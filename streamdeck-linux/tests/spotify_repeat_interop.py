#!/usr/bin/env python3
"""Spotify Repeat and Shuffle through private MPRIS and imported profiles."""
import argparse,hashlib,json,os,shutil,subprocess,sys,tempfile,threading,time
from pathlib import Path
import dbus
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib
from spotify_linux_interop import Player
from system_interop import Host


def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--plugin',type=Path,required=True);p.add_argument('--inside',action='store_true');p.add_argument('--output',type=Path,default=Path('target/plugin-compatibility/spotify-repeat'));a=p.parse_args();project=Path(__file__).resolve().parents[1];plugin=a.plugin.resolve();output=a.output.resolve();output.mkdir(parents=True,exist_ok=True);(output/'proof.json').unlink(missing_ok=True)
 if not a.inside:
  subprocess.run(['unshare','--user','--map-root-user','--net','dbus-run-session','--',sys.executable,str(Path(__file__).resolve()),'--inside','--plugin',str(plugin),'--output',str(output)],check=True);return
 subprocess.run(['ip','link','set','lo','up'],check=True);nodes=list((Path.home()/'.nvm/versions/node').glob('v*/bin/node'))
 DBusGMainLoop(set_as_default=True);bus=dbus.SessionBus();service=Player(bus);loop=GLib.MainLoop();worker=threading.Thread(target=loop.run,daemon=True);worker.start();host=None
 cases=[('repeat-macos',['Playlist','None']),('repeat-windows',['Playlist','Track','None']),('repeat',['Playlist','Track','None'])]
 try:
  with tempfile.TemporaryDirectory(prefix='spotify-repeat-') as directory:
   root=Path(directory);private=root/'plugins'/plugin.name;shutil.copytree(plugin,private)
   for f in private.rglob('*.log'):f.unlink()
   for node in nodes:os.environ['DECKFORGE_NODE'+node.parent.parent.name.split('.')[0][1:]]=str(node)
   os.environ['HOME']=str(root/'home')
   for key in ['XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_STATE_HOME','XDG_CACHE_HOME']:os.environ[key]=str(root/key)
   host=Host(project/'target/release/deckforge',[private],root/'source',output/'source-host.log').ready()
   for index,(action,_) in enumerate(cases):
    host.post({'command':'assign','controller':'Keypad','index':index,'uuid':'com.elgato.spotify.'+action})
    slot=next(s for s in host.state()['slots'] if s['controller']=='Keypad' and s['index']==index)
    host.post({'command':'settings','context':slot['context'],'settings':{'FutureSetting':{'kept':action}}})
   host.post({'command':'assign','controller':'Keypad','index':3,'uuid':'com.elgato.spotify.shuffle'})
   export=root/'legacy.streamDeckProfile';host.post({'command':'export_profile','path':str(export)});host.stop();host=None
   host=Host(project/'target/release/deckforge',[private],root/'imported',output/'imported-host.log').ready();host.post({'command':'import_profile','path':str(export)})
   host.wait(lambda s:any(p['id']=='com.elgato.spotify' and p['connected'] for p in s['plugins']),'Spotify registered')
   def slot(index):return next(s for s in host.state()['slots'] if s['controller']=='Keypad' and s['index']==index)
   def until(fn,label):
    deadline=time.monotonic()+5
    while time.monotonic()<deadline:
     if fn():return
     time.sleep(.04)
    raise AssertionError(label)
   def tap(index):host.post({'command':'input','event':'keyDown','index':index});host.post({'command':'input','event':'keyUp','index':index})
   time.sleep(.6);results=[]
   for index,(action,modes) in enumerate(cases):
    assert slot(index)['uuid']=='com.elgato.spotify.'+action
    assert slot(index)['settings']['FutureSetting']=={'kept':action}
    assert str(service.values['LoopStatus'])=='None'
    for mode in modes:
     tap(index);until(lambda:str(service.values['LoopStatus'])==mode,action+' did not set '+mode)
     expected={'None':0,'Playlist':1,'Track':2}[mode];until(lambda:slot(index)['state']==expected,action+' feedback did not show '+mode)
    results.append({'action':action,'cycle':modes,'feedback':True})
   # The two-state legacy action treats external Track as On and turns it off.
   service.values['LoopStatus']=dbus.String('Track')
   until(lambda:slot(0)['state']==1,'macOS legacy Track feedback must remain two-state')
   tap(0);until(lambda:str(service.values['LoopStatus'])=='None','macOS legacy On must cycle to Off')
   # Exercise the shipped Shuffle handler, including externally changed state.
   assert slot(3)['uuid']=='com.elgato.spotify.shuffle'
   for enabled in [True,False]:
    tap(3);until(lambda:bool(service.values['Shuffle'])==enabled,'Shuffle did not toggle')
    until(lambda:slot(3)['state']==int(enabled),'Shuffle key feedback did not update')
   service.values['Shuffle']=dbus.Boolean(True)
   until(lambda:slot(3)['state']==1,'External Shuffle change not reflected')
   tap(3);until(lambda:not service.values['Shuffle'],'External Shuffle On must toggle Off')
   host.stop();host=None;host=Host(project/'target/release/deckforge',[private],root/'imported',output/'restart-host.log').ready()
   host.wait(lambda s:any(p['id']=='com.elgato.spotify' and p['connected'] for p in s['plugins']),'Spotify restart');time.sleep(.6)
   for index,(action,_) in enumerate(cases):assert slot(index)['settings']['FutureSetting']=={'kept':action}
   tap(0);until(lambda:str(service.values['LoopStatus'])=='Playlist','legacy action not registered after restart')
   tap(3);until(lambda:bool(service.values['Shuffle']),'Shuffle not registered after restart')
   (output/'proof.json').write_text(json.dumps({'bundle_sha256':hashlib.sha256((private/'bin/plugin.js').read_bytes()).hexdigest(),'host_sha256':hashlib.sha256((project/'target/release/deckforge').read_bytes()).hexdigest(),'helper_sha256':hashlib.sha256((private/'bin/spotify-linux.mjs').read_bytes()).hexdigest(),'imported_original_action_identities':True,'unknown_settings_preserved':True,'cycles':results,'macos_track_maps_to_on':True,'shuffle_toggle_feedback_external_change':True,'shuffle_restart_execution':True,'restart_execution':True,'private_dbus_and_network':True,'live_spotify_accessed':False},indent=2)+'\n')
 finally:
  if host:host.stop()
  loop.quit();worker.join(timeout=2)
 print('PASS: imported macOS/Windows/current Repeat and Shuffle, original cycles, external MPRIS state and key feedback, opaque settings and restart execution.')
if __name__=='__main__':main()
