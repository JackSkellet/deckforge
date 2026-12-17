#!/usr/bin/env python3
"""Preview GIF/WebP/APNG library icons in native WebKit; preserve source artwork."""
import argparse, hashlib, json, subprocess, tempfile, zipfile
from pathlib import Path
from PIL import Image
from native_editor_interop import environment, result, cleanup

SCRIPT=r'''
const b=window.deckforge,cmd=p=>b.request('command',p),snapshot=()=>b.request('snapshot');
const pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(f,label)=>{for(let i=0;i<200;i++){const v=await f();if(v)return v;await pause(30)}throw Error('Timeout: '+label)};
const click=async name=>(await until(()=>[...document.querySelectorAll('button')].find(e=>e.textContent===name&&!e.disabled),name)).click();
const tile=name=>document.querySelector(`.pack-icon-grid [aria-label="${name}"]`);
const pixel=e=>{const image=e.querySelector('img');if(!image?.complete||!image.naturalWidth)return null;const c=document.createElement('canvas');c.width=image.naturalWidth;c.height=image.naturalHeight;if(c.width>64||c.height>64)throw Error('Oversized preview');const x=c.getContext('2d');x.drawImage(image,0,0);return [...x.getImageData(0,0,1,1).data].slice(0,3).join(',');};
const sample=async(e,ms=700)=>{const colors=new Set();const start=performance.now();while(performance.now()-start<ms){const c=pixel(e);if(c)colors.add(c);await pause(20)}return [...colors]};
if(!(await snapshot()).simulate)throw Error('Private simulation required');
await b.request('icon_packs',{operation:'install',path:__PACK__});
await cmd({command:'assign',controller:'Keypad',index:0,uuid:'com.elgato.streamdeck.system.text'});
const before=await snapshot();await click('Manage icon packs…');
const observations={};
for(const name of ['GIF','WebP','APNG']){
 const e=await until(()=>tile(name),'tile '+name);await until(()=>pixel(e),'still '+name);
 if(name==='GIF')e.dispatchEvent(new MouseEvent('mouseover',{bubbles:true}));else e.focus();
 const colors=await sample(e);if(!colors.includes('255,0,0')||!colors.some(c=>c==='0,0,255'||(name==='WebP'&&c==='0,0,254')))throw Error(name+' did not animate: '+colors);
 observations[name]=colors;
 if(name==='GIF')e.dispatchEvent(new MouseEvent('mouseout',{bubbles:true,relatedTarget:document.body}));else e.blur();
 await pause(50);const stopped=await sample(e,220);if(stopped.length!==1||stopped[0]!=='255,0,0')throw Error(name+' did not restore still image: '+stopped);
}
const finite=await until(()=>tile('Finite'),'finite tile');finite.focus();await pause(500);
if((await sample(finite,300)).join(',')!=='0,0,255')throw Error('Finite animation did not hold last frame');finite.blur();
await click('Cancel');await until(()=>!document.querySelector('dialog[open]'),'closed library');
const after=await snapshot();if(JSON.stringify(before.library)!==JSON.stringify(after.library)||JSON.stringify(before.slots)!==JSON.stringify(after.slots))throw Error('Preview changed an action');
// Emulate the browser's OS preference only inside this owned test window.
const originalMatchMedia=window.matchMedia;
window.matchMedia=query=>query==='(prefers-reduced-motion: reduce)'?{matches:true,addEventListener(){},removeEventListener(){}}:originalMatchMedia.call(window,query);
await click('Manage icon packs…');const quiet=await until(()=>tile('GIF'),'reduced-motion tile');quiet.focus();
if((await sample(quiet)).join(',')!=='255,0,0')throw Error('Reduced motion still animated');
await click('Cancel');await until(()=>!document.querySelector('dialog[open]'),'closed quiet library');window.matchMedia=originalMatchMedia;
// Selecting an animated preview must retain the source file, not its current PNG frame.
const details=await until(()=>document.querySelector('.appearance-options'),'appearance');if(!details.open)details.querySelector('summary').click();
await click('Icon library…');const choice=await until(()=>tile('GIF'),'selectable GIF');choice.focus();await sample(choice,300);choice.click();
await until(()=>!document.querySelector('dialog[open]'),'chosen');await click('Save changes');
await until(async()=>(await snapshot()).slots[0].appearance.image_custom,'saved original');
await cmd({command:'export_profile',path:__EXPORT__});
await click('Manage icon packs…');(await until(()=>tile('GIF'),'capture tile')).focus();
return {observations,hover_and_keyboard_preview:true,leave_restores_still:true,finite_stops:true,reduced_motion:true,preview_does_not_edit_actions:true,original_selected_after_preview:true,usb_access:false};
'''

def main():
    project=Path(__file__).resolve().parents[1];p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,default=project/'target/release/deckforge');p.add_argument('--output',type=Path,required=True);args=p.parse_args()
    binary=args.binary.resolve();output=args.output.resolve();output.mkdir(parents=True,exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='deckforge-icon-animation-') as directory:
        root=Path(directory);pack=root/'org.test.animation.sdIconPack';icons=pack/'icons';icons.mkdir(parents=True)
        (pack/'manifest.json').write_text(json.dumps({'Name':'Animated icons','Version':'1','Author':'Fixture','Icon':'cover.svg'}))
        (pack/'cover.svg').write_text('<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="red"/></svg>')
        a=Image.new('RGB',(32,32),(255,0,0));b=Image.new('RGB',(32,32),(0,0,255));metadata=[]
        for name,filename,loop in [('GIF','motion.gif',0),('WebP','motion.webp',0),('APNG','motion.png',0),('Finite','finite.png',1)]:
            a.save(icons/filename,save_all=True,append_images=[b],duration=[80,120],loop=loop,lossless=True);metadata.append({'path':filename,'name':name,'tags':[]})
        (pack/'icons.json').write_text(json.dumps(metadata));original=(icons/'motion.gif').read_bytes();export=root/'selected.streamDeckProfile'
        script=root/'test.js';proof=root/'proof.json';script.write_text(SCRIPT.replace('__PACK__',json.dumps(str(pack))).replace('__EXPORT__',json.dumps(str(export))))
        env=environment(root);env.update(DECKFORGE_WEBVIEW_TEST_SCRIPT=str(script),DECKFORGE_WEBVIEW_TEST_RESULT=str(proof),DECKFORGE_CAPTURE=str(output/'native.png'))
        with (output/'native.log').open('w') as log:
            process=subprocess.Popen([str(binary),'desktop','--simulate','--state',str(root/'state'),'--port','0'],env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
            try:
                assert process.wait(timeout=45)==0,(output/'native.log').read_text()[-4000:]
                value=result(proof);assert value;report=value['result']
            finally:cleanup(process)
        with zipfile.ZipFile(export) as z:assert any(z.read(n)==original for n in z.namelist() if n.endswith('.gif'))
        assert (icons/'motion.gif').read_bytes()==original
        report.update(host_sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),original_bytes_preserved=True,ok=True)
        (output/'proof.json').write_text(json.dumps(report,indent=2)+'\n')
    print('PASS: native GIF/WebP/APNG hover/focus previews, finite playback, stop, reduced motion, no action edits and original GIF selection/export.')
if __name__=='__main__':main()
