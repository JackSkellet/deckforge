#!/usr/bin/env python3
"""Original Brightness actions through the host with process-level simulated DDC."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import select
import shutil
import subprocess
import sys
import tempfile
import time
from system_interop import Host

ROOT = Path(__file__).resolve().parents[1]
ID = 'co.raphii.streamdeck-display-brightness'
PI_DRIVER = r'''<script>
(async()=>{
 const pause=ms=>new Promise(r=>setTimeout(r,ms));
 const until=async fn=>{for(let i=0;i<200;i++){const value=fn();if(value)return value;await pause(50)}throw Error('PI control timeout')};
 const report=message=>window.streamDeck.send({event:'logMessage',context:window.streamDeck.uuid,payload:{message}});
 try{
  await until(()=>window.streamDeck&&document.querySelectorAll('.monitor-name').length===2);
  if([...document.querySelectorAll('.monitor-backend')].some(e=>e.textContent!=='ddcutil'))throw Error('Unexpected backend');
  const boxes=()=>[...document.querySelectorAll('input[type=checkbox]')];
  if(boxes().length!==2)throw Error('Both monitors must have selectable controls');
  for(let index=0;index<2;index++){if(!boxes()[index].checked)boxes()[index].click();await pause(100)}
  if(!boxes().every(box=>box.checked))throw Error('Monitor checkbox selection lost');
  const mode=document.querySelector('#operation-mode');
  if(mode){mode.value='set';mode.dispatchEvent(new Event('change',{bubbles:true}));await pause(100);
   const range=await until(()=>document.querySelector('#set-value-container input[type=range]'));
   range.value='75';range.dispatchEvent(new Event('input',{bubbles:true}));await pause(100)}
  report('BRIGHTNESS_PI_OK __NAME__');
 }catch(error){await until(()=>window.streamDeck);report('BRIGHTNESS_PI_FAIL '+String(error))}
})();
</script>'''


def inside(args):
    subprocess.run(['ip', 'link', 'set', 'lo', 'up'], check=True)
    spec = importlib.util.spec_from_file_location('brightness_patch', ROOT / 'scripts/patch-brightness-linux.py')
    patcher = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(patcher)
    with tempfile.TemporaryDirectory(prefix='deckforge-brightness-') as temporary:
        root = Path(temporary)
        plugin = root / 'plugins' / args.plugin.name
        shutil.copytree(args.plugin, plugin)
        backup = patcher.patch(plugin, args.reference_app)
        assert patcher.digest(backup / 'bin/plugin.js') == patcher.ORIGINAL
        assert patcher.patch(plugin, args.reference_app) is None
        for ui in (args.plugin / 'ui').rglob('*'):
            if ui.is_file():
                assert ui.read_bytes() == (plugin / ui.relative_to(args.plugin)).read_bytes()
        for log in plugin.rglob('*.log'):
            log.unlink()
        for key in ['HOME', 'XDG_CONFIG_HOME', 'XDG_DATA_HOME', 'XDG_STATE_HOME', 'XDG_CACHE_HOME', 'XDG_RUNTIME_DIR']:
            directory = root / key
            directory.mkdir(mode=0o700)
            os.environ[key] = str(directory)
        os.environ.pop('DISPLAY', None)
        os.environ.pop('WAYLAND_DISPLAY', None)
        os.environ['DBUS_SESSION_BUS_ADDRESS'] = 'unix:path=' + str(root / 'absent-bus')
        for name in ['brightness-button', 'contrast-button', 'brightness-dial']:
            html = plugin / 'ui' / (name + '-pi.html')
            html.write_text(html.read_text().replace('</body>', PI_DRIVER.replace('__NAME__', name) + '</body>'))
        fixture = root / 'ddc'
        setup = json.loads(subprocess.check_output(['/usr/bin/node', str(ROOT / 'tests/brightness_ddcutil_test.mjs'), '--setup', str(fixture)]))
        os.environ.update(DECKFORGE_DDC_FIXTURE=str(fixture),
                          DECKFORGE_BRIGHTNESS_DDCUTIL=setup['binary'],
                          DECKFORGE_BRIGHTNESS_DRM_ROOT=setup['drmRoot'])
        ids = setup['ids']
        host = None
        read, write = os.pipe()
        display_log = (args.output / 'xvfb.log').open('w')
        display = subprocess.Popen([str(ROOT / 'target/x11-layouts/tools/usr/bin/Xvfb'),
            '-displayfd', str(write), '-screen', '0', '1280x900x24', '-nolisten', 'tcp', '-noreset'],
            pass_fds=(write,), stdout=display_log, stderr=display_log)
        os.close(write)
        assert select.select([read], [], [], 8)[0], 'private Xvfb startup'
        os.environ['DISPLAY'] = ':' + os.read(read, 100).decode().strip()
        os.close(read)
        os.environ['GDK_BACKEND'] = 'x11'

        def until(predicate, description, seconds=10):
            deadline = time.monotonic() + seconds
            while time.monotonic() < deadline:
                if predicate():
                    return
                time.sleep(.04)
            raise AssertionError(description)

        def calls():
            return [json.loads(line) for line in (fixture / 'calls.jsonl').read_text().splitlines()]

        def writes():
            return [call for call in calls() if call['phase'] == 'write']

        def value(bus, code):
            file = fixture / f'{bus}-{code}.txt'
            return int(file.read_text()) if file.exists() else None

        def selected(index=0, controller='Keypad'):
            return next(s for s in host.state()['slots'] if s['index'] == index and s['controller'] == controller)

        def assign(action, settings, index=0, controller='Keypad'):
            host.post({'command': 'assign', 'uuid': ID + '.' + action, 'controller': controller, 'index': index})
            host.post({'command': 'settings', 'context': selected(index, controller)['context'], 'settings': settings})

        def event(name, index=0, **extra):
            host.post({'command': 'input', 'event': name, 'index': index, **extra})

        def key(index=0):
            event('keyDown', index)
            event('keyUp', index)

        def logs():
            return '\n'.join(p.read_text() for p in plugin.rglob('*.log'))

        try:
            host = Host(ROOT / 'target/release/deckforge', [plugin], root / 'state', args.output / 'host.log').ready()
            host.wait(lambda s: any(p['id'] == ID and p['connected'] for p in s['plugins']), 'Brightness registration')
            until(lambda: 'Monitor manager initialized' in logs(), 'monitor initialization')
            for action, name, index, controller in [
                ('button', 'brightness-button', 0, 'Keypad'),
                ('contrast-button', 'contrast-button', 1, 'Keypad'),
                ('dial', 'brightness-dial', 0, 'Encoder')]:
                assign(action, {'selectedMonitors': []}, index=index, controller=controller)
                context = selected(index, controller)['context']
                host.post({'command': 'open_inspector', 'context': context})
                until(lambda: any('BRIGHTNESS_PI_OK ' + name in line for line in host.state()['logs']),
                      'original native property inspector controls: ' + name, seconds=20)
                assert sorted(selected(index, controller)['settings']['selectedMonitors']) == sorted(ids)
                if controller == 'Keypad':
                    assert selected(index, controller)['settings']['setValue'] == 75
                host.post({'command': 'close_inspector', 'context': context})
            assign('button', {'selectedMonitors': [ids[0]], 'operationMode': 'set', 'setValue': 75})
            assign('contrast-button', {'selectedMonitors': [ids[1]], 'operationMode': 'set', 'setValue': 50}, index=1)
            assign('dial', {'selectedMonitors': ids, 'stepSize': 5, 'controlMode': 'brightness'}, controller='Encoder')
            until(lambda: all(any(c['command'] == 'getvcp' and c['bus'] == bus and c['args'][1] == '12' for c in calls()) for bus in [7, 8]), 'contrast polls')
            assert not writes(), 'startup or assigning actions changed a monitor'
            key()
            until(lambda: value(7, '10') == 750, 'brightness button raw maximum scaling')
            key(1)
            until(lambda: value(8, '12') == 50, 'contrast button routing')
            event('dialRotate', ticks=1)
            until(lambda: value(7, '10') == 550 and value(8, '10') == 550, 'dial group brightness')
            event('dialDown'); event('dialUp')
            until(lambda: selected(0, 'Encoder')['settings'].get('controlMode') == 'contrast', 'dial switches to contrast')
            event('touchTap', x=100, y=40, hold=False)
            until(lambda: value(7, '12') == 100 and value(8, '12') == 100, 'touch sets contrast maximum')
            event('touchTap', x=100, y=40, hold=True)
            until(lambda: value(7, '12') == 0 and value(8, '12') == 0, 'held touch sets contrast zero')
            event('dialRotate', ticks=2)
            until(lambda: value(7, '12') == 10 and value(8, '12') == 10, 'dial rotates contrast')
            assert not any('SDK command rejected' in line for line in host.state()['logs'])
            assert 'WinAPI' not in logs() and 'Cannot find module' not in logs()
            settings = selected(0, 'Encoder')['settings']
            # Let the vendor's bounded enforcement settle before checking restart.
            time.sleep(3)
            host.stop()
            before = len(writes())
            host = Host(ROOT / 'target/release/deckforge', [plugin], root / 'state', args.output / 'restart.log').ready()
            host.wait(lambda s: any(p['id'] == ID and p['connected'] for p in s['plugins']), 'restart registration')
            assert selected(0, 'Encoder')['settings'] == settings
            time.sleep(.5)
            assert len(writes()) == before, 'restart unexpectedly wrote monitor values'
            event('touchTap', x=100, y=40, hold=False)
            until(lambda: value(7, '12') == 100 and value(8, '12') == 100, 'restored dial selection operates')
            proof = {'host_sha256': patcher.digest(ROOT / 'target/release/deckforge'),
                     'original_sha256': patcher.ORIGINAL,
                     'patched_sha256': patcher.digest(plugin / 'bin/plugin.js'),
                     'adapter_sha256': patcher.digest(plugin / 'bin/ddcutil.mjs'),
                     'action_count': 3, 'both_no_serial_monitors_retained': True,
                     'brightness_button_scaled_maximum_1000': True, 'contrast_button': True,
                     'dial_brightness_and_contrast': True, 'touch_and_hold': True,
                     'settings_and_selection_survive_restart': True,
                     'startup_and_restart_no_writes': True, 'original_inspectors_unchanged': True,
                     'native_inspectors_clicked': True, 'real_monitor_access': False,
                     'network_namespace': True, 'usb_used': False}
            (args.output / 'proof.json').write_text(json.dumps(proof, indent=2) + '\n')
        finally:
            if host:
                host.stop()
            display.terminate()
            display.wait(timeout=5)
            display_log.close()
            (args.output / 'plugin.log').write_text(logs())
    print('PASS: original brightness/contrast buttons, multi-monitor dial, touch, hold and restart through Deckforge. Simulated monitors only.')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--plugin', type=Path, required=True)
    parser.add_argument('--reference-app', type=Path, required=True)
    parser.add_argument('--output', type=Path, default=Path('target/brightness-linux/interop'))
    parser.add_argument('--inside', action='store_true')
    args = parser.parse_args()
    for key in ['plugin', 'reference_app', 'output']:
        setattr(args, key, getattr(args, key).resolve())
    args.output.mkdir(parents=True, exist_ok=True)
    if args.inside:
        inside(args)
    else:
        (args.output / 'proof.json').unlink(missing_ok=True)
        env = {**os.environ, 'DECKFORGE_NODE20': shutil.which('node'), 'DECKFORGE_NODE24': '/usr/bin/node'}
        subprocess.run(['unshare', '--user', '--map-root-user', '--net', '--', sys.executable,
            str(Path(__file__).resolve()), '--inside', '--plugin', str(args.plugin),
            '--reference-app', str(args.reference_app), '--output', str(args.output)], check=True, env=env, timeout=120)


if __name__ == '__main__':
    main()
