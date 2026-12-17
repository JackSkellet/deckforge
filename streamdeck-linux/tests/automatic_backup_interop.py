#!/usr/bin/env python3
"""Saved-library backup while the host runs, with no plugin/device execution."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile
from system_interop import Host


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, default=Path('target/release/deckforge'))
    parser.add_argument('--output', type=Path, default=Path('target/profile-backups/automatic-interop'))
    parser.add_argument('--inside', action='store_true')
    args = parser.parse_args(); args.binary = args.binary.resolve(); args.output = args.output.resolve()
    args.output.mkdir(parents=True, exist_ok=True)
    if not args.inside:
        (args.output / 'proof.json').unlink(missing_ok=True)
        subprocess.run(['unshare', '--user', '--map-root-user', '--net', '--', sys.executable,
                        str(Path(__file__).resolve()), '--inside', '--binary', str(args.binary),
                        '--output', str(args.output)], check=True)
        return
    subprocess.run(['ip', 'link', 'set', 'lo', 'up'], check=True)
    with tempfile.TemporaryDirectory(prefix='deckforge-auto-backup-') as directory:
        root = Path(directory)
        for key in ['HOME', 'XDG_CONFIG_HOME', 'XDG_DATA_HOME', 'XDG_STATE_HOME', 'XDG_CACHE_HOME', 'XDG_RUNTIME_DIR']:
            value = root / key; value.mkdir(mode=0o700); os.environ[key] = str(value)
        os.environ['DBUS_SESSION_BUS_ADDRESS'] = 'unix:path=' + str(root / 'absent-bus')
        os.environ.pop('DISPLAY', None); os.environ.pop('WAYLAND_DISPLAY', None)
        state = root / 'state'
        host = Host(args.binary, [], state, args.output / 'host.log').ready()
        def backup(valid=True):
            result = subprocess.run([str(args.binary), 'backup-saved', '--state', str(state), '--reason', 'before-update'],
                                    capture_output=True, text=True, timeout=30)
            assert (result.returncode == 0) == valid, result.stderr
            return json.loads(result.stdout) if valid else None
        try:
            host.post({'command': 'profile_create', 'name': 'Saved first device'})
            host.post({'command': 'device_add', 'device': 'backup-second', 'model': 'plus'})
            host.post({'command': 'device_select', 'device': 'backup-second'})
            host.post({'command': 'assign', 'controller': 'Keypad', 'index': 0, 'uuid': 'com.elgato.streamdeck.system.text'})
            slot = next(s for s in host.state()['slots'] if s['controller'] == 'Keypad' and s['index'] == 0)
            host.post({'command': 'settings', 'context': slot['context'], 'settings': {'text': 'Saved fixture payload'}})
            before = digest(state / 'session.json')
            live = backup()
            assert live['created'] and digest(state / 'session.json') == before
            assert host.process.poll() is None
            assert Path(live['path']).stat().st_mode & 0o777 == 0o600
        finally:
            host.stop()
        saved = json.loads((state / 'session.json').read_text())
        count = len(saved['library']['profiles'])
        plugin = root / 'fixture.sdPlugin'; plugin.mkdir()
        marker = root / 'must-not-execute'
        program = plugin / 'run.sh'
        program.write_text('#!/bin/sh\ntouch ' + str(marker) + '\n'); program.chmod(0o700)
        (plugin / 'manifest.json').write_text(json.dumps({'UUID': 'fixture.backup', 'Name': 'Backup fixture',
            'Version': '1.0', 'SDKVersion': 2, 'CodePath': 'run.sh',
            'Actions': [{'UUID': 'fixture.backup.action', 'Name': 'Fixture', 'Controllers': ['Keypad'], 'States': [{}]}]}))
        saved['plugins'] = [str(plugin)]
        saved['globals'] = {'fixture.backup': {'secret': 'PRIVATE-GLOBAL-MUST-NOT-BE-EXPORTED'}}
        (state / 'session.json').write_text(json.dumps(saved))
        before = digest(state / 'session.json')
        offline = backup()
        assert digest(state / 'session.json') == before and not marker.exists()
        with zipfile.ZipFile(offline['path']) as archive:
            files = {name: archive.read(name) for name in archive.namelist()}
        assert not any(b'PRIVATE-GLOBAL-MUST-NOT-BE-EXPORTED' in content for content in files.values())
        assert any(b'Saved fixture payload' in content for content in files.values())
        metadata = json.loads(files['Deckforge/Library.json'])
        assert len(metadata['devices']) == 2 and len(metadata['profiles']) == count
        inspection = subprocess.run([str(args.binary), 'profile-backup', offline['path']], capture_output=True, text=True, check=True)
        assert len(json.loads(inspection.stdout)['profiles']) == count
        backups = list((state / 'profile-backups').glob('*.streamDeckProfilesBackup'))
        assert len(backups) == 2
        # Simulate an installed-build change after additional saved edits. This
        # starts the real host entrypoint, not only the policy's unit-test seam.
        saved['plugins'] = []
        saved['library']['profiles'][0]['name'] = 'Late edit before new build'
        (state / 'session.json').write_text(json.dumps(saved))
        policy_path = state / 'profile-backups/policy.json'
        policy = json.loads(policy_path.read_text()); policy['build'] = 'previous-installed-build'
        policy_path.write_text(json.dumps(policy))
        restarted = Host(args.binary, [], state, args.output / 'new-build.log').ready()
        restarted.stop()
        receipts = [json.loads(p.read_text()) for p in (state / 'profile-backups').glob('automatic-*.json')]
        startup = next(item for item in receipts if item['reason'] == 'startup')
        inspection = subprocess.run([str(args.binary), 'profile-backup', startup['path']], capture_output=True, text=True, check=True)
        assert any(profile['name'] == 'Late edit before new build' for profile in json.loads(inspection.stdout)['profiles'])
        assert not marker.exists()
        (state / 'session.json').write_text('{invalid')
        backup(False)
        assert (state / 'session.json').read_text() == '{invalid'
        assert len(list((state / 'profile-backups').glob('*.streamDeckProfilesBackup'))) == 3
        proof = {'host_sha256': digest(args.binary), 'saved_profiles': count, 'devices': 2,
                 'backup_with_running_host': True, 'saved_state_bytes_unchanged': True,
                 'private_global_omitted': True, 'action_settings_preserved': True,
                 'plugin_executable_never_started': True, 'invalid_state_preserved_no_new_archive': True,
                 'archives_private_and_cli_inspectable': True, 'usb_used': False, 'network_namespace': True}
        proof['real_startup_entrypoint_protects_late_edits'] = True
        (args.output / 'proof.json').write_text(json.dumps(proof, indent=2) + '\n')
    print('PASS: running/offline saved-library backups, two-device preservation, private globals omitted, no plugin launch and malformed-state refusal.')


if __name__ == '__main__':
    main()
