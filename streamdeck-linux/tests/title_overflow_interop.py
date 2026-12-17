#!/usr/bin/env python3
"""Styled feedback title overflow through unchanged SDK and native WebKit. No USB."""
import argparse,hashlib,json,os,select,subprocess,sys,tempfile,uuid
from pathlib import Path
from PIL import ImageChops
from display_targets_interop import make_plugin,wait,rows,action,decode,DIAL
from sample_interop import COUNTER_LOCK_SHA256
from system_interop import Host
ROOT=Path(__file__).resolve().parents[1]
TITLE='ABCDEFGHIJKLMNOPQRSTUVWXYZ'
NATIVE=r'''
const b=window.deckforge,pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(fn,label)=>{for(let i=0;i<200;i++){const v=await fn();if(v)return v;await pause(40)}throw Error(label)};
const snap=()=>b.request('snapshot');
await until(async()=>{const s=await snap();if(!s.simulate)throw Error('Private simulation required');return s.plugins.some(p=>p.connected)},'SDK');
const modes=['clip','ellipsis','fade'],frames=[];
for(let index=0;index<3;index++){
 if(index)await b.request('command',{command:'assign',controller:'Encoder',index,uuid:__DIAL__});
 let slot=(await snap()).slots.find(s=>s.controller==='Encoder'&&s.index===index);
 await b.request('command',{command:'appearance',context:slot.context,expected_state:slot.state,title:__TITLE__,title_parameters:{fontFamily:'DejaVu Sans',fontSize:18,fontStyle:'Regular',fontUnderline:true,titleAlignment:'middle',titleColor:'#ffffff',showTitle:true}});
 await b.request('command',{command:'settings',context:slot.context,settings:{displayProbe:{nonce:'native-'+index+'-'+Date.now(),method:'setFeedback',value:{title:{value:'SDK text must not replace custom title','text-overflow':modes[index]}}}}});
 slot=await until(async()=>{const s=(await snap()).slots.find(s=>s.context===slot.context);return s.feedback.title?.['text-overflow']===modes[index]&&s},'feedback mode');
 await until(()=>{const img=document.querySelectorAll('.deck-dial > img')[index];return img?.complete&&img.src.endsWith(slot.preview)},'native rendered frame');frames.push(slot.preview);
}
if(new Set(frames).size!==3)throw Error('Native title overflow modes are identical');
return {native_webkit:true,distinct_modes:3,frames};
'''
def native(binary,root,out,state):
 script=root/'native.js';script.write_text(NATIVE.replace('__DIAL__',json.dumps(DIAL)).replace('__TITLE__',json.dumps(TITLE)));result=out/'native-result.json';result.unlink(missing_ok=True)
 env={**os.environ,'GDK_BACKEND':'x11','GSETTINGS_BACKEND':'memory','DECKFORGE_WEBVIEW_TEST_SCRIPT':str(script),'DECKFORGE_WEBVIEW_TEST_RESULT':str(result),'DECKFORGE_CAPTURE':str(out/'native.png')};env.pop('WAYLAND_DISPLAY',None)
 r,w=os.pipe()
 with (out/'xvfb.log').open('w') as log:
  display=subprocess.Popen([str(ROOT/'target/x11-layouts/tools/usr/bin/Xvfb'),'-displayfd',str(w),'-screen','0','1400x1000x24','-nolisten','tcp','-noreset'],pass_fds=(w,),stdout=log,stderr=log,env=env);os.close(w)
  try:
   assert select.select([r],[],[],8)[0];env['DISPLAY']=':'+os.read(r,100).decode().strip();os.close(r)
   with (out/'native.log').open('w') as log:run=subprocess.run([str(binary),'desktop','--simulate','--state',str(state),'--port','0'],env=env,stdout=log,stderr=log,timeout=35)
   assert run.returncode==0,(out/'native.log').read_text()[-2000:]
   proof=json.loads(result.read_text());assert proof['ok'],proof
   for mode,frame in zip(['clip','ellipsis','fade'],proof['result'].pop('frames')):decode(frame).save(out/('native-'+mode+'.png'))
   result.write_text(json.dumps(proof,indent=2)+'\n')
  finally:display.terminate();display.wait(timeout=5)
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,default=ROOT/'target/release/deckforge');p.add_argument('--output',type=Path,required=True);p.add_argument('--inside',action='store_true');a=p.parse_args();binary=a.binary.resolve(strict=True);out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
 if not a.inside:
  subprocess.run(['unshare','--user','--map-root-user','--net','--',sys.executable,str(Path(__file__).resolve()),'--inside','--binary',str(binary),'--output',str(out)],check=True);return
 subprocess.run(['ip','link','set','lo','up'],check=True);node=subprocess.check_output(['which','node'],text=True).strip()
 sample=ROOT.parent/'evidence/official-samples/counter';sdk=sample/'node_modules/@elgato/streamdeck'
 assert hashlib.sha256((sample/'package-lock.json').read_bytes()).hexdigest()==COUNTER_LOCK_SHA256
 tracked=['dist/plugin/actions/dial.js','dist/plugin/connection.js'];hashes={p:hashlib.sha256((sdk/p).read_bytes()).hexdigest() for p in tracked}
 with tempfile.TemporaryDirectory(prefix='df-title-overflow-') as tmp:
  root=Path(tmp)
  for key in ['HOME','XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_STATE_HOME','XDG_CACHE_HOME','XDG_RUNTIME_DIR']:
   folder=root/key;folder.mkdir(mode=0o700);os.environ[key]=str(folder)
  os.environ.update(DECKFORGE_NODE20=node,DBUS_SESSION_BUS_ADDRESS='unix:path='+str(root/'absent-bus'),NO_AT_BRIDGE='1');os.environ.pop('AT_SPI_BUS_ADDRESS',None)
  plugin,proof=make_plugin(root,sdk);manifest=json.loads((plugin/'manifest.json').read_text());dial=manifest['Actions'][1]
  dial['Encoder']['layout']='overflow.json';dial['States'][0].update(FontSize=18,FontFamily='DejaVu Sans',TitleAlignment='middle',FontUnderline=True)
  (plugin/'manifest.json').write_text(json.dumps(manifest));(plugin/'overflow.json').write_text(json.dumps({'id':'overflow','items':[{'key':'title','type':'text','rect':[10,5,80,45],'background':'#123456','color':'red','text-overflow':'clip'},{'key':'neighbor','type':'text','rect':[100,5,95,45],'value':'Neighbor','color':'green'}]}))
  state=root/'state';host=Host(binary,[plugin],state,out/'host.log').ready();checks=[]
  def call(mode,text=TITLE):
   slot=action(host,'Encoder');nonce=str(uuid.uuid4());settings={'displayProbe':{'nonce':nonce,'method':'setFeedback','value':{'title':{'value':text,'text-overflow':mode}}}}
   host.post({'command':'settings','context':slot['context'],'settings':settings});wait(host,proof,lambda:any(r.get('nonce')==nonce and r['kind']=='done' for r in rows(proof)),'SDK feedback barrier');return decode(action(host,'Encoder')['preview'])
  def modes(prefix):
   images={mode:call(mode) for mode in ['clip','ellipsis','fade']}
   assert len({im.tobytes() for im in images.values()})==3,'Styled overflow modes are identical'
   for mode,im in images.items():
    im.save(out/(prefix+'-'+mode+'.png'));assert ImageChops.difference(im.crop((100,0,200,100)),images['clip'].crop((100,0,200,100))).getbbox() is None
   return images
  try:
   wait(host,proof,lambda:host.state()['plugins'][0]['connected'],'SDK connected');host.post({'command':'assign','controller':'Encoder','index':0,'uuid':DIAL})
   modes('manifest');checks.append('manifest style plus SDK clip/ellipsis/fade')
   item=action(host,'Encoder');host.post({'command':'appearance','context':item['context'],'expected_state':item['state'],'title':TITLE,'title_parameters':{'fontFamily':'DejaVu Serif','fontSize':21,'fontStyle':'Bold Italic','fontUnderline':True,'titleAlignment':'middle','titleColor':'#ffffff','showTitle':True}})
   custom=modes('custom');checks.append('user family/size/style/underline/color and title priority')
   host.post({'command':'appearance','context':item['context'],'expected_state':item['state'],'title':'Hi'})
   short=[call(mode).tobytes() for mode in ['clip','ellipsis','fade']];assert len(set(short))==1;checks.append('fitting custom title unchanged by overflow mode')
   host.post({'command':'appearance','context':item['context'],'expected_state':item['state'],'title':TITLE});expected=call('ellipsis').tobytes()
  finally:host.stop()
  host=Host(binary,[],state,out/'restart.log').ready()
  try:
   wait(host,proof,lambda:host.state()['plugins'][0]['connected'],'SDK restart');assert call('ellipsis').tobytes()==expected;checks.append('font/title state and overflow rendering survive restart')
  finally:host.stop()
  native(binary,root,out,state);checks.append('native WebKit renders all three modes')
 assert all(hashlib.sha256((sdk/p).read_bytes()).hexdigest()==h for p,h in hashes.items())
 (out/'proof.json').write_text(json.dumps({'ok':True,'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'private_network_home_xdg_xvfb':True,'sdk':'2.0.4','sdk_sha256':hashes,'checks':checks},indent=2)+'\n');print('PASS '+ '; '.join(checks))
if __name__=='__main__':main()
