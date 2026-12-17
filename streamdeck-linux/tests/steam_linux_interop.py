#!/usr/bin/env python3
"""Steam Hub Linux activity through the real host, private library and owned process."""
import argparse,hashlib,importlib.util,json,os,shutil,subprocess,sys,tempfile,time
from pathlib import Path
from system_interop import Host

def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--plugin',type=Path,required=True);p.add_argument('--reference-app',type=Path,required=True);p.add_argument('--inside',action='store_true');p.add_argument('--output',type=Path,default=Path('target/steam-linux/interop'));a=p.parse_args();project=Path(__file__).resolve().parents[1]
 a.output.mkdir(parents=True,exist_ok=True);output=a.output.resolve();(output/'proof.json').unlink(missing_ok=True)
 if not a.inside:
  subprocess.run(['unshare','--user','--map-root-user','--net',sys.executable,str(Path(__file__).resolve()),'--inside','--plugin',str(a.plugin.resolve()),'--reference-app',str(a.reference_app.resolve()),'--output',str(output)],check=True);return
 subprocess.run(['ip','link','set','lo','up'],check=True)
 spec=importlib.util.spec_from_file_location('steam_patch',project/'scripts/patch-steam-linux.py');patch=importlib.util.module_from_spec(spec);spec.loader.exec_module(patch)
 node_roots=list((Path.home()/'.nvm/versions/node').glob('v*/bin/node'))
 with tempfile.TemporaryDirectory(prefix='deckforge-steam-host-') as d:
  root=Path(d);plugin=root/'plugins'/a.plugin.name;shutil.copytree(a.plugin,plugin)
  patch.patch(plugin,a.reference_app)
  # Original logs are runtime data, not test inputs. Keep only this run's evidence.
  for old_log in plugin.rglob('*.log'):old_log.unlink()
  manifest=json.loads((plugin/'manifest.json').read_text());version=str(manifest.get('Nodejs',{}).get('Version','24'))
  for node in node_roots:
   if node.parent.parent.name.startswith('v'+version+'.'):os.environ['DECKFORGE_NODE'+version]=str(node)
  original_home=os.environ.get('HOME');os.environ['HOME']=str(root/'home')
  for key in ['XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_STATE_HOME','XDG_CACHE_HOME']:os.environ[key]=str(root/key)
  steam=root/'home/.steam/steam/steamapps';steam.mkdir(parents=True)
  game_id='2147483002';name='Deckforge owned game fixture'
  manifest_file=steam/f'appmanifest_{game_id}.acf'
  manifest_file.write_text('"AppState" { "appid" "'+game_id+'" "name" "'+name+'" "StateFlags" "4" "installdir" "fixture" "LastPlayed" "0" }')
  from PIL import Image
  artwork=steam.parent/'appcache/librarycache'/game_id;artwork.mkdir(parents=True)
  Image.new('RGB',(460,215),(30,45,70)).save(artwork/'header.jpg')
  game=None;client=None
  host=Host(project/'target/release/deckforge',[plugin],root/'state',output/'host.log')
  try:
   host.ready();host.wait(lambda s:any(p['id']==manifest['UUID'] and p['connected'] for p in s['plugins']),'Steam Hub Linux registration')
   for index,action in [(0,'nowplaying'),(1,'playtimer')]:
    host.post({'command':'assign','controller':'Keypad','index':index,'uuid':'com.unai-gonzalez.steam-hub.'+action})
    slot=next(s for s in host.state()['slots'] if s['controller']=='Keypad' and s['index']==index)
    host.post({'command':'settings','context':slot['context'],'settings':{'showTitle':True,'artStyle':'header' if index==0 else 'none'}})
   def selected(state,index):return next(s for s in state['slots'] if s['controller']=='Keypad' and s['index']==index)
   time.sleep(.6);idle=selected(host.state(),0)['preview']
   game=subprocess.Popen(['/usr/bin/sleep','60'],env={**os.environ,'SteamAppId':game_id},stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
   playing=host.wait(lambda s:selected(s,0)['preview']!=idle,'owned game image shown by original Now Playing action')
   import base64
   (output/'now-playing.png').write_bytes(base64.b64decode(selected(playing,0)['preview'].split(',',1)[-1]))
   # The original Play Timer renders its clock into an image. It must refresh while running.
   time.sleep(4.5);before=selected(host.state(),1)['preview'];host.wait(lambda s:selected(s,1)['preview']!=before,'Play Timer advancing')
   game.terminate();game.wait(timeout=3)
   host.wait(lambda s:selected(s,0)['preview']==idle,'Now Playing clears after owned game exits')
   # The native client's executable identity is observed, but this owned fixture
   # is only sleep: no Steam account or updater is started.
   client_binary=root/'steam';shutil.copy2('/usr/bin/sleep',client_binary)
   client=subprocess.Popen([str(client_binary),'90'],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
   def manifest_state(flags):
    temporary=manifest_file.with_suffix('.tmp')
    temporary.write_text('"AppState" { "appid" "'+game_id+'" "name" "'+name+'" "StateFlags" "'+str(flags)+'" "installdir" "fixture" "LastPlayed" "0" }')
    temporary.replace(manifest_file)
   manifest_state(260)
   updating=host.wait(lambda s:selected(s,0)['preview']!=idle,'Updating manifest is shown without a running game')
   update_image=selected(updating,0)['preview'];assert update_image!=selected(playing,0)['preview'],'Updating must differ from Playing'
   (output/'updating.png').write_bytes(base64.b64decode(update_image.split(',',1)[-1]))
   with Image.open(output/'updating.png') as frame:
    assert sum(1 for r,g,b in frame.convert('RGB').getdata() if r>180 and 100<g<210 and b<90)>20,'Updating must render the original amber status badge'
   for flags,label in [(772,'paused'),(6,'queued'),(1026,'started but not active'),(4,'completed')]:
    manifest_state(flags)
    host.wait(lambda s:selected(s,0)['preview']==idle,label+' update clears activity')
    time.sleep(4.5);assert selected(host.state(),0)['preview']==idle,label
   manifest_state(260);host.wait(lambda s:selected(s,0)['preview']!=idle,'Updating resumes')
   client.terminate();client.wait(timeout=3)
   host.wait(lambda s:selected(s,0)['preview']==idle,'Steam exit suppresses stale Updating flags')

   proof={'original_bundle_sha256':hashlib.sha256((a.plugin/'bin/plugin.js').read_bytes()).hexdigest(),'shim_sha256':hashlib.sha256((project/'plugins/steam-linux/steam-linux.mjs').read_bytes()).hexdigest(),'plugin_version':manifest['Version'],'action_count':len(manifest['Actions']),'host_registration':True,'now_playing_owned_process':True,'play_timer_updates':True,'exit_clears_activity':True,'active_update_artwork':True,'paused_queued_started_completed_clear':True,'client_exit_suppresses_stale_flags':True,'real_steam_download_tested':False,'network_namespace':True,'usb_used':False,'user_games_launched':False}
   (output/'proof.json').write_text(json.dumps(proof,indent=2)+'\n')
  finally:
   for base in [root/'state',plugin]:
    for logfile in base.rglob('*.log'):
     if base.name=='state' or logfile.name.endswith('.0.log'):shutil.copy2(logfile,output/(base.name+'-'+logfile.name))
   host.stop()
   if game is not None and game.poll() is None:game.terminate();game.wait(timeout=3)
   if client is not None and client.poll() is None:client.terminate();client.wait(timeout=3)
   if original_home is not None:os.environ['HOME']=original_home
 print('PASS: authenticated Steam Hub derivative registers, shows an owned Linux game, advances Play Timer and clears activity after exit and distinguishes active/paused/queued/completed/offline updates. No user game or network access.')
if __name__=='__main__':main()
