#!/usr/bin/env python3
"""Bounded feedback text through unchanged SDK2.0.4 and an isolated host."""
import argparse,base64,hashlib,json,os,subprocess,sys,tempfile,time,uuid
from pathlib import Path
from display_targets_interop import make_plugin,wait,rows,action,decode,DIAL
from sample_interop import COUNTER_LOCK_SHA256
from system_interop import Host
from native_action_wheel_interop import private_desktop
from native_editor_interop import environment,cleanup
ROOT=Path(__file__).resolve().parents[1]
NATIVE=r"""
const b=window.deckforge,pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(f,label)=>{for(let i=0;i<160;i++){const v=await f();if(v)return v;await pause(25)}throw Error(label)};
const snap=()=>b.request('snapshot'),dial=async()=>(await snap()).slots.find(s=>s.controller==='Encoder'&&s.index===0);
await until(async()=>{const s=await snap();if(!s.simulate)throw Error('Simulation required');return s.plugins.some(p=>p.connected)},'SDK registration');
const frames=[];
for(const mode of ['clip','ellipsis','fade']){
 const s=await dial();
 await b.request('command',{command:'settings',context:s.context,settings:{displayProbe:{nonce:mode+'-'+Date.now(),method:'setFeedback',value:{status:{value:'AVATAR '.repeat(120),'text-overflow':mode}}}}});
 const value=await until(async()=>{const s=await dial();return s.feedback.status['text-overflow']===mode&&s},'feedback mode');
 await until(()=>{const image=document.querySelector('.deck-dial > img');return image?.complete&&image.src.endsWith(value.preview)},'native rendered feedback');
 frames.push(value.preview);
}
if(new Set(frames).size!==3)throw Error('Overflow modes render identically');
for(const mode of ['clip','ellipsis','fade']){
 const pair=[];
 for(const text of ['Café Åse '.repeat(20),'Cafe\u0301 A\u030ase '.repeat(20)]){
  const s=await dial();
  await b.request('command',{command:'settings',context:s.context,settings:{displayProbe:{nonce:mode+'-'+Date.now(),method:'setFeedback',value:{status:{value:text,'text-overflow':mode}}}}});
  const value=await until(async()=>{const s=await dial();return s.feedback.status.value===text&&s.feedback.status['text-overflow']===mode&&s},'accented SDK feedback');
  await until(()=>{const img=document.querySelector('.deck-dial > img');return img?.complete&&img.src.endsWith(value.preview)},'native accented feedback');
  pair.push(value.preview);
 }
 if(pair[0]!==pair[1])throw Error('Equivalent accents differ in '+mode);
}
return {native_webkit:true,frames,distinct_overflow_modes:3,equivalent_unicode_pairs:3,usb_access:false};
"""
def native(binary,root,out):
 script=root/'native.js';script.write_text(NATIVE);proof=out/'native-result.json'
 with private_desktop(ROOT,out):
  env=environment(root);env.update(DECKFORGE_WEBVIEW_TEST_SCRIPT=str(script),DECKFORGE_WEBVIEW_TEST_RESULT=str(proof),DECKFORGE_CAPTURE=str(out/'native.png'))
  with (out/'native.log').open('w') as log:
   process=subprocess.Popen([str(binary),'desktop','--simulate','--state',str(root/'state'),'--port','0'],env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
   try:
    code=process.wait(timeout=35);value=json.loads(proof.read_text());assert code==0 and value['ok'],value
    for mode,frame in zip(['clip','ellipsis','fade'],value['result'].pop('frames')):
     image=decode(frame);assert image.getpixel((150,50))==(64,128,32);image.save(out/(mode+'.png'))
    proof.write_text(json.dumps(value,indent=2)+'\n')
   finally:cleanup(process)

def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,default=ROOT/'target/release/deckforge');p.add_argument('--output',type=Path,required=True);p.add_argument('--inside',action='store_true');p.add_argument('--native',action='store_true');a=p.parse_args();binary=a.binary.resolve(strict=True);out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
 if not a.inside:
  subprocess.run(['unshare','--user','--map-root-user','--net','--',sys.executable,str(Path(__file__).resolve()),'--inside','--binary',str(binary),'--output',str(out)]+(['--native'] if a.native else []),check=True);return
 subprocess.run(['ip','link','set','lo','up'],check=True);node=subprocess.check_output(['which','node'],text=True).strip()
 sample=ROOT.parent/'evidence/official-samples/counter';sdk=sample/'node_modules/@elgato/streamdeck';assert hashlib.sha256((sample/'package-lock.json').read_bytes()).hexdigest()==COUNTER_LOCK_SHA256
 with tempfile.TemporaryDirectory(prefix='df-layout-text-') as tmp:
  root=Path(tmp)
  for key in ['HOME','XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_STATE_HOME','XDG_CACHE_HOME','XDG_RUNTIME_DIR']:
   folder=root/key;folder.mkdir(mode=0o700);os.environ[key]=str(folder)
  os.environ.update(DECKFORGE_NODE20=node,DBUS_SESSION_BUS_ADDRESS='unix:path='+str(root/'absent-bus'),NO_AT_BRIDGE='1');os.environ.pop('AT_SPI_BUS_ADDRESS',None)
  plugin,proof=make_plugin(root,sdk);manifest=json.loads((plugin/'manifest.json').read_text());manifest['Actions'][1]['Encoder']['layout']='text.json';(plugin/'manifest.json').write_text(json.dumps(manifest))
  (plugin/'text.json').write_text(json.dumps({'id':'text','items':[{'key':'status','type':'text','rect':[0,0,100,100],'font':{'size':16},'alignment':'left','background':'#102030'},{'key':'neighbor','type':'pixmap','rect':[110,0,90,100],'background':'#408020'}]}))
  tracked=['dist/plugin/actions/dial.js','dist/plugin/connection.js'];hashes={name:hashlib.sha256((sdk/name).read_bytes()).hexdigest() for name in tracked}
  host=Host(binary,[plugin],root/'state',out/'host.log').ready();timings=[]
  try:
   wait(host,proof,lambda:host.state()['plugins'][0]['connected'],'SDK registration');host.post({'command':'assign','controller':'Encoder','index':0,'uuid':DIAL});context=action(host,'Encoder')['context']
   for count in [1,16]:
    nonce=str(uuid.uuid4());text=('A'*4096+'\n')*count;start=time.monotonic();host.post({'command':'settings','context':context,'settings':{'displayProbe':{'nonce':nonce,'method':'setFeedback','value':{'status':{'value':text,'text-overflow':'ellipsis'}}}}})
    wait(host,proof,lambda:any(r.get('nonce')==nonce and r['kind']=='done' for r in rows(proof)),'long feedback completion');elapsed=time.monotonic()-start
    image=decode(action(host,'Encoder')['preview']);assert image.getpixel((150,50))==(64,128,32);image.save(out/f'lines-{count}.png');timings.append({'lines':count,'characters':len(text),'elapsed_seconds':round(elapsed,4)})
   report={'ok':True,'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'timings':timings,'sdk':'2.0.4','sdk_sha256':hashes,'neighbor_preserved':True,'private_home_network':True,'usb_access':False};(out/'timing.json').write_text(json.dumps(report,indent=2)+'\n')
  finally:host.stop()
  if a.native:native(binary,root,out);report['native_webkit']=True
  assert all(hashlib.sha256((sdk/name).read_bytes()).hexdigest()==digest for name,digest in hashes.items())
  (out/'proof.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report))
if __name__=='__main__':main()
