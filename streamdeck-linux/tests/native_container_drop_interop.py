#!/usr/bin/env python3
"""Configured canvas drops through native WebKit, private state/network and no USB."""
import argparse, hashlib, json, subprocess, sys, tempfile, zipfile
from pathlib import Path
from PIL import Image
from native_editor_interop import environment, result, cleanup
from native_action_wheel_interop import private_desktop
ROOT=Path(__file__).resolve().parents[1]
SCRIPT=r'''
const b=window.deckforge,cmd=p=>b.request('command',p),snap=()=>b.request('snapshot');
const pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(f,label)=>{for(let i=0;i<150;i++){const v=await f();if(v)return v;await pause(35)}throw Error('Timeout: '+label)};
const TEXT='com.elgato.streamdeck.system.text',WHEEL='com.elgato.streamdeck.keys.stack',MULTI='com.elgato.streamdeck.multiactions.routine',STACK='com.elgato.streamdeck.dial.stack',VOLUME='com.elgato.streamdeck.system.multimedia';
const slot=async(controller,index)=>(await snap()).slots.find(s=>s.controller===controller&&s.index===index);
const check=(ok,label)=>{if(!ok)throw Error(label)};
if(!(await snap()).simulate)throw Error('Simulation required');
if(!__RESTART__){
 for(const [controller,index,uuid] of [['Keypad',0,TEXT],['Keypad',1,TEXT],['Keypad',2,MULTI],['Encoder',0,WHEEL],['Encoder',1,STACK],['Encoder',2,VOLUME]])await cmd({command:'assign',controller,index,uuid});
 for(const index of [0,1]){let s=await slot('Keypad',index);await cmd({command:'settings',context:s.context,settings:{text:'saved '+index,Future:{kept:42}}});}
 let source=await slot('Keypad',0);
 await cmd({command:'appearance',context:source.context,expected_state:source.state,image_path:__IMAGE__,title:'Portable art',title_parameters:{fontSize:19}});
 await cmd({command:'slot_copy',context:source.context});const clipboard=JSON.stringify((await snap()).clipboard);
 async function drop(sourceController,sourceIndex,targetController,targetIndex,region,copy){
  const selector=c=>c==='Keypad'?'.deck-key':'.deck-dial';
  document.querySelectorAll(selector(targetController))[targetIndex].click();
  const target=await until(()=>document.querySelector(`[aria-label="${region}"] .sequence-drop-target`),region+' drop target');
  const data=new DataTransfer();const sourceElement=document.querySelectorAll(selector(sourceController))[sourceIndex];
  sourceElement.dispatchEvent(new DragEvent('dragstart',{bubbles:true,cancelable:true,dataTransfer:data,ctrlKey:copy}));
  check(!!data.getData('application/x-deckforge-slot'),'Canvas drag omitted context');
  await pause(150);
  check(target.isConnected,'Drag start replaced the destination inspector');
  const over=new DragEvent('dragover',{bubbles:true,cancelable:true,dataTransfer:data,ctrlKey:copy});target.dispatchEvent(over);
  check(over.defaultPrevented,'Configured drop was not accepted');
  target.dispatchEvent(new DragEvent('drop',{bubbles:true,cancelable:true,dataTransfer:data,ctrlKey:copy}));
  sourceElement.dispatchEvent(new DragEvent('dragend',{bubbles:true,dataTransfer:data}));
 }
 await drop('Keypad',0,'Encoder',0,'Action wheel',true);
 let wheel=await until(async()=>{const w=await slot('Encoder',0);return w.multi_children[0].length===1&&w},'wheel copy');
 check(!!await slot('Keypad',0),'Copy removed source');
 check(wheel.multi_children[0][0].settings.Future.kept===42,'Copy lost settings');
 check(wheel.multi_children[0][0].title==='Portable art','Copy lost title');
 check(wheel.multi_children[0][0].context!==source.context,'Copy reused context');
 await drop('Keypad',1,'Keypad',2,'Action sequence',false);
 await until(async()=>!(await slot('Keypad',1))&&(await slot('Keypad',2)).multi_children[0].length===1,'move into multi');
 const undo=()=>[...document.querySelectorAll('button')].find(e=>e.textContent.trim()==='Undo'&&!e.disabled);
 (await until(undo,'Undo')).click();
 await until(async()=>!!(await slot('Keypad',1))&&(await slot('Keypad',2)).multi_children[0].length===0,'undo restores source');
 (await until(()=>[...document.querySelectorAll('button')].find(e=>e.textContent.trim()==='Redo'&&!e.disabled),'Redo')).click();
 await until(async()=>!(await slot('Keypad',1))&&(await slot('Keypad',2)).multi_children[0].length===1,'redo moves source');
 await drop('Encoder',2,'Encoder',1,'Dial stack',false);
 await until(async()=>!(await slot('Encoder',2))&&(await slot('Encoder',1)).stack_children.length===1,'move into stack');
 check(JSON.stringify((await snap()).clipboard)===clipboard,'Drag changed clipboard');
 return {configured_copy:true,configured_moves:2,undo_redo:true,clipboard_preserved:true,usb_access:false};
}
const wheel=await slot('Encoder',0),multi=await slot('Keypad',2),stack=await slot('Encoder',1);
check(wheel.multi_children[0][0].settings.text==='saved 0','Wheel copy lost on restart');
check(wheel.multi_children[0][0].title==='Portable art','Wheel title lost on restart');
check(multi.multi_children[0][0].settings.text==='saved 1','Multi move lost on restart');
check(stack.stack_children[0].uuid===VOLUME,'Stack move lost on restart');
check(!await slot('Keypad',1)&&!await slot('Encoder',2),'Moved source returned');
await cmd({command:'export_profile',path:__EXPORT__});
return {restart_preserved:true,export_without_original:true,usb_access:false};
'''
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,default=ROOT/'target/release/deckforge');p.add_argument('--output',type=Path,required=True);p.add_argument('--inside',action='store_true');a=p.parse_args();binary=a.binary.resolve(strict=True);out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
 if not a.inside:
  subprocess.run(['unshare','--user','--map-root-user','--net','--',sys.executable,str(Path(__file__).resolve()),'--inside','--binary',str(binary),'--output',str(out)],check=True);return
 report={'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'phases':[]}
 with private_desktop(ROOT,out),tempfile.TemporaryDirectory(prefix='df-container-drop-') as tmp:
  root=Path(tmp);art=root/'art.png';Image.new('RGB',(72,72),(37,149,211)).save(art);original=art.read_bytes();archive=root/'export.streamDeckProfile'
  for restart in [False,True]:
   phase='restart' if restart else 'drop';script=root/'test.js';proof=root/(phase+'.json')
   script.write_text(SCRIPT.replace('__RESTART__',json.dumps(restart)).replace('__IMAGE__',json.dumps(str(art))).replace('__EXPORT__',json.dumps(str(archive))))
   env=environment(root);env.update(DECKFORGE_WEBVIEW_TEST_SCRIPT=str(script),DECKFORGE_WEBVIEW_TEST_RESULT=str(proof),DECKFORGE_CAPTURE=str(out/(phase+'.png')))
   with (out/(phase+'.log')).open('w') as log:
    process=subprocess.Popen([str(binary),'desktop','--simulate','--state',str(root/'state'),'--port','0'],env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
    try:
     code=process.wait(timeout=35);value=json.loads(proof.read_text()) if proof.exists() else None
     (out/(phase+'-result.json')).write_text(json.dumps(value,indent=2)+'\n')
     assert code==0 and value and value['ok'],value or (out/(phase+'.log')).read_text()[-1500:]
     report['phases'].append(value['result'])
    finally:cleanup(process)
   if not restart:art.unlink()
  with zipfile.ZipFile(archive) as z:
   copies=[n for n in z.namelist() if n.endswith('.png') and z.read(n)==original]
   assert len(copies)>=2,copies
   report['original_artwork_copies']=len(copies)
 report['ok']=True;(out/'proof.json').write_text(json.dumps(report,indent=2)+'\n');print('PASS native configured action drops, undo/redo, clipboard, restart and portable artwork')
if __name__=='__main__':main()
