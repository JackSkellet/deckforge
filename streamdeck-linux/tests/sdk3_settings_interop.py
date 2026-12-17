#!/usr/bin/env python3
"""Unchanged SDK 3 settings lifecycle through host and native property inspectors."""
import argparse,hashlib,json,os,select,subprocess,sys,tempfile
from pathlib import Path
from system_interop import Host
from resources_interop import rows,wait
from native_editor_interop import cleanup

SDK_INTEGRITY='sha512-Y7vfZH8YB442+iYleey/lNF4WRY8y5OKlY3e0FxKlDDl9Ztc9NLSwiwIy6PZRK87NrJVeq7IXoFxH6PkcZQLkA=='
JS=r'''
import streamDeck from __SDK__;
import {connection} from __CONNECTION__;
import {settingsCache} from __CACHE__;
import {appendFileSync,readFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const record=(kind,value={})=>appendFileSync(__PROOF__,JSON.stringify({kind,...value})+'\n');
const phase=readFileSync(__PHASE__,'utf8').trim(),owner=__OWNER__;
let actionChanges=0,globalChanges=0;const receivedIds=new Set();
streamDeck.settings.onDidReceiveSettings(e=>{actionChanges++;record('action_change',{settings:e.payload.settings})});
streamDeck.settings.onDidReceiveGlobalSettings(e=>{globalChanges++;record('global_change',{settings:e.settings})});
connection.on('didReceiveGlobalSettings',m=>{if(m.id)receivedIds.add(m.id)});
connection.on('sendToPlugin',async m=>{
 if(m.payload?.kind==='pi_complete'){
  try{
   const action=streamDeck.actions.getActionById(m.context);
   assert.deepEqual(await action.getSettings(),{fromPI:owner});
   assert.deepEqual(await streamDeck.settings.getGlobalSettings(),{globalPI:owner});
   assert.equal(actionChanges,1);assert.equal(globalChanges,1);
   record('pi_complete',{actionChanges,globalChanges,distinctPI:m.payload.distinctPI});
  }catch(e){record('failure',{message:String(e)})}
 }
});
streamDeck.actions.onWillAppear(async ev=>{
 try{
  const action=ev.action;
  if(phase==='restart'){
   assert.deepEqual(await action.getSettings(),{fromPI:owner});
   assert.deepEqual(await streamDeck.settings.getGlobalSettings(),{globalPI:owner});
   assert.equal(actionChanges,0);assert.equal(globalChanges,0);record('restored');return;
  }
  await action.setSettings({owner,nested:{value:7}});
  await streamDeck.settings.setGlobalSettings({owner,secret:'fixture-'+owner});
  // Clear only SDK's local cache to exercise its actual correlated wire request.
  settingsCache.clear();
  const values=await Promise.all(Array.from({length:12},()=>action.getSettings()));
  for(const value of values)assert.deepEqual(value,{owner,nested:{value:7}});
  values[0].nested.value=999;assert.equal((await action.getSettings()).nested.value,7);
  for(const value of await Promise.all(Array.from({length:12},()=>streamDeck.settings.getGlobalSettings())))assert.deepEqual(value,{owner,secret:'fixture-'+owner});
  // Wire replies can complete after SDK resolves several simultaneous listeners.
  await new Promise(resolve=>setTimeout(resolve,80));
  assert.equal(receivedIds.size,12);assert.equal(actionChanges,0);assert.equal(globalChanges,0);
  record('ready',{correlatedGlobals:receivedIds.size,actionChanges,globalChanges,cacheClone:true});
 }catch(e){record('failure',{message:String(e),stack:e.stack})}
});
process.on('unhandledRejection',e=>record('failure',{message:String(e)}));
await streamDeck.connect();record('connected');
'''
PI=r'''<!doctype html><html><body>SDK settings probe<script>
window.connectElgatoStreamDeckSocket=(port,registration,event,info,actionInfo)=>{
 const action=JSON.parse(actionInfo),owner=action.action.slice(0,-4),ws=new WebSocket(`ws://127.0.0.1:${port}`);
 const send=(event,payload,id)=>ws.send(JSON.stringify({event,context:registration,action:action.action,payload,...(id?{id}:{})}));
 ws.onopen=()=>{ws.send(JSON.stringify({event,uuid:registration}));send('setSettings',{fromPI:owner});send('setGlobalSettings',{globalPI:owner});send('getSettings',undefined,'action-barrier');send('getGlobalSettings',undefined,'global-barrier')};
 const replies=new Set();ws.onmessage=({data})=>{const m=JSON.parse(data);if(m.id)replies.add(m.id);if(replies.size===2){replies.clear();send('sendToPlugin',{kind:'pi_complete',distinctPI:registration!==action.context})}};
};
</script></body></html>'''

