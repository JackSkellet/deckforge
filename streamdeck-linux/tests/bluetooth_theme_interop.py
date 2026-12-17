#!/usr/bin/env python3
"""Shared Bluetooth theme, actual host pixels, original protocol, persistence."""
import base64,hashlib,json,os,shutil,tempfile
from pathlib import Path
from system_interop import Host
from sample_interop import slot
from feedback_interop import preview
from bluetooth_plugin_interop import STUB,UUID

ROOT=Path(__file__).resolve().parents[1]
PI='''<!doctype html><script>
window.connectElgatoStreamDeckSocket=(port,uuid,event,info,actionInfo)=>{
 const ws=new WebSocket('ws://127.0.0.1:'+port),action=JSON.parse(actionInfo);let phase=0;
 const send=(event,payload)=>ws.send(JSON.stringify({event,context:uuid,payload}));
 ws.onopen=()=>{ws.send(JSON.stringify({event,uuid}));send('sendToPlugin',{action:'get-theme'})};
 ws.onmessage=({data})=>{const m=JSON.parse(data);if(m.event!=='sendToPropertyInspector'||m.payload.action!=='theme'||!m.payload.ready)return;
  const t=m.payload.theme;
  if(phase===0){phase=1;send('sendToPlugin',{action:'set-theme',theme:{icon:'#112233',background:'#334455',text:'#ddeeff'}})}
  else if(phase===1&&t.background==='#334455'){phase=2;send('sendToPlugin',{action:'set-theme',theme:{icon:'url(bad)'}})}
  else if(phase===2&&m.payload.error){phase=3;send('setSettings',{...action.payload.settings,themeChecked:true})}
 };
};</script>'''

def verify_pixels(host,color):
 rgb=tuple(bytes.fromhex(color[1:]));state=host.state()
 for action in ['device','radio','disconnect-all','battery-dial']:
  image=preview(slot(state,UUID+'.'+action)).convert('RGB');assert image.getpixel((1,1))==rgb,(action,image.getpixel((1,1)),rgb)

with tempfile.TemporaryDirectory(prefix='bluetooth-theme-') as directory:
 root=Path(directory);plugin=root/(UUID+'.sdPlugin');shutil.copytree(ROOT/'plugins/bluetooth-compat',plugin,ignore=shutil.ignore_patterns('__pycache__'));(plugin/'fk-bt-helper.py').write_text(STUB);(plugin/'fk-bt-helper.py').chmod(0o755)
 (plugin/'ui/index.html').write_text(PI)
 state=root/'state';state.mkdir();initial={'otherGlobal':{'keep':True},'theme':{'icon':'#abcdef','background':'#123456','text':'#fedcba','future':{'kept':True}}}
 (state/'session.json').write_text(json.dumps({'slots':[],'globals':{UUID:initial}}))
 output=ROOT/'target/plugin-compatibility/bluetooth-theme';output.mkdir(parents=True,exist_ok=True);(output/'proof.json').unlink(missing_ok=True)
 host=Host(ROOT/'target/release/deckforge',[plugin],state,output/'host.log').ready()
 try:
  for index,(kind,controller) in enumerate([('device','Keypad'),('radio','Keypad'),('disconnect-all','Keypad'),('battery-dial','Encoder')]):host.post({'command':'assign','uuid':UUID+'.'+kind,'controller':controller,'index':0 if controller=='Encoder' else index})
  def themed(s):
   value=slot(s,UUID+'.battery-dial').get('feedback',{}).get('canvas','');return '#123456' in base64.b64decode(value.split(',',1)[-1]).decode() if value.startswith('data:') else False
  host.wait(themed,'imported global theme rendered');verify_pixels(host,'#123456')
  context=slot(host.state(),UUID+'.device')['context'];host.post({'command':'settings','context':context,'settings':{'opaque':{'kept':True}}});host.post({'command':'open_inspector','context':context})
  host.wait(lambda s:slot(s,UUID+'.device')['settings'].get('themeChecked'),'original theme protocol applied and invalid color rejected');verify_pixels(host,'#334455')
  radio_pixels=list(preview(slot(host.state(),UUID+'.radio')).convert('RGB').get_flattened_data());assert radio_pixels.count((17,34,51))>15 and sum(r>125 and abs(g-r-17)<3 and abs(b-g-17)<3 for r,g,b in radio_pixels)>15,'Icon/text theme colors missing from rendered pixels'
  saved=json.loads((state/'session.json').read_text())['globals'][UUID]
  assert saved=={'otherGlobal':{'keep':True},'theme':{'icon':'#112233','background':'#334455','text':'#ddeeff','future':{'kept':True}}},saved
  assert slot(host.state(),UUID+'.device')['settings']['opaque']=={'kept':True}
  preview(slot(host.state(),UUID+'.radio')).save(output/'radio.png');preview(slot(host.state(),UUID+'.battery-dial')).save(output/'dial.png')
  host.stop();host=Host(ROOT/'target/release/deckforge',[plugin],state,output/'restart.log').ready()
  host.wait(lambda s:slot(s,UUID+'.battery-dial').get('feedback',{}).get('canvas','')!='','restored display')
  # A plugin can render once before the initial global response; wait for its theme.
  host.wait(lambda s:'#334455' in base64.b64decode(slot(s,UUID+'.battery-dial')['feedback']['canvas'].split(',',1)[-1]).decode(),'theme restored');verify_pixels(host,'#334455')
  (output/'proof.json').write_text(json.dumps({'all_four_rendered_pixels':True,'original_global_theme_fields':True,'native_inspector_protocol':True,'invalid_color_rejected':True,'opaque_global_and_action_settings_preserved':True,'restart_persistence':True,'real_bluetooth_writes':False},indent=2)+'\n')
 finally:host.stop()
print('PASS: Bluetooth shared themes, original protocol, all four rendered backgrounds, invalid input, opaque settings and restart.')
