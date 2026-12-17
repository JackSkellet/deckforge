#!/usr/bin/env python3
"""Real Chromium/AT-SPI controls in private DBus, Xvfb, HOME and network namespace."""
import argparse
import hashlib
import http.server
import json
import os
from pathlib import Path
import select
import shutil
import subprocess
import sys
import tempfile
import threading
import time

ROOT = Path(__file__).resolve().parents[1]
from system_interop import Host
HTML = '''<!doctype html><html lang="en"><title>Deckforge owned accessibility fixture</title><body>
<main id="controls"></main><textarea aria-label="Private fixture composer">Never read this text</textarea>
<script>
let signature='';
const emit=operation=>fetch('/action',{method:'POST',body:JSON.stringify({operation})});
async function update(){const state=await fetch('/state').then(r=>r.json()),key=JSON.stringify(state);if(key===signature)return;signature=key;
 const root=document.querySelector('#controls');root.replaceChildren();
 function button(name,operation,pressed){const b=document.createElement('button');b.setAttribute('aria-label',name);b.textContent=name;
  if(pressed!==undefined)b.setAttribute('aria-pressed',String(pressed));
  b.disabled=Boolean(state.disabled);b.onclick=()=>emit(operation);if(state.hidden)b.style.display='none';root.append(b);return b}
 button('Toggle bottom panel','bottom',state.bottom);button('Toggle side panel','review',state.review);
 for(const panel of ['bottom','review'])if(state[panel]){
  const trigger=button(panel==='bottom'?'Open bottom panel tab':'Open side panel tab','unused');trigger.id='launcher-'+panel;
  trigger.onclick=null;trigger.onpointerdown=()=>emit('menu-'+panel);
  trigger.setAttribute('aria-haspopup','menu');trigger.setAttribute('aria-expanded',String(state.menu===panel));
  if(state.menu===panel){trigger.setAttribute('aria-controls','owned-menu');
   const menu=document.createElement('div');menu.id='owned-menu';menu.setAttribute('role','menu');root.append(menu);
   for(const destination of panel==='bottom'?['terminal','files']:['browser']){
    const item=document.createElement('button');item.setAttribute('role','menuitem');
    const label=document.createElement('span');label.textContent=destination[0].toUpperCase()+destination.slice(1);item.append(label);
    const shortcut=document.createElement('kbd');shortcut.textContent=' Ctrl+T';item.append(shortcut);
    item.onclick=()=>emit('destination-'+destination);menu.append(item);
   }
  }
 }
 const tabs=document.createElement('div');tabs.setAttribute('role','tablist');tabs.setAttribute('aria-label','Task tabs');root.append(tabs);
 for(const tab of state.tabs||[]){const b=document.createElement('button');b.id='app-shell-tab-'+tab.id;b.setAttribute('role','tab');
  b.setAttribute('aria-selected',String(tab.id===state.selected));b.setAttribute('aria-controls','app-shell-tab-panel-'+tab.id);
  b.textContent='Private dynamic tab title';tabs.append(b);
  const panel=document.createElement('div');panel.id='app-shell-tab-panel-'+tab.id;panel.setAttribute('role','tabpanel');
  panel.setAttribute('aria-labelledby',b.id);if(tab.id!==state.selected)panel.style.display='none';root.append(panel);
 }
 const names={idle:'Dictate',starting:'Starting dictation; click to cancel',recording:'Stop dictation',transcribing:'Finishing dictation',preparing:'Preparing dictation',retry:'Retry dictation'};
 const name=state.foreign?'Dikter':names[state.dictation];
 const b=button(name,state.dictation==='recording'?'stop':'start');
 if(['starting','preparing','transcribing'].includes(state.dictation))b.setAttribute('aria-busy','true');
 if(['preparing','transcribing'].includes(state.dictation))b.disabled=true;
 if(state.duplicate)button(name,'duplicate');
 if(state.dictation==='recording')button('Transcribe and send','send');
}
update();setInterval(update,40);
</script></body></html>'''


