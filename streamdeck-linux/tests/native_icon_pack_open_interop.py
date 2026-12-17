#!/usr/bin/env python3
"""Native duplicate pack file review, cancellation, replacement, draft retention and cold open."""
import argparse, hashlib, json, subprocess, tempfile, zipfile
from pathlib import Path
from native_editor_interop import environment, result, cleanup, command
from plugin_runtime_interop import wait

SCRIPT = r'''
const b=window.deckforge, snapshot=()=>b.request('snapshot'), api=p=>b.request('icon_packs',p), cmd=p=>b.request('command',p);
const pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(f,label)=>{for(let i=0;i<200;i++){const v=await f();if(v)return v;await pause(30)}throw Error('Timeout: '+label)};
const click=async text=>(await until(()=>[...document.querySelectorAll('button')].find(e=>e.textContent===text&&!e.disabled),text)).click();
const field=name=>[...document.querySelectorAll('label.field')].find(e=>e.querySelector('span')?.textContent===name)?.querySelector('textarea,input');
const catalog=()=>api({operation:'list'}), pack=async()=>(await catalog()).packs.find(p=>p.id==='org.test.open-icons');
if(!(await snapshot()).simulate)throw Error('Simulation required');
if(__COLD__){
 const pending=await until(async()=>(await snapshot()).pending_icon_pack_review,'cold-start review');
 if(pending.review.current.version!=='2'||pending.review.replacement.version!=='1')throw Error('Cold review versions wrong');
 await until(()=>document.body.textContent.includes('Replace Open icons'),'review visible');
 await click('Cancel change');
 await until(async()=>!(await snapshot()).pending_icon_pack_review,'cancelled');
 if((await pack()).version!=='2')throw Error('Cold opening overwrote pack');
 if(!(await catalog()).archives.some(a=>a.version==='1'))throw Error('Previous version missing');
 await b.request('open_file',{path:__V1__});await until(()=>document.body.textContent.includes('Replace Open icons'),'review for capture');
 const dialog=document.querySelector('dialog[open]');const originalWidth=dialog.style.width;
 for(const width of ['500px','']){
  dialog.style.width=width;await pause(80);
  if(dialog.scrollWidth>dialog.clientWidth+1)throw Error('Review overflows dialog at '+width);
  for(const p of document.querySelectorAll('.pack-change-review p'))if(p.scrollWidth>p.clientWidth+1)throw Error('Review text overflows');
 }
 dialog.style.width=originalWidth;

 return {review_widths_checked:[500,810],cold_open_review:true,cancel_keeps_version:true,archive_survived_restart:true,usb_access:false};
}
let pending=(await snapshot()).pending_icon_pack_review;
let slot,imageBefore,draftBefore;
if(!pending){
await api({operation:'install',path:__V1__});
await cmd({command:'assign',controller:'Keypad',index:0,uuid:'com.elgato.streamdeck.system.text'});
slot=await until(async()=>(await snapshot()).slots[0],'assigned');
const original=await pack(), asset=await api({operation:'asset',id:original.id,revision:original.revision,path:original.icons[0].path});
await cmd({command:'appearance',context:slot.context,expected_state:slot.state,image_path:asset});
imageBefore=(await snapshot()).slots[0].appearance;
const input=await until(()=>field('Title'),'title input');
Object.getOwnPropertyDescriptor(input.tagName==='TEXTAREA'?HTMLTextAreaElement.prototype:HTMLInputElement.prototype,'value').set.call(input,'Keep this draft');
input.dispatchEvent(new Event('input',{bubbles:true}));input.dispatchEvent(new Event('change',{bubbles:true}));
await until(async()=>(await b.request('ui_state_get')).drafts[slot.context]?.dirty,'dirty draft');
draftBefore=(await b.request('ui_state_get')).drafts[slot.context];
await b.request('open_file',{path:__V2__});
pending=await until(async()=>(await snapshot()).pending_icon_pack_review,'replacement review');
void b.request('_test_result',{ok:true,result:{phase:'review',review_id:pending.id}});await new Promise(()=>{});
}else{
 slot=(await snapshot()).slots[0];imageBefore=slot.appearance;draftBefore=(await b.request('ui_state_get')).drafts[slot.context];
 if(!draftBefore?.dirty||draftBefore.title!=='Keep this draft')throw Error('Window recreation lost draft');
}
if(pending.review.current.version!=='1'||pending.review.replacement.version!=='2')throw Error('Wrong version review');
await until(()=>document.body.textContent.includes('Replace Open icons'),'review visible');
if((await pack()).version!=='1')throw Error('Replaced before confirmation');
await click('Cancel change');await until(async()=>!(await snapshot()).pending_icon_pack_review,'cancelled');
if((await pack()).version!=='1')throw Error('Cancel replaced pack');
await b.request('open_file',{path:__V2__});await until(async()=>(await snapshot()).pending_icon_pack_review,'second review');
await click('Apply replacement');await until(async()=>!(await snapshot()).pending_icon_pack_review,'applied');
if((await pack()).version!=='2')throw Error('New pack not installed');
if(JSON.stringify((await snapshot()).slots[0].appearance)!==JSON.stringify(imageBefore))throw Error('Saved artwork changed');
const draftAfter=(await b.request('ui_state_get')).drafts[slot.context];
if(!draftAfter?.dirty||draftAfter.title!=='Keep this draft'||JSON.stringify(draftAfter)!==JSON.stringify(draftBefore))throw Error('Draft changed');
await cmd({command:'export_profile',path:__EXPORT__});
return {review_id:pending.id,pending_review_survived_window_recreation:true,file_open_review:true,cancel_before_apply:true,actual_apply_button:true,version_updated:true,saved_artwork_unchanged:true,unsaved_draft_unchanged:true,usb_access:false};
'''

