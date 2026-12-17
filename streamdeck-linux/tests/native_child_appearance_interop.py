#!/usr/bin/env python3
"""Native child appearance preview/save, retained draft, export and restart."""
import argparse,base64,hashlib,json,subprocess,sys,tempfile,zipfile
from pathlib import Path
from PIL import Image
from native_editor_interop import environment,cleanup,command,wait,result
from native_action_wheel_interop import private_desktop
ROOT=Path(__file__).resolve().parents[1]
SCRIPT=r'''
const b=window.deckforge,cmd=p=>b.request('command',p),snap=()=>b.request('snapshot');let phase=__PHASE__;
if(phase==='draft'&&(await b.request('ui_state_get'))?.childAppearance)phase='save';
const pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(f,label)=>{for(let i=0;i<150;i++){const v=await f();if(v)return v;await pause(35)}throw Error('Timeout: '+label)};
const check=(ok,label)=>{if(!ok)throw Error(label)};
const WHEEL='com.elgato.streamdeck.keys.stack',TEXT='com.elgato.streamdeck.system.text';
const wheel=async()=>(await snap()).slots.find(s=>s.uuid===WHEEL);
const modal=()=>document.querySelector('dialog[open]');
const button=text=>[...(modal()||document).querySelectorAll('button')].find(e=>e.textContent.trim()===text&&!e.disabled);
const field=label=>[...modal().querySelectorAll('label')].find(e=>e.querySelector('span')?.textContent===label)?.querySelector('input,select');
function set(input,value){const proto=input.tagName==='TEXTAREA'?HTMLTextAreaElement.prototype:input.tagName==='SELECT'?HTMLSelectElement.prototype:HTMLInputElement.prototype;Object.getOwnPropertyDescriptor(proto,'value').set.call(input,String(value));input.dispatchEvent(new Event(input.tagName==='SELECT'?'change':'input',{bubbles:true}));input.dispatchEvent(new Event('blur',{bubbles:true}));}
const preview=()=>modal()?.querySelector('.selected-art img')?.src;
if(!(await snap()).simulate)throw Error('Simulation required');
if(phase==='draft'){
 await b.request('icon_packs',{operation:'install',path:__PACK__});
 await cmd({command:'assign',controller:'Encoder',index:0,uuid:WHEEL});
 await cmd({command:'wheel_save',context:(await wheel()).context,raw:{Settings:{CurrentIdx:0,ExtTitles:false},Actions:[0,1].map(i=>({UUID:TEXT,ActionID:'child-'+i,Settings:{text:'keep '+i,Future:42},States:[{Title:i?'Sibling':'Sample'}]}))}});
 document.querySelector('.deck-dial').click();
 (await until(()=>document.querySelectorAll('.sequence-select')[0],'select child')).click();
 (await until(()=>button('Edit child appearance…'),'child appearance button')).click();
 await until(()=>modal()?.querySelector('[aria-label="Title"]'),'appearance dialog');
 modal().querySelector('.appearance-options summary').click();
 await until(()=>field('Font family')?.querySelector('option[value="DejaVu Sans"]'),'font catalog');
 set(field('Font family'),'DejaVu Sans');set(field('Font size'),11);
 async function settled(size,family){
  await until(async()=>{const u=await b.request('ui_state_get'),p=u?.childAppearance?.draft.appearanceEdits?.[0]?.title_parameters;return p?.fontSize===size&&p?.fontFamily===family},'font draft');
  return until(()=>{const img=modal()?.querySelector('.selected-art[aria-busy="false"] img[alt="Draft appearance preview"]');return img?.complete&&img.src},'completed font preview');
 }
 const small=await settled(11,'DejaVu Sans');
 set(field('Font size'),23);const large=await settled(23,'DejaVu Sans');
 set(field('Font family'),'DejaVu Serif');const serif=await settled(23,'DejaVu Serif');
 check(new Set([small,large,serif]).size===3,'Typography did not change pixels');
 if(__FONTS_ONLY__)return {typography_frames:[small,large,serif],completed_preview_frames:true,font_sizes:[11,23,23],families:['DejaVu Sans','DejaVu Sans','DejaVu Serif'],usb_access:false};
 button('Icon library…').click();
 (await until(()=>document.querySelector('.pack-icon-grid button'),'library icon')).click();
 await until(async()=>{const u=await b.request('ui_state_get');return u?.childAppearance?.draft.appearanceEdits?.[0]?.image_path?.endsWith('art.png')},'retained icon draft');
 const w=await wheel();check(!w.multi_children[0][0].appearance.image_custom,'Draft changed saved artwork');
 void b.request('_test_result',{ok:true,result:{phase:'waiting',retained_draft:true,completed_preview_frames:true,font_preview_count:3,typography_frames:[small,large,serif],saved_unchanged:true,usb_access:false}});
 await new Promise(()=>{});
}
if(phase==='save'){
 await until(()=>modal()?.querySelector('[aria-label="Title"]'),'restored dialog');
 modal().querySelector('.appearance-options summary').click();
 await until(()=>field('Font family')?.value==='DejaVu Serif'&&Number(field('Font size')?.value)===23,'restored font draft');
 const before=(await wheel()).preview;
 (await until(()=>button('Save appearance'),'save child')).click();
 const w=await until(async()=>{const w=await wheel();return !modal()&&w.multi_children[0][0].appearance.title_parameters.fontSize===23&&w},'saved child');
 check(w.preview!==before,'Wheel did not redraw');
 check(w.multi_children[0][0].appearance.title_parameters.fontFamily==='DejaVu Serif','Family not saved');
 check(w.multi_children[0][0].appearance.image_custom,'Icon not saved');
 check(w.multi_children[0][0].settings.text==='keep 0'&&w.multi_children[0][0].settings.Future===42,'Settings changed');
 check(!w.multi_children[0][1].appearance.image_custom&&w.multi_children[0][1].title==='Sibling','Sibling changed');
 // Cancel a second edit; the saved child must retain its size.
 document.querySelector('.deck-dial').click();(await until(()=>document.querySelectorAll('.sequence-select')[0],'select saved child')).click();(await until(()=>button('Edit child appearance…'),'reopen appearance')).click();
 await until(()=>modal()?.querySelector('.appearance-options summary'),'reopened child');modal().querySelector('.appearance-options summary').click();
 await until(()=>field('Font size'),'size');set(field('Font size'),30);button('Cancel').click();
 check((await wheel()).multi_children[0][0].appearance.title_parameters.fontSize===23,'Cancel saved draft');
 return {draft_restored:true,font_and_icon_saved:true,parent_redrawn:true,sibling_and_settings_unchanged:true,cancel_preserved:true,usb_access:false};
}
const w=await until(wheel,'restored wheel'),c=w.multi_children[0][0];
check(c.appearance.title_parameters.fontSize===23&&c.appearance.title_parameters.fontFamily==='DejaVu Serif'&&c.appearance.image_custom,'Appearance lost on restart');
await cmd({command:'export_profile',path:__EXPORT__});
return {restart_preserved:true,export_without_source:true,usb_access:false};
'''
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,default=ROOT/'target/release/deckforge');p.add_argument('--output',type=Path,required=True);p.add_argument('--inside',action='store_true');p.add_argument('--fonts-only',action='store_true');a=p.parse_args();binary=a.binary.resolve(strict=True);out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
 if not a.inside:
  subprocess.run(['unshare','--user','--map-root-user','--net','--',sys.executable,str(Path(__file__).resolve()),'--inside','--binary',str(binary),'--output',str(out)]+(['--fonts-only'] if a.fonts_only else []),check=True);return
 report={'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'phases':[]}
 with private_desktop(ROOT,out),tempfile.TemporaryDirectory(prefix='df-child-appearance-') as tmp:
  root=Path(tmp);pack=root/'org.test.child-art.sdIconPack';(pack/'icons').mkdir(parents=True);(pack/'manifest.json').write_text(json.dumps({'Name':'Child art','Version':'1','Author':'Fixture','Icon':'icons/art.png'}));(pack/'icons.json').write_text(json.dumps([{'path':'art.png','name':'Blue artwork','tags':[]}]));art=pack/'icons/art.png';Image.new('RGB',(72,72),(29,112,162)).save(art);original=art.read_bytes();archive=root/'export.streamDeckProfile'
  for phase in (['draft'] if a.fonts_only else ['draft','restart']):
   script=root/'test.js';proof=root/(phase+'.json');script.write_text(SCRIPT.replace('__PHASE__',json.dumps(phase)).replace('__FONTS_ONLY__',json.dumps(a.fonts_only)).replace('__IMAGE__',json.dumps(str(art))).replace('__PACK__',json.dumps(str(pack))).replace('__EXPORT__',json.dumps(str(archive))))
   env=environment(root);env.update(DECKFORGE_WEBVIEW_TEST_SCRIPT=str(script),DECKFORGE_WEBVIEW_TEST_RESULT=str(proof),DECKFORGE_CAPTURE=str(out/(phase+'.png')))
   with (out/(phase+'.log')).open('w') as log:
    process=subprocess.Popen([str(binary),'desktop','--simulate','--state',str(root/'state'),'--port','0'],env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
    try:
     if phase=='draft' and not a.fonts_only:
      pending=wait(lambda:result(proof,'waiting'),'child draft before window recreation')
      for index,data in enumerate(pending['result'].pop('typography_frames')):(out/f'font-{index}.png').write_bytes(base64.b64decode(data.split(',')[-1]))
      (out/'waiting-result.json').write_text(json.dumps(pending,indent=2)+'\n');report['phases'].append(pending['result'])
      proof.unlink();command(binary,root/'state','close');wait(lambda:not command(binary,root/'state','status')['window_open'],'closed editor');command(binary,root/'state','show')
     code=process.wait(timeout=35);value=json.loads(proof.read_text()) if proof.exists() else None
     if value and value.get('ok'):
      for index,data in enumerate(value['result'].pop('typography_frames',[])):(out/f'font-{index}.png').write_bytes(base64.b64decode(data.split(',')[-1]))
     (out/(phase+'-result.json')).write_text(json.dumps(value,indent=2)+'\n')
     assert code==0 and value and value['ok'],value or (out/(phase+'.log')).read_text()[-1500:]
     report['phases'].append(value['result'])
    finally:cleanup(process)
   if phase=='draft':art.unlink()
  if not a.fonts_only:
   with zipfile.ZipFile(archive) as z:
    report['original_artwork_preserved']=any(n.endswith('.png') and z.read(n)==original for n in z.namelist());assert report['original_artwork_preserved']
 report['ok']=True;(out/'proof.json').write_text(json.dumps(report,indent=2)+'\n');print('PASS completed native font size/family previews' if a.fonts_only else 'PASS native child typography pixels, retained draft, save/cancel, siblings, restart and portable artwork')
if __name__=='__main__':main()