def inside(args):
    subprocess.run(['ip', 'link', 'set', 'lo', 'up'], check=True)
    with tempfile.TemporaryDirectory(prefix='df-accessibility-') as directory:
        root = Path(directory)
        for name in ['HOME', 'XDG_CONFIG_HOME', 'XDG_DATA_HOME', 'XDG_STATE_HOME', 'XDG_CACHE_HOME', 'XDG_RUNTIME_DIR']:
            folder = root / name; folder.mkdir(mode=0o700); os.environ[name] = str(folder)
        os.environ.pop('WAYLAND_DISPLAY', None)
        os.environ.pop('DISPLAY', None)
        os.environ['AT_SPI_BUS_ADDRESS'] = os.environ['DBUS_SESSION_BUS_ADDRESS']
        os.environ['GTK_A11Y'] = 'atspi'
        os.environ['ACCESSIBILITY_ENABLED'] = '1'
        # DBus was created by the outer runner before this private HOME. Its
        # activation environment must also be private, not just its clients'.
        subprocess.run(['dbus-update-activation-environment', 'HOME', 'XDG_CONFIG_HOME', 'XDG_DATA_HOME',
                        'XDG_STATE_HOME', 'XDG_CACHE_HOME', 'XDG_RUNTIME_DIR', 'AT_SPI_BUS_ADDRESS',
                        'GTK_A11Y', 'ACCESSIBILITY_ENABLED'], check=True)
        state = {'dictation': 'idle', 'bottom': False, 'review': False, 'tabs': [], 'selected': None, 'menu': None}
        events = []
        focus_change = threading.Event()

        class Handler(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                content = json.dumps(state).encode() if self.path == '/state' else HTML.encode()
                self.send_response(200)
                self.send_header('Content-Type', 'application/json' if self.path == '/state' else 'text/html')
                self.end_headers(); self.wfile.write(content)
            def do_POST(self):
                operation = json.loads(self.rfile.read(int(self.headers['Content-Length'])))['operation']
                events.append(operation)
                if state.get('move_focus'):
                    focus_change.set()
                elif not state.get('inert'):
                    if operation in ['bottom', 'review']:
                        state[operation] = not state[operation]
                    elif operation == 'start':
                        state['dictation'] = 'starting'
                        threading.Timer(.18, lambda: state.update(dictation='recording')).start()
                    elif operation == 'stop':
                        state['dictation'] = 'transcribing'
                        threading.Timer(.18, lambda: state.update(dictation='idle')).start()
                    elif operation.startswith('menu-'):
                        state['menu'] = operation.removeprefix('menu-')
                    elif operation.startswith('destination-'):
                        destination = operation.removeprefix('destination-')
                        existing = next((tab for tab in state['tabs'] if tab.get('kind') == destination), None)
                        if destination != 'files' or existing is None:
                            existing = {'id': str(len(state['tabs']) + 1), 'kind': destination}
                            state['tabs'].append(existing)
                        state.update(selected=existing['id'], menu=None)
                self.send_response(204); self.end_headers()
            def log_message(self, *unused):
                pass

        server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        url = f'http://127.0.0.1:{server.server_port}/'
        logs = []
        processes = []
        host = None

        def start(command, log_name, **kwargs):
            log = (args.output / log_name).open('w'); logs.append(log)
            process = subprocess.Popen(command, stdout=log, stderr=log, **kwargs)
            processes.append(process)
            return process

        def browser(profile):
            return start(['/usr/bin/chromium', '--no-sandbox', '--no-first-run', '--no-default-browser-check',
                '--password-store=basic', '--disable-background-networking', '--disable-extensions', '--disable-gpu',
                '--ozone-platform=x11', '--force-renderer-accessibility', '--user-data-dir=' + str(root / profile),
                '--app=' + url], profile + '.log')

        def call(operation, **extra):
            result = subprocess.run(['/usr/bin/python3', str(ROOT / 'plugins/codex-linux/accessibility.py')],
                input=json.dumps({'operation': operation, **extra}), capture_output=True, text=True, timeout=9)
            assert result.returncode == 0, result.stderr[-1500:]
            return json.loads(result.stdout)

        def configure(**changes):
            state.update(changes)
            time.sleep(.15)

        try:
            read, write = os.pipe()
            start([str(ROOT / 'target/x11-layouts/tools/usr/bin/Xvfb'), '-displayfd', str(write), '-screen',
                   '0', '1100x800x24', '-nolisten', 'tcp', '-noreset'], 'display.log', pass_fds=(write,))
            os.close(write)
            assert select.select([read], [], [], 8)[0]
            os.environ['DISPLAY'] = ':' + os.read(read, 100).decode().strip(); os.close(read)
            subprocess.run(['dbus-update-activation-environment', 'DISPLAY'], check=True)
            registry = start(['/usr/lib/at-spi2-registryd'], 'registry.log')
            chrome = browser('profile')
            until = time.monotonic() + 12
            while time.monotonic() < until:
                try:
                    os.environ['CODEX_STREAM_DECK_APP_EXECUTABLE'] = str((Path('/proc') / str(chrome.pid) / 'exe').resolve(strict=True))
                    ready = call('status')
                    if ready['ok']:
                        break
                except (FileNotFoundError, json.JSONDecodeError):
                    pass
                time.sleep(.1)
            else:
                import gi
                gi.require_version('Atspi', '2.0')
                from gi.repository import Atspi
                Atspi.init()
                desktop = Atspi.get_desktop(0)
                info = {'expected_executable': os.environ['CODEX_STREAM_DECK_APP_EXECUTABLE'], 'apps': []}
                for i in range(desktop.get_child_count()):
                    app = desktop.get_child_at_index(i)
                    info['apps'].append({'pid': app.get_process_id(),
                        'exe': str((Path('/proc') / str(app.get_process_id()) / 'exe').resolve()),
                        'frames': [{'role': app.get_child_at_index(j).get_role_name(),
                            'states': [s.value_nick for s in app.get_child_at_index(j).get_state_set().get_states()]}
                            for j in range(app.get_child_count())]})
                (args.output / 'startup-failure.json').write_text(json.dumps(info, indent=2))
                raise AssertionError('Chromium did not expose fixture controls: ' + repr(ready))
            assert ready['state'] == 'idle' and ready['enabled']
            address = os.environ['AT_SPI_BUS_ADDRESS']
            os.environ['AT_SPI_BUS_ADDRESS'] = 'unix:path=' + str(root / 'absent-accessibility-bus')
            unavailable = call('status')
            assert not unavailable['ok'] and not unavailable['invoked']
            os.environ['AT_SPI_BUS_ADDRESS'] = address
            assert call('panel', target='bottom')['state'] == 'open'
            assert call('panel', target='bottom')['state'] == 'closed'
            assert call('panel', target='review')['state'] == 'open'
            for target in ['terminal', 'browser', 'files']:
                result = call('panel', target=target)
                if not result['ok']:
                    import importlib.util
                    spec = importlib.util.spec_from_file_location('a11y_debug', ROOT / 'plugins/codex-linux/accessibility.py')
                    module = importlib.util.module_from_spec(spec); spec.loader.exec_module(module)
                    controls = module.Controls()
                    nodes = controls.find(None, {module.Atspi.Role.PUSH_BUTTON, module.Atspi.Role.MENU_ITEM})
                    (args.output / 'control-actions.json').write_text(json.dumps([
                        {'name': node.get_name(), 'actions': [node.get_action_iface().get_action_name(i)
                            for i in range(node.get_action_iface().get_n_actions())]} for node, _ in nodes], indent=2))
                assert result['ok'] and result['confirmation'] == 'tab-transition', (target, result)
            assert call('panel', target='files')['confirmation'] == 'menu-dispatched'
            assert events.count('destination-terminal') == events.count('destination-browser') == 1
            assert len(state['tabs']) == 3
            assert call('start')['state'] == 'recording'
            assert call('stop')['state'] in ['transcribing', 'idle']
            time.sleep(.3)
            assert call('status')['state'] == 'idle'
            assert 'send' not in events and events.count('start') == events.count('stop') == 1
            if args.plugin:
                private = root / 'plugins' / args.plugin.name
                shutil.copytree(args.plugin, private)
                assert (private / 'bin/accessibility.py').read_bytes() == (ROOT / 'plugins/codex-linux/accessibility.py').read_bytes()
                for log in private.rglob('*.log'):
                    log.unlink()
                (root / 'owned-fixture').write_text('Isolated Codex/desktop services')
                for source, name in [('codex-app-server.mjs', 'codex'), ('codex-desktop-tool.mjs', 'desktop-tool')]:
                    shutil.copy2(ROOT / 'tests/fixtures' / source, root / name); (root / name).chmod(0o700)
                os.environ.update(CODEX_HOME=str(root), DECKFORGE_CODEX_FIXTURE=str(root),
                    CODEX_STREAM_DECK_LINUX_CLI=str(root / 'codex'),
                    CODEX_STREAM_DECK_XDG_MIME=str(root / 'desktop-tool'), CODEX_STREAM_DECK_XDG_OPEN=str(root / 'desktop-tool'))
                host = Host(ROOT / 'target/release/deckforge', [private], root / 'host-state', args.output / 'host.log').ready()
                host.wait(lambda s: any(p['id'] == 'com.elgato.openai-codex' and p['connected'] for p in s['plugins']), 'native Codex registration')
                def until(predicate, message):
                    limit = time.monotonic() + 12
                    while time.monotonic() < limit:
                        if predicate(): return
                        time.sleep(.05)
                    raise AssertionError(message)
                def key(index):
                    host.post({'command': 'input', 'event': 'keyDown', 'index': index})
                    host.post({'command': 'input', 'event': 'keyUp', 'index': index})
                host.post({'command': 'assign', 'controller': 'Keypad', 'index': 0, 'uuid': 'com.elgato.openai-codex.dictate'})
                started = events.count('start'); stopped = events.count('stop')
                key(0); until(lambda: events.count('start') == started + 1 and state['dictation'] == 'recording', 'original Dictate starts through AT-SPI')
                time.sleep(.3)
                key(0); until(lambda: events.count('stop') == stopped + 1 and state['dictation'] == 'idle', 'original Dictate stops without sending')
                time.sleep(.5)
                configure(disabled=True)
                before = len(events)
                key(0)
                until(lambda: any('Control result=failure action=dictate' in p.read_text() for p in private.rglob('*.log')), 'disabled control reports failure')
                assert len(events) == before
                configure(disabled=False)
                host.post({'command': 'assign', 'controller': 'Keypad', 'index': 1, 'uuid': 'com.elgato.openai-codex.toggle-panel'})
                def panel_slot():
                    return next(s for s in host.state()['slots'] if s['controller'] == 'Keypad' and s['index'] == 1)
                until(lambda: panel_slot()['settings'].get('actionContractVersion') == 1, 'panel contract migration')
                for target in ['bottom', 'review', 'terminal', 'files', 'browser']:
                    host.post({'command': 'settings', 'context': panel_slot()['context'],
                               'settings': {'actionContractVersion': 1, 'panelTarget': target}})
                    before = len(events); key(1)
                    expected_event = target if target in ['bottom', 'review'] else 'destination-' + target
                    until(lambda: expected_event in events[before:], 'original panel route: ' + target)
                    time.sleep(.4)
                assert not any('SDK command rejected' in line for line in host.state()['logs'])
                host.stop(); host = None
                (args.output / 'plugin.log').write_text('\n'.join(p.read_text() for p in private.rglob('*.log')))
            for changes in [{'disabled': True}, {'duplicate': True}, {'hidden': True}, {'foreign': True},
                            {'dictation': 'starting'}, {'dictation': 'transcribing'}, {'dictation': 'retry'}]:
                configure(disabled=False, duplicate=False, hidden=False, foreign=False, dictation='idle')
                configure(**changes)
                before = len(events); result = call('start')
                assert not result['ok'] and not result['invoked'], (changes, result)
                assert len(events) == before
            configure(dictation='idle', inert=True)
            before = len(events)
            timeout = call('panel', target='bottom')
            assert not timeout['ok'] and timeout['invoked'] and len(events) == before + 1
            expected = os.environ['CODEX_STREAM_DECK_APP_EXECUTABLE']
            os.environ['CODEX_STREAM_DECK_APP_EXECUTABLE'] = '/usr/bin/false'
            before = len(events)
            assert not call('start')['ok'] and len(events) == before
            os.environ['CODEX_STREAM_DECK_APP_EXECUTABLE'] = expected
            configure(inert=False, move_focus=True)
            with subprocess.Popen(['/usr/bin/python3', str(ROOT / 'plugins/codex-linux/accessibility.py')],
                    stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True) as changing:
                changing.stdin.write(json.dumps({'operation': 'panel', 'target': 'bottom'})); changing.stdin.close()
                assert focus_change.wait(timeout=4)
                other = browser('other-profile')
                changing.wait(timeout=8)
                result = json.loads(changing.stdout.read())
                assert not result['ok'] and result['invoked'] and 'window' in result['reason'], result
            proof = {'adapter_sha256': hashlib.sha256((ROOT / 'plugins/codex-linux/accessibility.py').read_bytes()).hexdigest(),
                'chromium_executable': expected, 'actual_atspi_process_and_frame_identity': True,
                'native_toggle_pressed_readback': True, 'dictation_start_stop_readback': True,
                'controlled_menu_destinations': True, 'stable_dom_tab_panel_linkage': True, 'files_singleton_dispatch': True,
                'send_never_invoked': 'send' not in events, 'disabled_duplicate_hidden_locale_busy_refused': True,
                'missing_readback_invoked_once': True, 'wrong_executable_refused': True,
                'focus_change_refused': True, 'private_dbus_x11_home_network': True,
                'unreachable_bus_returns_error_without_abort': True,
                'real_chatgpt_or_microphone_used': False}
            if args.plugin:
                proof.update(original_plugin_dictate_and_all_panel_targets=True,
                    plugin_backend_sha256=hashlib.sha256((args.plugin / 'bin/plugin.js').read_bytes()).hexdigest(),
                    node_bridge_sha256=hashlib.sha256((args.plugin / 'bin/accessibility.mjs').read_bytes()).hexdigest())
            (args.output / 'proof.json').write_text(json.dumps(proof, indent=2) + '\n')
        finally:
            (args.output / 'events.json').write_text(json.dumps(events))
            if host:
                host.stop()
                (args.output / 'plugin.log').write_text('\n'.join(p.read_text() for p in private.rglob('*.log')))
            for process in reversed(processes):
                if process.poll() is None:
                    process.terminate()
                    try:
                        process.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        process.kill(); process.wait()
            server.shutdown(); server.server_close()
            for log in logs:
                log.close()
    print('PASS: real Chromium AT-SPI start/stop/panel transitions and refusal paths. No ChatGPT, microphone or real desktop accessed.')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--inside', action='store_true')
    parser.add_argument('--plugin', type=Path)
    parser.add_argument('--output', type=Path, default=Path('target/codex-linux/a11y/interop'))
    args = parser.parse_args(); args.output = args.output.resolve(); args.output.mkdir(parents=True, exist_ok=True)
    if args.plugin: args.plugin = args.plugin.resolve()
    if args.inside:
        inside(args)
    else:
        (args.output / 'proof.json').unlink(missing_ok=True)
        def host_sockets():
            folder = Path('/run/user') / str(os.getuid()) / 'at-spi'
            return {str(p): (p.stat().st_ino, p.stat().st_mtime_ns) for p in folder.glob('bus_*')}
        before = host_sockets()
        subprocess.run(['unshare', '--user', '--map-root-user', '--net', '--', 'dbus-run-session', '--', sys.executable,
                        str(Path(__file__).resolve()), '--inside', '--output', str(args.output),
                        *(['--plugin', str(args.plugin)] if args.plugin else [])],
                       check=True, timeout=100, env={**os.environ, 'DECKFORGE_NODE20': shutil.which('node')})
        assert host_sockets() == before, 'Private fixture changed a host accessibility socket'
        proof = json.loads((args.output / 'proof.json').read_text())
        proof['host_accessibility_sockets_unchanged'] = True
        (args.output / 'proof.json').write_text(json.dumps(proof, indent=2) + '\n')


if __name__ == '__main__':
    main()
