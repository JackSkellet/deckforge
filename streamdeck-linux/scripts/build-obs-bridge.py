#!/usr/bin/env python3
"""Build the pinned GPL OBS bridge against local OBS/Qt6; never starts OBS.

Requires git, cmake, ninja, a C++ compiler, OBS development files and Qt6 Widgets.
Output includes the complete corresponding source and build wrapper.
"""
import argparse
import ctypes
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile

PROJECT = Path(__file__).resolve().parents[1]
REVISION = 'fcddcde567bdeafd235829d4fe8519894b158e29'
REPOSITORY = 'https://github.com/elgatosf/streamdeck-obs-plugin2.git'

def run(*args, cwd=None):
    subprocess.run(list(args), cwd=cwd, check=True)

def publish(staged, output):
    if output.is_symlink() or (output.exists() and not output.is_dir()):
        raise ValueError(f'Unsafe OBS bridge output: {output}')
    if not output.exists():
        staged.rename(output)
        return
    # Linux can exchange two non-empty directories in one atomic operation.
    renameat2 = ctypes.CDLL(None, use_errno=True).renameat2
    renameat2.argtypes = [ctypes.c_int, ctypes.c_char_p, ctypes.c_int, ctypes.c_char_p, ctypes.c_uint]
    at_fdcwd, rename_exchange = -100, 2
    if renameat2(at_fdcwd, os.fsencode(staged), at_fdcwd, os.fsencode(output), rename_exchange):
        error = ctypes.get_errno()
        raise OSError(error, os.strerror(error), str(output))


def check_clean(source):
    if subprocess.check_output(
            ['git', '-C', str(source), 'status', '--porcelain',
             '--untracked-files=all', '--ignore-submodules=none'], text=True).strip():
        raise SystemExit('OBS bridge checkout must be clean.')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, default=PROJECT / 'target/release/obs-bridge')
    args = parser.parse_args()
    source = PROJECT / 'target/obs-bridge-source'
    if not source.exists():
        run('git', 'clone', '--no-checkout', REPOSITORY, str(source))
        run('git', 'checkout', '--detach', REVISION, cwd=source)
    head = subprocess.check_output(['git', '-C', str(source), 'rev-parse', 'HEAD'], text=True).strip()
    if head != REVISION:
        raise SystemExit(f'Expected pinned OBS bridge {REVISION}; checkout has {head}. Use a fresh target/obs-bridge-source checkout.')
    check_clean(source)
    run('git', 'submodule', 'update', '--init', '--recursive', cwd=source)
    check_clean(source)
    output = args.output.absolute()
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='.deckforge-obs-build-', dir=output.parent) as work:
        build = Path(work) / 'build'
        staged = Path(work) / 'package'
        run('cmake', '-S', str(PROJECT/'scripts/obs-bridge'), '-B', str(build), '-G', 'Ninja',
            f'-DUPSTREAM={source}', '-DCMAKE_BUILD_TYPE=Release')
        run('cmake', '--build', str(build), '--parallel', str(min(os.cpu_count() or 2, 2)))
        check_clean(source)
        staged.mkdir()
        shutil.copy2(build/'StreamDeckPlugin.so', staged/'StreamDeckPlugin.so')
        shutil.copytree(source/'data', staged/'data')
        for name in ('LICENSE.md', 'LICENSES.md'):
            shutil.copy2(source/name, staged/name)
        # Include submodule contents; exclude git internals.
        with tarfile.open(staged/'source.tar.gz', 'w:gz') as archive:
            def source_only(entry):
                return None if '.git' in Path(entry.name).parts else entry
            archive.add(source, arcname='upstream', filter=source_only)
            archive.add(PROJECT/'scripts/obs-bridge', arcname='linux-build')
        (staged/'build.json').write_text(json.dumps({
            'repository': REPOSITORY, 'revision': REVISION, 'version': '5.5.4.0-deckforge-linux',
            'sha256': hashlib.sha256((staged/'StreamDeckPlugin.so').read_bytes()).hexdigest(),
            'build': 'cmake -S linux-build -B build -DUPSTREAM="$PWD/upstream" -DCMAKE_BUILD_TYPE=Release && cmake --build build',
        }, indent=2)+'\n')
        publish(staged, output)
    print(output)

if __name__ == '__main__':
    main()
