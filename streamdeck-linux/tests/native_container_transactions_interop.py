#!/usr/bin/env python3
"""Native container Save failure, running sequence preservation, retry and unchanged SDK execution."""
import argparse,hashlib,json,subprocess,sys,tempfile
from pathlib import Path
from native_action_wheel_interop import private_desktop
from native_editor_interop import environment,cleanup,result
from sample_interop import COUNTER_LOCK_SHA256
from display_targets_interop import make_plugin
ROOT=Path(__file__).resolve().parents[1]
SCRIPT=r'''
const b=window.deckforge,cmd=p=>b.request('command',p),snap=()=>b.request('snapshot'),pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(f,label)=>{for(let i=0;i<180;i++){const v=await f();if(v)return v;await pause(30)}throw Error(label)};
const check=(ok,label)=>{if(!ok)throw Error(label)};
const MULTI='com.elgato.streamdeck.multiactions.routine',COUNTER='com.deckforge.display-target-probe.key',DELAY='com.elgato.streamdeck.multiactions.delay';
const parent=async()=>(await snap()).slots.find(s=>s.uuid===MULTI);
const button=text=>[...document.querySelectorAll('button')].find(e=>e.textContent.trim()===text&&!e.disabled);
await until(async()=>{const s=await snap();check(s.simulate,'Simulation required');return s.plugins.some(p=>p.connected)},'SDK ready');
if(__PHASE__==='restart'){
 const s=await parent();check(s.context===__CONTEXT__&&s.multi_children[0].length===2,'Container lost on restart');
 check(s.multi_children[0][1].settings.count===1&&s.raw.FutureParent===81&&!s.multi_running,'Child settings/run state lost');
 return {restart_preserved:true,usb_access:false};
}
await cmd({command:'assign',controller:'Keypad',index:0,uuid:MULTI});let p=await parent();const context=p.context;
await cmd({command:'multi_save',context,raw:{Actions:[{Actions:[{UUID:DELAY,ActionID:'wait',Settings:{delay:30000},States:[{}]}]},{Actions:[]}],FutureParent:81}});
document.querySelectorAll('.deck-key')[0].click();
await until(()=>document.querySelector('.sequence-row')?.textContent.includes(DELAY),'saved delay row');
const select=await until(()=>document.querySelector('select[aria-label="Action to add"]'),'sequence action picker');
Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype,'value').set.call(select,COUNTER);select.dispatchEvent(new Event('change',{bubbles:true}));
(await until(()=>[...document.querySelectorAll('.add-action button')].find(e=>e.textContent==='Add'&&!e.disabled),'Add child')).click();
await until(()=>document.querySelectorAll('.sequence-row').length===2,'draft child');
await cmd({command:'input',event:'keyDown',index:0});await cmd({command:'input',event:'keyUp',index:0});await until(async()=>(await parent()).multi_running,'running delay');
const revision=(await snap()).history.revision;
await b.request('_test_progress',{stage:'deckforge-save-arm'});(await until(()=>button('Save changes'),'save draft')).click();
await until(()=>document.body.textContent.includes('Flush session contents'),'save error');p=await parent();
check(p.multi_running&&p.multi_children[0].length===1&&p.raw.FutureParent===81,'Failed save stopped/changed running sequence');
check((await snap()).history.revision===revision&&document.querySelectorAll('.sequence-row').length===2,'Failed save lost draft/history');
await b.request('_test_progress',{stage:'deckforge-save-clear'});(await until(()=>button('Save changes'),'retry')).click();
await until(async()=>{const p=await parent();return p.multi_children[0].length===2&&!p.multi_running},'committed edit cancels old run');
p=await parent();const raw=JSON.parse(JSON.stringify(p.raw));raw.Actions[0].Actions[0].Settings.delay=0;await cmd({command:'multi_save',context,raw});
await cmd({command:'input',event:'keyDown',index:0});await cmd({command:'input',event:'keyUp',index:0});
await until(async()=>{const p=await parent();return !p.multi_running&&p.multi_children[0][1].settings.count===1},'saved SDK child executes');
return {context,failed_save_kept_running_sequence:true,draft_and_history_preserved:true,retry_cancelled_old_run:true,unchanged_sdk_child_executed:true,usb_access:false};
'''

