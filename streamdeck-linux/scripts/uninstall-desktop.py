#!/usr/bin/env python3
"""Preview or remove this user's Deckforge desktop installation, retaining saved data."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import tempfile
import time


def locations():
    home = Path.home()
    data = Path(os.environ.get('XDG_DATA_HOME') or (home / '.local/share'))
    config = Path(os.environ.get('XDG_CONFIG_HOME') or (home / '.config'))
    if not all(p.is_absolute() for p in (home, data, config)):
        raise ValueError('HOME and XDG directories must be absolute paths')
    files = [home / '.local/bin/deckforge', home / '.local/bin/deckforge-uninstall',
             data / 'applications/deckforge.desktop',
             data / 'icons/hicolor/256x256/apps/deckforge.png',
             data / 'icons/hicolor/scalable/apps/deckforge.svg',
             data / 'mime/packages/deckforge.xml']
    return data, config, files


def fingerprint(path, *, contents=False):
    """Do not follow a replaced file or symlink; hash the open regular file."""
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    with os.fdopen(fd, 'rb') as file:
        metadata = os.fstat(file.fileno())
        if not stat.S_ISREG(metadata.st_mode):
            raise ValueError('Not a regular file')
        data = None
        if contents:
            if metadata.st_size > 1024 * 1024:
                raise ValueError('Configuration exceeds 1 MiB; preserved')
            data = file.read(1024 * 1024 + 1)
            if len(data) > 1024 * 1024:
                raise ValueError('Configuration exceeds 1 MiB; preserved')
            digest = hashlib.sha256(data).hexdigest()
        else:
            hasher = hashlib.sha256()
            for chunk in iter(lambda: file.read(128 * 1024), b''):
                hasher.update(chunk)
            digest = hasher.hexdigest()
        after = os.fstat(file.fileno())
        identity = lambda s: (s.st_dev, s.st_ino, s.st_size, s.st_mtime_ns)
        if identity(after) != identity(metadata):
            raise ValueError('File changed while reading')
        return digest, identity(metadata), stat.S_IMODE(metadata.st_mode), data


def atomic_write(path, data, mode):
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as file:
        temporary = Path(file.name)
        file.write(data)
        file.flush()
        os.fsync(file.fileno())
    try:
        temporary.chmod(mode)
        temporary.replace(path)
    finally:
        temporary.unlink(missing_ok=True)


def remove_associations(text):
    """Remove only the exact desktop ID, preserving other applications and sections."""
    section = ''
    result = []
    for line in text.splitlines(keepends=True):
        stripped = line.strip()
        if stripped.startswith('[') and stripped.endswith(']'):
            section = stripped[1:-1]
        if section in ('Default Applications', 'Added Associations', 'Removed Associations') and '=' in line and not stripped.startswith(('#', ';')):
            key, value = line.split('=', 1)
            entries = [v.strip() for v in value.strip().split(';') if v.strip()]
            if 'deckforge.desktop' in entries:
                kept = [v for v in entries if v != 'deckforge.desktop']
                if kept:
                    newline = '\r\n' if line.endswith('\r\n') else '\n' if line.endswith('\n') else ''
                    result.append(key + '=' + ';'.join(kept) + ';' + newline)
                continue
        result.append(line)
    return ''.join(result)


def managed_startup(text):
    fields = {}
    section = ''
    for line in text.splitlines():
        line = line.strip()
        if line.startswith('['):
            section = line
        elif section == '[Desktop Entry]' and '=' in line and not line.startswith('#'):
            key, value = line.split('=', 1)
            if key in fields:
                return False
            fields[key] = value
    return fields.get('X-Deckforge-Managed') == 'true' and fields.get('Name') == 'Deckforge' and fields.get('Type') == 'Application'


def running(executable):
    executable = executable.resolve()
    for process in Path('/proc').iterdir():
        if not process.name.isdigit():
            continue
        try:
            target = os.readlink(process / 'exe')
            if target.endswith(' (deleted)'):
                target = target[:-10]
            if target == str(executable):
                return True
        except OSError:
            pass
    return False


def prepare():
    data, config, allowed = locations()
    receipt = data / 'deckforge/install-receipt.json'
    try:
        receipt_fingerprint = fingerprint(receipt, contents=True)
        record = json.loads(receipt_fingerprint[3])
    except FileNotFoundError:
        raise ValueError('Installation receipt missing. Run the current installer once before uninstalling.') from None
    if record.get('version') != 1 or not isinstance(record.get('files'), dict):
        raise ValueError('Invalid installation receipt; rerun the installer')
    if set(record['files']) != {str(p) for p in allowed} or not all(isinstance(h, str) and re.fullmatch('[0-9a-f]{64}', h) for h in record['files'].values()):
        raise ValueError('Installation receipt does not match this user installation')
    remove, preserve, changes = [], [], []
    for path in allowed:
        try:
            proof = fingerprint(path)
            if proof[0] != record['files'][str(path)]:
                preserve.append((path, 'changed since installation'))
            else:
                remove.append((path, proof))
        except FileNotFoundError:
            continue
        except (OSError, ValueError) as error:
            preserve.append((path, str(error)))
    startup = config / 'autostart/deckforge.desktop'
    candidates = {config / 'mimeapps.list', data / 'applications/mimeapps.list'}
    for folder in (config, data / 'applications'):
        candidates.update(folder.glob('*-mimeapps.list'))
    if len(candidates) > 128:
        raise ValueError('Too many desktop association files')
    candidates.add(startup)
    for path in sorted(candidates):
        try:
            proof = fingerprint(path, contents=True)
            text = proof[3].decode('utf-8')
            if path == startup:
                if not managed_startup(text):
                    preserve.append((path, 'custom login entry'))
                    continue
                replacement = '[Desktop Entry]\nType=Application\nName=Deckforge\nHidden=true\nX-Deckforge-Managed=true\n'
            else:
                replacement = remove_associations(text)
            if text != replacement:
                changes.append((path, proof, replacement.encode()))
        except FileNotFoundError:
            continue
        except (OSError, ValueError, UnicodeError) as error:
            preserve.append((path, str(error)))
    if preserve:
        helper = Path.home() / '.local/bin/deckforge-uninstall'
        remove = [(path, proof) for path, proof in remove if path != helper]
    return data, receipt, receipt_fingerprint, remove, changes, preserve


def refresh(data):
    commands = [('update-desktop-database', str(data / 'applications')),
                ('update-mime-database', str(data / 'mime')),
                ('xdg-icon-resource', 'forceupdate', '--theme', 'hicolor', '--mode', 'user'),
                ('kbuildsycoca6',)]
    warnings = []
    for command in commands:
        if shutil.which(command[0]):
            try:
                subprocess.run(command, check=True, capture_output=True, timeout=30)
            except (OSError, subprocess.SubprocessError):
                warnings.append(command[0] + ' cache refresh failed; log out and in to refresh the desktop')
    return warnings


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--apply', action='store_true', help='Remove verified application files; saved profiles, plugins and credentials are retained')
    args = parser.parse_args()
    data, receipt, receipt_proof, remove, changes, preserve = prepare()
    report = {'applied': False, 'remove': [str(p) for p, _ in remove],
              'update': [str(p) for p, _, _ in changes],
              'preserve': [{'path': str(p), 'reason': reason} for p, reason in preserve],
              'saved_data': str(data / 'deckforge'), 'backups_retained': True,
              'startup': 'Managed login startup stays disabled with a per-user mask.'}
    if args.apply:
        if running(Path.home() / '.local/bin/deckforge'):
            raise ValueError('Quit Deckforge, including its background host, before uninstalling.')
        # Validate the whole plan before changing any file.
        for path, expected in [(receipt, receipt_proof), *remove, *((p, f) for p, f, _ in changes)]:
            if fingerprint(path, contents=expected[3] is not None) != expected:
                raise ValueError('Installation changed during review; retry: ' + str(path))
        backups = []
        for path, proof, replacement in changes:
            backup = path.with_name(path.name + '.before-deckforge-uninstall-' + str(time.time_ns()))
            # Preserve exact original configuration, without replacing an earlier backup.
            fd = os.open(backup, os.O_CREAT | os.O_EXCL | os.O_WRONLY, proof[2])
            with os.fdopen(fd, 'wb') as file:
                file.write(proof[3])
                os.fchmod(file.fileno(), proof[2])
            atomic_write(path, replacement, proof[2])
            backups.append(str(backup))
        for path, _ in remove:
            path.unlink()
        if not preserve:
            receipt.unlink()
        report.update(applied=True, configuration_backups=backups, warnings=refresh(data))
    print(json.dumps(report, indent=2))
    return 2 if args.apply and preserve else 0


if __name__ == '__main__':
    try:
        raise SystemExit(main())
    except (OSError, ValueError, json.JSONDecodeError) as error:
        raise SystemExit(str(error)) from None
