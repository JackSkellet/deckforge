#!/usr/bin/env python3
"""Replace Windows-only monitor access in an authenticated Brightness 1.1 bundle."""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import shutil

ORIGINAL = '5ab00081758438b1755cbbaf706f4d3383b7d7312924362826245fea54c3fa90'


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def patched(source):
    changes = [
        ('import{DisplayManager as m}from"@raphiiko/ddc-node";import y from"koffi";',
         'import{DisplayManager as m}from"./ddcutil.mjs";'),
        ('generateStableIdFromEdid(e,t){',
         'generateStableIdFromEdid(e,t){if("ddcutil"===e.backend)return e.displayId;'),
        ('id:`fallback:${e.backend}:${e.index}`',
         'id:"ddcutil"===e.backend?e.displayId:`fallback:${e.backend}:${e.index}`'),
    ]
    for old, new in changes:
        if source.count(old) != 1:
            raise ValueError('Unsupported Brightness source; no files changed')
        source = source.replace(old, new)
    start = source.index('const qp=y.struct("RECT",')
    end = source.index('class Oh{', start)
    source = source[:start] + source[end:]
    start = source.index('getWinApiEnrichmentData(){')
    end = source.index('resolveDisplay(e,t,r){', start)
    source = source[:start] + 'getWinApiEnrichmentData(){return{physicalMapping:[],registryInfo:new Map}}' + source[end:]
    return source


def patch(plugin, reference):
    root = Path(__file__).resolve().parents[1]
    spec = importlib.util.spec_from_file_location('spotify_patch', root / 'scripts/patch-spotify-linux.py')
    auth = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(auth)
    with auth.staged_bundle(plugin, plugin.parent) as stage:
        entry = stage / 'bin/plugin.js'
        shim = root / 'plugins/brightness-linux/ddcutil.mjs'
        receipt = stage / '.deckforge-brightness-linux.json'
        if receipt.exists():
            saved = json.loads(receipt.read_text())
            if digest(entry) == saved['patched_sha256'] and digest(entry.parent / shim.name) == digest(shim):
                print('Identical Display Brightness Linux adaptation already installed.')
                return None
            raise ValueError('Existing adaptation differs; restore its backup before updating.')
        if digest(entry) != ORIGINAL:
            raise ValueError('Unrecognized Brightness backend; no files changed')
        manifest = auth.verify_staged(stage, reference)
        if (manifest.get('UUID') != 'co.raphii.streamdeck-display-brightness'
                or manifest.get('Version') != '1.1.0.0' or manifest.get('CodePath') != 'bin/plugin.js'):
            raise ValueError('Unexpected Brightness identity, version or entrypoint')
        changed = patched(entry.read_text())
        (stage / 'bin/plugin.js').write_text(changed)
        shutil.copy2(shim, stage / 'bin' / shim.name)
        shutil.copy2(root / 'plugins/brightness-linux/README.md', stage / 'README-linux.md')
        manifest.pop('Files', None)
        manifest.pop('Marketplace', None)
        manifest.update(Name='Display Brightness Control for Linux',
                        Description='Local Linux ddcutil adaptation of Display Brightness Control.',
                        OS=[{'Platform': 'linux', 'MinimumVersion': '1'}])
        (stage / 'manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')
        (stage / receipt.name).write_text(json.dumps({
            'original_sha256': ORIGINAL, 'patched_sha256': digest(stage / 'bin/plugin.js'),
            'adapter_sha256': digest(shim),
        }, indent=2) + '\n')
        backup = auth.publish(stage, plugin, 'brightness')
    print('Installed Display Brightness Control for Linux. Authenticated original backup:', backup)
    return backup


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('plugin', type=Path)
    parser.add_argument('--reference-app', type=Path, required=True)
    args = parser.parse_args()
    patch(args.plugin.absolute(), args.reference_app.resolve(strict=True))
