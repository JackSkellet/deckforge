#!/usr/bin/env python3
"""Native failed Save/retry and canvas replacement/removal with unchanged Counter."""
import argparse,hashlib,json,subprocess,sys,tempfile
from pathlib import Path
from native_action_wheel_interop import private_desktop
from native_editor_interop import environment,cleanup,result
from sample_interop import COUNTER_LOCK_SHA256
ROOT=Path(__file__).resolve().parents[1]
SCRIPT=r'''
const b=window.deckforge,cmd=p=>b.request('command',p),snap=()=>b.request('snapshot'),pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(f,label)=>{for(let i=0;i<170;i++){const v=await f();if(v)return v;await pause(30)}throw Error(label)};
const check=(ok,label)=>{if(!ok)throw Error(label)};
const key=async()=>(await snap()).slots.find(s=>s.controller==='Keypad'&&s.index===0);
const button=text=>[...document.querySelectorAll('button')].find(e=>e.textContent.trim()===text&&!e.disabled);
const field=label=>[...document.querySelectorAll('label.field')].find(e=>e.querySelector('span')?.textContent===label)?.querySelector('input');
await until(async()=>{const s=await snap();check(s.simulate,'Simulation required');return s.plugins.some(p=>p.connected)},'Counter ready');
if(__PHASE__==='restart'){
 const s=await key();check(s.context===__CONTEXT__&&(s.settings.count??0)===0,'Canvas state lost on restart');
 check((await snap()).slots.length===2,'Empty assignment lost');return {restart_preserved:true,usb_access:false};
}
await cmd({command:'assign',controller:'Keypad',index:0,uuid:'com.elgato.counter.action'});let s=await key();const original=s.context;
await cmd({command:'settings',context:original,settings:{count:0,incrementBy:1,keep:73}});
await until(async()=>(await key()).title==='0','Counter title');document.querySelectorAll('.deck-key')[0].click();
const input=await until(()=>field('Increment by'),'native increment control');Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(input,'3');input.dispatchEvent(new Event('input',{bubbles:true}));
await until(()=>button('Save changes'),'dirty save');const revision=(await snap()).history.revision;
await b.request('_test_progress',{stage:'deckforge-save-arm'});button('Save changes').click();
await until(()=>document.body.textContent.includes('Flush session contents'),'save error');
s=await key();check(s.settings.incrementBy===1&&s.settings.keep===73,'Failed Save changed live settings');check((await snap()).history.revision===revision,'Failed Save created history');
check(field('Increment by').value==='3','Failed Save lost draft');
await b.request('_test_progress',{stage:'deckforge-save-clear'});(await until(()=>button('Save changes'),'retry save')).click();
await until(async()=>(await key()).settings.incrementBy===3,'retry committed');
await cmd({command:'input',event:'keyDown',index:0});await cmd({command:'input',event:'keyUp',index:0});await until(async()=>(await key()).settings.count===3,'Counter uses saved increment');
await cmd({command:'assign',controller:'Keypad',index:1,uuid:'com.elgato.counter.action'});check((await snap()).slots.length===2,'Empty slot assignment');
await cmd({command:'input',event:'keyDown',index:0});check((await key()).settings.count===3,'Counter activated before key release');
await cmd({command:'assign',controller:'Keypad',index:0,uuid:'com.elgato.counter.action'});
s=await until(async()=>{const s=await key();return s.context!==original&&s.title==='0'&&s},'replacement identity');const replacement=s.context;
await cmd({command:'input',event:'keyUp',index:0});await pause(70);check(((await key()).settings.count??0)===0,'Late release changed replacement');
await cmd({command:'remove',context:replacement});await until(async()=>!(await key()),'removed control');
(await until(()=>{const e=button('Undo');return e?.title.includes('Remove')&&e},'undo removal')).click();await until(async()=>(await key())?.context===replacement,'removed identity restored');
return {failed_save_preserved_state_and_draft:true,retry_saved:true,counter_increment_verified:true,assignment_replacement_removal:true,late_release_ignored:true,undo_restored_identity:true,replacement,usb_access:false};
'''
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,default=ROOT/'target/release/deckforge');p.add_argument('--output',type=Path,required=True);p.add_argument('--inside',action='store_true');a=p.parse_args();binary=a.binary.resolve(strict=True);out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
 if not a.inside:subprocess.run(['unshare','--user','--map-root-user','--net','--',sys.executable,str(Path(__file__).resolve()),'--inside','--binary',str(binary),'--output',str(out)],check=True);return
 sample=ROOT.parent/'evidence/official-samples/counter';assert hashlib.sha256((sample/'package-lock.json').read_bytes()).hexdigest()==COUNTER_LOCK_SHA256;plugin=sample/'com.elgato.counter.sdPlugin';source=plugin/'bin/plugin.js';original=hashlib.sha256(source.read_bytes()).hexdigest();report={'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'counter_sha256':original,'phases':[],'private_home_network_desktop':True,'usb_access':False}
 with private_desktop(ROOT,out),tempfile.TemporaryDirectory(prefix='df-native-canvas-') as tmp:
  root=Path(tmp);state=root/'state';arm=root/'arm';trace=root/'trace';shim=root/'fault.so';subprocess.run(['cc','-shared','-fPIC','-O2','-o',str(shim),str(ROOT/'tests/fixtures/session_save_fault.c'),'-ldl'],check=True)
  context=None
  for phase in ['edit','restart']:
   script=root/'test.js';proof=root/(phase+'.json');script.write_text(SCRIPT.replace('__PHASE__',json.dumps(phase)).replace('__CONTEXT__',json.dumps(context)))
   env=environment(root);env.update(DECKFORGE_WEBVIEW_TEST_SCRIPT=str(script),DECKFORGE_WEBVIEW_TEST_RESULT=str(proof),DECKFORGE_CAPTURE=str(out/(phase+'.png')),LD_PRELOAD=str(shim),DECKFORGE_TEST_SAVE_ROOT=str(state),DECKFORGE_TEST_SAVE_ARM=str(arm),DECKFORGE_TEST_SAVE_TRACE=str(trace),DECKFORGE_TEST_SAVE_PROGRESS='1')
   with (out/(phase+'.log')).open('w') as log:
    process=subprocess.Popen([str(binary),'desktop','--simulate','--state',str(state),'--port','0','--plugin',str(plugin)],env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
    try:
     code=process.wait(timeout=40);value=result(proof);assert code==0 and value,value;context=value['result'].get('replacement',context);report['phases'].append(value['result'])
    finally:arm.unlink(missing_ok=True);cleanup(process)
  assert trace.read_text().splitlines()==['file-sync-enter'],'Fault was not limited to the intended Save'
 assert hashlib.sha256(source.read_bytes()).hexdigest()==original;report['ok']=True;(out/'proof.json').write_text(json.dumps(report,indent=2)+'\n');print('PASS native failed Save/retry, unchanged Counter, canvas edits, Undo and restart')
if __name__=='__main__':main()
