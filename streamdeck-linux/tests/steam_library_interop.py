#!/usr/bin/env python3
"""Original Steam Hub library/actions with private manifests, stats and URI sink."""
import argparse,base64,hashlib,json,os,shutil,struct,subprocess,sys,tempfile,time
from pathlib import Path
from PIL import Image
from system_interop import Host
from feedback_interop import preview

UUID='com.unai-gonzalez.steam-hub'
def binary_vdf(values):
 out=b''
 for key,value in values.items():
  name=str(key).encode()+b'\0'
  if isinstance(value,dict):out+=b'\0'+name+binary_vdf(value)
  elif isinstance(value,int):out+=b'\x02'+name+struct.pack('<i',value)
  else:out+=b'\x01'+name+str(value).encode()+b'\0'
 return out+b'\x08'

def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--plugin',type=Path,required=True);p.add_argument('--inside',action='store_true');p.add_argument('--output',type=Path,default=Path('target/plugin-compatibility/steam-library'));a=p.parse_args();project=Path(__file__).resolve().parents[1];plugin=a.plugin.resolve();output=a.output.resolve();output.mkdir(parents=True,exist_ok=True);(output/'proof.json').unlink(missing_ok=True)
 if not a.inside:
  subprocess.run(['unshare','--user','--map-root-user','--net',sys.executable,str(Path(__file__).resolve()),'--inside','--plugin',str(plugin),'--output',str(output)],check=True);return
 subprocess.run(['ip','link','set','lo','up'],check=True);nodes=list((Path.home()/'.nvm/versions/node').glob('v*/bin/node'));host=None;game=None
 with tempfile.TemporaryDirectory(prefix='steam-library-') as directory:
  root=Path(directory);private=root/'plugins'/plugin.name;shutil.copytree(plugin,private)
  for f in private.rglob('*.log'):f.unlink()
  for node in nodes:os.environ['DECKFORGE_NODE'+node.parent.parent.name.split('.')[0][1:]]=str(node)
  os.environ['HOME']=str(root/'home')
  for key in ['XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_STATE_HOME','XDG_CACHE_HOME']:os.environ[key]=str(root/key)
  steam=root/'home/.steam/steam';apps=steam/'steamapps';apps.mkdir(parents=True);captures=root/'launches.jsonl'
  sink='#!/usr/bin/python3\nimport json,sys\nfrom pathlib import Path\nwith Path('+repr(str(captures))+').open("a") as f:f.write(json.dumps({"program":Path(sys.argv[0]).name,"argv":sys.argv[1:]})+"\\n")\n'
  executable=steam/'steam.sh';executable.write_text(sink);executable.chmod(0o755);bin=root/'bin';bin.mkdir();(bin/'xdg-open').write_text(sink);(bin/'xdg-open').chmod(0o755);os.environ['PATH']=str(bin)+':'+os.environ['PATH']
  ids=['2147483101','2147483102','2147483103']
  for index,app in enumerate(ids):
   (apps/f'appmanifest_{app}.acf').write_text(f'"AppState" {{ "appid" "{app}" "name" "{chr(65+index)} Fixture game" "StateFlags" "4" "installdir" "fixture{index}" "LastPlayed" "0" }}')
  config=steam/'config';config.mkdir();account=424242;(config/'loginusers.vdf').write_text('"users" { "'+str(76561197960265728+account)+'" { "MostRecent" "1" } }')
  stats=steam/'appcache/stats';stats.mkdir(parents=True);bits={str(i):{'name':f'fixture_{i}','display':{'name':{'english':f'Fixture achievement {i+1}'},'desc':{'english':'Synthetic achievement'},'icon':f'fixture-{i}.png'}} for i in range(2)}
  (stats/f'UserGameStatsSchema_{ids[0]}.bin').write_bytes(binary_vdf({ids[0]:{'stats':{'1':{'bits':bits}}}}))
  (stats/f'UserGameStats_{account}_{ids[0]}.bin').write_bytes(binary_vdf({'cache':{'1':{'data':3,'AchievementTimes':{'0':100,'1':200}}}}))
  cache=private/'cache';cache.mkdir(exist_ok=True)
  for i,color in enumerate([(220,30,20),(20,180,220)]):Image.new('RGB',(64,64),color).save(cache/f'{ids[0]}_achievement_fixture-{i}.png',format='PNG')
  def rows():return [json.loads(l) for l in captures.read_text().splitlines()] if captures.exists() else []
  def input(event,index=0,**extra):host.post({'command':'input','event':event,'index':index,**extra})
  def key(index):input('keyDown',index);input('keyUp',index)
  def item(index,controller='Keypad'):return next(s for s in host.state()['slots'] if s['index']==index and s['controller']==controller)
  def until(fn,label,timeout=12):
   deadline=time.monotonic()+timeout
   while time.monotonic()<deadline:
    if fn():return
    time.sleep(.04)
   raise AssertionError(label)
  def launch(action,expected=None):
   count=len(rows());action();until(lambda:len(rows())==count+1,'one URI launch');row=rows()[-1]
   assert len(row['argv'])==1,row
   if expected:assert row['argv']==[expected],row
   return row['argv'][0]
  try:
   host=Host(project/'target/release/deckforge',[private],root/'state',output/'host.log').ready();host.wait(lambda s:any(p['id']==UUID and p['connected'] for p in s['plugins']),'Steam Hub registered')
   cases=[('launch',{'appId':ids[1],'artStyle':'none'}),('random',{'rememberLast':True,'artStyle':'none'}),('slot',{'mode':'fixed','index':'1','artStyle':'none','topInfo':'name','sortOrder':'name'}),('page',{'direction':'next','backOnFirst':False}),('shortcut',{'destination':'library'}),('status',{'mode':'set','state':'away'}),('lastachievement',{'showTitle':True}),('gamepage',{'appId':ids[2],'page':'hub','artStyle':'none'})]
   for index,(action,settings) in enumerate(cases):
    host.post({'command':'assign','uuid':UUID+'.'+action,'controller':'Keypad','index':index});host.post({'command':'settings','context':item(index)['context'],'settings':settings})
   host.post({'command':'assign','uuid':UUID+'.library-dial','controller':'Encoder','index':0});host.post({'command':'settings','context':item(0,'Encoder')['context'],'settings':{'sortOrder':'name','artStyle':'none','tapOpens':'store'}})
   until(lambda:item(0,'Encoder').get('feedback',{}).get('name')=='A Fixture game','library dial populated')
   launch(lambda:key(0),'steam://rungameid/'+ids[1]);first=launch(lambda:key(1));second=launch(lambda:key(1));assert first!=second and all(uri.split('/')[-1] in ids for uri in [first,second])
   launch(lambda:key(2),'steam://rungameid/'+ids[0]);before=item(2)['preview'];key(3);until(lambda:item(2)['preview']!=before,'page key updates library slot');launch(lambda:key(2),'steam://rungameid/'+ids[1])
   launch(lambda:key(4),'steam://open/games');launch(lambda:key(5),'steam://friends/status/away');launch(lambda:key(7),'steam://url/GameHub/'+ids[2])
   input('dialRotate',ticks=1);until(lambda:item(0,'Encoder')['feedback']['name']=='B Fixture game','dial selection advances');launch(lambda:input('dialDown'),'steam://rungameid/'+ids[1]);input('dialUp');launch(lambda:input('touchTap',x=100,y=40,hold=False),'steam://store/'+ids[1])
   idle=item(6)['preview'];game=subprocess.Popen(['/usr/bin/sleep','120'],env={**os.environ,'SteamAppId':ids[0]},stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
   until(lambda:item(6)['preview']!=idle,'latest achievement for running fixture game');achievement=preview(item(6));achievement.save(output/'achievement.png');r,g,b=achievement.convert('RGB').getpixel((60,50));assert r<80 and g>100 and b>150,(r,g,b)
   launch(lambda:key(6),'steam://url/GameHub/'+ids[0]);assert all(r['program']=='steam.sh' for r in rows())
   host.stop();host=None;executable.unlink();host=Host(project/'target/release/deckforge',[private],root/'state',output/'restart.log').ready();host.wait(lambda s:any(p['id']==UUID and p['connected'] for p in s['plugins']),'Steam restart');launch(lambda:key(0),'steam://rungameid/'+ids[1]);assert rows()[-1]['program']=='xdg-open'
   (output/'proof.json').write_text(json.dumps({'host_sha256':hashlib.sha256((project/'target/release/deckforge').read_bytes()).hexdigest(),'shim_sha256':hashlib.sha256((private/'bin/steam-linux.mjs').read_bytes()).hexdigest(),'bundle_sha256':hashlib.sha256((private/'bin/plugin.js').read_bytes()).hexdigest(),'launch_random_no_repeat':True,'library_slot_page_dial':True,'shortcut_status_game_page':True,'latest_binary_vdf_achievement':True,'uri_executable_and_shell_fallback':True,'private_library_and_network':True,'real_games_launched':False,'real_steam_commands_sent':False},indent=2)+'\n')
  finally:
   if host:host.stop()
   if game and game.poll() is None:game.terminate();game.wait(timeout=3)
   (output/'launches.json').write_text(json.dumps(rows(),indent=2)+'\n')
   for i,f in enumerate(root.rglob('*.log')):shutil.copy2(f,output/f'plugin-{i}.log')
 print('PASS: Steam Hub private library keys/dial/paging, URI dispatch/fallback and latest binary-VDF achievement.')
if __name__=='__main__':main()