def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--sdk-root',type=Path,default=Path('target/sdk3'));p.add_argument('--inside',action='store_true');p.add_argument('--output',type=Path,default=Path('target/plugin-compatibility/sdk3-settings'));a=p.parse_args();project=Path(__file__).resolve().parents[1];a.sdk_root=a.sdk_root.resolve();output=a.output.resolve();output.mkdir(parents=True,exist_ok=True);(output/'proof.json').unlink(missing_ok=True)
 assert (a.sdk_root/'package-lock.json').read_bytes()==(project/'tests/fixtures/sdk3/package-lock.json').read_bytes(),'Install the fixture SDK3 dependency lock'
 lock=json.loads((a.sdk_root/'package-lock.json').read_text());entry=lock['packages']['node_modules/@elgato/streamdeck'];assert entry['version']=='3.0.0' and entry['integrity']==SDK_INTEGRITY
 sdk=a.sdk_root/'node_modules/@elgato/streamdeck';assert json.loads((sdk/'package.json').read_text())['version']=='3.0.0'
 sdk_files={str(f.relative_to(sdk)):hashlib.sha256(f.read_bytes()).hexdigest() for f in sdk.rglob('*') if f.is_file()}
 if not a.inside:
  subprocess.run(['unshare','--user','--map-root-user','--net',sys.executable,str(Path(__file__).resolve()),'--inside','--sdk-root',str(a.sdk_root),'--output',str(output)],check=True);return
 subprocess.run(['ip','link','set','lo','up'],check=True)
 nodes=list((Path.home()/'.nvm/versions/node').glob('v*/bin/node'))
 with tempfile.TemporaryDirectory(prefix='sdk3-settings-') as directory:
  root=Path(directory);phase=root/'phase';phase.write_text('first');plugins=[];proofs=[]
  for suffix in ['primary','foreign']:
   owner='com.deckforge.sdk3-'+suffix;plugin=root/(owner+'.sdPlugin');plugin.mkdir();proof=plugin/'proof.jsonl';proofs.append(proof);plugins.append(plugin)
   source=JS
   for key,value in {'__SDK__':(sdk/'dist/plugin/index.js').as_uri(),'__CONNECTION__':(sdk/'dist/plugin/connection.js').as_uri(),'__CACHE__':(sdk/'dist/plugin/actions/cache.js').as_uri(),'__PROOF__':str(proof),'__PHASE__':str(phase),'__OWNER__':owner}.items():source=source.replace(key,json.dumps(value))
   (plugin/'plugin.mjs').write_text(source);(plugin/'inspector.html').write_text(PI)
   (plugin/'manifest.json').write_text(json.dumps({'UUID':owner,'Name':'SDK3 '+suffix,'Version':'1.0.0','SDKVersion':2,'Software':{'MinimumVersion':'7.1'},'CodePath':'plugin.mjs','Nodejs':{'Version':'20'},'Actions':[{'UUID':owner+'.key','Name':'Settings probe','Controllers':['Keypad'],'States':[{}],'PropertyInspectorPath':'inspector.html'}]}))
  for node in nodes:os.environ['DECKFORGE_NODE'+node.parent.parent.name.split('.')[0][1:]]=str(node)
  os.environ['HOME']=str(root/'home')
  for key in ['XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_STATE_HOME','XDG_CACHE_HOME']:os.environ[key]=str(root/key)
  runtime=root/'run';runtime.mkdir(mode=0o700);os.environ['XDG_RUNTIME_DIR']=str(runtime);os.environ['DBUS_SESSION_BUS_ADDRESS']='unix:path='+str(runtime/'absent-bus');os.environ.pop('WAYLAND_DISPLAY',None);os.environ['GDK_BACKEND']='x11';os.environ['WEBKIT_DISABLE_COMPOSITING_MODE']='1'
  read,write=os.pipe();xvfb=subprocess.Popen([str(project/'target/x11-layouts/tools/usr/bin/Xvfb'),'-displayfd',str(write),'-screen','0','1024x768x24','-nolisten','tcp'],pass_fds=(write,),stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL);os.close(write);number=b''
  while not number.endswith(b'\n'):
   assert select.select([read],[],[],5)[0];chunk=os.read(read,100);assert chunk;number+=chunk
  os.close(read);os.environ['DISPLAY']=':'+number.decode().strip();host=None
  try:
   host=Host(project/'target/release/deckforge',plugins,root/'state',output/'host.log').ready()
   for index,plugin in enumerate(plugins):host.post({'command':'assign','controller':'Keypad','index':index,'uuid':plugin.name.removesuffix('.sdPlugin')+'.key'})
   wait(host,proofs,lambda:all(any(r['kind']=='ready' for r in rows(p)) for p in proofs),'SDK3 correlated settings and isolation')
   contexts=[s['context'] for s in host.state()['slots'] if s['controller']=='Keypad']
   for context in contexts:host.post({'command':'open_inspector','context':context})
   wait(host,proofs,lambda:all(any(r['kind']=='pi_complete' for r in rows(p)) for p in proofs),'native inspector settings event lifecycle')
   assert all(next(r for r in rows(p) if r['kind']=='pi_complete')['distinctPI'] for p in proofs)
   host.stop();phase.write_text('restart');host=Host(project/'target/release/deckforge',plugins,root/'state',output/'restart.log').ready()
   wait(host,proofs,lambda:all(any(r['kind']=='restored' for r in rows(p)) for p in proofs),'SDK3 restart settings restore')
   assert sdk_files=={str(f.relative_to(sdk)):hashlib.sha256(f.read_bytes()).hexdigest() for f in sdk.rglob('*') if f.is_file()}
   (output/'sdk-files.json').write_text(json.dumps(sdk_files,indent=2)+'\n')
   (output/'proof.json').write_text(json.dumps({'sdk_version':'3.0.0','sdk_integrity':SDK_INTEGRITY,'lock_sha256':hashlib.sha256((a.sdk_root/'package-lock.json').read_bytes()).hexdigest(),'host_sha256':hashlib.sha256((project/'target/release/deckforge').read_bytes()).hexdigest(),'plugins':[[r for r in rows(p)] for p in proofs],'private_network':True,'usb_used':False},indent=2)+'\n')
  finally:
   if host:host.stop()
   cleanup(xvfb)
   for i,p in enumerate(proofs):
    if p.exists():(output/f'plugin-{i}.jsonl').write_bytes(p.read_bytes())
 print('PASS: unchanged SDK3 concurrent settings, cache independence, PI-only change events, two-plugin isolation and restart persistence.')
if __name__=='__main__':main()
