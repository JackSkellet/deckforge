#!/usr/bin/env python3
"""Missing plugin lookup and recovery in private native state.

Only lookup contacts the anonymous public catalog. Recovery installs a generated
local Node plugin, never the real OBS plugin, and exercises its WebSocket action.
"""
import argparse,hashlib,json,os,select,subprocess,tempfile,zipfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
ID='com.elgato.obsstudio'
ACTION=ID+'.fixture'
JS=r'''
const b=window.deckforge,phase=__PHASE__,action=__ACTION__;
const pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(fn,label)=>{for(let i=0;i<300;i++){const x=await fn();if(x)return x;await pause(50)}throw Error('Timeout '+label)};
const state=()=>b.request('snapshot');
if(!(await state()).simulate)throw Error('Private simulation required');
const slot=await until(async()=>{const s=await state();return s.slots.find(x=>x.uuid===action)},'imported action');
if(slot.settings.keep!=='opaque'||slot.title!=='Saved title')throw Error('Imported data lost');
if(phase==='lookup'){
 if(slot.available)throw Error('Fixture plugin already installed');
 (await until(()=>document.querySelector('.deck-key'),'key')).click();
 const section=await until(()=>document.querySelector('[aria-label="Missing plugin"]'),'recovery controls');
 const find=await until(()=>[...section.querySelectorAll('button')].find(x=>x.textContent==='Find plugin on Marketplace'),'find button');
 find.click();
 const start=performance.now();await state();if(performance.now()-start>1000)throw Error('Lookup blocked editor snapshot');
 await until(()=>[...section.querySelectorAll('button')].find(x=>x.textContent==='Open plugin page'),'exact catalog match');
 if(!section.textContent.includes('Catalog version'))throw Error('No release detail');
 if((await state()).plugins.length)throw Error('Lookup installed a plugin');
 section.scrollIntoView({block:'center'});
 return {phase,context:slot.context,settings:slot.settings,catalog_match:true,read_only:true};
}
if(phase==='restore')await b.request('command',{command:'install_plugin',path:__PLUGIN__});
const restored=await until(async()=>{const s=await state();const p=s.plugins.find(p=>p.id==='com.elgato.obsstudio');const a=s.slots.find(x=>x.uuid===action);return p?.connected&&a?.available&&a},'backend registration and restored action');
if(restored.context!==slot.context||restored.settings.keep!=='opaque'||restored.title!=='Saved title')throw Error('Assignment changed during repair');
if(phase==='restore'){
 if(restored.settings.count!==11)throw Error('Original settings not preserved');
 await b.request('command',{command:'input',event:'keyDown',index:0});
 await b.request('command',{command:'input',event:'keyUp',index:0});
}
const working=await until(async()=>{const a=(await state()).slots.find(x=>x.uuid===action);return a.settings.count===12&&a},'saved plugin action result');
if(working.title!=='Saved title'||working.settings.keep!=='opaque')throw Error('Action overwrote unrelated data');
return {phase,context:working.context,settings:working.settings,available:working.available,connected:true,title:working.title};
'''
BACKEND=r'''
import {appendFileSync} from 'node:fs';
const args=Object.fromEntries(process.argv.slice(2).reduce((a,v,i,all)=>i%2===0?[...a,[v,all[i+1]]]:a,[]));
const settings=new Map();
const ws=new WebSocket('ws://127.0.0.1:'+args['-port']);
ws.addEventListener('open',()=>ws.send(JSON.stringify({event:args['-registerEvent'],uuid:args['-pluginUUID']})));
ws.addEventListener('message',({data})=>{
 const m=JSON.parse(data);
 if(m.event==='willAppear'||m.event==='didReceiveSettings'){
  settings.set(m.context,m.payload.settings);appendFileSync(__EVENTS__,JSON.stringify({event:m.event,context:m.context,settings:m.payload.settings})+'\n');
 }
 if(m.event==='keyDown'){
  const value={...settings.get(m.context),count:(settings.get(m.context)?.count||0)+1};
  settings.set(m.context,value);ws.send(JSON.stringify({event:'setSettings',context:m.context,payload:value}));
 }
});
'''
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,default=ROOT/'target/release/deckforge');p.add_argument('--output',type=Path,required=True);a=p.parse_args();binary=a.binary.resolve(strict=True);out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
 with tempfile.TemporaryDirectory(prefix='df-missing-plugin-') as tmp:
  root=Path(tmp);env=os.environ.copy()
  for k in ['HOME','XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_STATE_HOME','XDG_CACHE_HOME','XDG_RUNTIME_DIR']:
   d=root/k;d.mkdir(mode=0o700);env[k]=str(d)
  env.update(DBUS_SESSION_BUS_ADDRESS='unix:path='+str(root/'absent-bus'),NO_AT_BRIDGE='1',GSETTINGS_BACKEND='memory',GDK_BACKEND='x11',DECKFORGE_NODE24='/usr/bin/node')
  for k in ['WAYLAND_DISPLAY','AT_SPI_BUS_ADDRESS','DECKFORGE_CAPTURE','DECKFORGE_WEBVIEW_TEST_SCRIPT','DECKFORGE_WEBVIEW_TEST_RESULT']:env.pop(k,None)
  plugin=root/(ID+'.sdPlugin');plugin.mkdir();events=root/'events.jsonl'
  (plugin/'backend.mjs').write_text(BACKEND.replace('__EVENTS__',json.dumps(str(events))))
  (plugin/'manifest.json').write_text(json.dumps({'UUID':ID,'Name':'Recovery fixture','Version':'1','CodePath':'backend.mjs','Nodejs':{'Version':'24'},'Actions':[{'UUID':ACTION,'Name':'Recovered action','Controllers':['Keypad'],'States':[{'Title':'Plugin title'}]}]}))
  profile=root/'missing.streamDeckProfile'
  with zipfile.ZipFile(profile,'w') as z:
   z.writestr('fixture.sdProfile/manifest.json',json.dumps({'Name':'Missing plugin fixture','Device':{'Model':'20GBD9901'},'Controllers':[{'Type':'Keypad','Actions':{'0,0':{'UUID':ACTION,'Name':'Retained action','Plugin':{'UUID':ID,'Name':'OBS fixture'},'Settings':{'count':11,'keep':'opaque'},'States':[{'Title':'Saved title','FontSize':18}]}}}]}))
  original=hashlib.sha256(profile.read_bytes()).hexdigest();r,w=os.pipe()
  with (out/'xvfb.log').open('w') as log:
   display=subprocess.Popen([str(ROOT/'target/x11-layouts/tools/usr/bin/Xvfb'),'-displayfd',str(w),'-screen','0','1400x1100x24','-nolisten','tcp','-noreset'],pass_fds=(w,),stdout=log,stderr=log,env=env);os.close(w)
   try:
    assert select.select([r],[],[],8)[0];env['DISPLAY']=':'+os.read(r,100).decode().strip();os.close(r);proofs=[]
    for phase in ['lookup','restore','restart']:
     script=root/(phase+'.js');script.write_text(JS.replace('__PHASE__',json.dumps(phase)).replace('__ACTION__',json.dumps(ACTION)).replace('__PLUGIN__',json.dumps(str(plugin))))
     result=out/(phase+'.json');result.unlink(missing_ok=True);runenv={**env,'DECKFORGE_WEBVIEW_TEST_SCRIPT':str(script),'DECKFORGE_WEBVIEW_TEST_RESULT':str(result),'DECKFORGE_CAPTURE':str(out/(phase+'.png'))}
     cmd=[str(binary),'desktop','--simulate','--state',str(root/'state'),'--port','0']
     if phase=='lookup':cmd+=['--profile',str(profile)]
     with (out/(phase+'.log')).open('w') as log:
      run=subprocess.run(cmd,env=runenv,stdout=log,stderr=log,timeout=40)
     assert run.returncode==0,(out/(phase+'.log')).read_text()[-2000:]
     proof=json.loads(result.read_text());assert proof['ok'],proof;proofs.append(proof['result'])
    assert len({p['context'] for p in proofs})==1
    assert hashlib.sha256(profile.read_bytes()).hexdigest()==original
    backend=[json.loads(l) for l in events.read_text().splitlines()]
    assert any(e['event']=='willAppear' and e['settings']['count']==11 for e in backend)
    assert any(e['event']=='willAppear' and e['settings']['count']==12 for e in backend)
    (out/'proof.json').write_text(json.dumps({'ok':True,'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'private_home_xdg_xvfb':True,'absent_dbus':True,'live_anonymous_catalog_only':True,'source_archive_unchanged':True,'generated_backend_settings_replayed':True,'phases':proofs},indent=2)+'\n')
   finally:display.terminate();display.wait(timeout=5)
 print('PASS native missing-plugin lookup, local recovery, key input and restart')
if __name__=='__main__':main()