def make_pack(path, version, color):
    svg=f'<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="{color}"/></svg>'.encode()
    with zipfile.ZipFile(path,'w') as z:
        z.writestr('org.test.open-icons.sdIconPack/manifest.json',json.dumps({'Name':'Open icons','Version':version,'Author':'Fixture','Icon':'mark.svg'}))
        z.writestr('org.test.open-icons.sdIconPack/icons/mark.svg',svg)
    return svg

def main():
    project=Path(__file__).resolve().parents[1]
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,default=project/'target/release/deckforge');p.add_argument('--output',type=Path,required=True);a=p.parse_args()
    binary=a.binary.resolve();output=a.output.resolve();output.mkdir(parents=True,exist_ok=True)
    report={'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'phases':[]}
    with tempfile.TemporaryDirectory(prefix='deckforge-pack-open-') as directory:
        root=Path(directory);v1=root/'old % icons.streamDeckIconPack';v2=root/'new # icons.streamDeckIconPack';export=root/'artwork.streamDeckProfile'
        original=make_pack(v1,'1','red');make_pack(v2,'2','blue')
        for cold in [False,True]:
            name='cold' if cold else 'warm';script=root/(name+'.js');proof=root/(name+'.json')
            script.write_text(SCRIPT.replace('__COLD__',json.dumps(cold)).replace('__V1__',json.dumps(str(v1))).replace('__V2__',json.dumps(str(v2))).replace('__EXPORT__',json.dumps(str(export))))
            env=environment(root);env.update(DECKFORGE_WEBVIEW_TEST_SCRIPT=str(script),DECKFORGE_WEBVIEW_TEST_RESULT=str(proof),DECKFORGE_CAPTURE=str(output/(name+'.png')))
            launch=[str(binary),'desktop','--simulate','--state',str(root/'state'),'--port','0']
            if cold:launch+=['--open',v1.as_uri()]
            with (output/(name+'.log')).open('w') as log:
                process=subprocess.Popen(launch,env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
                try:
                    if not cold:
                        wait(lambda:result(proof,'review'),'initial pending review')
                        pending_id=result(proof,'review')['result']['review_id']
                        command(binary,root/'state','hide');wait(lambda:not command(binary,root/'state','status')['window_open'],'hidden window')
                        command(binary,root/'state','show')
                    assert process.wait(timeout=40)==0,(output/(name+'.log')).read_text()[-4000:]
                    value=result(proof);assert value
                    if not cold:assert value['result']['review_id']==pending_id
                    report['phases'].append(value['result'])
                finally:cleanup(process)
        with zipfile.ZipFile(export) as z:assert any(z.read(n)==original for n in z.namelist() if n.endswith('.svg')),'Export lost original selected artwork'
        report['export_preserves_original_artwork']=True
    report['ok']=True;(output/'proof.json').write_text(json.dumps(report,indent=2)+'\n');print('PASS: native warm/cold file review, cancel/apply, rollback archive, saved artwork and unsaved draft retention, original-byte export.')
if __name__=='__main__':main()
