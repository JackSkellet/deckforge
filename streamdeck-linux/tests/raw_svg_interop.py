#!/usr/bin/env python3
"""Raw SVG through unchanged SDK2.0.4, private state/network, no USB."""
import argparse,hashlib,json,os,select,subprocess,sys,tempfile,uuid
from pathlib import Path
from display_targets_interop import make_plugin,wait,rows,action,decode,KEY,DIAL
from sample_interop import COUNTER_LOCK_SHA256
from system_interop import Host
ROOT=Path(__file__).resolve().parents[1]
def svg(color):return '<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120"><rect width="120" height="120" fill="'+color+'"/></svg>'
NATIVE = r'''const b=window.deckforge,pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(fn,label)=>{for(let i=0;i<200;i++){const v=await fn();if(v)return v;await pause(40)}throw Error(label)};
const snapshot=()=>b.request('snapshot');
await until(async()=>{const s=await snapshot();if(!s.simulate)throw Error('Simulation required');return s.plugins.some(p=>p.connected)},'SDK registration');
const svg=color=>'<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120"><rect width="120" height="120" fill="'+color+'"/></svg>';
const send=async(controller,method,value)=>{const s=(await snapshot()).slots.find(s=>s.controller===controller&&s.index===0);await b.request('command',{command:'settings',context:s.context,settings:{...s.settings,displayProbe:{nonce:String(Date.now())+'-'+Math.random(),method,value}}});};
await send('Keypad','setImage',svg('rgb(30,210,130)'));
await send('Encoder','setFeedback',{art:{value:svg('rgb(180,30,210)')}});
const pixel=selector=>{const image=document.querySelector(selector);if(!image?.complete||!image.naturalWidth)return '';const c=document.createElement('canvas');c.width=image.naturalWidth;c.height=image.naturalHeight;const x=c.getContext('2d');x.drawImage(image,0,0);return [...x.getImageData(2,2,1,1).data].slice(0,3).join(',')};
await until(()=>pixel('.deck-key > img')==='30,210,130','native key SVG pixels');
await until(()=>pixel('.deck-dial > img')==='180,30,210','native feedback SVG pixels');
return {key:pixel('.deck-key > img'),dial:pixel('.deck-dial > img'),native_webkit:true};'''
def native(binary,root,out,state):
 script=root/'native.js';script.write_text(NATIVE);result=out/'native-result.json';result.unlink(missing_ok=True)
 env={**os.environ,'GDK_BACKEND':'x11','GSETTINGS_BACKEND':'memory','DECKFORGE_WEBVIEW_TEST_SCRIPT':str(script),'DECKFORGE_WEBVIEW_TEST_RESULT':str(result),'DECKFORGE_CAPTURE':str(out/'native.png')};env.pop('WAYLAND_DISPLAY',None)
 r,w=os.pipe()
 with (out/'xvfb.log').open('w') as log:
  display=subprocess.Popen([str(ROOT/'target/x11-layouts/tools/usr/bin/Xvfb'),'-displayfd',str(w),'-screen','0','1400x1000x24','-nolisten','tcp','-noreset'],pass_fds=(w,),stdout=log,stderr=log,env=env);os.close(w)
  try:
   assert select.select([r],[],[],8)[0];env['DISPLAY']=':'+os.read(r,100).decode().strip();os.close(r)
   with (out/'native.log').open('w') as log:run=subprocess.run([str(binary),'desktop','--simulate','--state',str(state),'--port','0'],env=env,stdout=log,stderr=log,timeout=35)
   assert run.returncode==0,(out/'native.log').read_text()[-2000:]
   proof=json.loads(result.read_text());assert proof['ok'],proof
  finally:display.terminate();display.wait(timeout=5)

