#!/usr/bin/env python3
"""Add a Linux MPRIS controller to the installed Spotify 2.5 bundle, with backup.

No vendor files are redistributed. Refuse unfamiliar bundles rather than guessing.
"""
import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
import stat
import re
import subprocess
import tempfile
from pathlib import Path
import shutil
from contextlib import contextmanager

DERIVATIVE_NAME = 'Spotify for Linux'
DERIVATIVE_DESCRIPTION = 'Local Linux MPRIS adaptation of the installed Elgato Spotify plugin.'

PREFIX = 'import {SpotifyLinuxController as DeckforgeSpotifyLinuxController} from "./spotify-linux.mjs";\n'
PATCHES = [
    ('const xe={win32:', 'const xe={linux:()=>i($e),win32:'),
    ('if("darwin"===process.platform){const e=await Promise.resolve().then(function(){return UP})',
     'if("linux"===process.platform){this.osImpl=new DeckforgeSpotifyLinuxController}else if("darwin"===process.platform){const e=await Promise.resolve().then(function(){return UP})'),
    ('isSupported(){return"darwin"===process.platform||"win32"===process.platform}',
     'isSupported(){return"linux"===process.platform||"darwin"===process.platform||"win32"===process.platform}'),
    ('"darwin"===process.platform?am.actions.registerAction(new jx):"win32"===process.platform&&am.actions.registerAction(new Bx)',
     '["darwin","linux"].includes(process.platform)&&am.actions.registerAction(new jx),["win32","linux"].includes(process.platform)&&am.actions.registerAction(new Bx)'),
    ('await lb.ready,this.instances.has(e.action.id)&&this.applySource(e.action.id,e.payload.settings)',
     'await lb.ready,this.instances.get(e.action.id)===i&&this.applySource(e.action.id,i.settings)'),
    ('async runSearch(e,t){const i=t.searchType??"track",n=Array.isArray(t.results)&&t.results.length>0;try{let r=await jk.searchList(t.query,i);if(0===r.length&&(await new Promise(e=>setTimeout(e,2e3)),r=await jk.searchList(t.query,i)),0===r.length&&n)',
     'async runSearch(e,t){const deckforgeSearchOwner=this.instances.get(e),deckforgeSearchCurrent=()=>this.instances.get(e)===deckforgeSearchOwner&&deckforgeSearchOwner?.settings===t;if(!deckforgeSearchCurrent())return;const i=t.searchType??"track",n=Array.isArray(t.results)&&t.results.length>0;try{let r=await jk.searchList(t.query,i);if(!deckforgeSearchCurrent())return;if(0===r.length){await new Promise(e=>setTimeout(e,2e3));if(!deckforgeSearchCurrent())return;r=await jk.searchList(t.query,i)}if(!deckforgeSearchCurrent())return;if(0===r.length&&n)'),
]


