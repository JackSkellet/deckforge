#!/usr/bin/env python3
"""Actual native Action Wheel UI and unchanged Counter, isolated from user state/USB."""
import argparse,hashlib,json,os,select,shutil,subprocess,sys,tempfile
from contextlib import contextmanager
from pathlib import Path
from native_editor_interop import environment,result,cleanup
from sample_interop import COUNTER_LOCK_SHA256

SCRIPT=r'''
const b=window.deckforge, command=payload=>b.request('command',payload), snapshot=()=>b.request('snapshot');
const pause=ms=>new Promise(resolve=>setTimeout(resolve,ms));
const until=async(fn,label)=>{for(let i=0;i<180;i++){const v=await fn();if(v)return v;await pause(35)}throw Error('Timed out: '+label)};
const wheel=async()=>(await snapshot()).slots.find(s=>s.uuid==='com.elgato.streamdeck.keys.stack');
await until(async()=>{const s=await snapshot();if(!s.simulate)throw Error('Simulation required');return s.plugins.some(p=>p.id==='com.elgato.counter'&&p.connected)},'Counter registration');
if(__RESTART__){const w=await until(async()=>{const w=await wheel();return w?.multi_children[0][0]?.title==='5'&&w},'restored Counter');if(!w.settings.InvertRotation||!w.settings.ExtTitles||w.settings.CurrentIdx!==0)throw Error('Wheel options lost on restart');return {restart_preserved:true,counts:w.multi_children[0].map(c=>c.settings.count??0),usb_access:false};}
await command({command:'assign',controller:'Encoder',index:0,uuid:'com.elgato.streamdeck.keys.stack'});
await command({command:'wheel_save',context:(await wheel()).context,raw:{Settings:{CurrentIdx:0,ExtTitles:false,InvertRotation:false,ControlOffset:0},Actions:[3,7].map((count,i)=>({UUID:'com.elgato.counter.action',ActionID:'counter-'+i,Name:'Counter '+(i+1),Settings:{count,incrementBy:1},States:[{}]}))}});
await until(async()=>{const w=await wheel();return w.multi_children[0].every((c,i)=>c.title===String([3,7][i]))},'child titles');
(await until(()=>document.querySelector('.deck-dial'),'dial')).click();
const zone=await until(()=>document.querySelector('[aria-label="Action wheel"]'),'wheel editor');
const transfer=new DataTransfer();transfer.setData('application/x-deckforge-action','com.elgato.counter.action');
const over=new DragEvent('dragover',{bubbles:true,cancelable:true,dataTransfer:transfer});zone.dispatchEvent(over);if(!over.defaultPrevented)throw Error('Wheel did not accept library drag');
zone.dispatchEvent(new DragEvent('drop',{bubbles:true,cancelable:true,dataTransfer:transfer}));
(await until(()=>[...document.querySelectorAll('button')].find(b=>b.textContent.trim()==='Save changes'&&!b.disabled),'save dropped child')).click();
await until(async()=>{const w=await wheel();return w.multi_children[0].length===3&&w.multi_children[0][2].title==='0'},'library drop saved');

const strip=()=>document.querySelector('.deck-dial > img');
const previews=()=>[...document.querySelectorAll('.sequence-preview')];
await until(()=>strip()?.complete&&strip().naturalWidth===200&&previews().length===3&&previews().every(i=>i.complete&&i.naturalWidth>0),'native strip and child previews');
const pressFrames=new Set();
const pressObserver=new MutationObserver(()=>{if(strip())pressFrames.add(strip().src)});
pressObserver.observe(strip(),{attributes:true,attributeFilter:['src']});
await command({command:'input',event:'touchTap',index:0,x:100,y:35,hold:false});
await pause(350);pressObserver.disconnect();
if(pressFrames.size<3)throw Error('Touch press lacks intermediate native frames: '+pressFrames.size);
await until(async()=>(await wheel()).multi_children[0][0].settings.count===4,'one touch activation');
const pressSettled=strip().src;await pause(80);
if(strip().src!==pressSettled)throw Error('Touch press did not settle');
const original=strip().src;
await command({command:'input',event:'dialRotate',index:0,ticks:1});
await until(async()=>{const w=await wheel();return w.settings.CurrentIdx===1&&strip().src!==original},'dial selection redraw');
const frames=new Set();const animationStart=performance.now();
while(performance.now()-animationStart<380){if(strip()?.complete)frames.add(strip().src);await pause(20);}
if(frames.size<3)throw Error('Carousel did not produce intermediate native frames: '+frames.size);
const settled=strip().src;await pause(100);if(strip().src!==settled)throw Error('Carousel did not settle');

(await until(()=>document.querySelector('[aria-label="Show action 1 on dial"]'),'Show control')).click();
await until(async()=>(await wheel()).settings.CurrentIdx===0,'Show selects saved child');
document.querySelector('.wheel-options summary').click();
const check=text=>[...document.querySelectorAll('label')].find(l=>l.textContent.includes(text))?.querySelector('input[type=checkbox]');
(await until(()=>check('Reverse rotation'),'reverse option')).click();
check('Show selected title across the dial display').click();
const save=await until(()=>[...document.querySelectorAll('button')].find(b=>b.textContent.trim()==='Save changes'&&!b.disabled),'save wheel draft');save.click();
await until(async()=>{const w=await wheel();return w.settings.InvertRotation&&w.settings.ExtTitles},'wheel options saved');
document.querySelector('.wheel-options summary').click();
await command({command:'input',event:'dialDown',index:0});await command({command:'input',event:'dialUp',index:0});
const w=await until(async()=>{const w=await wheel();return w.multi_children[0][0].settings.count===5&&w.multi_children[0][0].title==='5'&&w},'Counter consumed wheel push').catch(async error=>{const w=await wheel();throw Error(String(error)+' '+JSON.stringify({selected:w.settings.CurrentIdx,children:w.multi_children[0].map(c=>({count:c.settings.count,title:c.title,appearance:c.appearance}))}))});
if(w.multi_children[0][1].settings.count!==7)throw Error('Sibling Counter changed');
await until(()=>strip().src==='data:image/png;base64,'+w.preview&&strip().complete,'extended title frame');
return{native_strip:[strip().naturalWidth,strip().naturalHeight],press_frames:pressFrames.size,press_settled:true,animation_frames:frames.size,animation_settled:true,child_previews:previews().length,physical_input_simulated:true,show_control:true,options_saved:true,counter_counts:[5,7,0],library_drop:true,usb_access:false};
'''

