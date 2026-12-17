#!/usr/bin/env python3
"""Native stack-child background/icon controls, crop, undo, export and restart."""
import argparse,base64,hashlib,io,json,subprocess,sys,tempfile,zipfile
from pathlib import Path
from PIL import Image
from native_editor_interop import environment,cleanup,command,wait,result
from native_action_wheel_interop import private_desktop
ROOT=Path(__file__).resolve().parents[1]
SCRIPT=r'''
const b=window.deckforge,cmd=p=>b.request('command',p),snap=()=>b.request('snapshot'),phase=__PHASE__;
const pause=ms=>new Promise(r=>setTimeout(r,ms));const until=async(f,label)=>{for(let i=0;i<160;i++){const v=await f();if(v)return v;await pause(35)}throw Error('Timeout: '+label)};
const check=(ok,label)=>{if(!ok)throw Error(label)};
const STACK='com.elgato.streamdeck.dial.stack',HOTKEY='com.elgato.streamdeck.system.hotkey';
const stack=async()=>(await snap()).slots.find(s=>s.uuid===STACK);
const child=async()=>(await stack()).stack_children[0];
const editor=()=>document.querySelector('.child-editor');
const button=(root,label)=>[...root.querySelectorAll('button')].find(e=>e.textContent.trim()===label&&!e.disabled);
if(!(await snap()).simulate)throw Error('Simulation required');
if(phase==='edit'&&!(await b.request('ui_state_get'))?.cropEdit?.path){
 await cmd({command:'assign',controller:'Encoder',index:0,uuid:STACK});
 await cmd({command:'stack_save',context:(await stack()).context,raw:{Settings:{ShowStackIcon:false},Actions:[0,1].map(i=>({UUID:HOTKEY,ActionID:'child-'+i,Name:'Dial '+i,Settings:{Future:42+i},Encoder:{IconVisible:true,Future:70+i},States:[{Title:''}]}))}});
 document.querySelector('.deck-dial').click();
 (await until(()=>document.querySelector('.sequence-select'),'stack child')).click();
 const crop=await until(()=>editor()&&button(editor(),'Customize background…'),'child background controls');
 const toggle=editor().querySelector('input[type=checkbox]');check(toggle?.checked,'Missing icon checkbox');toggle.click();
 await until(async()=>(await child()).raw.Encoder.IconVisible===false,'child icon hidden');
 check((await stack()).raw.Encoder?.IconVisible!==false,'Parent icon changed');
 check((await stack()).stack_children[1].raw.Encoder.IconVisible===true,'Sibling icon changed');
 crop.click();await until(()=>document.querySelector('dialog[open]'),'crop dialog');
 const draft=await until(async()=>{const u=await b.request('ui_state_get');return u?.cropEdit},'child crop target');
 check(draft.context===(await child()).context,'Crop targets parent instead of child');
 button(document.querySelector('dialog'),'Cancel').click();await until(()=>!document.querySelector('dialog[open]'),'cancel');
 check(!(await child()).raw.Encoder.background,'Cancel changed background');
 button(editor(),'Customize background…').click();
 await until(async()=>(await b.request('ui_state_get'))?.cropEdit,'second crop');
 const ui=await b.request('ui_state_get');
 await b.request('ui_state_set',{state:{...ui,cropEdit:{...ui.cropEdit,path:__SOURCE__,frame:0,rect:{x:-200,y:0,width:400,height:100}}}});
 void b.request('_test_result',{ok:true,result:{phase:'seed',child_target:true,icon_isolation:true,cancel_unchanged:true}});
 await b.request('window',{action:'hide'});await new Promise(()=>{});
}
if(phase==='edit'){
 const save=await until(()=>{const d=document.querySelector('dialog[open]');return d&&button(d,'Set Image')},'restored crop');save.click();
 await until(async()=>!document.querySelector('dialog[open]')&&!!(await child()).raw.Encoder.background,'saved nested crop');
 document.querySelector('.deck-dial').click();(await until(()=>document.querySelector('.sequence-select'),'saved child row')).click();
 (await until(()=>editor()&&button(editor(),'Remove background'),'remove child background')).click();
 await until(async()=>!(await child()).raw.Encoder.background,'child background removed');
 await until(()=>[...editor().querySelectorAll('button')].find(e=>e.textContent.trim()==='Remove background')?.disabled,'removal reflected in editor');
 (await until(()=>button(document,'Undo'),'undo removal')).click();
 await until(async()=>!!(await child()).raw.Encoder.background,'restored child background').catch(async error=>{throw Error(String(error)+' '+document.querySelector('[role=alert]')?.textContent+' '+JSON.stringify((await snap()).history))});
}
const s=await stack(),c=s.stack_children[0],sibling=s.stack_children[1];
check(c.raw.Encoder.background&&c.raw.Encoder.IconVisible===false&&c.raw.Encoder.Future===70,'Child encoder metadata lost');
check(c.settings.Future===42&&sibling.settings.Future===43,'Child settings changed');
check(!s.raw.Encoder?.background&&!sibling.raw.Encoder.background&&sibling.raw.Encoder.IconVisible===true,'Parent or sibling changed');
if(phase==='restart')await cmd({command:'export_profile',path:__EXPORT__});
return {phase,preview:s.preview,background_saved:true,icon_hidden:true,settings_and_sibling_preserved:true,undo_verified:phase==='edit',restart_preserved:phase==='restart',usb_access:false};
'''
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,default=ROOT/'target/release/deckforge');p.add_argument('--output',type=Path,required=True);p.add_argument('--inside',action='store_true');a=p.parse_args();binary=a.binary.resolve(strict=True);out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
 if not a.inside:
  subprocess.run(['unshare','--user','--map-root-user','--net','--',sys.executable,str(Path(__file__).resolve()),'--inside','--binary',str(binary),'--output',str(out)],check=True);return
 report={'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'phases':[],'file_choice_seeded':True}
 with private_desktop(ROOT,out),tempfile.TemporaryDirectory(prefix='df-nested-crop-') as tmp:
  root=Path(tmp);source=root/'source.png';im=Image.new('RGB',(400,100),'red');im.paste('blue',(200,0,400,100));im.save(source);archive=root/'export.streamDeckProfile'
  for phase in ['edit','restart']:
   script=root/'test.js';proof=root/(phase+'.json');script.write_text(SCRIPT.replace('__PHASE__',json.dumps(phase)).replace('__SOURCE__',json.dumps(str(source))).replace('__EXPORT__',json.dumps(str(archive))))
   env=environment(root);env.update(DECKFORGE_WEBVIEW_TEST_SCRIPT=str(script),DECKFORGE_WEBVIEW_TEST_RESULT=str(proof),DECKFORGE_CAPTURE=str(out/(phase+'.png')))
   with (out/(phase+'.log')).open('w') as log:
    process=subprocess.Popen([str(binary),'desktop','--simulate','--state',str(root/'state'),'--port','0'],env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
    try:
     if phase=='edit':
      seed=wait(lambda:result(proof,'seed'),'child crop target');report['phases'].append(seed['result']);proof.unlink()
      wait(lambda:not command(binary,root/'state','status')['window_open'],'hidden editor');command(binary,root/'state','show')
     code=process.wait(timeout=35);value=result(proof);assert code==0 and value,value
     png=base64.b64decode(value['result'].pop('preview'));(out/(phase+'-strip.png')).write_bytes(png)
     image=Image.open(io.BytesIO(png)).convert('RGB');assert image.getpixel((5,5))==(0,0,255),'Selected child background is not blue'
     report['phases'].append(value['result'])
    finally:cleanup(process)
   if phase=='edit':source.unlink()
  with zipfile.ZipFile(archive) as z:
   candidates=[]
   for n in z.namelist():
    if n.endswith('.png'):
     im=Image.open(io.BytesIO(z.read(n))).convert('RGB')
     if im.size==(200,100) and im.getpixel((5,5))==(0,0,255):candidates.append(n)
   assert candidates,'Export omitted nested crop';report['portable_crop_files']=len(candidates)
 report['ok']=True;(out/'proof.json').write_text(json.dumps(report,indent=2)+'\n');print('PASS native nested dial background/icon controls, crop, undo, sibling isolation, restart and export')
if __name__=='__main__':main()
