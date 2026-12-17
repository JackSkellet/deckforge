#!/usr/bin/env python3
"""Native library editing and saved navigation/artwork across restart."""
import argparse,base64,hashlib,io,json,subprocess,sys,tempfile,zipfile
from pathlib import Path
from PIL import Image
from native_action_wheel_interop import private_desktop
from native_editor_interop import environment,cleanup,result
ROOT=Path(__file__).resolve().parents[1]
SCRIPT=r'''
const b=window.deckforge,cmd=p=>b.request('command',p),snap=()=>b.request('snapshot'),pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(f,label)=>{for(let i=0;i<160;i++){const v=await f();if(v)return v;await pause(35)}throw Error(label)};
const check=(ok,label)=>{if(!ok)throw Error(label)};
const button=(text,root=document)=>[...root.querySelectorAll('button')].find(e=>e.textContent.trim()===text&&!e.disabled);
const profile=s=>s.library.profiles.find(p=>p.id===s.library.active_profile);
const text=async()=>(await snap()).slots.find(s=>s.uuid==='com.elgato.streamdeck.system.text');
const menu=async()=>{const d=await until(()=>document.querySelector('.page-menu'),'page menu');if(!d.open)d.querySelector('summary').click();};
async function dialog(trigger,name){
 (await until(trigger,'dialog trigger')).click();const d=await until(()=>document.querySelector('dialog[open]'),'dialog');
 if(name!==undefined){const input=d.querySelector('input');Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(input,name);input.dispatchEvent(new Event('input',{bubbles:true}));await until(async()=>(await b.request('ui_state_get'))?.libraryEdit?.name===name,'name draft');}
 button(name===undefined?'Delete':'Save',d).click();await until(()=>!document.querySelector('dialog[open]'),'dialog saved');
}
let s=await snap();check(s.simulate,'Simulation required');
if(__PHASE__==='edit'){
 await dialog(()=>document.querySelector('[aria-label="New profile"]'),'Transactional library');
 await until(()=>document.querySelector('h1')?.textContent==='Transactional library','profile selected');s=await snap();const owner=s.library.active_profile,first=s.library.active_page;
 await cmd({command:'assign',controller:'Keypad',index:0,uuid:'com.elgato.streamdeck.system.text'});
 let original=await text();const context=original.context;
 await cmd({command:'settings',context,settings:{pastedText:'never executed',isTypingMode:false,keep:73}});
 await cmd({command:'appearance',context,expected_state:0,image_path:__SOURCE__,title_parameters:{showTitle:false}});
 await menu();await dialog(()=>button('Duplicate page'),'Copy');
 let copy=(await snap()).library.active_page;check(copy!==first&&(await text()).context!==context&&(await text()).settings.keep===73,'Duplicate lost settings/identity');
 await until(()=>document.querySelector('.page-tabs [aria-current="page"]')?.textContent.includes('Copy'),'copy tab');
 await menu();button('Move page left').click();await until(async()=>profile(await snap()).page_order[0]===copy,'reorder');
 (await until(()=>{const e=button('Undo');return e?.title.includes('Reorder page')&&e},'Undo reorder')).click();await until(async()=>profile(await snap()).page_order[0]===first,'undo order');
 (await until(()=>button('Redo'),'Redo')).click();await until(async()=>profile(await snap()).page_order[0]===copy,'redo order');
 await menu();await dialog(()=>button('Delete page'));await until(async()=>(await snap()).library.active_page===first,'deleted copy fallback');
 check((await text()).context===context,'Delete replaced original action');
 await dialog(()=>document.querySelector('[aria-label="New page"]'),'Extra');const extra=(await snap()).library.active_page;
 await cmd({command:'assign',controller:'Keypad',index:0,uuid:'com.elgato.streamdeck.page.indicator'});
 await until(async()=>(await snap()).slots[0].title==='2 / 2','page indicator');
 await until(()=>document.querySelector('.page-tabs [aria-current="page"]')?.textContent.includes('Extra'),'extra tab');
 await menu();button('Move page left').click();await until(async()=>(await snap()).slots[0].title==='1 / 2','indicator redraw after reorder');
 await cmd({command:'page_select',id:first});
 await cmd({command:'folder_create',name:'Inner',index:2});s=await snap();const folder=s.slots.find(s=>s.uuid==='com.elgato.streamdeck.profile.openchild').settings.ProfileUUID;
 await cmd({command:'page_select',id:folder});check((await snap()).library.folder_depth===1,'folder entry');
 await cmd({command:'folder_back'});check((await snap()).library.active_page===first,'folder return');
 await cmd({command:'slot_pin',context,pinned:true});await cmd({command:'slot_pin_exclusions',context,expected:[],excluded_pages:[extra]});
 await cmd({command:'page_select',id:extra});check(!(await snap()).slots.some(s=>s.context===context),'pin exclusion');
 await cmd({command:'page_select',id:first});await cmd({command:'slot_pin',context,pinned:false});check((await text()).context===context,'unpin');
 await dialog(()=>document.querySelector('[aria-label="New profile"]'),'Discard');
 await until(()=>document.querySelector('h1')?.textContent==='Discard','temporary profile');
 const options=[...document.querySelectorAll('summary')].find(e=>e.textContent==='Profile options');if(!options.parentElement.open)options.click();
 await dialog(()=>button('Delete profile'));check(!(await snap()).library.profiles.some(p=>p.name==='Discard'),'profile delete');
 await cmd({command:'profile_select',id:owner});s=await snap();check(s.library.active_page===first,'profile cursor restoration');
 await until(async()=>{const t=await text();const i=document.querySelector('.deck-key img');return t&&i?.complete&&i.src.endsWith(t.preview)},'native retained artwork');
 return {phase:'edit',context,native_create_duplicate_delete:true,reorder_undo_redo:true,page_indicator_redrawn:true,folder_and_pin_navigation:true,profile_cursor_restored:true,preview:(await text()).preview,usb_access:false};
}
const t=await text();check(profile(s).name==='Transactional library'&&t.context===__CONTEXT__&&t.settings.keep===73,'restart lost library state');
check(profile(s).pages.some(p=>p.name==='Extra')&&profile(s).pages.some(p=>p.name==='Inner'),'restart lost pages/folder');
await cmd({command:'export_profile',path:__EXPORT__});return {phase:'restart',restart_preserved:true,preview:t.preview,usb_access:false};
'''
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,default=ROOT/'target/release/deckforge');p.add_argument('--output',type=Path,required=True);p.add_argument('--inside',action='store_true');a=p.parse_args();binary=a.binary.resolve(strict=True);out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
 if not a.inside:subprocess.run(['unshare','--user','--map-root-user','--net','--',sys.executable,str(Path(__file__).resolve()),'--inside','--binary',str(binary),'--output',str(out)],check=True);return
 report={'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'phases':[],'private_home_network_desktop':True,'usb_access':False}
 with private_desktop(ROOT,out),tempfile.TemporaryDirectory(prefix='df-library-') as tmp:
  root=Path(tmp);source=root/'original.png';Image.new('RGB',(72,72),(15,90,170)).save(source);original=source.read_bytes();archive=root/'export.streamDeckProfile';context=None
  for phase in ['edit','restart']:
   script=root/'native.js';proof=root/(phase+'.json');script.write_text(SCRIPT.replace('__PHASE__',json.dumps(phase)).replace('__SOURCE__',json.dumps(str(source))).replace('__EXPORT__',json.dumps(str(archive))).replace('__CONTEXT__',json.dumps(context)))
   env=environment(root);env.update(DECKFORGE_WEBVIEW_TEST_SCRIPT=str(script),DECKFORGE_WEBVIEW_TEST_RESULT=str(proof),DECKFORGE_CAPTURE=str(out/(phase+'.png')))
   with (out/(phase+'.log')).open('w') as log:
    process=subprocess.Popen([str(binary),'desktop','--simulate','--state',str(root/'state'),'--port','0'],env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
    try:
     code=process.wait(timeout=40);value=result(proof);assert code==0 and value,value;data=value['result'];png=base64.b64decode(data.pop('preview'));(out/(phase+'-key.png')).write_bytes(png);im=Image.open(io.BytesIO(png)).convert('RGB');assert im.getpixel((60,60))==(15,90,170)
     context=data.get('context',context);report['phases'].append(data)
    finally:cleanup(process)
   if phase=='edit':source.unlink()
  with zipfile.ZipFile(archive) as z:assert original in [z.read(n) for n in z.namelist() if n.endswith('.png')]
 report.update(ok=True,original_artwork_exported=True);(out/'proof.json').write_text(json.dumps(report,indent=2)+'\n');print('PASS native library editing, navigation, Undo/Redo, restart and artwork export')
if __name__=='__main__':main()
