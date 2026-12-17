#!/usr/bin/env python3
"""Both original Random actions through Deckforge and private X11/Wayland clipboards."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import select
import shutil
import subprocess
import sys
import tempfile
import time

from system_interop import Host
from sample_interop import tap

ROOT = Path(__file__).resolve().parents[1]
ID = 'io.viaduct.generate-random'


def until(predicate, description, seconds=8):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if predicate():
            return
        time.sleep(.04)
    raise AssertionError(description)


def plugin_logs(plugin):
    return '\n'.join(p.read_text() for p in plugin.rglob('*.log'))


def exercise(plugin, root, output, mode, tools):
    host = Host(ROOT / 'target/release/deckforge', [plugin], root / ('state-' + mode), output / (mode + '-host.log'))
    command = ([str(tools / 'wl-paste'), '--no-newline', '--type', 'text/plain;charset=utf-8']
               if mode == 'wayland' else [str(tools / 'xclip'), '-selection', 'clipboard', '-o'])
    def clipboard():
        return subprocess.check_output(command, timeout=3).decode()
    def selected(state, index=0):
        return next(s for s in state['slots'] if s['index'] == index and s['controller'] == 'Keypad')
    def assign(action, settings, index=0):
        host.post({'command': 'assign', 'controller': 'Keypad', 'index': index, 'uuid': ID + '.' + action})
        # Let the vendor's onWillAppear seed its defaults before editing them.
        field = 'length' if action == 'password' else 'version'
        host.wait(lambda s: field in selected(s, index)['settings'], 'vendor action initialization')
        host.post({'command': 'settings', 'context': selected(host.state(), index)['context'], 'settings': settings})
        host.wait(lambda s: selected(s, index)['settings'] == settings, 'action settings saved')
    def press_success():
        count = plugin_logs(plugin).count('copied it to the clipboard.')
        started = time.monotonic()
        tap(host)
        until(lambda: plugin_logs(plugin).count('copied it to the clipboard.') == count + 1,
              'original action did not finish while clipboard still owned', seconds=3)
        return time.monotonic() - started
    latencies = []
    try:
        host.ready()
        host.wait(lambda s: any(p['id'] == ID and p['connected'] for p in s['plugins']), 'plugin registration')
        settings = dict(length=32, lowercase=True, uppercase=True, numbers=True, symbols=True, excludeAmbiguous=True)
        assign('password', settings)
        latencies.append(press_success())
        first = clipboard()
        assert len(first) == 32 and not set(first).intersection('Il1O0o5S2Z8B|')
        assert all(any(c in chars for c in first) for chars in [
            'abcdefghijklmnopqrstuvwxyz', 'ABCDEFGHIJKLMNOPQRSTUVWXYZ', '0123456789', '!@#$%^&*()-_=+[]{};:,.?'])
        latencies.append(press_success())
        assert clipboard() != first, 'repeated action did not replace clipboard'
        assert first not in plugin_logs(plugin), 'generated secret was logged'
        for version in ['v4', 'v7']:
            assign('uuid', {'version': version})
            latencies.append(press_success())
            value = clipboard()
            assert re.fullmatch(r'[0-9a-f]{8}-[0-9a-f]{4}-' + version[1] + r'[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}', value)
            assert value not in plugin_logs(plugin)
        # Exercise the error path with no generated-value changes to the clipboard.
        before = clipboard()
        assign('password', {**settings, 'lowercase': False, 'uppercase': False, 'numbers': False, 'symbols': False})
        errors = plugin_logs(plugin).count('Failed to generate password')
        tap(host)
        until(lambda: plugin_logs(plugin).count('Failed to generate password') == errors + 1, 'invalid settings error')
        assert clipboard() == before
        assign('password', settings)
        helper = plugin / 'bin/clipboard-tools' / ('wl-copy' if mode == 'wayland' else 'xclip')
        saved = helper.with_suffix('.saved')
        helper.rename(saved)
        try:
            errors = plugin_logs(plugin).count('Failed to generate password')
            tap(host)
            until(lambda: plugin_logs(plugin).count('Failed to generate password') == errors + 1, 'missing executable error')
            assert clipboard() == before
            helper.write_text('#!/bin/sh\nexec /usr/bin/sleep 30\n')
            helper.chmod(0o755)
            errors += 1
            start = time.monotonic()
            tap(host)
            until(lambda: plugin_logs(plugin).count('Failed to generate password') == errors + 1, 'clipboard setup timeout', seconds=7)
            assert 4.5 < time.monotonic() - start < 7
            assert clipboard() == before
        finally:
            helper.unlink(missing_ok=True)
            saved.rename(helper)
        latencies.append(press_success())
        assert len(clipboard()) == 32
        # Use the exact adapted helper for UTF-8, independent of generator alphabets.
        source = (plugin / 'bin/plugin.js').read_text()
        snippet = source[source.index('function clipboardCommand() {'):source.index('const CHARSETS =')]
        module = plugin / 'bin/clipboard-test.mjs'
        module.write_text('import {spawn} from "node:child_process";\nimport {platform} from "node:os";\n' +
                          'import {fileURLToPath as deckforgeClipboardPath} from "node:url";\n' + snippet +
                          '\nawait copyToClipboard("Deckforge isolated ÅΩ🙂\\n");\n')
        subprocess.run([os.environ['DECKFORGE_NODE20'], str(module)], check=True, timeout=7)
        assert clipboard() == 'Deckforge isolated ÅΩ🙂\n'
        module.unlink()
        host.stop()
        host = Host(ROOT / 'target/release/deckforge', [plugin], root / ('state-' + mode), output / (mode + '-restart.log'))
        host.ready()
        host.wait(lambda s: any(p['id'] == ID and p['connected'] for p in s['plugins']), 'restart registration')
        assert selected(host.state())['settings'] == settings
        latencies.append(press_success())
        assert len(clipboard()) == 32
        return {'password_rules': True, 'uuid_v4_v7': True, 'repeat_copy': True,
                'invalid_settings_preserve_clipboard': True, 'missing_tool_error': True,
                'hung_tool_timeout': True, 'recovery': True, 'utf8_exact': True,
                'settings_survive_restart': True, 'generated_values_not_logged': True,
                'completion_seconds': [round(t, 3) for t in latencies]}
    finally:
        host.stop()


def inside(args):
    subprocess.run(['ip', 'link', 'set', 'lo', 'up'], check=True)
    spec = importlib.util.spec_from_file_location('random_patch', ROOT / 'scripts/patch-random-linux.py')
    patcher = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(patcher)
    with tempfile.TemporaryDirectory(prefix='deckforge-random-') as temporary:
        root = Path(temporary)
        for key in ['HOME', 'XDG_CONFIG_HOME', 'XDG_DATA_HOME', 'XDG_STATE_HOME', 'XDG_CACHE_HOME', 'XDG_RUNTIME_DIR']:
            directory = root / key
            directory.mkdir(mode=0o700)
            os.environ[key] = str(directory)
        os.environ.pop('WAYLAND_SOCKET', None)
        os.environ['LIBGL_ALWAYS_SOFTWARE'] = '1'
        plugin = root / 'plugins' / args.plugin.name
        shutil.copytree(args.plugin, plugin)
        backup = patcher.patch(plugin, args.reference_app, args.clipboard_tools)
        assert (backup / 'bin/plugin.js').read_bytes() == (args.plugin / 'bin/plugin.js').read_bytes()
        assert patcher.patch(plugin, args.reference_app, args.clipboard_tools) is None
        for ui in (args.plugin / 'ui').rglob('*'):
            if ui.is_file():
                assert ui.read_bytes() == (plugin / ui.relative_to(args.plugin)).read_bytes()
        for log in plugin.rglob('*.log'):
            log.unlink()
        proof = {'host_sha256': patcher.digest(ROOT / 'target/release/deckforge'),
                 'original_sha256': patcher.digest(args.plugin / 'bin/plugin.js'),
                 'patched_sha256': patcher.digest(plugin / 'bin/plugin.js'),
                 'tools_sha256': patcher.TOOLS, 'network_namespace': True,
                 'usb_used': False, 'real_clipboard_used': False, 'original_ui_unchanged': True}
        for mode in ['x11', 'wayland']:
            os.environ.pop('DISPLAY', None)
            os.environ.pop('WAYLAND_DISPLAY', None)
            read = None
            with (args.output / (mode + '-display.log')).open('w') as log:
                if mode == 'x11':
                    read, write = os.pipe()
                    display = subprocess.Popen([str(ROOT / 'target/x11-layouts/tools/usr/bin/Xvfb'),
                        '-displayfd', str(write), '-screen', '0', '1280x900x24', '-nolisten', 'tcp', '-noreset'],
                        pass_fds=(write,), stdout=log, stderr=log)
                    os.close(write)
                else:
                    os.environ['WAYLAND_DISPLAY'] = 'deckforge-private-random'
                    display = subprocess.Popen(['kwin_wayland', '--virtual', '--no-lockscreen', '--no-global-shortcuts',
                        '--socket', os.environ['WAYLAND_DISPLAY']], env={**os.environ, 'QT_QPA_PLATFORM': 'offscreen'},
                        stdout=log, stderr=log)
                try:
                    if mode == 'x11':
                        assert select.select([read], [], [], 8)[0], 'private Xvfb startup'
                        os.environ['DISPLAY'] = ':' + os.read(read, 100).decode().strip()
                    else:
                        until(lambda: (Path(os.environ['XDG_RUNTIME_DIR']) / os.environ['WAYLAND_DISPLAY']).exists(), 'private Wayland startup')
                    proof[mode] = exercise(plugin, root, args.output, mode, args.clipboard_tools)
                finally:
                    if read is not None:
                        os.close(read)
                    display.terminate()
                    display.wait(timeout=8)
        assert patcher.digest(plugin / 'bin/plugin.js') == proof['patched_sha256']
        assert all(patcher.digest(plugin / 'bin/clipboard-tools' / name) == value for name, value in patcher.TOOLS.items())
        (args.output / 'proof.json').write_text(json.dumps(proof, indent=2) + '\n')
    print('PASS: both actions, clipboard completion, failure/recovery and restart on private X11 and Wayland.')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--plugin', type=Path, required=True)
    parser.add_argument('--reference-app', type=Path, required=True)
    parser.add_argument('--clipboard-tools', type=Path, required=True)
    parser.add_argument('--output', type=Path, default=Path('target/random-linux/interop'))
    parser.add_argument('--inside', action='store_true')
    args = parser.parse_args()
    for key in ['plugin', 'reference_app', 'clipboard_tools', 'output']:
        setattr(args, key, getattr(args, key).resolve())
    args.output.mkdir(parents=True, exist_ok=True)
    if args.inside:
        inside(args)
    else:
        (args.output / 'proof.json').unlink(missing_ok=True)
        env = os.environ.copy()
        env['DECKFORGE_NODE20'] = shutil.which('node')
        env.setdefault('RUSTUP_HOME', str(Path.home() / '.rustup'))
        env.setdefault('CARGO_HOME', str(Path.home() / '.cargo'))
        subprocess.run(['unshare', '--user', '--map-root-user', '--net', '--', 'dbus-run-session', '--',
            sys.executable, str(Path(__file__).resolve()), '--inside', '--plugin', str(args.plugin),
            '--reference-app', str(args.reference_app), '--clipboard-tools', str(args.clipboard_tools),
            '--output', str(args.output)], check=True, env=env, timeout=150)


if __name__ == '__main__':
    main()
