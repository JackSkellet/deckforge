#!/usr/bin/env python3
"""Backup MIME, warm GIO/cold opening, review lifetime, synthetic drop and actual restore."""
import argparse,hashlib,importlib.util,json,shutil,subprocess,tempfile
from pathlib import Path
from native_editor_interop import cleanup,environment,result,command,wait
SCRIPT=r'''
const b=window.deckforge,snap=()=>b.request('snapshot'),cmd=p=>b.request('command',p),api=p=>b.request('profile_backups',p),phase=__PHASE__;
const pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(f,label)=>{for(let i=0;i<220;i++){const v=await f();if(v)return v;await pause(25)}throw Error('Timeout '+label+' '+(document.querySelector('[role=alert]')?.textContent||''))};
const click=async name=>(await until(()=>[...document.querySelectorAll('button')].find(e=>e.textContent.trim()===name&&!e.disabled),name)).click();
const readPending=async()=>(await snap()).pending_backup_review;
if(!(await snap()).simulate)throw Error('Simulation required');
let pending=await readPending();
if(phase==='cold'){
 pending=await until(readPending,'cold review');await until(()=>document.querySelector('dialog')?.textContent.includes('Review replacement'),'cold dialog');
 const before=await snap();if(!document.querySelector('dialog input[type=checkbox]')||document.querySelector('dialog input[type=checkbox]').checked)throw Error('Cold open supplied consent');
 await click('Cancel restore');await until(async()=>!(await readPending()),'cold cancelled');
 const after=await snap();if(JSON.stringify(before.library)!==JSON.stringify(after.library)||JSON.stringify(before.slots)!==JSON.stringify(after.slots))throw Error('Cold open/cancel changed profiles');
 return {phase,cold_review_only:true,cancel_unchanged:true};
}
if(!pending){
 await cmd({command:'assign',controller:'Keypad',index:0,uuid:'com.elgato.streamdeck.system.text'});
 await api({operation:'export',path:__BACKUP__});await api({operation:'export',path:__OTHER__});
 const slot=(await snap()).slots[0];const input=await until(()=>[...document.querySelectorAll('label.field')].find(e=>e.querySelector('span')?.textContent==='Title')?.querySelector('textarea,input'),'title');
 Object.getOwnPropertyDescriptor(input.tagName==='TEXTAREA'?HTMLTextAreaElement.prototype:HTMLInputElement.prototype,'value').set.call(input,'Keep unsaved title');input.dispatchEvent(new Event('input',{bubbles:true}));input.dispatchEvent(new Event('change',{bubbles:true}));
 await until(async()=>(await b.request('ui_state_get')).drafts?.[slot.context]?.dirty,'unsaved title');
 void b.request('_test_result',{ok:true,result:{phase:'seed'}});await new Promise(()=>{});
}
await until(()=>document.querySelector('dialog')?.textContent.includes('Review replacement'),'warm review');
let ui=await b.request('ui_state_get');
if(!ui.formDrafts?.['backup-file-fixture']){
 document.querySelector('dialog input[type=checkbox]').click();await pause(50);
 ui=await b.request('ui_state_get');await b.request('ui_state_set',{state:{...ui,formDrafts:{...ui.formDrafts,'backup-file-fixture':{id:pending.review_id}}}});
 void b.request('_test_result',{ok:true,result:{phase:'review'}});await new Promise(()=>{});
}
if(ui.formDrafts['backup-file-fixture'].id!==pending.review_id)throw Error('Pending review identity lost');
if(document.querySelector('dialog input[type=checkbox]').checked)throw Error('Consent survived window recreation');
const slot=(await snap()).slots[0],draft=ui.drafts[slot.context];if(!draft?.dirty||draft.title!=='Keep unsaved title')throw Error('Opening backup lost action draft');
await b.request('open_file',{path:__BACKUP__});if((await readPending()).review_id!==pending.review_id)throw Error('Duplicate open replaced review');
let rejected=false;try{await b.request('open_file',{path:__OTHER__});}catch{rejected=true}if(!rejected||(await readPending()).review_id!==pending.review_id)throw Error('Another backup replaced review');
await click('Cancel restore');await until(async()=>!(await readPending()),'cancelled');
if(!(await b.request('ui_state_get')).drafts[slot.context]?.dirty)throw Error('Cancel lost draft');
(await until(()=>{const e=document.querySelector('dialog header button');return e&&!e.disabled&&e},'close available')).click();await until(()=>!document.querySelector('dialog[open]'),'closed panel');
window.dispatchEvent(new CustomEvent('deckforge-file-drag',{detail:{phase:'drop',path:__BACKUP__,kind:'backup',x:300,y:230}}));
pending=await until(readPending,'drop review');await until(()=>document.querySelector('dialog input[type=checkbox]'),'drop confirmation');
if((await snap()).slots[0].context!==slot.context)throw Error('Drop restored without consent');
document.querySelector('dialog input[type=checkbox]').click();await click('Restore profiles');
await until(()=>document.querySelector('dialog')?.textContent.includes('Profiles restored.'),'restore complete');
if(await readPending())throw Error('Completed review was not cleared');
if((await b.request('ui_state_get')).drafts[slot.context]?.dirty)throw Error('Restore kept replaced action draft');
return {phase,warm_gio_review:true,stable_review_across_recreation:true,duplicate_open_coalesced:true,second_backup_rejected:true,cancel_retained_draft:true,synthetic_drop_review:true,explicit_restore:true};
'''
def main():
 project=Path(__file__).resolve().parents[1];p=argparse.ArgumentParser();p.add_argument('--binary',type=Path,default=project/'target/release/deckforge');p.add_argument('--output',type=Path,required=True);a=p.parse_args();binary=a.binary.resolve();out=a.output.resolve();out.mkdir(parents=True,exist_ok=True);reports=[]
 with tempfile.TemporaryDirectory(prefix='deckforge-backup-open-') as d:
  root=Path(d);state=root/'data/deckforge';backup=root/'space % # library.streamDeckProfilesBackup';other=root/'other.streamDeckProfilesBackup'
  spec=importlib.util.spec_from_file_location('installer',project/'scripts/install-desktop.py');installer=importlib.util.module_from_spec(spec);spec.loader.exec_module(installer)
  for phase in ['warm','cold']:
   script=root/'test.js';proof=root/'proof.json';proof.unlink(missing_ok=True);script.write_text(SCRIPT.replace('__PHASE__',json.dumps(phase)).replace('__BACKUP__',json.dumps(str(backup))).replace('__OTHER__',json.dumps(str(other))))
   env=environment(root);env['XDG_DATA_HOME']=str(root/'data');env.update(DECKFORGE_WEBVIEW_TEST_SCRIPT=str(script),DECKFORGE_WEBVIEW_TEST_RESULT=str(proof),DECKFORGE_CAPTURE=str(out/(phase+'.png')))
   args=[str(binary),'desktop','--simulate','--state',str(state),'--port','0'];
   if phase=='cold':args+=['--open',other.as_uri()]
   with (out/(phase+'.log')).open('w') as log:
    process=subprocess.Popen(args,env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
    try:
     if phase=='warm':
      wait(lambda:result(proof,'seed'),'seed backup/draft');command(binary,state,'hide');wait(lambda:not command(binary,state,'status')['window_open'],'hidden host');
      entry=root/'fixture.desktop';entry.write_text('[Desktop Entry]\nType=Application\nName=Backup fixture\nExec='+installer.desktop_quote(binary)+' desktop --simulate --state '+installer.desktop_quote(state)+' --open %u\nTerminal=false\n')
      dispatch=subprocess.run(['gio','launch',str(entry),backup.as_uri()],env=env,capture_output=True,text=True,timeout=5);assert dispatch.returncode==0,dispatch.stderr
      assert command(binary,state,'status')['pid']==process.pid
      wait(lambda:result(proof,'review'),'opened review');command(binary,state,'hide');wait(lambda:not command(binary,state,'status')['window_open'],'pending review hidden');command(binary,state,'show')
     assert process.wait(timeout=45)==0,(out/(phase+'.log')).read_text()[-3000:];r=result(proof);assert r;reports.append(r['result'])
    finally:cleanup(process)
  assert len(list((state/'profile-recovery').glob('*.streamDeckProfilesBackup')))==1
  mime=root/'data/mime';(mime/'packages').mkdir(parents=True);shutil.copy2(project/'assets/deckforge-mime.xml',mime/'packages/deckforge.xml');subprocess.run(['update-mime-database',str(mime)],env=env,capture_output=True,check=True)
  info=subprocess.check_output(['gio','info','-a','standard::content-type',str(backup)],env=env,text=True);assert 'application/x-streamdeck-backup' in info,info
 (out/'proof.json').write_text(json.dumps({'ok':True,'host_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'runs':reports,'mime_detected':True,'same_owner_pid':True,'real_file_manager_gesture_tested':False,'usb_access':False},indent=2)+'\n');print('PASS native backup warm GIO/cold opening, draft retention, synthetic drop and restore')
if __name__=='__main__':main()
