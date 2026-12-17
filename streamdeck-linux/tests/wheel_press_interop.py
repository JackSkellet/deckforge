#!/usr/bin/env python3
"""Observe Action Wheel touch frames and unchanged Counter input in private state."""
import argparse,base64,hashlib,io,json,os,shutil,subprocess,sys,tempfile,time
from pathlib import Path
from PIL import Image
from system_interop import Host
from sample_interop import COUNTER,COUNTER_LOCK_SHA256
WHEEL='com.elgato.streamdeck.keys.stack'
ROOT=Path(__file__).resolve().parents[1]
def width(value):
 image=Image.open(io.BytesIO(base64.b64decode(value))).convert('RGB')
 pixels=[x for x in range(image.width) if (lambda c:c[0]>150 and c[1]<100 and c[2]<130)(image.getpixel((x,42)))]
 return max(pixels)-min(pixels)+1 if pixels else 0

def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,default=ROOT/'target/release/deckforge');p.add_argument('--output',type=Path,required=True);p.add_argument('--inside',action='store_true');a=p.parse_args();binary=a.binary.resolve(strict=True);out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
 if not a.inside:
  subprocess.run(['unshare','--user','--map-root-user','--net','--',sys.executable,str(Path(__file__).resolve()),'--inside','--binary',str(binary),'--output',str(out)],check=True);return
 subprocess.run(['ip','link','set','lo','up'],check=True);node=shutil.which('node')
 sample=ROOT.parent/'evidence/official-samples/counter';assert hashlib.sha256((sample/'package-lock.json').read_bytes()).hexdigest()==COUNTER_LOCK_SHA256
 plugin=sample/'com.elgato.counter.sdPlugin'
 with tempfile.TemporaryDirectory(prefix='df-wheel-press-') as tmp:
  root=Path(tmp)
  for key in ['HOME','XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_STATE_HOME','XDG_CACHE_HOME','XDG_RUNTIME_DIR']:
   folder=root/key;folder.mkdir(mode=0o700);os.environ[key]=str(folder)
  os.environ.update(DECKFORGE_NODE20=node,DBUS_SESSION_BUS_ADDRESS='unix:path='+str(root/'absent-bus'),NO_AT_BRIDGE='1');os.environ.pop('AT_SPI_BUS_ADDRESS',None)
  art=root/'red.png';Image.new('RGB',(72,72),(220,30,60)).save(art)
  host=Host(binary,[plugin],root/'state',out/'host.log').ready()
  def wheel():return next(s for s in host.state()['slots'] if s['uuid']==WHEEL)
  try:
   host.wait(lambda s:s['plugins'][0]['connected'],'Counter registration');host.post({'command':'assign','controller':'Encoder','index':0,'uuid':WHEEL})
   host.post({'command':'wheel_save','context':wheel()['context'],'raw':{'Settings':{'CurrentIdx':0,'ExtTitles':False},'Actions':[{'UUID':COUNTER,'ActionID':'press-counter','Settings':{'count':0,'incrementBy':1},'States':[{}]}]}})
   host.wait(lambda s:next(x for x in s['slots'] if x['uuid']==WHEEL)['multi_children'][0][0]['title']=='0','Counter title')
   child=wheel()['multi_children'][0][0];host.post({'command':'appearance','context':child['context'],'expected_state':child['state'],'image_path':str(art),'title_parameters':{'showTitle':False}})
   resting=width(wheel()['preview']);start=time.monotonic();host.post({'command':'input','event':'touchTap','index':0,'x':100,'y':35,'hold':False})
   frames=[]
   while time.monotonic()-start<.35:
    frames.append([round((time.monotonic()-start)*1000,1),width(wheel()['preview'])]);time.sleep(.008)
   count=wheel()['multi_children'][0][0]['settings']['count'];settled=width(wheel()['preview'])
   report={'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'counter_sha256':hashlib.sha256((plugin/'bin/plugin.js').read_bytes()).hexdigest(),'private_home_network':True,'usb_access':False,'resting_width':resting,'frames':frames,'settled_width':settled,'counter_count':count}
   report['ok']=len({w for _,w in frames})>=3 and settled==resting and count==1
   (out/'proof.json').write_text(json.dumps(report,indent=2)+'\n')
   assert count==1,'Touch produced duplicate/missing Counter activation'
   assert settled==resting,'Press did not settle'
   assert len({w for _,w in frames})>=3,('Touch did not produce intermediate scale frames',frames)
  finally:host.stop()
 print('PASS real wheel press frames and one unchanged Counter activation')
if __name__=='__main__':main()
