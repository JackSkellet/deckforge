#!/usr/bin/env python3
"""Exercise the Linux controller against a real private D-Bus MPRIS service."""
import os
import json
import shutil
import hashlib
from pathlib import Path
import subprocess
import sys
import threading
import tempfile
import time
import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

PLAYER = 'org.mpris.MediaPlayer2.Player'
PROPS = 'org.freedesktop.DBus.Properties'

class Player(dbus.service.Object):
    def __init__(self, bus):
        self.name = dbus.service.BusName('org.mpris.MediaPlayer2.spotify', bus)
        super().__init__(bus, '/org/mpris/MediaPlayer2')
        self.values = {
            'PlaybackStatus': dbus.String('Paused'), 'Volume': dbus.Double(.5),
            'LoopStatus': dbus.String('None'), 'Shuffle': dbus.Boolean(False),
            'Position': dbus.Int64(12_000_000), 'CanControl': dbus.Boolean(True),
            'Metadata': dbus.Dictionary({'xesam:title': dbus.String('Fixture track'),
                'xesam:artist': dbus.Array(['Fixture artist'], signature='s'),
                'mpris:length': dbus.Int64(120_000_000),
                'xesam:url': dbus.String('spotify:track:fixture')}, signature='sv'),
        }
    @dbus.service.method(PROPS, in_signature='s', out_signature='a{sv}')
    def GetAll(self, interface):
        assert interface == PLAYER
        return self.values
    @dbus.service.method(PROPS, in_signature='ss', out_signature='v')
    def Get(self, interface, name):
        assert interface == PLAYER
        return self.values[name]
    @dbus.service.method(PROPS, in_signature='ssv')
    def Set(self, interface, name, value):
        assert interface == PLAYER
        self.values[name] = value
    @dbus.service.method(PLAYER)
    def PlayPause(self):
        self.values['PlaybackStatus'] = dbus.String('Playing' if self.values['PlaybackStatus'] == 'Paused' else 'Paused')
    @dbus.service.method(PLAYER, in_signature='x')
    def Seek(self, delta):
        self.values['Position'] = dbus.Int64(self.values['Position'] + delta)
    @dbus.service.method(PLAYER, in_signature='s')
    def OpenUri(self, uri):
        self.values['Metadata']['xesam:url'] = dbus.String(uri)


