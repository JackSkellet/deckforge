#!/usr/bin/env python3
"""Install a locally verified Codex derivative, retaining the authenticated original."""
import argparse
import importlib.util
import json
from pathlib import Path
import shutil
import tempfile


def install(plugin, candidate, reference):
    root = Path(__file__).resolve().parents[1]
    spec = importlib.util.spec_from_file_location('codex_stage', root / 'scripts/stage-codex-linux.py')
    stage = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(stage)
    spec = importlib.util.spec_from_file_location('spotify_patch', root / 'scripts/patch-spotify-linux.py')
    auth = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(auth)
    with auth.staged_bundle(candidate, plugin.parent) as snapshot:
        checked = json.loads((snapshot / '.deckforge-codex-linux.json').read_text())
        files = {'patched_sha256': 'bin/plugin.js', 'discovery_sha256': 'bin/linux-discovery.mjs',
                 'routes_sha256': 'bin/desktop-routes.mjs', 'accessibility_js_sha256': 'bin/accessibility.mjs',
                 'accessibility_py_sha256': 'bin/accessibility.py'}
        for key, file in files.items():
            if stage.digest(snapshot / file) != checked[key]:
                raise ValueError('Candidate changed after staging: ' + file)
        with auth.staged_bundle(plugin, plugin.parent) as existing:
            marker = existing / '.deckforge-codex-linux.json'
            if marker.exists():
                saved = json.loads(marker.read_text())
                if all(saved.get(key) == checked[key] and stage.digest(existing / file) == checked[key] for key, file in files.items()):
                    print('Identical Codex Linux adaptation already installed.')
                    return None
                raise ValueError('Existing adaptation differs; retain/restore its original before updating')
        with tempfile.TemporaryDirectory(prefix='.codex-linux-', dir=plugin.parent) as temporary:
            staged = Path(temporary) / plugin.name
            actual = stage.stage(plugin, reference, staged)
            if any(actual[key] != checked[key] for key in files):
                raise ValueError('Current source differs from the tested candidate')
            if (staged / 'ui/property-inspector.html').read_bytes() != (snapshot / 'ui/property-inspector.html').read_bytes():
                raise ValueError('Current inspector differs from the tested candidate')
            manifest = json.loads((staged / 'manifest.json').read_text())
            manifest.update(Name='ChatGPT & Codex for Linux', Description='Local Linux IPC and desktop-accessibility adaptation of ChatGPT & Codex.')
            (staged / 'manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')
            backup = auth.backup_path(plugin, 'codex')
            (staged / marker.name).write_text(json.dumps({**actual, 'installed': True, 'original_backup': str(backup)}, indent=2) + '\n')
            shutil.copy2(root / 'plugins/codex-linux/README.md', staged / 'README-linux.md')
            plugin.rename(backup)
            try:
                staged.rename(plugin)
            except BaseException:
                backup.rename(plugin)
                raise
    print('Installed ChatGPT & Codex for Linux. Authenticated original backup:', backup)
    return backup


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('plugin', type=Path)
    parser.add_argument('--candidate', type=Path, required=True)
    parser.add_argument('--reference-app', type=Path, required=True)
    args = parser.parse_args()
    install(args.plugin.absolute(), args.candidate.absolute(), args.reference_app.resolve(strict=True))
