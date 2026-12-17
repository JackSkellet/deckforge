#!/usr/bin/env python3
"""Read-only copies of installed icons verify native preview backdrops and source fidelity."""
import argparse,hashlib,json,shutil,subprocess,tempfile,zipfile
from pathlib import Path
from native_editor_interop import cleanup,environment,result,command,wait
SCRIPT=r'''
const b=window.deckforge,api=p=>b.request('icon_packs',p),cmd=p=>b.request('command',p),snap=()=>b.request('snapshot'),variant=__MODE__,mode=variant==='white'?'dark':variant;
const pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(f,label)=>{for(let i=0;i<200;i++){const v=await f();if(v)return v;await pause(30)}throw Error('Timeout '+label)};
const click=async name=>(await until(()=>[...document.querySelectorAll('button')].find(e=>e.textContent===name&&!e.disabled),name)).click();
const choose=async(label,value)=>{const e=await until(()=>{const select=[...document.querySelectorAll('label')].find(e=>e.textContent.includes(label))?.querySelector('select');return select&&[...select.options].some(option=>option.value===value)&&select},label);Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype,'value').set.call(e,value);e.dispatchEvent(new Event('change',{bubbles:true}));await pause(40);};
if(!(await snap()).simulate)throw Error('Private simulation required');
const catalog=await api({operation:'list'});
for(const pack of __PACKS__)if(!catalog.packs.some(p=>p.id===pack.id))await api({operation:'install',path:pack.path});
if(!(await snap()).slots.length)await cmd({command:'assign',controller:'Keypad',index:0,uuid:'com.elgato.streamdeck.system.text'});
const before=await snap(),ui=await b.request('ui_state_get');
if(!document.querySelector('dialog[open]'))await click('Manage icon packs…');
await until(()=>document.querySelector('.pack-icon-grid img')?.complete,'loaded preview');
const background=()=>[...document.querySelectorAll('label')].find(e=>e.textContent.includes('Preview background'))?.querySelector('select');
if(mode==='light' && ui.formDrafts?.['icon-library-background']!=='light') {
 if(background().value!=='neutral')throw Error('Expected quiet neutral default');
 await choose('Preview background','light');await until(async()=>(await b.request('ui_state_get')).formDrafts?.['icon-library-background']==='light','persisted backdrop');
 void b.request('_test_result',{ok:true,result:{phase:'waiting'}});await new Promise(()=>{});
}
if(mode==='light' && background().value!=='light')throw Error('Window recreation lost backdrop');
await choose('Preview background',mode);
await choose('Icon pack',variant==='white'?'org.test.white':mode==='light'?'org.test.black':'org.test.gaming');
const span=await until(()=>{const e=document.querySelector('.pack-icon-preview');return e?.querySelector('img')?.complete&&e},'preview image');
const source=span.querySelector('img').src;
const colors={neutral:'rgb(128, 136, 144)',light:'rgb(238, 240, 242)',dark:'rgb(21, 25, 29)'};
for(const value of ['neutral','light','dark','checkerboard',mode]){
 await choose('Preview background',value);const css=getComputedStyle(span);
 if(value==='checkerboard'){if(!css.backgroundImage.includes('conic-gradient'))throw Error('Transparency grid missing');}
 else if(css.backgroundColor!==colors[value]||css.backgroundImage!=='none')throw Error('Incorrect solid backdrop '+value);
 if(span.querySelector('img').src!==source)throw Error('Backdrop changed image bytes');
}
const image=span.querySelector('img'),canvas=document.createElement('canvas');canvas.width=image.naturalWidth;canvas.height=image.naturalHeight;canvas.getContext('2d').drawImage(image,0,0);
if(canvas.getContext('2d').getImageData(0,0,1,1).data[3]!==0)throw Error('Thumbnail lost transparency');
if(JSON.stringify((await snap()).library)!==JSON.stringify(before.library)||JSON.stringify((await snap()).slots)!==JSON.stringify(before.slots))throw Error('Backdrop edited an action');
if(mode==='light'){
 await click('Cancel');await until(()=>!document.querySelector('dialog[open]'),'closed manager');
 const details=await until(()=>document.querySelector('.appearance-options'),'appearance');if(!details.open)details.querySelector('summary').click();
 await click('Icon library…');await choose('Icon pack','org.test.black');
 if(background().value!=='light')throw Error('Picker did not retain background');
 (await until(()=>document.querySelector('.pack-icon-grid button'),'select original icon')).click();
 await until(()=>!document.querySelector('dialog[open]'),'selection closed');await click('Save changes');
 await cmd({command:'export_profile',path:__EXPORT__});
 await click('Manage icon packs…');await choose('Icon pack','org.test.black');
}
const dialog=document.querySelector('dialog[open]');dialog.style.width='500px';await pause(40);if(dialog.scrollWidth>dialog.clientWidth+1)throw Error('Backdrop control overflows');dialog.style.width='';
return {phase:variant,transparent_pixels:true,backdrop_does_not_edit_images:true,unchanged_actions_before_selection:true,recreated:mode==='light'};
'''
def main():
 p=argparse.ArgumentParser();p.add_argument('--binary',type=Path,default=Path('target/release/deckforge'));p.add_argument('--packs-source',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args();binary=a.binary.resolve();out=a.output.resolve();out.mkdir(parents=True,exist_ok=True);reports=[];originals={}
 with tempfile.TemporaryDirectory(prefix='deckforge-backdrops-') as d:
  root=Path(d);packs=[];first_black=None
  for kind,name in [('black','com.elgato.defaulticonsblack.sdIconPack'),('white','com.elgato.defaulticonswhite.sdIconPack'),('gaming','com.overlaysuno.gamingpack.sdIconPack')]:
   source=a.packs_source/name;entries=json.loads((source/'icons.json').read_text())[:12];target=root/('org.test.'+kind+'.sdIconPack');(target/'icons').mkdir(parents=True)
   for entry in entries:
    path=source/'icons'/entry['path'];data=path.read_bytes();originals[str(path)]=hashlib.sha256(data).hexdigest();dest=target/'icons'/entry['path'];dest.parent.mkdir(parents=True,exist_ok=True);dest.write_bytes(data)
   if kind=='black':first_black=(source/'icons'/entries[0]['path']).read_bytes()
   (target/'icons.json').write_text(json.dumps(entries));(target/'cover.svg').write_text('<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="black"/></svg>');(target/'manifest.json').write_text(json.dumps({'Name':kind.title()+' icons','Version':'1','Author':'Read-only test copies','Icon':'cover.svg'}));packs.append({'id':'org.test.'+kind,'path':str(target)})
  for mode in ['light','dark','white','checkerboard']:
   script=root/'test.js';proof=root/'proof.json';proof.unlink(missing_ok=True);profile=root/'selected.streamDeckProfile';script.write_text(SCRIPT.replace('__MODE__',json.dumps(mode)).replace('__PACKS__',json.dumps(packs)).replace('__EXPORT__',json.dumps(str(profile))))
   env=environment(root);env.update(DECKFORGE_WEBVIEW_TEST_SCRIPT=str(script),DECKFORGE_WEBVIEW_TEST_RESULT=str(proof),DECKFORGE_CAPTURE=str(out/(mode+'.png')))
   with (out/(mode+'.log')).open('w') as log:
    process=subprocess.Popen([str(binary),'desktop','--simulate','--state',str(root/'state'),'--port','0'],env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
    try:
     if mode=='light':
      wait(lambda:result(proof,'waiting'),'backdrop edit');command(binary,root/'state','hide');wait(lambda:not command(binary,root/'state','status')['window_open'],'closed viewer');command(binary,root/'state','show')
     assert process.wait(timeout=45)==0,(out/(mode+'.log')).read_text()[-3500:];r=result(proof);assert r;reports.append(r['result'])
    finally:cleanup(process)
   if mode=='light':
    with zipfile.ZipFile(profile) as archive:assert any(archive.read(n)==first_black for n in archive.namelist() if not n.endswith('/')),'Selection changed original SVG'
 for path,digest in originals.items():assert hashlib.sha256(Path(path).read_bytes()).hexdigest()==digest
 (out/'proof.json').write_text(json.dumps({'ok':True,'host_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'phases':reports,'original_asset_hashes':originals,'selected_svg_bytes_preserved':True,'usb_access':False},indent=2)+'\n');print('PASS native icon backdrop contrast, transparency, recreation and original SVG export')
if __name__=='__main__':main()
