#!/usr/bin/env python3
"""Wheel backdrops on striped artwork, native preview/restart and original export."""
import argparse,base64,hashlib,io,json,subprocess,sys,tempfile,zipfile
from pathlib import Path
from PIL import Image
from system_interop import Host
from native_action_wheel_interop import private_desktop
from native_editor_interop import environment,cleanup,result
ROOT=Path(__file__).resolve().parents[1]
WHEEL='com.elgato.streamdeck.keys.stack'
COUNTS=[1,2,3,2]
NATIVE=r'''
const b=window.deckforge,snap=()=>b.request('snapshot'),pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(f,label)=>{for(let i=0;i<150;i++){const v=await f();if(v)return v;await pause(35)}throw Error(label)};
const s=await until(async()=>{const s=await snap();if(!s.simulate)throw Error('Simulation required');return s.slots.length===4&&s},'imported wheels');
await until(()=>[...document.querySelectorAll('.deck-dial > img')].filter(i=>i.complete&&i.naturalWidth===200).length===4,'native wheel previews');
await b.request('command',{command:'export_profile',path:__EXPORT__});
return {native_webkit:true,previews:s.slots.map(s=>({index:s.index,preview:s.preview,selected:s.settings.CurrentIdx})),usb_access:false};
'''
def digest(data):return hashlib.sha256(data).hexdigest()
def inspect(previews,out):
 frames={}
 for s in previews:
  im=Image.open(io.BytesIO(base64.b64decode(s['preview']))).convert('RGB');im.save(out/f"wheel-{s['index']}.png");frames[s['index']]=im
 # Sample the exposed interior of side cards, away from borders/front overlap.
 probes={1:(120,145),2:(30,55),3:(48,72)}
 contrast={str(i):max(frames[i].getpixel((x,40))[0] for x in range(a,b))-min(frames[i].getpixel((x,40))[0] for x in range(a,b)) for i,(a,b) in probes.items()}
 return frames,contrast

def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,default=ROOT/'target/release/deckforge');p.add_argument('--output',type=Path,required=True);p.add_argument('--inside',action='store_true');p.add_argument('--baseline',action='store_true');a=p.parse_args();binary=a.binary.resolve(strict=True);out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
 if not a.inside:
  subprocess.run(['unshare','--user','--map-root-user','--net','--',sys.executable,str(Path(__file__).resolve()),'--inside','--binary',str(binary),'--output',str(out)]+(['--baseline'] if a.baseline else []),check=True);return
 report={'binary_sha256':digest(binary.read_bytes()),'private_home_network_desktop':True,'usb_access':False}
 with private_desktop(ROOT,out),tempfile.TemporaryDirectory(prefix='df-wheel-blur-') as tmp:
  root=Path(tmp);source=root/'source.streamDeckProfile';archive=root/'export.streamDeckProfile';state=root/'state'
  bg=Image.new('RGB',(800,100));bg.putdata([(255,255,255) if (x//4)%2 else (0,0,0) for y in range(100) for x in range(800)])
  assets={}
  for name,im in [('background.png',bg),('black.png',Image.new('RGB',(72,72),'black')),('red.png',Image.new('RGB',(72,72),(220,30,60)))]:
   buf=io.BytesIO();im.save(buf,format='PNG');assets[name]=buf.getvalue()
  actions={}
  for i,count in enumerate(COUNTS):
   selected=1 if i==3 else 0
   actions[f'{i},0']={'UUID':WHEEL,'Settings':{'CurrentIdx':selected,'ExtTitles':False,'FutureWheel':73},'Actions':[{'UUID':'com.elgato.streamdeck.system.text','ActionID':f'child-{i}-{j}','Settings':{'pastedText':'never executed','isTypingMode':False},'States':[{'Title':'','ShowTitle':False,'Image':'red.png' if j==selected else 'black.png'}],'FutureChild':j} for j in range(count)]}
  with zipfile.ZipFile(source,'w',zipfile.ZIP_DEFLATED) as z:
   z.writestr('manifest.json',json.dumps({'Name':'Wheel blur','Device':{'Model':'20GBD9901'},'Controllers':[{'Type':'Encoder','Background':'background.png','Actions':actions}]}))
   for name,data in assets.items():z.writestr(name,data)
  host=Host(binary,[],state,out/'host.log').ready()
  try:
   host.post({'command':'import_profile','path':str(source)});frames,contrast=inspect(host.state()['slots'],out);report['side_background_contrast']=contrast
   report['ok']=all(c<30 for c in contrast.values());(out/'comparison.json').write_text(json.dumps(report,indent=2)+'\n')
   if a.baseline:return
   assert report['ok'],contrast
   for i,im in frames.items():
    assert im.getpixel((5,40))==bg.getpixel((i*200+5,40)),'Blur escaped side cards'
    center=120 if i==3 else 80 if i==1 else 100
    assert im.getpixel((center,40))==(220,30,60),'Selected card artwork blurred/changed'
  finally:host.stop()
  source.unlink()
  script=root/'native.js';script.write_text(NATIVE.replace('__EXPORT__',json.dumps(str(archive))));proof=root/'native.json';env=environment(root);env.update(DECKFORGE_WEBVIEW_TEST_SCRIPT=str(script),DECKFORGE_WEBVIEW_TEST_RESULT=str(proof),DECKFORGE_CAPTURE=str(out/'native.png'))
  with (out/'native.log').open('w') as log:
   process=subprocess.Popen([str(binary),'desktop','--simulate','--state',str(state),'--port','0'],env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
   try:
    code=process.wait(timeout=35);value=result(proof);assert code==0 and value,value
    restart,again=inspect(value['result'].pop('previews'),out);assert contrast==again
    assert all(frames[i].tobytes()==im.tobytes() for i,im in restart.items());report.update(value['result']);report['restart_pixels_identical']=True
   finally:cleanup(process)
  with zipfile.ZipFile(archive) as z:
   payloads=[z.read(n) for n in z.namelist()]
   assert all(data in payloads for data in assets.values()),'Source artwork changed'
   found=[]
   for name in z.namelist():
    if name.endswith('manifest.json'):
     for c in json.loads(z.read(name)).get('Controllers',[]):found.extend(v for v in c.get('Actions',{}).values() if v.get('UUID')==WHEEL)
   assert len(found)==4
   assert all(v['Settings']['FutureWheel']==73 and all(c['FutureChild']==j for j,c in enumerate(v['Actions'])) for v in found)
  report['source_artwork_and_settings_preserved']=True
 (out/'proof.json').write_text(json.dumps(report,indent=2)+'\n');print('PASS native wheel backdrop blur, foreground isolation, restart and original asset export')
if __name__=='__main__':main()
