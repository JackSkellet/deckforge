#!/usr/bin/env python3
"""Bounded crash recovery with owned Node children and two simulated decks."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time

from plugin_runtime_interop import JS, fixture, plugin_state, rows, wait
from plugin_enable_interop import reject_old_registration
from multi_device_interop import assign, inspect, post
from sample_interop import COUNTER_LOCK_SHA256
from system_interop import Host


def main():
    project = Path(__file__).resolve().parents[1]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, default=project/'target/release/deckforge')
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--inside', action='store_true')
    args = parser.parse_args()
    binary, output = args.binary.resolve(), args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    if not args.inside:
        subprocess.run(['unshare', '--user', '--map-root-user', '--net', '--', sys.executable,
                        str(Path(__file__).resolve()), '--inside', '--binary', str(binary),
                        '--output', str(output)], check=True)
        return
    subprocess.run(['ip', 'link', 'set', 'lo', 'up'], check=True)
    sample = project.parent/'evidence/official-samples/counter'
    assert hashlib.sha256((sample/'package-lock.json').read_bytes()).hexdigest() == COUNTER_LOCK_SHA256
    report = {'binary_sha256': hashlib.sha256(binary.read_bytes()).hexdigest(),
              'private_network_and_state': True, 'usb_access': False}
    with tempfile.TemporaryDirectory(prefix='deckforge-plugin-recovery-') as directory:
        root = Path(directory)
        for key in ['HOME', 'XDG_CONFIG_HOME', 'XDG_DATA_HOME', 'XDG_STATE_HOME', 'XDG_CACHE_HOME']:
            path = root/key
            path.mkdir(mode=0o700)
            os.environ[key] = str(path)
        os.environ['DBUS_SESSION_BUS_ADDRESS'] = 'unix:path='+str(root/'absent-bus')
        proof, mode = root/'events.jsonl', root/'mode'
        mode.write_text('stable')
        source = JS.replace('__ROOT__', json.dumps(str(sample/'package.json'))).replace('__PROOF__', json.dumps(str(proof)))
        source = source.replace("import{appendFileSync}from'node:fs'", "import{appendFileSync,readFileSync}from'node:fs'")
        source = source.replace("const ws=new WebSocket", "record('boot',{at:Date.now()});if(readFileSync("+json.dumps(str(mode))+",'utf8')==='crash')process.exit(23);\nconst ws=new WebSocket")
        source = source.replace("record(m.event,{context:m.context,payload:m.payload});", "record(m.event,{context:m.context,payload:m.payload});if(m.event==='didReceiveSettings'&&m.payload?.settings?.seedGlobal)ws.send(JSON.stringify({event:'setGlobalSettings',context:args['-pluginUUID'],payload:{preserved:42}}));")
        flaky, identifier, _ = fixture(root, 'recover', source)
        healthy, healthy_id, _ = fixture(root, 'healthy', JS.replace('__ROOT__', json.dumps(str(sample/'package.json'))).replace('__PROOF__', json.dumps(str(root/'healthy.jsonl'))))
        host = Host(binary, [flaky, healthy], root/'state', output/'host.log').ready()
        try:
            host.wait(lambda s: all(p['connected'] for p in s['plugins']), 'Both plugins register')
            healthy_pid = plugin_state(host, healthy_id)['pid']
            first = host.state()['device']
            host.post({'command':'device_add', 'device':'recovery-mini', 'model':'mini'})
            contexts = {device: assign(host, device, 0, identifier+'.action', {'kept':device, 'seedGlobal':True})
                        for device in [first, 'recovery-mini']}
            wait(lambda: json.loads((root/'state/session.json').read_text()).get('globals', {}).get(identifier) == {'preserved':42}, 'Global seed persisted')
            for device in contexts:
                post(host, device, 'input', event='keyDown', index=0)
            pid = plugin_state(host, identifier)['pid']
            old_launch = next(r['launch'] for r in rows(proof) if r['kind']=='registered' and r['pid']==pid)
            os.kill(pid, signal.SIGKILL)
            wait(lambda: plugin_state(host, identifier)['status']=='retrying', 'Crash recovery scheduled')
            assert plugin_state(host, identifier)['retry_attempts']==1
            reject_old_registration(host, sample, old_launch)
            wait(lambda: plugin_state(host, identifier)['connected'], 'Automatic restart connected')
            replacement = plugin_state(host, identifier)['pid']
            assert replacement != pid and not Path(f'/proc/{pid}').exists()
            for device, context in contexts.items():
                slot = next(s for s in inspect(host, device)['slots'] if s['context']==context)
                assert slot['settings']=={'kept':device, 'seedGlobal':True}
                wait(lambda: any(r['pid']==replacement and r['kind']=='willAppear' and r.get('context')==context for r in rows(proof)), 'Reappearance on each device')
                post(host, device, 'input', event='keyUp', index=0)
            time.sleep(.25)
            assert not any(r['pid']==replacement and r['kind']=='keyUp' for r in rows(proof)), 'Old held input reached replacement'
            wait(lambda: any(r['pid']==replacement and r['kind']=='didReceiveGlobalSettings' and r.get('payload',{}).get('settings')=={'preserved':42} for r in rows(proof)), 'Globals restored')
            assert plugin_state(host, healthy_id)['pid']==healthy_pid
            report['automatic_recovery_settings_globals_two_devices_stale_registration_and_held_release'] = True

            # Disable must cancel a pending recovery before it can spawn.
            os.kill(replacement, signal.SIGKILL)
            wait(lambda: plugin_state(host, identifier)['status']=='retrying', 'Second crash scheduled')
            boots = len([r for r in rows(proof) if r['kind']=='boot'])
            host.post({'command':'plugin_enabled', 'id':identifier, 'enabled':False, 'expected_enabled':True})
            time.sleep(2.4)
            assert plugin_state(host, identifier)['status']=='disabled'
            assert len([r for r in rows(proof) if r['kind']=='boot'])==boots
            host.post({'command':'plugin_enabled', 'id':identifier, 'enabled':True, 'expected_enabled':False})
            wait(lambda: plugin_state(host, identifier)['connected'], 'Enable starts fresh')
            assert plugin_state(host, identifier)['retry_attempts']==0
            report['disable_cancels_pending_retry'] = True

            # Startup crashes get exactly three delayed retries, then remain failed.
            mode.write_text('crash')
            offset = len([r for r in rows(proof) if r['kind']=='boot'])
            host.post({'command':'restart_plugin', 'id':identifier})
            wait(lambda: plugin_state(host, identifier)['status']=='failed', 'Crash loop stopped')
            state = plugin_state(host, identifier)
            assert state['retry_attempts']==3 and state['retry_in_seconds'] is None and state['pid'] is None
            assert '3 attempts' in state['error']
            boot_rows = [r for r in rows(proof) if r['kind']=='boot'][offset:]
            assert len(boot_rows)==4, boot_rows
            delays = [(b['at']-a['at'])/1000 for a,b in zip(boot_rows,boot_rows[1:])]
            assert all(observed >= minimum for observed,minimum in zip(delays,[1,2,4])), delays
            assert plugin_state(host, healthy_id)['pid']==healthy_pid
            report['crash_loop_retries'] = {'launches':4, 'delays_seconds':delays, 'stopped':True}

            # Manual Restart clears exhaustion; shutdown cancels another pending retry.
            mode.write_text('stable')
            host.post({'command':'restart_plugin', 'id':identifier})
            wait(lambda: plugin_state(host, identifier)['connected'], 'Manual repair after exhaustion')
            assert plugin_state(host, identifier)['retry_attempts']==0
            os.kill(plugin_state(host, identifier)['pid'], signal.SIGKILL)
            wait(lambda: plugin_state(host, identifier)['status']=='retrying', 'Final retry scheduled')
            boots = len([r for r in rows(proof) if r['kind']=='boot'])
            host.stop()
            time.sleep(1.4)
            assert len([r for r in rows(proof) if r['kind']=='boot'])==boots
            assert not Path(f'/proc/{healthy_pid}').exists()
            report['manual_restart_resets_budget_and_shutdown_cancels_retry'] = True
        finally:
            host.stop()
    report['ok'] = True
    (output/'proof.json').write_text(json.dumps(report, indent=2)+'\n')
    print('PASS: automatic recovery, preserved two-device settings/globals, stale registration/held input rejection, retry bounds, disable/manual restart/shutdown and unaffected peer process.')


if __name__=='__main__':
    main()