def main():
    if '--private-bus' not in sys.argv:
        return subprocess.call(['unshare', '--user', '--map-root-user', '--net', 'dbus-run-session', '--', sys.executable, __file__, '--private-bus', *sys.argv[1:]])
    subprocess.run(['ip','link','set','lo','up'],check=True)
    output=Path(sys.argv[sys.argv.index('--output')+1] if '--output' in sys.argv else 'target/plugin-compatibility/spotify-return-values').resolve();output.mkdir(parents=True,exist_ok=True);(output/'proof.json').unlink(missing_ok=True)
    DBusGMainLoop(set_as_default=True)
    bus = dbus.SessionBus()
    service = Player(bus)
    loop = GLib.MainLoop()
    worker = threading.Thread(target=loop.run, daemon=True)
    worker.start()
    try:
        result = subprocess.run(['node', '--input-type=module', '-e', r'''
import assert from 'node:assert/strict';
import {SpotifyLinuxController} from './plugins/spotify-linux/spotify-linux.mjs';
const player = new SpotifyLinuxController();
let state = await player.getState();
assert.equal(state.isRunning, true);
assert.equal(state.player.state, 'paused');
assert.equal(state.currentTrack.title, 'Fixture track');
assert.equal(state.currentTrack.artist, 'Fixture artist');
assert.equal(state.currentTrack.durationSeconds, 120);
assert.equal(state.player.positionSeconds, 12);
await player.playPause();
assert.equal(await player.getPlaybackState(), 'playing');
assert.equal(await player.setVolume(150), 100);
assert.equal(await player.getVolume(), 100);
assert.equal(await player.changeVolume(-25), 75);
assert.equal(await player.getVolume(), 75);
await assert.rejects(player.setVolume(NaN), /finite/);
await assert.rejects(player.changeVolume(Infinity), /finite/);
assert.equal(await player.getVolume(), 75);
await assert.rejects(player.skipBySeconds(Infinity), /safe number/);
await assert.rejects(player.skipBySeconds(1e20), /safe number/);
await player.setShuffling(true);
assert.equal(await player.isShuffleActive(), true);
await player.setRepeating('List');
assert.equal(await player.getAutoRepeatMode(), 'List');
assert.equal(await player.skipBySeconds(-2), 10);
assert.equal((await player.getState()).player.positionSeconds, 10);
await player.playSpotifyUri('spotify:track:second');
assert.equal((await player.getCurrentTrack()).uri, 'spotify:track:second');
assert.throws(() => player.playSpotifyUri('file:///tmp/not-music'));
const absent = new SpotifyLinuxController({service:'org.mpris.MediaPlayer2.absent'});
assert.equal((await absent.getState()).isRunning, false);
if (process.env.DECKFORGE_SPOTIFY_FIXTURE_BUNDLE) {
 const fs=await import('node:fs/promises'),vm=await import('node:vm');
 const source=await fs.readFile(process.env.DECKFORGE_SPOTIFY_FIXTURE_BUNDLE,'utf8');
 const begin=source.indexOf('async changeVolume(e,t){const i=Xb(this.state.player.volume,e);');
 const end=source.indexOf('async volume(e=5,t)',begin);
 assert(begin>=0 && end>begin);
 const methods=source.slice(begin,end);
 const events=[];
 const store=vm.runInNewContext('({'+methods.replace('}async skipBySeconds','},async skipBySeconds')+'})',{Xb:(v,d)=>v+d,jb:'state'});
 Object.assign(store,{router:player,state:{player:{volume:75,positionSeconds:10}},stateWillChange(){},emit(_,value){events.push(structuredClone(value))},logger:{info(){},error(e){throw Error(e)}}});
 await store.changeVolume(-5);assert.equal(store.state.player.volume,70);assert.equal(events.at(-1).player.volume,70);
 await store.skipBySeconds(3);assert.equal(store.state.player.positionSeconds,13);assert.equal(events.at(-1).player.positionSeconds,13);
}
console.log('PASS: real private D-Bus playback, metadata, volume, shuffle, repeat, seek, URI, absent-player handling');
'''], cwd=Path(__file__).resolve().parents[1], env={**os.environ, **({'DECKFORGE_SPOTIFY_FIXTURE_BUNDLE':str(Path(sys.argv[sys.argv.index('--plugin')+1]).resolve()/'bin/plugin.js')} if '--plugin' in sys.argv else {})})
        if result.returncode:
            return result.returncode
        if '--plugin' in sys.argv:
            from system_interop import Host
            plugin = Path(sys.argv[sys.argv.index('--plugin') + 1]).resolve()
            project = Path(__file__).resolve().parents[1]
            with tempfile.TemporaryDirectory(prefix='spotify-host-') as directory:
                root = Path(directory)
                private_plugin=root/'plugins'/plugin.name;shutil.copytree(plugin,private_plugin)
                shutil.copy2(project/'plugins/spotify-linux/spotify-linux.mjs',private_plugin/'bin/spotify-linux.mjs')
                saved_env=os.environ.copy()
                for node in (Path.home()/'.nvm/versions/node').glob('v*/bin/node'):
                    version=node.parent.parent.name.split('.')[0][1:];os.environ['DECKFORGE_NODE'+version]=str(node)
                os.environ['HOME']=str(root/'home')
                for key in ['XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_STATE_HOME','XDG_CACHE_HOME']:os.environ[key]=str(root/key)
                host = Host(project / 'target/release/deckforge', [private_plugin], root / 'state', root / 'host.log')
                try:
                    host.ready()
                    host.wait(lambda state: any(p['id'] == 'com.elgato.spotify' and p['connected'] for p in state['plugins']), 'Spotify registered')
                    host.post({'command': 'assign', 'controller': 'Keypad', 'index': 0, 'uuid': 'com.elgato.spotify.player-control'})
                    context = next(s['context'] for s in host.state()['slots'] if s['index'] == 0)
                    host.post({'command': 'settings', 'context': context, 'settings': {'multimediaCommand': 'togglePlayPause'}})
                    time.sleep(.5)
                    host.post({'command': 'input', 'event': 'keyDown', 'index': 0})
                    host.post({'command': 'input', 'event': 'keyUp', 'index': 0})
                    deadline = time.monotonic() + 5
                    while service.values['PlaybackStatus'] != 'Paused' and time.monotonic() < deadline:
                        time.sleep(.05)
                    assert service.values['PlaybackStatus'] == 'Paused', 'Original action failed to reach Linux MPRIS'
                    host.post({'command':'assign','controller':'Keypad','index':1,'uuid':'com.elgato.spotify.volume'})
                    volume_context=next(s['context'] for s in host.state()['slots'] if s['index']==1 and s['controller']=='Keypad')
                    host.post({'command':'settings','context':volume_context,'settings':{'volumeStep':5}})
                    time.sleep(.5)
                    for expected in [.75,.80]:
                        host.post({'command':'input','event':'keyDown','index':1});host.post({'command':'input','event':'keyUp','index':1})
                        deadline=time.monotonic()+5
                        while abs(float(service.values['Volume'])-expected)>.001 and time.monotonic()<deadline:time.sleep(.05)
                        assert abs(float(service.values['Volume'])-expected)<.001,'Original Volume action failed to accumulate numeric state'
                    print('PASS: original Spotify Playback and repeated Volume key actions reach private MPRIS')
                finally:
                    host.stop()
                    shutil.copy2(root/'host.log',output/'host.log')
                    os.environ.clear();os.environ.update(saved_env)
        proof={'shim_sha256':hashlib.sha256((Path(__file__).resolve().parents[1]/'plugins/spotify-linux/spotify-linux.mjs').read_bytes()).hexdigest(),'private_dbus':True,'network_namespace':True,'numeric_volume_seek_returns':True,'invalid_numeric_inputs_rejected':True,'vendor_state_consumer': '--plugin' in sys.argv,'real_host_playback_volume': '--plugin' in sys.argv,'live_spotify_accessed':False}
        if '--plugin' in sys.argv:proof['vendor_bundle_sha256']=hashlib.sha256((plugin/'bin/plugin.js').read_bytes()).hexdigest()
        (output/'proof.json').write_text(json.dumps(proof,indent=2)+'\n')
        return 0
    finally:
        loop.quit()
        worker.join(timeout=2)

if __name__ == '__main__':
    raise SystemExit(main())
