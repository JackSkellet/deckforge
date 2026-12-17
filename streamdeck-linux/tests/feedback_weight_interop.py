#!/usr/bin/env python3
"""SDK layout font weights, user-title priority, native frames and restart."""
import argparse,base64,hashlib,json,subprocess,sys,tempfile,time,uuid,zipfile
from pathlib import Path
from display_targets_interop import make_plugin,wait,rows,action,decode,DIAL
from sample_interop import COUNTER_LOCK_SHA256
from system_interop import Host
from native_action_wheel_interop import private_desktop
from native_editor_interop import environment,cleanup,result
ROOT=Path(__file__).resolve().parents[1]
NATIVE=r'''
const b=window.deckforge,snap=()=>b.request('snapshot'),pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(f,label)=>{for(let i=0;i<160;i++){const v=await f();if(v)return v;await pause(35)}throw Error(label)};
await until(async()=>{const s=await snap();if(!s.simulate)throw Error('Simulation required');return s.plugins.some(p=>p.connected)},'SDK registration');
const dial=async()=>(await snap()).slots.find(s=>s.controller==='Encoder'&&s.index===0),frames=[];
const restored=await dial();if(restored.appearance.title_parameters.fontFamily!=='DejaVu Serif'||restored.settings.keep!==73)throw Error('Saved title/settings lost');
for(const weight of [200,400,700]){
 const s=await dial();await b.request('command',{command:'settings',context:s.context,settings:{keep:73,displayProbe:{nonce:'weight-'+weight+'-'+Date.now(),method:'setFeedback',value:{status:{value:'Aa Bb',font:{weight}},title:{font:{weight}}}}}});
 const updated=await until(async()=>{const s=await dial();return s.feedback.status.font.weight===weight&&s},'weight update');
 await until(()=>{const i=document.querySelector('.deck-dial > img');return i?.complete&&i.src.endsWith(updated.preview)},'native weighted frame');
 frames.push({weight,preview:updated.preview});
}
if(new Set(frames.map(f=>f.preview)).size!==3)throw Error('Native weight frames are identical');
await b.request('command',{command:'export_profile',path:__EXPORT__});
return {native_webkit:true,restart_preserved:true,frames,usb_access:false};
'''
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,default=ROOT/'target/release/deckforge');p.add_argument('--output',type=Path,required=True);p.add_argument('--inside',action='store_true');p.add_argument('--baseline',action='store_true');a=p.parse_args();binary=a.binary.resolve(strict=True);out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
 if not a.inside:
  subprocess.run(['unshare','--user','--map-root-user','--net','--',sys.executable,str(Path(__file__).resolve()),'--inside','--binary',str(binary),'--output',str(out)]+(['--baseline'] if a.baseline else []),check=True);return
 sample=ROOT.parent/'evidence/official-samples/counter';sdk=sample/'node_modules/@elgato/streamdeck';assert hashlib.sha256((sample/'package-lock.json').read_bytes()).hexdigest()==COUNTER_LOCK_SHA256
 report={'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'sdk':'2.0.4','weights':[],'private_home_network_desktop':True,'usb_access':False}
 with private_desktop(ROOT,out),tempfile.TemporaryDirectory(prefix='df-weight-') as tmp:
  root=Path(tmp);plugin,proof=make_plugin(root,sdk);manifest=json.loads((plugin/'manifest.json').read_text());manifest['Actions'][1]['Encoder']['layout']='weights.json';(plugin/'manifest.json').write_text(json.dumps(manifest))
  (plugin/'weights.json').write_text(json.dumps({'id':'weights','items':[{'key':'title','type':'text','rect':[0,0,200,26],'value':'Plugin title','font':{'size':12}}, {'key':'status','type':'text','rect':[0,30,150,70],'value':'Aa Bb','font':{'size':30,'weight':400}}, {'key':'neighbor','type':'pixmap','rect':[160,30,40,70],'background':'red'}]}))
  tracked=['dist/plugin/actions/dial.js','dist/plugin/connection.js'];hashes={p:hashlib.sha256((sdk/p).read_bytes()).hexdigest() for p in tracked};report['sdk_sha256']=hashes
  host=Host(binary,[plugin],root/'state',out/'host.log').ready();frames={}
  try:
   wait(host,proof,lambda:host.state()['plugins'][0]['connected'],'SDK ready');host.post({'command':'assign','controller':'Encoder','index':0,'uuid':DIAL});s=action(host,'Encoder');context=s['context']
   host.post({'command':'appearance','context':context,'expected_state':0,'title':'Fixed title','title_parameters':{'fontFamily':'DejaVu Serif','fontSize':13,'fontStyle':'Italic','titleAlignment':'middle','titleColor':'#ffff00'}})
   for weight in [100,200,300,400,450,500,600,700,800,900,1000]:
    nonce=str(uuid.uuid4());start=time.monotonic();host.post({'command':'settings','context':context,'settings':{'keep':73,'displayProbe':{'nonce':nonce,'method':'setFeedback','value':{'status':{'font':{'weight':weight}},'title':{'font':{'weight':weight}}}}}})
    wait(host,proof,lambda:any(r.get('nonce')==nonce and r['kind']=='done' for r in rows(proof)),'SDK weight barrier');im=decode(action(host,'Encoder')['preview']);frames[weight]=im;im.save(out/f'weight-{weight}.png');report['weights'].append({'weight':weight,'pixels_sha256':hashlib.sha256(im.tobytes()).hexdigest(),'elapsed_seconds':round(time.monotonic()-start,4)})
   ink=lambda im:sum(p[0] for p in im.crop((0,30,150,100)).get_flattened_data())
   report['ink_200_400_700']=[ink(frames[w]) for w in [200,400,700]];report['ok']=report['ink_200_400_700'][0]<report['ink_200_400_700'][1]<report['ink_200_400_700'][2]
   (out/'comparison.json').write_text(json.dumps(report,indent=2)+'\n')
   if a.baseline:return
   assert report['ok'],report['ink_200_400_700']
   title=frames[200].crop((0,0,200,30)).tobytes()
   assert all(im.crop((0,0,200,30)).tobytes()==title and im.getpixel((180,60))==(255,0,0) for im in frames.values())
  finally:host.stop()
  archive=root/'export.streamDeckProfile';script=root/'native.js';native=root/'native.json';script.write_text(NATIVE.replace('__EXPORT__',json.dumps(str(archive))));env=environment(root);env.update(DECKFORGE_WEBVIEW_TEST_SCRIPT=str(script),DECKFORGE_WEBVIEW_TEST_RESULT=str(native),DECKFORGE_CAPTURE=str(out/'native.png'))
  with (out/'native.log').open('w') as log:
   process=subprocess.Popen([str(binary),'desktop','--simulate','--state',str(root/'state'),'--port','0'],env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
   try:
    code=process.wait(timeout=35);value=result(native);assert code==0 and value,value
    for frame in value['result'].pop('frames'):
     im=decode(frame['preview']);assert im.tobytes()==frames[frame['weight']].tobytes();im.save(out/f"native-{frame['weight']}.png")
    report.update(value['result'])
   finally:cleanup(process)
  with zipfile.ZipFile(archive) as z:
   found=[]
   for name in z.namelist():
    if name.endswith('manifest.json'):
     for ctrl in json.loads(z.read(name)).get('Controllers',[]):found.extend(a for a in ctrl.get('Actions',{}).values() if a.get('UUID')==DIAL)
   assert len(found)==1 and found[0]['States'][0]['FontFamily']=='DejaVu Serif' and found[0]['States'][0]['FontSize']==13 and found[0]['Settings']['keep']==73
  assert all(hashlib.sha256((sdk/p).read_bytes()).hexdigest()==h for p,h in hashes.items());report.update(user_title_and_neighbors_unchanged=True,export_preserves_saved_style=True)
 (out/'proof.json').write_text(json.dumps(report,indent=2)+'\n');print('PASS SDK font weights, native redraws, title override, restart and export')
if __name__=='__main__':main()