def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,default=ROOT/'target/release/deckforge');p.add_argument('--output',type=Path,required=True);p.add_argument('--inside',action='store_true');a=p.parse_args();binary=a.binary.resolve(strict=True);out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
 if not a.inside:subprocess.run(['unshare','--user','--map-root-user','--net','--',sys.executable,str(Path(__file__).resolve()),'--inside','--binary',str(binary),'--output',str(out)],check=True);return
 sample=ROOT.parent/'evidence/official-samples/counter';assert hashlib.sha256((sample/'package-lock.json').read_bytes()).hexdigest()==COUNTER_LOCK_SHA256;sdk=sample/'node_modules/@elgato/streamdeck';tracked=['dist/plugin/actions/key.js','dist/plugin/connection.js'];hashes={name:hashlib.sha256((sdk/name).read_bytes()).hexdigest() for name in tracked};report={'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'sdk':'2.0.4','sdk_sha256':hashes,'phases':[],'private_home_network_desktop':True,'usb_access':False}
 with private_desktop(ROOT,out),tempfile.TemporaryDirectory(prefix='df-native-canvas-') as tmp:
  root=Path(tmp);state=root/'state';arm=root/'arm';trace=root/'trace';shim=root/'fault.so';subprocess.run(['cc','-shared','-fPIC','-O2','-o',str(shim),str(ROOT/'tests/fixtures/session_save_fault.c'),'-ldl'],check=True)
  plugin,_=make_plugin(root,sdk);entry=plugin/'plugin.mjs';entry.write_text(entry.read_text().replace('await streamDeck.connect();',"connection.on('keyUp',async m=>{const a=streamDeck.actions.getActionById(m.context);const settings={...m.payload.settings,count:(m.payload.settings.count??0)+1};await a.setSettings(settings);await a.setTitle(String(settings.count));});\nawait streamDeck.connect();"))
  context=None
  for phase in ['edit','restart']:
   script=root/'test.js';proof=root/(phase+'.json');script.write_text(SCRIPT.replace('__PHASE__',json.dumps(phase)).replace('__CONTEXT__',json.dumps(context)))
   env=environment(root);env.update(DECKFORGE_WEBVIEW_TEST_SCRIPT=str(script),DECKFORGE_WEBVIEW_TEST_RESULT=str(proof),DECKFORGE_CAPTURE=str(out/(phase+'.png')),LD_PRELOAD=str(shim),DECKFORGE_TEST_SAVE_ROOT=str(state),DECKFORGE_TEST_SAVE_ARM=str(arm),DECKFORGE_TEST_SAVE_TRACE=str(trace),DECKFORGE_TEST_SAVE_PROGRESS='1')
   with (out/(phase+'.log')).open('w') as log:
    process=subprocess.Popen([str(binary),'desktop','--simulate','--state',str(state),'--port','0','--plugin',str(plugin)],env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
    try:
     code=process.wait(timeout=40);value=result(proof);assert code==0 and value,value;context=value['result'].get('context',context);report['phases'].append(value['result'])
    finally:arm.unlink(missing_ok=True);cleanup(process)
  assert trace.read_text().splitlines()==['file-sync-enter'],'Fault was not limited to the intended Save'
 assert all(hashlib.sha256((sdk/name).read_bytes()).hexdigest()==digest for name,digest in hashes.items());report['ok']=True;(out/'proof.json').write_text(json.dumps(report,indent=2)+'\n');print('PASS native container failure/retry, running sequence preservation, SDK child and restart')
if __name__=='__main__':main()
