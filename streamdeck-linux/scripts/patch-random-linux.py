#!/usr/bin/env python3
"""Adapt an authenticated Password Generator bundle using pinned clipboard tools.

No vendor bundle or third-party executables are redistributed by this script.
Supply locally extracted Arch x86_64 xclip 0.13-6 and wl-clipboard 1:2.3.0-1.
"""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import shutil
import tempfile

PREFIX = 'import { fileURLToPath as deckforgeClipboardPath } from "node:url";\n'
TOOLS = {
    'xclip': '1a757a1ae88441c9fc6101c0750d86a1afb5cb7b2073a0ed98967c41dc292d20',
    'wl-copy': '22638b83ecbbe4d639cb47f3c6680d41df2a86e7aa82fdd99609cc26b5fd9c3a',
}
PATCHES = [
    ('    switch (platform()) {\n        case "darwin":', '''    switch (platform()) {
        case "linux": {
            const wayland = Boolean(process.env.WAYLAND_DISPLAY);
            if (!wayland && !process.env.DISPLAY) {
                throw new Error("Clipboard needs a Wayland or X11 desktop session.");
            }
            const tool = wayland ? "wl-copy" : "xclip";
            return {
                command: deckforgeClipboardPath(new URL("./clipboard-tools/" + tool, import.meta.url)),
                args: wayland ? ["--type", "text/plain;charset=utf-8"] : ["-selection", "clipboard"],
            };
        }
        case "darwin":'''),
    ('        const child = spawn(command, args);',
     '        const child = spawn(command, args, { stdio: ["pipe", "ignore", "ignore"], timeout: 5000, killSignal: "SIGKILL" });'),
]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def patched(source):
    for old, new in PATCHES:
        if source.count(old) != 1:
            raise ValueError('Unsupported Password Generator bundle; no files changed')
        source = source.replace(old, new)
    return PREFIX + source


def patch(plugin, reference, clipboard_tools):
    root = Path(__file__).resolve().parents[1]
    spec = importlib.util.spec_from_file_location('spotify_patch', root / 'scripts/patch-spotify-linux.py')
    auth = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(auth)
    with auth.staged_bundle(plugin, plugin.parent) as stage, tempfile.TemporaryDirectory(prefix='random-tools-') as tools:
        staged_tools = Path(tools) / 'clipboard-tools'
        auth.copy_bundle(clipboard_tools, staged_tools)
        tool_hashes = {name: digest(staged_tools / name) for name in TOOLS}
        for name, expected in TOOLS.items():
            if tool_hashes[name] != expected:
                raise ValueError('Unrecognized clipboard executable: ' + name)
        entry = stage / 'bin/plugin.js'
        source = entry.read_text()
        if source.startswith(PREFIX):
            receipt = json.loads((stage / '.deckforge-random-linux.json').read_text())
            if (all(new in source for _, new in PATCHES)
                    and digest(entry) == receipt['patched_sha256']
                    and all(digest(entry.parent / 'clipboard-tools' / name) == expected
                            for name, expected in TOOLS.items())):
                print('Identical Password Generator Linux adaptation already installed.')
                return None
            raise ValueError('Existing adaptation differs; restore its backup before updating.')
        manifest = auth.verify_staged(stage, reference)
        if (manifest.get('UUID') != 'io.viaduct.generate-random'
                or manifest.get('Version') != '1.3.0.0'
                or manifest.get('CodePath') != 'bin/plugin.js'):
            raise ValueError('Unexpected Password Generator identity, version or entrypoint')
        original_sha256 = digest(entry)
        entry.write_text(patched(entry.read_text()))
        destination = entry.parent / 'clipboard-tools'
        destination.mkdir(mode=0o700)
        for name in TOOLS:
            shutil.copy2(staged_tools / name, destination / name)
            (destination / name).chmod(0o755)
        # Preserve local provenance and license references alongside the tools.
        shutil.copy2(root / 'plugins/random-linux/README.md', destination / 'README.md')
        for license_name in ['GPL-2.0-only.txt', 'GPL-3.0-or-later.txt']:
            shutil.copy2(Path('/usr/share/licenses/spdx') / license_name, destination)
        manifest.pop('Files', None)
        manifest.pop('Marketplace', None)
        manifest.update(Name='Password Generator for Linux',
                        Description='Local Linux clipboard adaptation of Password Generator.',
                        OS=[{'Platform': 'linux', 'MinimumVersion': '1'}])
        (stage / 'manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')
        (stage / '.deckforge-random-linux.json').write_text(json.dumps({
            'original_sha256': original_sha256,
            'patched_sha256': digest(stage / 'bin/plugin.js'),
            'clipboard_tools_sha256': tool_hashes,
        }, indent=2) + '\n')
        backup = auth.publish(stage, plugin, 'random')
    print('Installed Password Generator for Linux. Authenticated original backup:', backup)
    return backup


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('plugin', type=Path)
    parser.add_argument('--reference-app', type=Path, required=True)
    parser.add_argument('--clipboard-tools', type=Path, required=True)
    args = parser.parse_args()
    patch(args.plugin.absolute(), args.reference_app.resolve(strict=True),
          args.clipboard_tools.absolute())
