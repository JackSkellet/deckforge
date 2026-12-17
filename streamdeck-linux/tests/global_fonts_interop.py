#!/usr/bin/env python3
"""Native global Style preferences, custom-style isolation, SDK events and restart."""
import argparse,hashlib,json,os,subprocess,sys,tempfile,uuid,zipfile
from pathlib import Path
from display_targets_interop import make_plugin,wait,rows,action,decode,KEY,DIAL
from sample_interop import COUNTER_LOCK_SHA256
from system_interop import Host
from native_action_wheel_interop import private_desktop
from native_editor_interop import environment,cleanup,command,wait as wait_native,result
ROOT=Path(__file__).resolve().parents[1]
SCRIPT=r'''
const b=window.deckforge,cmd=p=>b.request('command',p),snap=()=>b.request('snapshot'),phase=__PHASE__;
const pause=ms=>new Promise(r=>setTimeout(r,ms));const until=async(f,label)=>{for(let i=0;i<160;i++){const v=await f();if(v)return v;await pause(35)}throw Error(label)};
const check=(ok,label)=>{if(!ok)throw Error(label)};
const key=async index=>(await snap()).slots.find(s=>s.controller==='Keypad'&&s.index===index);
const dial=async()=>(await snap()).slots.find(s=>s.controller==='Encoder'&&s.index===0);
const button=(root,text)=>[...root.querySelectorAll('button')].find(e=>e.textContent.trim()===text&&!e.disabled);
const modal=()=>document.querySelector('dialog[open]');
const field=label=>[...modal().querySelectorAll('label')].find(e=>e.querySelector('span')?.textContent===label)?.querySelector('input,select');
function set(input,value){Object.getOwnPropertyDescriptor(input.tagName==='SELECT'?HTMLSelectElement.prototype:HTMLInputElement.prototype,'value').set.call(input,String(value));input.dispatchEvent(new Event(input.tagName==='SELECT'?'change':'input',{bubbles:true}));}
await until(async()=>{const s=await snap();if(!s.simulate)throw Error('Simulation required');return s.plugins.some(p=>p.connected)},'SDK registration');
if(phase==='edit'){
 const retained=(await b.request('ui_state_get'))?.formDrafts?.['global-font-settings'];
 if(!retained?.dirty){
  (await until(()=>button(document,'Preferences'),'Preferences')).click();
  (await until(()=>modal()&&button(modal(),'Style'),'Style preferences')).click();
  await until(()=>field('Default font family')?.querySelector('option[value="DejaVu Serif"]'),'font list');
  set(field('Default font size'),21);button(modal(),'Revert font changes').click();
  await until(()=>field('Default font size').value==='12','Revert restores saved defaults');
  set(field('Default font size'),23);set(field('Default font family'),'DejaVu Serif');set(field('Default key title colour'),'#00ff00');
  [...modal().querySelectorAll('label')].find(e=>e.textContent.trim()==='Show dial titles').querySelector('input').click();
  await until(async()=>{const u=await b.request('ui_state_get');return u?.formDrafts?.['global-font-settings']?.value.keys.fontSize===23},'retained font draft');
  check((await key(0)).appearance.title_parameters.fontSize===12,'Draft applied before Apply');
  void b.request('_test_result',{ok:true,result:{phase:'waiting',revert:true,draft_only:true}});await new Promise(()=>{});
 }
 await until(()=>modal()&&field('Default font size')?.value==='23','restored Style draft');
 check((await key(0)).appearance.title_parameters.fontSize===12,'Recreated draft applied prematurely');
 const defaultBefore=(await key(0)).preview,customBefore=(await key(2)).preview;
 button(modal(),'Apply font defaults').click();
 await until(async()=>(await snap()).font_preferences.keys.fontSize===23,'applied global defaults');
 const normal=await key(0),custom=await key(2),rotary=await dial();
 check(normal.preview!==defaultBefore&&normal.appearance.title_parameters.fontFamily==='DejaVu Serif','Default key did not redraw');
 check(custom.preview===customBefore&&custom.appearance.title_parameters.fontSize===18,'Custom key style changed');
 check(rotary.appearance.title_parameters.showTitle===false,'Dial titles not hidden');
 check((await key(1)).appearance.title_parameters.fontSize===17,'Other custom style changed');
 (await until(()=>document.querySelector('[aria-label="Close Preferences"]'),'close preferences')).click();
 document.querySelectorAll('.deck-key')[1].click();
 const details=await until(()=>document.querySelector('.appearance-options'),'key appearance');if(!details.open)details.querySelector('summary').click();
 (await until(()=>button(document,'Reset title style'),'reset style')).click();
 await until(()=>document.querySelector('.selected-art[aria-busy="false"] img[alt="Draft appearance preview"]'),'reset preview');
 check((await key(1)).appearance.title_parameters.fontSize===17,'Reset preview changed saved state');
 (await until(()=>button(document,'Save changes'),'save reset')).click();
 await until(async()=>{const s=await key(1);return s.appearance.title_parameters.fontSize===23&&!s.appearance.style_custom},'reset inherits global');
 return {global_applied:true,custom_style_preserved:true,dial_title_hidden:true,draft_recreated:true,reset_inherits:true,usb_access:false};
}
const s=await snap();check(s.font_preferences.keys.fontSize===23&&s.font_preferences.keys.fontFamily==='DejaVu Serif','Defaults lost on restart');
check((await key(0)).appearance.title_parameters.fontSize===23&&(await key(1)).appearance.title_parameters.fontSize===23,'Inherited style lost');
check((await key(2)).appearance.title_parameters.fontSize===18,'Custom style lost');
check((await dial()).appearance.title_parameters.showTitle===false,'Dial visibility lost');
for(let i=0;i<3;i++)check((await key(i)).settings.keep===42,'Action settings changed');
await cmd({command:'export_profile',path:__EXPORT__});
return {restart_preserved:true,settings_preserved:true,usb_access:false};
'''
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,default=ROOT/'target/release/deckforge');p.add_argument('--output',type=Path,required=True);p.add_argument('--inside',action='store_true');a=p.parse_args();binary=a.binary.resolve(strict=True);out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
 if not a.inside:
  subprocess.run(['unshare','--user','--map-root-user','--net','--',sys.executable,str(Path(__file__).resolve()),'--inside','--binary',str(binary),'--output',str(out)],check=True);return
 sample=ROOT.parent/'evidence/official-samples/counter';sdk=sample/'node_modules/@elgato/streamdeck';assert hashlib.sha256((sample/'package-lock.json').read_bytes()).hexdigest()==COUNTER_LOCK_SHA256
 report={'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'phases':[]}
 with private_desktop(ROOT,out),tempfile.TemporaryDirectory(prefix='df-global-fonts-') as tmp:
  root=Path(tmp);plugin,proof=make_plugin(root,sdk);manifest=json.loads((plugin/'manifest.json').read_text())
  for act in manifest['Actions']:
   for state in act['States']:
    for field in ['FontFamily','FontSize','FontStyle','FontUnderline','TitleAlignment','TitleColor','ShowTitle']:state.pop(field,None)
  (plugin/'manifest.json').write_text(json.dumps(manifest));script=plugin/'plugin.mjs';script.write_text(script.read_text().replace("await streamDeck.connect();", "connection.on('titleParametersDidChange',m=>record('title_parameters',{context:m.context,style:m.payload.titleParameters,state:m.payload.state}));\nawait streamDeck.connect();"))
  tracked=['dist/plugin/actions/key.js','dist/plugin/actions/dial.js','dist/plugin/connection.js'];hashes={p:hashlib.sha256((sdk/p).read_bytes()).hexdigest() for p in tracked};report['sdk_sha256']=hashes
  state=root/'state';host=Host(binary,[plugin],state,out/'setup.log').ready();contexts=[]
  try:
   wait(host,proof,lambda:host.state()['plugins'][0]['connected'],'SDK ready')
   for i,label in enumerate(['default','reset','custom']):
    host.post({'command':'assign','controller':'Keypad','index':i,'uuid':KEY});s=next(s for s in host.state()['slots'] if s['controller']=='Keypad' and s['index']==i);contexts.append(s['context']);host.post({'command':'settings','context':s['context'],'settings':{'label':label,'keep':42}})
    if i:host.post({'command':'appearance','context':s['context'],'expected_state':0,'state':0,'title_parameters':{'fontSize':16+i,'titleColor':'#ff0000' if i==1 else '#0000ff'}})
   host.post({'command':'assign','controller':'Encoder','index':0,'uuid':DIAL});d=action(host,'Encoder');nonce=str(uuid.uuid4());host.post({'command':'settings','context':d['context'],'settings':{'displayProbe':{'nonce':nonce,'method':'setFeedback','value':{}}}})
   wait(host,proof,lambda:any(r.get('nonce')==nonce and r['kind']=='done' for r in rows(proof)),'event barrier')
  finally:host.stop()
  baseline=len(rows(proof));archive=root/'export.streamDeckProfile'
  for phase in ['edit','restart']:
   test=root/'native.js';result_file=root/(phase+'.json');test.write_text(SCRIPT.replace('__PHASE__',json.dumps(phase)).replace('__EXPORT__',json.dumps(str(archive))))
   env=environment(root);env.update(DECKFORGE_WEBVIEW_TEST_SCRIPT=str(test),DECKFORGE_WEBVIEW_TEST_RESULT=str(result_file),DECKFORGE_CAPTURE=str(out/(phase+'.png')))
   with (out/(phase+'.log')).open('w') as log:
    process=subprocess.Popen([str(binary),'desktop','--simulate','--state',str(state),'--port','0'],env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
    try:
     if phase=='edit':
      waiting=wait_native(lambda:result(result_file,'waiting'),'Style draft');report['phases'].append(waiting['result']);result_file.unlink();command(binary,state,'close');wait_native(lambda:not command(binary,state,'status')['window_open'],'closed editor');command(binary,state,'show')
     code=process.wait(timeout=35);r=result(result_file);assert code==0 and r,r;report['phases'].append(r['result'])
    finally:cleanup(process)
  events=[r for r in rows(proof)[baseline:] if r['kind']=='title_parameters'];assert any(r['context']==contexts[0] and r['style']['fontSize']==23 for r in events);assert not any(r['context']==contexts[2] for r in events);assert any(r['style']['showTitle'] is False for r in events);report['sdk_style_events']=len(events)
  found={}
  with zipfile.ZipFile(archive) as z:
   for name in z.namelist():
    if not name.endswith('manifest.json'):continue
    for ctrl in json.loads(z.read(name)).get('Controllers',[]):
     for act in ctrl.get('Actions',{}).values():
      label=act.get('Settings',{}).get('label')
      if label:found[label]=act
  assert set(found)=={'default','reset','custom'},found.keys()
  for label in ['default','reset']:assert 'FontSize' not in found[label]['States'][0],label
  assert found['custom']['States'][0]['FontSize']==18;report['export_preserves_inheritance']=True
  assert all(hashlib.sha256((sdk/p).read_bytes()).hexdigest()==h for p,h in hashes.items())
 report['ok']=True;(out/'proof.json').write_text(json.dumps(report,indent=2)+'\n');print('PASS native global fonts, custom isolation, retained drafts, style reset, SDK notifications, restart and export')
if __name__=='__main__':main()
