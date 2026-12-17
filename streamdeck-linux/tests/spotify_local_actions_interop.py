#!/usr/bin/env python3
"""Original Spotify multimedia dial and real one-minute timer on private MPRIS."""
import argparse,base64,hashlib,io,json,os,shutil,subprocess,sys,tempfile,threading,time
from pathlib import Path
from urllib.parse import unquote
import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib
from spotify_linux_interop import Player,PLAYER
from system_interop import Host
from PIL import Image

class ObservedPlayer(Player):
 def __init__(self,bus):super().__init__(bus);self.calls=[]
 @dbus.service.method(PLAYER)
 def Play(self):self.calls.append('Play');self.values['PlaybackStatus']=dbus.String('Playing')
 @dbus.service.method(PLAYER)
 def Pause(self):self.calls.append('Pause');self.values['PlaybackStatus']=dbus.String('Paused')
 @dbus.service.method(PLAYER)
 def Next(self):self.calls.append('Next')
 @dbus.service.method(PLAYER)
 def Previous(self):self.calls.append('Previous')

def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--plugin',type=Path,required=True);p.add_argument('--inside',action='store_true');p.add_argument('--neo-only',action='store_true');p.add_argument('--output',type=Path,default=Path('target/plugin-compatibility/spotify-local-actions'));a=p.parse_args();project=Path(__file__).resolve().parents[1];plugin=a.plugin.resolve();output=a.output.resolve();output.mkdir(parents=True,exist_ok=True);(output/'proof.json').unlink(missing_ok=True)
 if not a.inside:
  subprocess.run(['unshare','--user','--map-root-user','--net','dbus-run-session','--',sys.executable,str(Path(__file__).resolve()),'--inside','--plugin',str(plugin),'--output',str(output),*(['--neo-only'] if a.neo_only else [])],check=True);return
 subprocess.run(['ip','link','set','lo','up'],check=True);nodes=list((Path.home()/'.nvm/versions/node').glob('v*/bin/node'))
 DBusGMainLoop(set_as_default=True);bus=dbus.SessionBus();service=ObservedPlayer(bus);loop=GLib.MainLoop();worker=threading.Thread(target=loop.run,daemon=True);worker.start();host=None
 try:
  with tempfile.TemporaryDirectory(prefix='spotify-local-actions-') as directory:
   root=Path(directory);private=root/'plugins'/plugin.name;shutil.copytree(plugin,private)
   for f in private.rglob('*.log'):f.unlink()
   for node in nodes:os.environ['DECKFORGE_NODE'+node.parent.parent.name.split('.')[0][1:]]=str(node)
   os.environ['HOME']=str(root/'home')
   for key in ['XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_STATE_HOME','XDG_CACHE_HOME']:os.environ[key]=str(root/key)
   def until(fn,label,timeout=8):
    deadline=time.monotonic()+timeout
    while time.monotonic()<deadline:
     if fn():return
     time.sleep(.03)
    raise AssertionError(label)
   def input(event,index=0,**extra):host.post({'command':'input','event':event,'index':index,**extra})
   def key(index):input('keyDown',index);input('keyUp',index)
   def slot(index,controller='Keypad'):return next(s for s in host.state()['slots'] if s['controller']==controller and s['index']==index)
   def decoded(value):
    text=json.dumps(value)
    if isinstance(value,dict):text+=''.join(decoded(v) for v in value.values())
    elif isinstance(value,str) and value.startswith('data:'):
     head,body=value.split(',',1);text+=base64.b64decode(body).decode(errors='replace') if ';base64' in head else unquote(body)
    return text
   try:
    host=Host(project/'target/release/deckforge',[private],root/'state',output/'host.log').ready()
    host.wait(lambda s:any(p['id']=='com.elgato.spotify' and p['connected'] for p in s['plugins']),'Spotify registered')
    if not a.neo_only:
     for action,controller,index,settings in [('multimedia','Encoder',0,{'preferVolume':True,'volumeStep':5,'currentView':'player'}),('sleep-timer','Keypad',0,{'durationMin':1,'onRunning':'toggle'})]:
      host.post({'command':'assign','uuid':'com.elgato.spotify.'+action,'controller':controller,'index':index});host.post({'command':'settings','context':slot(index,controller)['context'],'settings':settings})
     until(lambda:'Fixture track' in decoded(slot(0,'Encoder').get('feedback',{})),'track metadata on multimedia dial')
     assert not any('SDK command rejected' in line for line in host.state()['logs']),host.state()['logs']
     input('dialRotate',ticks=2);until(lambda:abs(float(service.values['Volume'])-.60)<.001,'dial volume increments')
     input('dialRotate',ticks=-2);until(lambda:abs(float(service.values['Volume'])-.50)<.001,'dial volume decrements')
     for _ in range(5):input('dialRotate',ticks=1)
     until(lambda:abs(float(service.values['Volume'])-.75)<.001,'five rapid dial events must retain every volume step')
     input('dialDown');input('dialUp');until(lambda:service.values['PlaybackStatus']=='Playing','dial press plays')
     input('touchTap',x=150,y=40,hold=True);until(lambda:'Next' in service.calls,'held right tap skips forward')
     input('touchTap',x=40,y=40,hold=True);until(lambda:'Previous' in service.calls,'held left tap skips backward')
     input('touchTap',x=100,y=40,hold=False);until(lambda:service.values['PlaybackStatus']=='Paused','short touch pauses')
     service.values['PlaybackStatus']=dbus.String('Playing');before=service.calls.count('Pause');idle=slot(0)['preview']
     key(0);until(lambda:slot(0)['preview']!=idle,'timer active artwork');time.sleep(.6);key(0);until(lambda:slot(0)['preview']==idle,'timer cancellation artwork')
     assert service.calls.count('Pause')==before,'Cancelling timer paused playback'
     time.sleep(.4);started=time.monotonic();key(0);until(lambda:service.calls.count('Pause')==before+1,'one-minute timer pauses private player',timeout=65);elapsed=time.monotonic()-started
     assert 59<=elapsed<=64,elapsed
     until(lambda:slot(0)['preview']==idle,'elapsed timer returns to idle artwork')
     (output/'local-proof.json').write_text(json.dumps({'bundle_sha256':hashlib.sha256((private/'bin/plugin.js').read_bytes()).hexdigest(),'host_sha256':hashlib.sha256((project/'target/release/deckforge').read_bytes()).hexdigest(),'helper_sha256':hashlib.sha256((private/'bin/spotify-linux.mjs').read_bytes()).hexdigest(),'rapid_volume_steps':True,'dial_press_and_touch_commands':True,'sleep_timer_cancel':True,'sleep_timer_pause_elapsed_seconds':elapsed},indent=2)+'\n')
    else:
     previous=json.loads((output/'local-proof.json').read_text());assert previous['bundle_sha256']==hashlib.sha256((private/'bin/plugin.js').read_bytes()).hexdigest();assert previous['host_sha256']==hashlib.sha256((project/'target/release/deckforge').read_bytes()).hexdigest();assert previous['helper_sha256']==hashlib.sha256((private/'bin/spotify-linux.mjs').read_bytes()).hexdigest();elapsed=previous['sleep_timer_pause_elapsed_seconds']
    host.stop();host=None;host=Host(project/'target/release/deckforge',[private],root/'neo-state',output/'neo-host.log',model='neo').ready()
    host.wait(lambda s:any(p['id']=='com.elgato.spotify' and p['connected'] for p in s['plugins']),'Spotify Neo registered')
    host.post({'command':'assign','uuid':'com.elgato.spotify.now-playing','controller':'Neo','index':1})
    until(lambda:bool(slot(1,'Neo').get('preview')),'Neo artwork rendered');time.sleep(1)
    neo_before=slot(1,'Neo')['preview'];service.values['Metadata']['xesam:title']=dbus.String('Changed local track')
    until(lambda:slot(1,'Neo')['preview']!=neo_before,'Neo track metadata changes artwork')
    neo=Image.open(io.BytesIO(base64.b64decode(slot(1,'Neo')['preview'].split(',',1)[-1])));assert neo.size==(232,50),neo.size;neo.save(output/'neo.png')
    assert not any('SDK command rejected' in line for line in host.state()['logs']),host.state()['logs']
    (output/'proof.json').write_text(json.dumps({'bundle_sha256':hashlib.sha256((private/'bin/plugin.js').read_bytes()).hexdigest(),'helper_sha256':hashlib.sha256((private/'bin/spotify-linux.mjs').read_bytes()).hexdigest(),'host_sha256':hashlib.sha256((project/'target/release/deckforge').read_bytes()).hexdigest(),'local_phase_reused':a.neo_only,'neo_inline_layout_and_metadata':True,'dial_metadata_and_volume':True,'rapid_volume_steps':True,'dial_press_and_touch_commands':True,'sleep_timer_cancel':True,'sleep_timer_pause_elapsed_seconds':elapsed,'private_mpris_and_network':True,'user_playback_touched':False},indent=2)+'\n')
   finally:
    if host:host.stop();host=None
    for i,f in enumerate(root.rglob('*.log')):shutil.copy2(f,output/f'plugin-{i}.log')
 finally:
  if host:host.stop()
  loop.quit();worker.join(timeout=2)
 print('PASS: multimedia dial metadata/volume/burst/input and real one-minute Sleep Timer on private MPRIS.')
if __name__=='__main__':main()