def copy_bundle(source, destination):
    """Snapshot regular files without following symlinks, even during a rename."""
    def copy_directory(fd, target):
        with os.scandir(fd) as entries:
            for entry in entries:
                output = target / entry.name
                flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK
                if entry.is_dir(follow_symlinks=False):
                    child = os.open(entry.name, flags | os.O_DIRECTORY, dir_fd=fd)
                    try:
                        output.mkdir(mode=0o700)
                        copy_directory(child, output)
                    finally:
                        os.close(child)
                else:
                    if not entry.is_file(follow_symlinks=False):
                        raise ValueError(f'Bundle contains a symlink or special file: {entry.name}')
                    with os.fdopen(os.open(entry.name, flags, dir_fd=fd), 'rb') as original:
                        mode = os.fstat(original.fileno()).st_mode
                        if not stat.S_ISREG(mode):
                            raise ValueError(f'Bundle contains a special file: {entry.name}')
                        with output.open('xb') as copy:
                            shutil.copyfileobj(original, copy)
                        output.chmod(0o600 | (mode & 0o155))

    fd = os.open(source, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        destination.mkdir(mode=0o700)
        copy_directory(fd, destination)
    finally:
        os.close(fd)


def trusted_directory(path, *, private=False):
    uid = os.getuid()
    path = path.resolve()
    for index, component in enumerate((path, *path.parents)):
        info = component.lstat()
        if not stat.S_ISDIR(info.st_mode) or info.st_uid not in (0, uid):
            return False
        sticky_root = info.st_uid == 0 and info.st_mode & stat.S_ISVTX
        if info.st_mode & 0o022 and (not sticky_root or (private and index == 0)):
            return False
    return True


@contextmanager
def staged_bundle(source, parent):
    parent = parent.resolve(strict=True)
    if not trusted_directory(parent):
        raise ValueError(f'Unsafe plugin staging directory: {parent}')
    with tempfile.TemporaryDirectory(prefix='.deckforge-plugin-', dir=parent) as work:
        stage = Path(work) / 'bundle'
        copy_bundle(source, stage)
        yield stage


def backup_path(plugin, label):
    base = plugin.parent.parent.resolve()
    if trusted_directory(base, private=True):
        parent = base / 'plugin-backups'
        parent.mkdir(mode=0o700, exist_ok=True)
        info = parent.lstat()
        if not stat.S_ISDIR(info.st_mode) or info.st_uid != os.getuid() or info.st_mode & 0o022:
            raise ValueError(f'Unsafe plugin backup directory: {parent}')
        parent.chmod(0o700)
        return parent / (label + '-' + datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%S%fZ'))
    return Path(tempfile.mkdtemp(prefix=f'.{label}-backup-', dir=plugin.parent)) / plugin.name


def publish(stage, plugin, label):
    backup = backup_path(plugin, label)
    plugin.rename(backup)
    try:
        stage.rename(plugin)
    except BaseException:
        backup.rename(plugin)
        raise
    return backup


def verify_staged(plugin, reference):
    with tempfile.TemporaryDirectory(prefix='deckforge-auth-') as temporary:
        return authenticated_manifest(plugin, reference, Path(temporary))


def update_localizations(plugin, *, backup_changes=False):
    changes = []
    for path in sorted(plugin.glob('*.json')):
        if path.is_symlink():
            raise ValueError(f'Symlink localization file: {path}')
        if not re.fullmatch(r'[a-z]{2}(?:_[A-Z]{2})?\.json', path.name):
            continue
        overlay = json.loads(path.read_text())
        if not isinstance(overlay, dict):
            raise SystemExit('Unexpected localization overlay: ' + str(path))
        if overlay.get('Name') == DERIVATIVE_NAME and overlay.get('Description') == DERIVATIVE_DESCRIPTION:
            continue
        overlay['Name'] = DERIVATIVE_NAME
        overlay['Description'] = DERIVATIVE_DESCRIPTION
        changes.append((path, json.dumps(overlay, ensure_ascii=False, indent=2) + '\n'))
    if changes and backup_changes:
        backup = backup_path(plugin, 'spotify-localization')
        backup.mkdir(parents=True)
        for path, _ in changes:
            shutil.copy2(path, backup / path.name)
        print('Localization backup:', backup)
    for path, content in changes:
        temporary = None
        try:
            with tempfile.NamedTemporaryFile(dir=path.parent, mode='w', encoding='utf-8', delete=False) as output:
                temporary = Path(output.name)
                output.write(content)
                os.fchmod(output.fileno(), stat.S_IMODE(path.stat().st_mode))
            temporary.replace(path)
        finally:
            if temporary is not None:
                temporary.unlink(missing_ok=True)
    return len(changes)


def rust_path_literal(path):
    return '"' + ''.join(
        f'\\u{{{ord(char):x}}}' if ord(char) < 32 and char not in '\t\r\n'
        else json.dumps(char, ensure_ascii=False)[1:-1]
        for char in str(path)
    ) + '"'


def authenticated_manifest(plugin, reference, work):
    root = Path(__file__).resolve().parents[1]
    source = work / 'verify.rs'
    source.write_text((root / 'plugins/spotify-linux/verify-manifest.rs').read_text().replace(
        '"PROTECTED_MANIFEST_SOURCE"', rust_path_literal(root / 'src/protected_manifest.rs')))
    deps = root / 'target/release/deps'
    command = ['rustc', '--edition=2024', str(source), '-L', 'dependency=' + str(deps), '-o', str(work / 'verify')]
    for name in ['aes_gcm', 'anyhow', 'base64', 'blake3', 'ed25519_dalek', 'hkdf', 'minicbor', 'serde_json', 'sha2', 'x25519_dalek', 'zeroize', 'libc']:
        libraries = sorted(deps.glob('lib' + name + '-*.rlib'), key=lambda p: p.stat().st_mtime, reverse=True)
        if not libraries:
            raise SystemExit('Build Deckforge release dependencies first: missing ' + name)
        command.extend(['--extern', name + '=' + str(libraries[0])])
    subprocess.run(command, check=True)
    output = work / 'authenticated.json'
    subprocess.run([str(work / 'verify'), str(plugin), str(reference), str(output)], check=True)
    return json.loads(output.read_text())


def patch(plugin, reference):
    shim = Path(__file__).resolve().parents[1] / 'plugins/spotify-linux/spotify-linux.mjs'
    with staged_bundle(plugin, plugin.parent) as stage:
        entry = stage / 'bin/plugin.js'
        source = entry.read_text()
        if source.startswith(PREFIX):
            if all(new in source for _, new in PATCHES) and (entry.parent / shim.name).read_bytes() == shim.read_bytes():
                changed = update_localizations(stage)
                if changed:
                    print('Localization backup:', publish(stage, plugin, 'spotify-localization'))
                print(f'Spotify Linux support already installed; updated {changed} localization overlays.')
                return
            raise SystemExit('Existing Linux patch differs; restore its backup before updating.')
        manifest = verify_staged(stage, reference)
        if manifest.get('UUID') != 'com.elgato.spotify' or manifest.get('CodePath') != 'bin/plugin.js':
            raise SystemExit('Unexpected Spotify identity or entrypoint; no files changed.')
        original_sha256 = hashlib.sha256(entry.read_bytes()).hexdigest()
        source = entry.read_text()
        for old, new in PATCHES:
            if source.count(old) != 1:
                raise SystemExit('Unsupported Spotify bundle; no files changed: ' + old[:70])
            source = source.replace(old, new)
        shutil.copy2(shim, entry.parent / shim.name)
        entry.write_text(PREFIX + source)
        manifest.pop('Files', None)
        manifest.pop('Marketplace', None)
        manifest['Name'] = DERIVATIVE_NAME
        manifest['Description'] = DERIVATIVE_DESCRIPTION
        manifest['OS'] = [{'Platform': 'linux', 'MinimumVersion': '1'}]
        manifest.setdefault('ApplicationsToMonitor', {})['linux'] = ['spotify']
        (stage / 'manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')
        update_localizations(stage)
        backup = publish(stage, plugin, 'spotify')
    print('Installed Spotify for Linux; authenticated original backup:', backup)
    print('Original bundle SHA256:', original_sha256)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('plugin', type=Path)
    parser.add_argument('--reference-app', type=Path, required=True)
    args = parser.parse_args()
    patch(args.plugin.absolute(), args.reference_app.resolve(strict=True))