def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,default=ROOT/'target/release/deckforge');p.add_argument('--output',type=Path,required=True);p.add_argument('--inside',action='store_true');a=p.parse_args();binary=a.binary.resolve(strict=True);out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
 if not a.inside:
  subprocess.run(['unshare','--user','--map-root-user','--net','--',sys.executable,str(Path(__file__).resolve()),'--inside','--binary',str(binary),'--output',str(out)],check=True);return
 subprocess.run(['ip','link','set','lo','up'],check=True)
 sample=ROOT.parent/'evidence/official-samples/counter';sdk=sample/'node_modules/@elgato/streamdeck'
 assert hashlib.sha256((sample/'package-lock.json').read_bytes()).hexdigest()==COUNTER_LOCK_SHA256
 tracked=['dist/plugin/actions/key.js','dist/plugin/actions/dial.js','dist/plugin/connection.js'];hashes={f:hashlib.sha256((sdk/f).read_bytes()).hexdigest() for f in tracked}
 node=subprocess.check_output(['which','node'],text=True).strip()
 with tempfile.TemporaryDirectory(prefix='df-raw-svg-') as tmp:
  root=Path(tmp)
  for k in ['HOME','XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_STATE_HOME','XDG_CACHE_HOME','XDG_RUNTIME_DIR']:
   d=root/k;d.mkdir(mode=0o700);os.environ[k]=str(d)
  os.environ.update(DBUS_SESSION_BUS_ADDRESS='unix:path='+str(root/'absent-bus'),NO_AT_BRIDGE='1',DECKFORGE_NODE20=node)
  os.environ.pop('AT_SPI_BUS_ADDRESS',None)
  plugin,proof=make_plugin(root,sdk)
  manifest=json.loads((plugin/'manifest.json').read_text());manifest['Actions'][1]['Encoder']['layout']='raw.json';(plugin/'manifest.json').write_text(json.dumps(manifest))
  (plugin/'raw.json').write_text(json.dumps({'id':'raw','items':[{'key':'art','type':'pixmap','rect':[0,0,200,100],'value':svg('rgb(20,80,140)')}]}))
  state=root/'state';host=Host(binary,[plugin],state,out/'host.log').ready();checks=[]
  def call(method,value,controller='Keypad',**options):
   item=action(host,controller);nonce=str(uuid.uuid4());settings=dict(item['settings'],displayProbe={'nonce':nonce,'method':method,'value':value,'options':options})
   host.post({'command':'settings','context':item['context'],'settings':settings})
   wait(host,proof,lambda:any(r.get('nonce')==nonce and r['kind']=='done' for r in rows(proof)),'SDK roundtrip')
  def pixel(value,color,point=(0,0)):
   actual=decode(value).getpixel(point);assert actual==color,(actual,color)
  try:
   wait(host,proof,lambda:host.state()['plugins'][0]['connected'],'SDK connected')
   host.post({'command':'assign','controller':'Keypad','index':0,'uuid':KEY})
   call('setImage',svg('rgb(90,170,30)'))
   pixel(action(host)['preview'],(90,170,30));checks.append('SDK key raw SVG')
   host.post({'command':'assign','controller':'Encoder','index':0,'uuid':DIAL})
   pixel(action(host,'Encoder')['preview'],(20,80,140),(100,50));checks.append('layout default raw SVG')
   call('setImage','\ufeff \n<?xml version="1.0"?>\n'+svg('rgb(160,40,100)'),'Encoder')
   pixel(action(host,'Encoder')['software_icon'],(160,40,100),(30,30));checks.append('SDK dial XML/BOM SVG')
   for value in [svg('rgb(10,110,230)'),{'value':'<!--'+('comment '*100)+'-->'+svg('rgb(10,110,230)')}]:
    call('setFeedback',{'art':value},'Encoder');pixel(action(host,'Encoder')['preview'],(10,110,230),(100,50))
   checks.append('SDK feedback scalar/object SVG with long XML comment')
   prior=action(host)['preview'];call('setImage','<svg>bad xml');assert action(host)['preview']==prior;checks.append('invalid SVG preserves prior key image')
   call('setImage','blue.svg',target=2);pixel(action(host)['preview'],(20,40,220));checks.append('file path remains supported')
   call('setImage',svg('rgb(90,170,30)'),target=2);pixel(action(host)['preview'],(90,170,30))
   call('setFeedback',{'art':'<svg>bad xml'},'Encoder');pixel(action(host,'Encoder')['preview'],(0,0,0),(100,50))
   logs=host.state()['logs'];assert any('inline SVG' in l for l in logs);assert not any('<svg>bad xml' in l for l in logs)
   checks.append('invalid feedback stays blank with bounded diagnostic')
  finally:host.stop()
  host=Host(binary,[],state,out/'restart.log').ready()
  try:
   pixel(action(host)['preview'],(90,170,30));pixel(action(host,'Encoder')['software_icon'],(160,40,100),(30,30));checks.append('SDK key and dial pixels survive restart')
  finally:host.stop()
  native(binary,root,out,state);checks.append('native WebKit key and dial SVG pixels')
 assert all(hashlib.sha256((sdk/f).read_bytes()).hexdigest()==h for f,h in hashes.items())
 (out/'proof.json').write_text(json.dumps({'ok':True,'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'sdk':'2.0.4','sdk_sha256':hashes,'private_network_and_state':True,'checks':checks},indent=2)+'\n');print('PASS '+ '; '.join(checks))
if __name__=='__main__':main()
