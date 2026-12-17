#!/usr/bin/env python3
"""Native icon authoring, transforms, saved designs, source retention and profile export."""
import argparse,hashlib,json,shutil,subprocess,tempfile,zipfile
from pathlib import Path
from PIL import Image
from native_editor_interop import cleanup,environment,result,command,wait

SCRIPT=r'''
const failures=[];window.addEventListener('error',e=>failures.push(String(e.error||e.message)));
const b=window.deckforge,cmd=p=>b.request('command',p),snapshot=()=>b.request('snapshot'),api=p=>b.request('icon_composer',p),phase=__PHASE__;
const pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(f,label)=>{for(let i=0;i<240;i++){const value=await f();if(value)return value;await pause(25)}throw Error('Timeout: '+label+' '+(modal()?.querySelector('.error')?.textContent||'')+' '+failures.join('; '))};
const modal=()=>document.querySelector('dialog.icon-composer[open]');
const button=name=>[...(modal()||document).querySelectorAll('button')].find(e=>e.textContent===name);
const click=async name=>(await until(()=>{const e=button(name);return e&&!e.disabled&&e},name)).click();
const field=name=>[...(modal()||document).querySelectorAll('label.field')].find(e=>e.querySelector('span')?.textContent===name)?.querySelector('input,textarea,select');
const set=async(name,value)=>{const e=await until(()=>field(name),'field '+name);const prototype=e.tagName==='TEXTAREA'?HTMLTextAreaElement.prototype:e.tagName==='SELECT'?HTMLSelectElement.prototype:HTMLInputElement.prototype;Object.getOwnPropertyDescriptor(prototype,'value').set.call(e,String(value));e.dispatchEvent(new Event('input',{bubbles:true}));e.dispatchEvent(new Event('change',{bubbles:true}));await pause(40);};
const check=async name=>{const e=await until(()=>[...modal().querySelectorAll('label')].find(e=>e.textContent.trim()===name)?.querySelector('input[type=checkbox]'),name);e.click();await pause(40);};
const draft=async()=>Object.entries((await b.request('ui_state_get')).formDrafts||{}).find(([key,value])=>key.startsWith('icon-composer:')&&value?.document?.layers?.length)?.[1];
const ready=()=>until(()=>button('Save design')&&!button('Save design').disabled,'render ready');
const key=(key,options={})=>{const canvas=modal().querySelector('canvas');canvas.focus();canvas.dispatchEvent(new KeyboardEvent('keydown',{key,bubbles:true,cancelable:true,...options}));};
const point=(x,y)=>{const r=modal().querySelector('canvas').getBoundingClientRect();return {clientX:r.left+x*r.width/288,clientY:r.top+y*r.height/288};};
const drag=async(from,to,shiftKey=false)=>{const c=modal().querySelector('canvas');c.setPointerCapture=()=>{};c.dispatchEvent(new PointerEvent('pointerdown',{...point(...from),pointerId:7,button:0,bubbles:true}));c.dispatchEvent(new PointerEvent('pointermove',{...point(...to),pointerId:7,buttons:1,bubbles:true,shiftKey}));c.dispatchEvent(new PointerEvent('pointerup',{...point(...to),pointerId:7,button:0,bubbles:true}));await ready();};
if(!(await snapshot()).simulate)throw Error('Private simulated host required');
if(phase==='reload' && (await b.request('ui_state_get')).formDrafts?.['icon-composer:global']?.document?.layers.some(l=>l.kind==='text'&&l.text==='WAIT')){
 await until(modal,'restored global designer');if(document.querySelectorAll('dialog[open]').length!==1)throw Error('Extra dialog after recreation');
 await ready();if(!modal().textContent.includes('Unsaved design changes'))throw Error('Unsaved marker lost');
 return {phase,editable_after_restart_and_source_deletion:true,old_action_artwork_unchanged:true,unsaved_design_survived_window_recreation:true,layer_count:modal().querySelectorAll('.composer-layers li').length,usb_access:false};
}
if(phase==='build'){
 await b.request('icon_packs',{operation:'install',path:__PACK__});
 await cmd({command:'assign',controller:'Keypad',index:0,uuid:'com.elgato.streamdeck.system.text'});
 const before=await snapshot();const details=await until(()=>document.querySelector('.appearance-options'),'appearance');if(!details.open)details.querySelector('summary').click();await click('Create icon…');await until(modal,'composer');
 await click('Rectangle');await set('Width',288);await set('Height',288);await set('Fill','#102030');
 const colorAt=(x,y)=>[...modal().querySelector('canvas').getContext('2d').getImageData(x,y,1,1).data].slice(0,3);
 const near=(actual,expected)=>actual.every((v,i)=>Math.abs(v-expected[i])<=1);
 const primitiveChecks=[];
 for(const [tool,point,expected] of [['Circle',[144,144],[66,133,232]],['Rounded rectangle',[144,144],[66,133,232]],['Line',[144,144],[66,133,232]],['Ellipse',[144,65],[255,255,255]],['Outline rectangle',[144,25],[255,255,255]],['Outline triangle',[144,25],[255,255,255]]]){
  await click(tool);await until(()=>modal().querySelectorAll('.composer-layers button').length===2,'new primitive');
  modal().querySelectorAll('.composer-layers button')[1].click();
  await until(()=>near(colorAt(...point),expected),tool+' pixels');
  if(tool==='Circle'||tool==='Rounded rectangle')if(!near(colorAt(30,30),[16,32,48]))throw Error(tool+' corner not clipped');
  modal().querySelectorAll('.composer-layers button')[0].click();await pause(40);await click('Delete layer');await until(()=>modal().querySelectorAll('.composer-layers button').length===1,'primitive removed');primitiveChecks.push(tool);
 }
 await click('Gradient');const canvas=modal().querySelector('canvas');await until(()=>[...canvas.getContext('2d').getImageData(144,80,1,1).data].slice(0,3).join(',')!=='16,32,48','gradient pixels');await check('Visible');
 await click('Triangle');await set('X',72);await set('Y',72);await set('Width',100);await set('Height',100);await set('Fill','#ff0000');await ready();
 await drag([72,72],[82,82]);await until(()=>Number(field('X').value)===82&&Number(field('Y').value)===82,'pointer movement');key('z',{ctrlKey:true});await until(()=>Number(field('X').value)===72,'drag undo');
 await drag([122,122],[152,152],true);await until(()=>Math.abs(Number(field('Horizontal scale').value)-1.6)<.01,'corner resize');key('z',{ctrlKey:true});await until(()=>Number(field('Horizontal scale').value)===1,'resize undo');
 await drag([72,4],[140,72],true);await until(()=>Number(field('Rotation').value)===90,'rotation handle');key('z',{ctrlKey:true});await until(()=>Number(field('Rotation').value)===0,'rotation undo');
 key('ArrowRight');await until(()=>Number(field('X').value)===73,'keyboard nudge');key('z',{ctrlKey:true});await until(()=>Number(field('X').value)===72,'nudge undo');
 await click('Library icon…');await until(()=>document.querySelector('.pack-icon-grid button[aria-label="Source image"]'),'source image choice');document.querySelector('.pack-icon-grid button[aria-label="Source image"]').click();await until(async()=>((await draft())?.document.layers||[]).some(l=>l.kind==='image'),'image source imported');await set('Y',160);await set('Opacity',.5);await check('Flip horizontally');await check('Flip vertically');await until(()=>near(colorAt(250,120),[8,144,152]),'vertical flip pixels');await check('Flip vertically');await until(()=>near(colorAt(250,120),[8,144,24]),'vertical flip restored');
 await click('Text');await set('Text','GO');await set('Y',245);await set('Font size',48);await set('Design name','Fixture icon');await ready();
 // Enter in a composer field must not submit the underlying action form.
 field('Design name').dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true,cancelable:true}));await pause(50);
 if(JSON.stringify((await snapshot()).library)!==JSON.stringify(before.library)||(await snapshot()).slots[0].appearance.image_custom)throw Error('Composer edited the parent action early');
 await click('Save design');await until(()=>modal().textContent.includes('Design saved.'),'saved design');
 const saved=(await api({operation:'list'})).designs.find(d=>d.name==='Fixture icon');if(!saved)throw Error('Design not saved');
 await click('Use icon');await until(()=>!modal(),'composer closed');if((await snapshot()).slots[0].appearance.image_custom)throw Error('Use icon skipped action draft');
 await click('Save changes');await until(async()=>(await snapshot()).slots[0].appearance.image_custom,'action saved');
 await cmd({command:'export_profile',path:__PROFILE__});
 return {phase,design_id:saved.id,png_path:saved.image_path,transforms_and_local_undo:true,primitive_checks:primitiveChecks,gradient:true,image_opacity_flip:true,text:true,save_and_profile_export:true,parent_draft_boundary:true,library_before:before.library,usb_access:false};
}
const before=await snapshot();const saved=(await api({operation:'list'})).designs[0];const record=await api({operation:'load',id:saved.id});await api({operation:'export',path:__PNG__,document:record.document,image:__EXPORTED_IMAGE__});await click('Icon designer…');await until(modal,'global designer');if(document.querySelectorAll('dialog[open]').length!==1)throw Error('Unexpected extra dialog over designer');
const designs=(await api({operation:'list'})).designs;await until(()=>field('Saved design')?.querySelectorAll('option').length>1,'saved list');await set('Saved design',designs[0].id);await ready();
await until(()=>modal().querySelectorAll('.composer-layers li').length===5,'restored layers');
const textLayer=[...modal().querySelectorAll('.composer-layers button')].find(e=>e.textContent==='Text');textLayer.click();await set('Text','OK');await ready();await click('Save design');await until(()=>modal().textContent.includes('Design saved.'),'edited saved design');
if(JSON.stringify((await snapshot()).slots)!==JSON.stringify(before.slots))throw Error('Editing saved design replaced already-applied artwork');
await cmd({command:'export_profile',path:__PROFILE_RELOAD__});
await set('Text','WAIT');await until(async()=>(await b.request('ui_state_get')).formDrafts?.['icon-composer:global']?.dirty,'unsaved design retained');void b.request('_test_result',{ok:true,result:{phase:'waiting'}});await new Promise(()=>{});
'''

