#!/usr/bin/env python3
"""Complete staged Codex plugin against owned Unix IPC and stdio app-server fixtures."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import select
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import time
from system_interop import Host

ROOT = Path(__file__).resolve().parents[1]
ID = 'com.elgato.openai-codex'
TASK = '11111111-2222-4333-8444-555555555555'
PI_DRIVER = r'''<script>
(async()=>{
 const pause=ms=>new Promise(r=>setTimeout(r,ms));
 const until=async fn=>{for(let i=0;i<200;i++){const value=fn();if(value)return value;await pause(50)}throw Error('Catalog control timed out')};
 const report=message=>websocket.send(JSON.stringify({event:'logMessage',context,payload:{message}}));
 try{
  await until(()=>typeof websocket!=='undefined'&&websocket.readyState===1);
  const kind=slug(),key=kind==='model'?'model':'skillId';
  const value=kind==='model'?'fixture-model-2':'fixture-skill';
  const control=await until(()=>{const e=document.querySelector('#field-'+key);return e&&!e.disabled&&e.querySelector('option[value="'+value+'"]')&&e});
  control.value=value;control.dispatchEvent(new CustomEvent('valuechange',{bubbles:true}));
  await pause(400);
  report('CODEX_PI_OK '+kind);
 }catch(error){await until(()=>typeof websocket!=='undefined'&&websocket.readyState===1);report('CODEX_PI_FAIL '+String(error))}
})();
</script>'''


class DesktopFixture:
    def __init__(self, root, actions=False):
        self.root = root
        self.messages = []
        self.clients = []
        self.connections = 0
        self.errors = []
        self.actions = actions
        self.revision = 1
        self.runtime_status = 'idle'
        self.unread = False
        self.confirm = True
        self.route_confirm = True
        self.route_confirmations = 0
        self.thread_settings = {'model': 'fixture-model', 'effort': 'medium', 'serviceTier': None}
        self.send_lock = threading.Lock()
        self.stop = threading.Event()
        self.server = socket.socket(socket.AF_UNIX)
        self.endpoint = root / 'ipc/ipc.sock'
        self.endpoint.parent.mkdir(mode=0o700)
        self.server.bind(str(self.endpoint))
        self.endpoint.chmod(0o640)  # Begin unsafe; plugin must not connect.
        self.server.listen()
        self.server.settimeout(.2)
        self.worker = threading.Thread(target=self.serve, daemon=True)
        self.worker.start()

    def send(self, client, message):
        body = json.dumps(message).encode()
        frame = struct.pack('<I', len(body)) + body
        # Real transport must handle fragmented headers and JSON bodies.
        with self.send_lock:
            for part in [frame[:2], frame[2:13], frame[13:]]:
                client.sendall(part)

    def snapshot(self, client):
        self.send(client, {'type': 'broadcast', 'sourceClientId': 'fixture-owner', 'version': 11,
            'method': 'thread-stream-state-changed', 'params': {
                'conversationId': TASK, 'hostId': 'local',
                'change': {'type': 'snapshot', 'revision': self.revision, 'conversationState': {
                    'title': 'Fixture chat', 'threadRuntimeStatus': {'type': self.runtime_status}, 'hasUnreadTurn': self.unread,
                    'cwd': str(self.root), 'latestModel': self.thread_settings['model'],
                    'latestReasoningEffort': self.thread_settings['effort'],
                    'latestThreadSettings': self.thread_settings,
                    'serviceTier': self.thread_settings['serviceTier'], 'requests': []}}}})

    def serve(self):
        while not self.stop.is_set():
            try:
                client, _ = self.server.accept()
            except socket.timeout:
                continue
            except OSError:
                break
            self.connections += 1
            self.clients.append(client)
            threading.Thread(target=self.connection, args=(client,), daemon=True).start()

    def connection(self, client):
        buffer = b''
        try:
            while not self.stop.is_set():
                chunk = client.recv(65536)
                if not chunk:
                    return
                buffer += chunk
                while len(buffer) >= 4:
                    size = struct.unpack('<I', buffer[:4])[0]
                    assert 0 < size < 1024 * 1024
                    if len(buffer) < size + 4:
                        break
                    message = json.loads(buffer[4:size + 4])
                    buffer = buffer[size + 4:]
                    self.messages.append(message)
                    if message['type'] == 'request':
                        method = message['method']
                        response = {'type': 'response', 'requestId': message['requestId'], 'method': method,
                                    'handledByClientId': 'fixture-owner'}
                        if method == 'initialize':
                            assert message['version'] == 0 and message['params']['clientType'] == 'codex-stream-deck'
                            self.send(client, {**response, 'resultType': 'success', 'result': {'clientId': 'fixture-plugin'}})
                            time.sleep(.1)
                            self.snapshot(client)
                        elif self.actions and method in ['thread-follower-start-turn', 'thread-follower-steer-turn', 'thread-follower-interrupt-turn', 'thread-follower-update-thread-settings']:
                            assert message['params']['conversationId'] == TASK
                            assert message.get('targetClientId') == 'fixture-owner'
                            self.send(client, {**response, 'resultType': 'success', 'result': {}})
                            if self.confirm:
                                if method.endswith('update-thread-settings'):
                                    self.thread_settings.update(message['params']['threadSettings'])
                                else:
                                    self.runtime_status = 'idle' if method.endswith('interrupt-turn') else 'active'
                                self.revision += 1
                                self.snapshot(client)
                        else:
                            self.send(client, {**response, 'resultType': 'error', 'error': 'fixture-unsupported-method'})
                    elif message['type'] == 'broadcast' and message.get('method') == 'thread-stream-following-status-requested':
                        assert message['params'] == {'conversationId': TASK, 'hostId': 'local'}
                        assert message['targetClientIds'] == ['fixture-owner']
                        if self.route_confirm:
                            self.route_confirmations += 1
                            self.send(client, {'type': 'broadcast', 'sourceClientId': 'fixture-owner', 'version': 1,
                                'method': 'thread-stream-following-changed',
                                'params': {'conversationId': TASK, 'hostId': 'local', 'following': True}})
        except (BrokenPipeError, ConnectionResetError, OSError):
            pass
        except BaseException as error:
            self.errors.append(str(error))

    def disconnect(self):
        for client in self.clients:
            try:
                client.shutdown(socket.SHUT_RDWR)
                client.close()
            except OSError:
                pass
        self.clients.clear()

    def close(self):
        self.stop.set()
        self.disconnect()
        self.server.close()
        self.worker.join(timeout=2)


def inside(args):
    subprocess.run(['ip', 'link', 'set', 'lo', 'up'], check=True)
    with tempfile.TemporaryDirectory(prefix='df-codex-') as temporary:
        root = Path(temporary)
        (root / 'owned-fixture').write_text('Synthetic app only')
        plugin = root / 'plugins' / args.plugin.name
        shutil.copytree(args.plugin, plugin)
        for log in plugin.rglob('*.log'):
            log.unlink()
        executable = root / 'codex'
        shutil.copy2(ROOT / 'tests/fixtures/codex-app-server.mjs', executable)
        executable.chmod(0o700)
        desktop_tool = root / 'desktop-tool'
        shutil.copy2(ROOT / 'tests/fixtures/codex-desktop-tool.mjs', desktop_tool)
        desktop_tool.chmod(0o700)
        for key in ['HOME', 'XDG_CONFIG_HOME', 'XDG_DATA_HOME', 'XDG_STATE_HOME', 'XDG_CACHE_HOME', 'XDG_RUNTIME_DIR']:
            directory = root / key
            directory.mkdir(mode=0o700)
            os.environ[key] = str(directory)
        os.environ.update(CODEX_HOME=str(root), CODEX_STREAM_DECK_LINUX_CLI=str(executable),
                          DECKFORGE_CODEX_FIXTURE=str(root), DBUS_SESSION_BUS_ADDRESS='unix:path=' + str(root / 'absent-bus'),
                          CODEX_STREAM_DECK_XDG_MIME=str(desktop_tool), CODEX_STREAM_DECK_XDG_OPEN=str(desktop_tool))
        for key in ['DISPLAY', 'WAYLAND_DISPLAY', 'CODEX_STREAM_DECK_MOCK_OFFLINE']:
            os.environ.pop(key, None)
        desktop = DesktopFixture(root, actions=args.actions)
        host = None
        display = None
        display_log = None
        if args.inspectors:
            html = plugin / 'ui/property-inspector.html'
            html.write_text(html.read_text().replace('</body>', PI_DRIVER + '</body>'))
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

        def until(predicate, description, seconds=12):
            deadline = time.monotonic() + seconds
            while time.monotonic() < deadline:
                assert not desktop.errors, desktop.errors
                if predicate():
                    return
                time.sleep(.05)
            raise AssertionError(description)

        def cli():
            file = root / 'cli.jsonl'
            return [json.loads(line) for line in file.read_text().splitlines()] if file.exists() else []

        def routes():
            file = root / 'desktop.jsonl'
            return [json.loads(line)['uri'] for line in file.read_text().splitlines()] if file.exists() else []

        try:
            host = Host(ROOT / 'target/release/deckforge', [plugin], root / 'state', args.output / 'host.log').ready()
            host.wait(lambda s: any(p['id'] == ID and p['connected'] for p in s['plugins']), 'Codex plugin registered')
            for index, action in enumerate(['task-selector', 'usage', 'model', 'run-skill']):
                host.post({'command': 'assign', 'controller': 'Keypad', 'index': index, 'uuid': ID + '.' + action})
            time.sleep(.7)
            assert desktop.connections == 0, 'unsafe socket was contacted'
            desktop.endpoint.chmod(0o600)
            until(lambda: any(m.get('method') == 'initialize' for m in desktop.messages), 'Linux IPC initialization')
            until(lambda: {'initialize', 'initialized', 'thread/list', 'account/rateLimits/read'}.issubset(
                {m['method'] for m in cli()}), 'Linux CLI initialization, catalog and usage requests')
            until(lambda: any(m.get('method') == 'model/list' for m in cli()), 'Linux model catalog')
            initializations = sum(m.get('method') == 'initialize' for m in desktop.messages)
            desktop.disconnect()
            until(lambda: sum(m.get('method') == 'initialize' for m in desktop.messages) > initializations,
                  'Linux IPC reconnect')
            if args.actions:
                def selected(index):
                    return next(s for s in host.state()['slots'] if s['controller'] == 'Keypad' and s['index'] == index)
                def key(index):
                    host.post({'command': 'input', 'event': 'keyDown', 'index': index})
                    host.post({'command': 'input', 'event': 'keyUp', 'index': index})
                def count(method):
                    return sum(m.get('method') == method for m in desktop.messages)
                usage_before = sum(m['method'] == 'account/rateLimits/read' for m in cli())
                key(1)
                until(lambda: sum(m['method'] == 'account/rateLimits/read' for m in cli()) > usage_before,
                      'Usage key refreshes synthetic rate limits')
                for index, action, prompt in [(4, 'send-prompt', 'Isolated send fixture'), (5, 'steer', 'Isolated steer fixture'), (6, 'interrupt', None)]:
                    host.post({'command': 'assign', 'controller': 'Keypad', 'index': index, 'uuid': ID + '.' + action})
                    if prompt:
                        until(lambda: selected(index)['settings'].get('actionContractVersion') == 1,
                              'vendor action contract migration')
                    settings = {'actionContractVersion': 1, **({'prompt': prompt} if prompt else {})}
                    host.post({'command': 'settings', 'context': selected(index)['context'], 'settings': settings})
                # Activity selects its rendered synthetic chat. Its separate URI
                # opener is still unavailable on Linux at this stage.
                time.sleep(.5)
                key(0)
                until(lambda: desktop.route_confirmations == 1, 'Activity exact-chat confirmation')
                assert routes() == ['codex://threads/' + TASK + '?hostId=local']
                time.sleep(.2)
                if args.inspectors:
                    for index, action, key_name, value in [(2, 'model', 'model', 'fixture-model-2'),
                                                           (3, 'run-skill', 'skillId', 'fixture-skill')]:
                        context = selected(index)['context']
                        host.post({'command': 'open_inspector', 'context': context})
                        until(lambda: any('CODEX_PI_OK ' + action in line for line in host.state()['logs']),
                              'original native catalog inspector: ' + action, seconds=20)
                        assert selected(index)['settings'][key_name] == value
                        host.post({'command': 'close_inspector', 'context': context})
                key(4)
                until(lambda: count('thread-follower-start-turn') == 1, 'Send Prompt to the selected synthetic chat')
                time.sleep(.2)
                key(5)
                until(lambda: count('thread-follower-steer-turn') == 1, 'Steer to the active synthetic chat')
                time.sleep(.2)
                key(6)
                until(lambda: count('thread-follower-interrupt-turn') == 1, 'Stop the active synthetic chat')
                sent = next(m for m in desktop.messages if m.get('method') == 'thread-follower-start-turn')
                assert sent['params']['turnStart']['request']['input'][0]['text'] == 'Isolated send fixture'
                steered = next(m for m in desktop.messages if m.get('method') == 'thread-follower-steer-turn')
                assert steered['params']['input'][0]['text'] == 'Isolated steer fixture'
                time.sleep(.2)
                until(lambda: any(m['method'] == 'skills/list' for m in cli()), 'selected-chat skill catalog')
                host.post({'command': 'settings', 'context': selected(3)['context'], 'settings': {'skillId': 'fixture-skill'}})
                key(3)
                until(lambda: count('thread-follower-start-turn') == 2, 'Run Skill on selected synthetic chat')
                skill = [m for m in desktop.messages if m.get('method') == 'thread-follower-start-turn'][-1]
                assert skill['params']['turnStart']['request']['input'][0]['text'] == '$fixture-skill'
                time.sleep(.2)
                key(6)
                until(lambda: count('thread-follower-interrupt-turn') == 2, 'Stop the synthetic skill turn')
                time.sleep(.2)
                for ordinal, action, settings, field, expected in [
                    (1, 'model', {'model': 'fixture-model-2'}, 'model', 'fixture-model-2'),
                    (2, 'reasoning', {'effort': 'high'}, 'effort', 'high'),
                    (3, 'speed', {}, 'serviceTier', 'priority')]:
                    host.post({'command': 'assign', 'controller': 'Keypad', 'index': 2, 'uuid': ID + '.' + action})
                    host.post({'command': 'settings', 'context': selected(2)['context'],
                               'settings': {'actionContractVersion': 1, **settings}})
                    time.sleep(.15)
                    key(2)
                    until(lambda: count('thread-follower-update-thread-settings') == ordinal,
                          'selected-chat setting: ' + action)
                    assert desktop.thread_settings[field] == expected
                    time.sleep(.2)
                host.post({'command': 'assign', 'controller': 'Encoder', 'index': 0, 'uuid': ID + '.power'})
                dial = next(s for s in host.state()['slots'] if s['controller'] == 'Encoder' and s['index'] == 0)
                host.post({'command': 'settings', 'context': dial['context'],
                           'settings': {'actionContractVersion': 1, 'dialControls': 'effort'}})
                time.sleep(.2)
                host.post({'command': 'input', 'event': 'dialRotate', 'index': 0, 'ticks': -1})
                until(lambda: desktop.thread_settings['effort'] == 'medium', 'Power dial adjusts foreground effort')
                host.post({'command': 'input', 'event': 'dialDown', 'index': 0})
                host.post({'command': 'input', 'event': 'dialUp', 'index': 0})
                until(lambda: desktop.thread_settings['serviceTier'] is None, 'Power press toggles Standard')
                host.post({'command': 'input', 'event': 'touchTap', 'index': 0, 'x': 100, 'y': 40, 'hold': False})
                until(lambda: desktop.thread_settings['serviceTier'] == 'priority', 'Power touch toggles Fast')
                host.post({'command': 'settings', 'context': dial['context'],
                           'settings': {'actionContractVersion': 1, 'dialControls': 'power'}})
                previous_pair = (desktop.thread_settings['model'], desktop.thread_settings['effort'])
                time.sleep(.2)
                host.post({'command': 'input', 'event': 'dialRotate', 'index': 0, 'ticks': 1})
                until(lambda: (desktop.thread_settings['model'], desktop.thread_settings['effort']) != previous_pair,
                      'Power dial changes combined model/effort preset')
                # A reply alone must not be presented as a confirmed prompt.
                desktop.confirm = False
                failure_count = sum(p.read_text().count('Control result=failure action=send-prompt') for p in plugin.rglob('*.log'))
                key(4)
                until(lambda: count('thread-follower-start-turn') == 3, 'unconfirmed prompt request')
                until(lambda: sum(p.read_text().count('Control result=failure action=send-prompt') for p in plugin.rglob('*.log')) > failure_count,
                      'acknowledgment without newer state must report failure', seconds=5)
                desktop.unread = True
                desktop.revision += 1
                desktop.route_confirm = False
                for client in desktop.clients:
                    desktop.snapshot(client)
                until(lambda: any('unread=true' in p.read_text() for p in plugin.rglob('*.log')), 'synthetic unread result')
                false_count = sum(p.read_text().count('unread=false') for p in plugin.rglob('*.log'))
                failure_count = sum(p.read_text().count('Control result=failure action=task-selector') for p in plugin.rglob('*.log'))
                key(0)
                until(lambda: sum(p.read_text().count('Control result=failure action=task-selector') for p in plugin.rglob('*.log')) > failure_count,
                      'Activity missing confirmation must fail', seconds=5)
                assert sum(p.read_text().count('unread=false') for p in plugin.rglob('*.log')) == false_count
                desktop.route_confirm = True
                key(0)
                until(lambda: sum(p.read_text().count('unread=false') for p in plugin.rglob('*.log')) > false_count,
                      'Activity clears unread only after exact owner confirms')
                host.post({'command': 'assign', 'controller': 'Keypad', 'index': 7, 'uuid': ID + '.new-task'})
                time.sleep(.1)
                key(7)
                until(lambda: 'codex://threads/new' in routes(), 'New Chat blank composer dispatch')
                (root / 'fail-desktop').write_text('fixture dispatch failure')
                failure_count = sum(p.read_text().count('Control result=failure action=new-task') for p in plugin.rglob('*.log'))
                key(7)
                until(lambda: sum(p.read_text().count('Control result=failure action=new-task') for p in plugin.rglob('*.log')) > failure_count,
                      'New Chat opener failure reported')
            else:
                assert all(not m.get('method', '').startswith('thread-follower-') for m in desktop.messages), 'fixture unexpectedly received a mutation'
            assert not any('SDK command rejected' in line for line in host.state()['logs'])
            receipt = json.loads((plugin / '.deckforge-codex-linux.json').read_text())
            proof = {**receipt, 'host_sha256': hashlib.sha256((ROOT / 'target/release/deckforge').read_bytes()).hexdigest(),
                     'unsafe_socket_not_contacted': True, 'private_socket_initialization': True,
                     'fragmented_frames': True, 'reconnect': True, 'original_plugin_registered': True,
                     'cli_methods': sorted({m['method'] for m in cli()}),
                     'ipc_methods': sorted({m.get('method', '') for m in desktop.messages}),
                     'real_app_socket_used': False, 'real_chats_read_or_mutated': False,
                     'synthetic_send_steer_stop': args.actions,
                     'synthetic_skill_model_effort_speed': args.actions,
                     'unconfirmed_prompt_reports_failure': args.actions,
                     'native_model_skill_catalogs_and_save': args.inspectors,
                     'activity_exact_owner_confirmation': args.actions, 'new_chat_dispatch_and_failure': args.actions,
                     'activity_unread_requires_confirmation': args.actions, 'power_foreground_dial_press_touch': args.actions,
                     'usage_key_refresh': args.actions,
                     'user_actions_exercised': False, 'network_namespace': True, 'usb_used': False}
            (args.output / 'proof.json').write_text(json.dumps(proof, indent=2) + '\n')
        finally:
            if host:
                host.stop()
            desktop.close()
            if display:
                display.terminate()
                display.wait(timeout=5)
                display_log.close()
            (args.output / 'cli.jsonl').write_text('\n'.join(json.dumps(m) for m in cli()) + '\n')
            (args.output / 'ipc.jsonl').write_text('\n'.join(json.dumps(m) for m in desktop.messages) + '\n')
            (args.output / 'desktop.jsonl').write_text('\n'.join(json.dumps({'uri': uri}) for uri in routes()) + '\n')
            for index, log in enumerate(plugin.rglob('*.log')):
                shutil.copy2(log, args.output / f'plugin-{index}.log')
    print('PASS: full staged plugin connects safely to isolated Linux IPC, reconnects and uses synthetic CLI catalogs/usage. No real app interaction.')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--plugin', type=Path, required=True)
    parser.add_argument('--output', type=Path, default=Path('target/codex-linux/transport'))
    parser.add_argument('--inside', action='store_true')
    parser.add_argument('--actions', action='store_true')
    parser.add_argument('--inspectors', action='store_true')
    args = parser.parse_args()
    assert not args.inspectors or args.actions, '--inspectors requires --actions'
    args.plugin = args.plugin.resolve()
    args.output = args.output.resolve()
    args.output.mkdir(parents=True, exist_ok=True)
    if args.inside:
        inside(args)
    else:
        (args.output / 'proof.json').unlink(missing_ok=True)
        subprocess.run(['unshare', '--user', '--map-root-user', '--net', '--', sys.executable,
            str(Path(__file__).resolve()), '--inside', '--plugin', str(args.plugin), '--output', str(args.output),
            *(['--actions'] if args.actions else []), *(['--inspectors'] if args.inspectors else [])],
            check=True, env={**os.environ, 'DECKFORGE_NODE20': shutil.which('node')}, timeout=90)


if __name__ == '__main__':
    main()