@contextmanager
def private_desktop(project, output):
 node=shutil.which('node')
 subprocess.run(['ip','link','set','lo','up'],check=True)
 with tempfile.TemporaryDirectory(prefix='df-wheel-desktop-') as directory:
  root=Path(directory)
  for key in ('HOME','XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_STATE_HOME','XDG_CACHE_HOME','XDG_RUNTIME_DIR'):
   folder=root/key;folder.mkdir(mode=0o700);os.environ[key]=str(folder)
  os.environ.update(DECKFORGE_NODE20=node,DBUS_SESSION_BUS_ADDRESS='unix:path='+str(root/'absent-bus'),NO_AT_BRIDGE='1',GDK_BACKEND='x11',GSETTINGS_BACKEND='memory')
  for key in ('AT_SPI_BUS_ADDRESS','WAYLAND_DISPLAY'):os.environ.pop(key,None)
  read,write=os.pipe()
  with (output/'xvfb.log').open('w') as log:
   display=subprocess.Popen([str(project/'target/x11-layouts/tools/usr/bin/Xvfb'),'-displayfd',str(write),'-screen','0','1400x1000x24','-nolisten','tcp','-noreset'],pass_fds=(write,),stdout=log,stderr=log);os.close(write)
   try:
    assert select.select([read],[],[],8)[0],'Xvfb did not start'
    os.environ['DISPLAY']=':'+os.read(read,100).decode().strip()
    yield
   finally:os.close(read);display.terminate();display.wait(timeout=5)

def main():
 project=Path(__file__).resolve().parents[1]; ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--binary',type=Path,default=project/'target/release/deckforge');ap.add_argument('--output',type=Path,required=True);ap.add_argument('--inside',action='store_true');args=ap.parse_args();binary=args.binary.resolve(strict=True);output=args.output.resolve();output.mkdir(parents=True,exist_ok=True)
 if not args.inside:
  subprocess.run(['unshare','--user','--map-root-user','--net','--',sys.executable,str(Path(__file__).resolve()),'--inside','--binary',str(binary),'--output',str(output)],check=True);return
 sample=project.parent/'evidence/official-samples/counter';assert hashlib.sha256((sample/'package-lock.json').read_bytes()).hexdigest()==COUNTER_LOCK_SHA256
 report={'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'phases':[]}
 with private_desktop(project,output), tempfile.TemporaryDirectory(prefix='deckforge-native-wheel-') as directory:
  root=Path(directory)
  for restart in [False,True]:
   name='restart' if restart else 'wheel';script=root/(name+'.js');script.write_text(SCRIPT.replace('__RESTART__',json.dumps(restart)));proof=root/(name+'.json');env=environment(root)
   env.update(DECKFORGE_WEBVIEW_TEST_SCRIPT=str(script),DECKFORGE_WEBVIEW_TEST_RESULT=str(proof),DECKFORGE_CAPTURE=str(output/(name+'.png')))
   with (output/(name+'.log')).open('w') as log:
    process=subprocess.Popen([str(binary),'desktop','--simulate','--state',str(root/'state'),'--port','0','--plugin',str(sample/'com.elgato.counter.sdPlugin')],env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
    try:
     assert process.wait(timeout=35)==0,(output/(name+'.log')).read_text()[-4000:]
     value=result(proof);assert value;report['phases'].append(value['result'])
    finally:cleanup(process)
 report['ok']=True;(output/'report.json').write_text(json.dumps(report,indent=2)+'\n')
 print('PASS: native Action Wheel cards, selection/Show control, saved options, unchanged Counter input and restart; no USB.')
if __name__=='__main__':main()
