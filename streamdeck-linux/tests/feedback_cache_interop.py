#!/usr/bin/env python3
"""Feedback pixmap cache through unchanged SDK, isolated state and native WebKit."""
import argparse,hashlib,json,os,subprocess,sys,tempfile,uuid
from pathlib import Path
from PIL import Image
from display_targets_interop import make_plugin,wait,rows,action,decode,DIAL
from sample_interop import COUNTER_LOCK_SHA256
from system_interop import Host
from native_action_wheel_interop import private_desktop
from native_editor_interop import environment,cleanup
ROOT=Path(__file__).resolve().parents[1]
NATIVE=r'''
const b=window.deckforge,pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(f,label)=>{for(let i=0;i<160;i++){const v=await f();if(v)return v;await pause(30)}throw Error(label)};
await until(async()=>{const s=await b.request('snapshot');if(!s.simulate)throw Error('Simulation required');return s.plugins.some(p=>p.connected)},'plugin registration');
const slot=await until(async()=>{const s=await b.request('snapshot');return s.slots.find(s=>s.controller==='Encoder'&&s.index===0)},'dial');
const image=await until(()=>{const i=document.querySelector('.deck-dial > img');return i?.complete&&i.src.endsWith(slot.preview)&&i},'native feedback');
const c=document.createElement('canvas');c.width=200;c.height=100;const x=c.getContext('2d');x.drawImage(image,0,0);
const pixel=[...x.getImageData(10,50,1,1).data].slice(0,3);if(pixel.join(',')!=='20,40,220')throw Error('Feedback update lost on restart');
return {native_webkit:true,restarted_feedback_pixel:pixel,usb_access:false};
'''
def native(binary,root,out):
 script=root/'native.js';script.write_text(NATIVE);proof=out/'native-result.json'
 with private_desktop(ROOT,out):
  env=environment(root);env.update(DECKFORGE_WEBVIEW_TEST_SCRIPT=str(script),DECKFORGE_WEBVIEW_TEST_RESULT=str(proof),DECKFORGE_CAPTURE=str(out/'native.png'))
  with (out/'native.log').open('w') as log:
   process=subprocess.Popen([str(binary),'desktop','--simulate','--state',str(root/'state'),'--port','0'],env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
   try:
    code=process.wait(timeout=35);value=json.loads(proof.read_text());assert code==0 and value['ok'],value
   finally:cleanup(process)
def rss(host):
 return int(next(line.split()[1] for line in Path(f'/proc/{host.process.pid}/status').read_text().splitlines() if line.startswith('VmRSS:')))
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,default=ROOT/'target/release/deckforge');p.add_argument('--output',type=Path,required=True);p.add_argument('--native',action='store_true');p.add_argument('--inside',action='store_true');a=p.parse_args();binary=a.binary.resolve(strict=True);out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
 if not a.inside:
  subprocess.run(['unshare','--user','--map-root-user','--net','--',sys.executable,str(Path(__file__).resolve()),'--inside','--binary',str(binary),'--output',str(out)]+(['--native'] if a.native else []),check=True);return
 subprocess.run(['ip','link','set','lo','up'],check=True);node=subprocess.check_output(['which','node'],text=True).strip()
 sample=ROOT.parent/'evidence/official-samples/counter';sdk=sample/'node_modules/@elgato/streamdeck';assert hashlib.sha256((sample/'package-lock.json').read_bytes()).hexdigest()==COUNTER_LOCK_SHA256
 with tempfile.TemporaryDirectory(prefix='df-feedback-cache-') as tmp:
  root=Path(tmp)
  for key in ['HOME','XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_STATE_HOME','XDG_CACHE_HOME','XDG_RUNTIME_DIR']:
   folder=root/key;folder.mkdir(mode=0o700);os.environ[key]=str(folder)
  os.environ.update(DECKFORGE_NODE20=node,DBUS_SESSION_BUS_ADDRESS='unix:path='+str(root/'absent-bus'),NO_AT_BRIDGE='1');os.environ.pop('AT_SPI_BUS_ADDRESS',None)
  plugin,proof=make_plugin(root,sdk);manifest=json.loads((plugin/'manifest.json').read_text());manifest['Actions'][1]['Encoder']['layout']='images.json';(plugin/'manifest.json').write_text(json.dumps(manifest))
  source=plugin/'large.png';gradient=Image.linear_gradient('L').resize((1024,1024));Image.merge('RGBA',(gradient.transpose(Image.Transpose.ROTATE_90),gradient,Image.new('L',(1024,1024),170),gradient)).save(source);original=source.read_bytes()
  (plugin/'images.json').write_text(json.dumps({'id':'images','items':[{'key':f'image-{i}','type':'pixmap','rect':[i*20,0,20,100],'value':'large.png'} for i in range(6)]}))
  tracked=['dist/plugin/actions/dial.js','dist/plugin/connection.js'];hashes={name:hashlib.sha256((sdk/name).read_bytes()).hexdigest() for name in tracked}
  host=Host(binary,[plugin],root/'state',out/'host.log').ready()
  try:
   wait(host,proof,lambda:host.state()['plugins'][0]['connected'],'registration');before=rss(host)
   host.post({'command':'assign','controller':'Encoder','index':0,'uuid':DIAL});s=action(host,'Encoder');image=decode(s['preview']);image.save(out/'initial.png');loaded=rss(host)
   digest=hashlib.sha256(image.tobytes()).hexdigest();nonce=str(uuid.uuid4());host.post({'command':'settings','context':s['context'],'settings':{'displayProbe':{'nonce':nonce,'method':'setFeedback','value':{'image-0':'blue.svg'}}}})
   wait(host,proof,lambda:any(r.get('nonce')==nonce and r['kind']=='done' for r in rows(proof)),'SDK image update');updated=decode(action(host,'Encoder')['preview']);assert updated.getpixel((10,50))==(20,40,220)
   assert image.crop((20,0,200,100)).tobytes()==updated.crop((20,0,200,100)).tobytes(),'Sibling item changed';updated.save(out/'updated.png');assert source.read_bytes()==original
   report={'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'sdk':'2.0.4','sdk_sha256':hashes,'initial_pixels_sha256':digest,'rss_kib_before':before,'rss_kib_loaded':loaded,'rss_kib_increase':loaded-before,'source_unchanged':True,'sibling_pixels_unchanged':True,'private_home_network':True,'usb_access':False}
  finally:host.stop()
  if a.native:native(binary,root,out);report['native_webkit']=True
  assert all(hashlib.sha256((sdk/name).read_bytes()).hexdigest()==digest for name,digest in hashes.items())
  report['ok']=True;(out/'proof.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report))
if __name__=='__main__':main()