def main():
 project=Path(__file__).resolve().parents[1];p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,default=project/'target/release/deckforge');p.add_argument('--output',type=Path,required=True);a=p.parse_args();binary=a.binary.resolve();out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
 report={'host_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'phases':[],'native_file_picker_tested':False,'pointer_capture_emulated':True}
 with tempfile.TemporaryDirectory(prefix='deckforge-composer-') as d:
  root=Path(d);pack=root/'org.test.composer.sdIconPack';(pack/'icons').mkdir(parents=True);(pack/'manifest.json').write_text(json.dumps({'Name':'Composer fixture','Version':'1','Author':'Fixture','Icon':'source.png'}));(pack/'icons.json').write_text(json.dumps([{'path':'source.png','name':'Source image','tags':[]}]));source=pack/'icons/source.png';image=Image.new('RGB',(32,16),(0,255,0));image.paste((0,0,255),(16,0,32,8));image.paste((0,255,255),(0,8,16,16));image.paste((255,0,255),(16,8,32,16));image.save(source);source_hash=hashlib.sha256(source.read_bytes()).hexdigest();png=root/'icon.png';profile=root/'icon.streamDeckProfile'
  for phase in ['build','reload']:
   script=root/(phase+'.js');proof=root/(phase+'.json');script.write_text(SCRIPT.replace('__PHASE__',json.dumps(phase)).replace('__IMAGE__',json.dumps(str(source))).replace('__PNG__',json.dumps(str(png))).replace('__PROFILE__',json.dumps(str(profile))).replace('__PROFILE_RELOAD__',json.dumps(str(root/'reloaded.streamDeckProfile'))).replace('__PACK__',json.dumps(str(pack))).replace('__EXPORTED_IMAGE__',json.dumps('data:image/png;base64,'+__import__('base64').b64encode(png.read_bytes()).decode() if png.exists() else '')))
   env=environment(root);env.update(DECKFORGE_WEBVIEW_TEST_SCRIPT=str(script),DECKFORGE_WEBVIEW_TEST_RESULT=str(proof),DECKFORGE_CAPTURE=str(out/(phase+'.png')))
   with (out/(phase+'.log')).open('w') as log:
    process=subprocess.Popen([str(binary),'desktop','--simulate','--state',str(root/'state'),'--port','0'],env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
    try:
     if phase=='reload':
      wait(lambda:result(proof,'waiting'),'unsaved design before window recreation')
      command(binary,root/'state','hide');wait(lambda:not command(binary,root/'state','status')['window_open'],'hidden designer')
      command(binary,root/'state','show')
     assert process.wait(timeout=60)==0,(out/(phase+'.log')).read_text()[-4500:]
     value=result(proof);assert value;report['phases'].append(value['result'])
    finally:cleanup(process)
   if phase=='build':
    shutil.copy2(Path(report['phases'][0]['png_path']),png)
    image=Image.open(png).convert('RGB');assert image.size==(288,288);assert image.getpixel((0,0))==(16,32,48);assert image.getpixel((72,65))==(255,0,0)
    for point,color in [((40,150),(8,16,152)),((230,150),(8,144,24))]:assert max(abs(a-b)for a,b in zip(image.getpixel(point),color))<=1,(point,image.getpixel(point))
    assert sum(1 for r,g,b in image.crop((50,215,238,280)).getdata() if min(r,g,b)>240)>20,'Text missing'
    assert (143,219,197) not in set(image.getdata()),'Selection handles leaked into output'
    with zipfile.ZipFile(profile) as z:assert any(z.read(n)==png.read_bytes() for n in z.namelist() if n.endswith('.png')),'Profile lost composed PNG'
    shutil.copy2(png,out/'composed.png');shutil.rmtree(pack);shutil.rmtree(root/'state/icon-packs');
    shutil.rmtree(root/'state/appearance-assets/icons'/source_hash)
   else:
    with zipfile.ZipFile(root/'reloaded.streamDeckProfile') as z:assert any(z.read(n)==png.read_bytes() for n in z.namelist() if n.endswith('.png')),'Editing a design broke the original applied PNG'
  report.update(ok=True,decoded_png_and_profile_bytes=True);(out/'proof.json').write_text(json.dumps(report,indent=2)+'\n')
 print('PASS: native layered icon authoring, transforms, undo, source capture, save, PNG/profile export and editable restart without original source.')
if __name__=='__main__':main()
