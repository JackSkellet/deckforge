#!/usr/bin/env python3
"""Animated key artwork and Deckforge's SDK animation extension, using unchanged SDK calls. No USB."""
import argparse,base64,hashlib,json,tempfile,time,uuid,zipfile
from pathlib import Path
from PIL import Image
from display_targets_interop import make_plugin,wait,rows,action,decode,KEY,DIAL
from sample_interop import require,COUNTER_LOCK_SHA256
from system_interop import Host

RED=(255,0,0);BLUE=(0,0,255);GREEN=(0,255,0)
def animation(path,loop=0):
 a=Image.new('RGB',(32,32),RED);b=Image.new('RGB',(32,32),BLUE)
 a.save(path,format="PNG" if path.suffix==".apng" else None,save_all=True,append_images=[b],duration=[80,120],loop=loop,lossless=True)
def colors(host,seconds=.65,controller="Keypad",tolerance=0):
 found=set();end=time.monotonic()+seconds
 while time.monotonic()<end:
  pixel=decode(action(host,controller)['software_icon' if controller=='Encoder' else 'preview']).getpixel((0,0))
  # image-webp alpha composition can differ from libwebp by one channel level.
  pixel=next((c for c in [RED,BLUE,GREEN] if max(abs(a-b) for a,b in zip(pixel,c))<=tolerance),pixel)
  found.add(pixel);time.sleep(.025)
 return found

def main():
 project=Path(__file__).resolve().parents[1];ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--binary',type=Path,default=project/'target/release/deckforge');ap.add_argument('--report',type=Path,required=True);ap.add_argument('--format',choices=['gif','webp','png','apng'],default='gif');args=ap.parse_args();binary=args.binary.resolve(strict=True)
 sample=project.parent/'evidence/official-samples/counter';require(hashlib.sha256((sample/'package-lock.json').read_bytes()).hexdigest()==COUNTER_LOCK_SHA256,'SDK fixture changed')
 sdk=sample/'node_modules/@elgato/streamdeck';tracked=['dist/plugin/actions/key.js','dist/plugin/connection.js'];hashes={n:hashlib.sha256((sdk/n).read_bytes()).hexdigest() for n in tracked}
 report={'format':args.format,'pixel_tolerance':1 if args.format=='webp' else 0,'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'sdk_version':json.loads((sdk/'package.json').read_text())['version'],'usb_access':False,'checks':[]}
 with tempfile.TemporaryDirectory(prefix='deckforge-key-animation-') as temporary:
  root=Path(temporary);plugin,proof=make_plugin(root,sdk);animated=plugin/('motion.'+args.format);animation(animated);original=animated.read_bytes();Image.new('RGB',(32,32),GREEN).save(plugin/'green.png')
  state=root/'state';host=Host(binary,[plugin],state,root/'host.log').ready()
  def observe(controller='Keypad'):return colors(host,controller=controller,tolerance=1 if args.format=='webp' else 0)
  def call(method,value,controller="Keypad",**options):
   item=action(host,controller);nonce=str(uuid.uuid4());host.post({'command':'settings','context':item['context'],'settings':dict(item['settings'],displayProbe={'nonce':nonce,'method':method,'value':value,'options':options})})
   wait(host,proof,lambda:any(r.get('nonce')==nonce and r['kind']=='done' for r in rows(proof)),'SDK image call')
  try:
   wait(host,proof,lambda:host.state()['plugins'][0]['connected'],'SDK registration');host.post({'command':'assign','controller':'Keypad','index':0,'uuid':KEY})
   call('setImage',animated.name,state=0);observed=observe();require(observed=={RED,BLUE},'SDK file did not animate: '+repr(observed)+'\n'+host.log.read_text()[-2500:])
   call('setImage','green.png',state=0,target=1);require(observe()=={RED,BLUE},'Hardware write changed software animation')
   call('setImage','green.png',state=0,target=2);require(observe()=={GREEN},'Static replacement did not stop software animation')
   call('setImage','data:image/'+args.format+';base64,'+base64.b64encode(original).decode(),state=0,target=2);require(observe()=={RED,BLUE},'SDK data URL did not animate')
   call('setImage','green.png',state=1);call('setState',1);require(observe()=={GREEN},'Inactive animated state leaked')
   call('setState',0);require(observe()=={RED,BLUE},'Returning to animated state failed')
   host.post({'command':'assign','controller':'Encoder','index':0,'uuid':DIAL})
   lcd=action(host,'Encoder')['preview'];call('setImage',animated.name,controller='Encoder')
   require(observe(controller='Encoder')=={RED,BLUE},'Encoder app icon did not animate')
   require(action(host,'Encoder')['preview']==lcd,'Animated app icon changed LCD feedback')
   report['checks'].append('unchanged SDK file/data URL, targeted writes, static replacement, state changes and animated encoder app icons')
   # Cached SDK bytes survive the source file disappearing and a restart without resending setImage.
   host.post({'command':'settings','context':action(host)['context'],'settings':{}});animated.unlink()
  finally:host.stop()
  host=Host(binary,[],state,root/'restart-sdk.log').ready()
  try:
   require(observe()=={RED,BLUE},'SDK animation cache did not survive restart')
   report['checks'].append('SDK original bytes survive source deletion and restart')
   custom=root/('custom.'+args.format);animation(custom);custom_bytes=custom.read_bytes();item=action(host)
   host.post({'command':'appearance','context':item['context'],'expected_state':item['state'],'image_path':str(custom)})
   require(observe()=={RED,BLUE},'User animation did not animate')
   call('setImage','green.png',state=0);require(observe()=={RED,BLUE},'SDK replaced user animation')
   exported=root/'animated.streamDeckProfile';host.post({'command':'export_profile','path':str(exported)})
   with zipfile.ZipFile(exported) as z:require(any(n.endswith('.'+args.format) and z.read(n)==custom_bytes for n in z.namelist()),'Export flattened animation bytes')
   custom.unlink()
  finally:host.stop()
  host=Host(binary,[],state,root/'restart-user.log').ready()
  try:
   require(observe()=={RED,BLUE},'User animation restart failed');host.post({'command':'import_profile','path':str(exported)})
   require(observe()=={RED,BLUE},'Imported animation did not animate')
   report['checks'].append('user override, original byte export, source deletion, restart and imported profile animation')
   item=action(host);host.post({'command':'appearance','context':item['context'],'expected_state':item['state'],'reset_image':True})
   require(len(observe())==1,'Reset did not retire imported animation')
   report['checks'].append('reset retires imported playback')
  finally:host.stop()
 require(all(hashlib.sha256((sdk/n).read_bytes()).hexdigest()==h for n,h in hashes.items()),'Official SDK modified')
 report['sdk_hashes']=hashes;report['ok']=True;args.report.parent.mkdir(parents=True,exist_ok=True);args.report.write_text(json.dumps(report,indent=2)+'\n')
 print('PASS:', '; '.join(report['checks']))
if __name__=='__main__':main()
