#!/usr/bin/env python3
"""Render production-engine avatar frames through Deckforge's real plugin host.

This complements the native runtime/private-HTTP tests. Frame replay is explicit;
no real Discord/CDN, USB or production profile is used.
"""
import argparse,base64,hashlib,io,json,os,subprocess,tempfile,time,zipfile
from pathlib import Path
from PIL import Image,ImageDraw
from system_interop import Host

p=argparse.ArgumentParser(description=__doc__);p.add_argument('--test-binary',type=Path,required=True);p.add_argument('--binary',type=Path,default=Path('target/release/deckforge'));p.add_argument('--output',type=Path,default=Path('target/plugin-compatibility/discord-avatars'));a=p.parse_args();a.output.mkdir(parents=True,exist_ok=True);(a.output/'render-proof.json').unlink(missing_ok=True);project=Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory(prefix='deckforge-avatar-render-') as d:
 root=Path(d);frames_file=root/'frames.json';env={**os.environ,'DECKFORGE_AVATAR_FRAMES':str(frames_file)}
 subprocess.run([str(a.test_binary.resolve()),'actions::tests::avatar_render_fixture','--exact','--ignored','--nocapture'],env=env,check=True,capture_output=True,text=True)
 frames=json.loads(frames_file.read_text());identifier='com.deckforge.avatar-fixture';plugin=root/(identifier+'.sdPlugin');plugin.mkdir()
 (plugin/'manifest.json').write_text(json.dumps({'UUID':identifier,'Name':'Avatar frame fixture','Version':'1.0.0','SDKVersion':2,'CodePath':'plugin.cjs','Nodejs':{'Version':'24'},'Actions':[{'UUID':identifier+'.frame','Name':'Avatar fixture','DisableAutomaticStates':True,'States':[{'Image':'base.svg'},{'Image':'base.svg'}]}]}))
 (plugin/'base.svg').write_text('<svg xmlns="http://www.w3.org/2000/svg" width="144" height="144"><rect width="144" height="144" fill="#252a35"/></svg>')
 (plugin/'frames.json').write_bytes(frames_file.read_bytes())
 code='''const fs=require('node:fs'),WebSocket=require(__WS__);const frames=JSON.parse(fs.readFileSync(__dirname+'/frames.json','utf8'));
const args={};for(let i=2;i<process.argv.length;i+=2)args[process.argv[i].replace(/^-/,'')]=process.argv[i+1];
const ws=new WebSocket('ws://127.0.0.1:'+args.port);let context,index=0;const send=v=>ws.send(JSON.stringify(v));
function draw(){const frame=frames[index];send({event:'setTitle',context,payload:{title:''}});send({event:'setImage',context,payload:{image:frame.image,target:0,state:0}});send({event:'setSettings',context,payload:{fixture_frame:frame.name}})}
ws.on('open',()=>send({event:args.registerEvent,uuid:args.pluginUUID}));ws.on('message',text=>{const event=JSON.parse(text);if(event.event==='willAppear'){context=event.context;draw()}if(event.event==='keyDown'){index++;draw()}});'''.replace('__WS__',json.dumps(str(project/'frontend/node_modules/ws')))
 (plugin/'plugin.cjs').write_text(code)
 host=Host(a.binary.resolve(),[plugin],root/'state',a.output/'host.log');pictures=[]
 try:
  host.ready();host.wait(lambda s:any(p['id']==identifier and p['connected'] for p in s['plugins']),'fixture registration')
  host.post({'command':'assign','controller':'Keypad','index':0,'uuid':identifier+'.frame'})
  def selected(state):return next(s for s in state['slots'] if s['controller']=='Keypad' and s['index']==0)
  def pixels(state):return Image.open(io.BytesIO(base64.b64decode(selected(state)['preview']))).convert('RGB')
  def color(image,x,y):return image.getpixel((round(x*image.width/144),round(y*image.height/144)))
  def near(actual,expected):return max(abs(a-b) for a,b in zip(actual,expected))<8
  red=(220,50,50);green=(40,190,80);blue=(40,80,220);orange=(240,160,30)
  expected={'one':[(72,72,red)],'two':[(36,72,red),(118,72,green)],'three':[(36,72,red),(92,72,green),(128,72,blue)],'four':[(36,72,red),(92,72,green),(128,72,blue)],'speaking':[(36,72,orange)],'muted':[(36,72,orange)],'deafened':[(36,72,orange)],'static':[(72,72,green)],'other-channel':[(72,72,green)],'empty-channel':[(72,72,(57,64,82))],'offline':[(72,72,(37,42,53))]}
  expected.update({name:[(72,54,green),(12,120,(37,44,59))] for name in ['server-both','server-online-unknown','server-online-zero','server-messages-only','server-users-only']})
  expected.update({'server-none':[(72,54,green),(12,120,(23,27,36))],'server-placeholder':[(72,20,(57,64,82))],'server-offline':[(72,72,(37,42,53))]})
  for index,frame in enumerate(frames):
   if index:host.post({'command':'input','event':'keyDown','index':0});host.post({'command':'input','event':'keyUp','index':0})
   def rendered(state):
    if selected(state)['settings'].get('fixture_frame')!=frame['name']:return False
    image=pixels(state);return all(near(color(image,x,y),rgb) for x,y,rgb in expected[frame['name']])
   state=host.wait(rendered,frame['name']+' decoded/rendered avatar pixels');image=pixels(state);image.save(a.output/(frame['name']+'.png'));pictures.append((frame['name'],image.copy()))
   if frame['name'] in ['three','server-both']:
    export=root/'export.streamDeckProfile';host.post({'command':'export_profile','path':str(export)})
    with zipfile.ZipFile(export) as archive:
     bodies=[archive.read(n) for n in archive.namelist()]
     assert all(b'data:image/png;base64,' not in body and not body.startswith(b'\x89PNG') for body in bodies),'Runtime avatar artwork leaked into portable profile'
     assert all(body==(plugin/'base.svg').read_bytes() for name,body in zip(archive.namelist(),bodies) if name.endswith('.svg')),'Unexpected runtime SVG in portable profile'
  assert (a.output/'three.png').read_bytes()!=(a.output/'four.png').read_bytes(),'Participant count was not visible'
  assert (a.output/'speaking.png').read_bytes()!=(a.output/'muted.png').read_bytes(),'Mute indicator did not render'
  assert (a.output/'muted.png').read_bytes()!=(a.output/'deafened.png').read_bytes(),'Deafen indicator did not render'
  assert (a.output/'server-online-unknown.png').read_bytes()!=(a.output/'server-online-zero.png').read_bytes(),'Unknown online count must differ from zero'
  assert not any('SDK command rejected' in line for line in host.state()['logs'])
 finally:host.stop()
 sheet=Image.new('RGB',(4*160,((len(pictures)+3)//4)*180),'#eeeeee');draw=ImageDraw.Draw(sheet)
 for i,(name,picture) in enumerate(pictures):x=(i%4)*160;y=(i//4)*180;sheet.paste(picture.resize((144,144)),(x+8,y+8));draw.text((x+8,y+156),name,fill='black')
 sheet.save(a.output/'contact-sheet.png')
 proof={'boundary':'Production ActionEngine frames replayed through a fixture plugin and the real host renderer; private HTTP/runtime tests are separate.','cases':[name for name,_ in pictures],'host_sha256':hashlib.sha256(a.binary.read_bytes()).hexdigest(),'test_binary_sha256':hashlib.sha256(a.test_binary.read_bytes()).hexdigest(),'portable_export_excludes_runtime_avatars':True,'real_discord_used':False,'usb_used':False}
 (a.output/'render-proof.json').write_text(json.dumps(proof,indent=2)+'\n')
print('PASS: decoded avatar pixels, 1/2/3 portraits, overflow count, speaking/mute/deafen, static server, other-channel and offline resets; runtime avatars excluded from portable export.')
