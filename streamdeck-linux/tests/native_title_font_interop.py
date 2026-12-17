#!/usr/bin/env python3
"""Native title-font controls vs fixed text inside a plugin-style SVG."""
import argparse,base64,hashlib,io,json,subprocess,tempfile,zipfile
from pathlib import Path
from PIL import Image,ImageChops
from native_editor_interop import environment,result,cleanup
SCRIPT=r'''
const b=window.deckforge,cmd=p=>b.request('command',p),snap=()=>b.request('snapshot');
const pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(f,label)=>{for(let i=0;i<240;i++){const value=await f();if(value)return value;await pause(25)}throw Error('Timeout '+label)};
const field=name=>[...document.querySelectorAll('label.field')].find(e=>e.querySelector('span')?.textContent===name)?.querySelector('input,textarea,select');
const set=async(name,value)=>{const e=await until(()=>field(name),name);const proto=e.tagName==='SELECT'?HTMLSelectElement.prototype:e.tagName==='TEXTAREA'?HTMLTextAreaElement.prototype:HTMLInputElement.prototype;Object.getOwnPropertyDescriptor(proto,'value').set.call(e,String(value));e.dispatchEvent(new Event('input',{bubbles:true}));e.dispatchEvent(new Event('change',{bubbles:true}));await pause(50);};
const ready=()=>until(()=>document.querySelector('.selected-art[aria-busy="false"] img')?.complete,'completed preview');
const image=()=>document.querySelector('.selected-art img').src;
if(!(await snap()).simulate)throw Error('Simulation required');
const fonts=await b.request('fonts');for(const font of ['DejaVu Sans','DejaVu Serif'])if(!fonts.includes(font))throw Error('Required installed fixture font missing: '+font);
await cmd({command:'import_profile',path:__PROFILE__});
const slot=await until(async()=>(await snap()).slots[0],'slot');
await cmd({command:'appearance',context:slot.context,expected_state:slot.state,title:'',image_path:__IMAGE__,title_parameters:{fontFamily:'DejaVu Sans',fontSize:12,fontStyle:'Regular',titleAlignment:'top',showTitle:true}});
const options=await until(()=>document.querySelector('.appearance-options'),'appearance');if(!options.open)options.querySelector('summary').click();await ready();
await until(()=>document.body.textContent.includes('No Title text is set.'),'empty title explanation');await set('Font size',13);await until(()=>document.querySelector('.selected-art img')?.alt==='Draft appearance preview','draft renderer baseline');await ready();const empty=image();
await set('Font size',30);await set('Font family','DejaVu Serif');await ready();if(image()!==empty)throw Error('Title fonts rewrote text inside the image');
await set('Title','Aa');await set('Font size',12);await set('Font family','DejaVu Sans');await ready();const small=image();if(small===empty)throw Error('Title not drawn');
await set('Font size',30);await ready();const large=image();if(large===small)throw Error('Title size did not affect preview');
await set('Font family','DejaVu Serif');await ready();const serif=image();if(serif===large)throw Error('Title family did not affect preview');
(await until(()=>[...document.querySelectorAll('button')].find(b=>b.textContent.trim()==='Save changes'&&!b.disabled),'save')).click();
const saved=await until(async()=>{const s=(await snap()).slots[0];return s.title==='Aa'&&s.appearance.title_parameters.fontSize===30&&s.appearance.title_parameters.fontFamily==='DejaVu Serif'&&s},'saved font settings');
return {small,large,serif,empty,title:saved.title,font:saved.appearance.title_parameters,empty_title_explained:true,original_image_text_unchanged:true,usb_access:false};
'''
def main():
 p=argparse.ArgumentParser();p.add_argument('--binary',type=Path,default=Path('target/release/deckforge'));p.add_argument('--output',type=Path,required=True);a=p.parse_args();binary=a.binary.resolve();out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
 with tempfile.TemporaryDirectory(prefix='deckforge-font-scope-') as d:
  root=Path(d);picture=root/'plugin.svg'
  # Deliberately fixed image text models the observed UDP receivedImage renderer.
  picture.write_text('<svg xmlns="http://www.w3.org/2000/svg" width="144" height="144"><rect width="144" height="144" fill="#1769aa"/><g fill="white" font-family="Arial, sans-serif" font-size="15" text-anchor="middle"><text x="72" y="117">RECEIVED</text></g></svg>')
  profile=root/'font.streamDeckProfile';profile_id='11111111-1111-4111-8111-111111111111';page='22222222-2222-4222-8222-222222222222';pin='33333333-3333-4333-8333-333333333333';prefix=profile_id+'.sdProfile/'
  with zipfile.ZipFile(profile,'w',zipfile.ZIP_DEFLATED) as archive:
   archive.writestr(prefix+'manifest.json',json.dumps({'Name':'Font fixture','Version':'2.0','Device':{'Model':'20GBD9901','UUID':''},'Pages':{'Current':page,'Default':pin,'Pages':[page]}}))
   archive.writestr(prefix+'Profiles/'+page+'/manifest.json',json.dumps({'Controllers':[{'Type':'Keypad','Actions':{'0,0':{'UUID':'com.elgato.streamdeck.system.text','States':[{'Title':''}],'Settings':{'text':'unused'}}}}]}))
   archive.writestr(prefix+'Profiles/'+pin+'/manifest.json',json.dumps({'Controllers':[]}))
  script=root/'test.js';proof=root/'result.json';script.write_text(SCRIPT.replace('__IMAGE__',json.dumps(str(picture))).replace('__PROFILE__',json.dumps(str(profile))))
  env=environment(root);env.update(DECKFORGE_WEBVIEW_TEST_SCRIPT=str(script),DECKFORGE_WEBVIEW_TEST_RESULT=str(proof),DECKFORGE_CAPTURE=str(out/'native.png'))
  with (out/'native.log').open('w') as log:
   process=subprocess.Popen([str(binary),'desktop','--simulate','--state',str(root/'state'),'--port','0'],env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
   try:
    assert process.wait(timeout=35)==0,(out/'native.log').read_text()[-3000:];report=result(proof);assert report
   finally:cleanup(process)
  value=report['result'];images={}
  for name in ['small','large','serif','empty']:
   data=base64.b64decode(value.pop(name).split(',',1)[-1]);image=Image.open(io.BytesIO(data)).convert('RGB');images[name]=image;image.save(out/(name+'.png'))
  def ink(im):return sum(min(pixel)>230 for pixel in im.crop((0,0,im.width,65)).getdata())
  assert ink(images['large'])>ink(images['small'])*1.5
  assert ImageChops.difference(images['large'],images['serif']).getbbox()
  bottom=lambda im:im.crop((0,78,im.width,im.height))
  assert all(ImageChops.difference(bottom(images[name]),bottom(images['empty'])).getbbox() is None for name in ['small','large','serif'])
  value.update(ok=True,host_sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),title_ink_pixels={'small':ink(images['small']),'large':ink(images['large'])},font_family_changes_pixels=True,embedded_image_text_retained=True)
  (out/'proof.json').write_text(json.dumps(value,indent=2)+'\n')
 print('PASS native font size/family preview/save; empty Title leaves embedded plugin text unchanged')
if __name__=='__main__':main()
