#!/usr/bin/env python3
"""Accented/ligature title shaping, native font edits, restart and source preservation.

Runs in a private network/desktop/home with simulated hardware and no DBus.
"""
import argparse
import base64
import hashlib
import io
import json
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

from PIL import Image
from system_interop import Host
from native_action_wheel_interop import private_desktop
from native_editor_interop import cleanup, environment, result

ROOT = Path(__file__).resolve().parents[1]
TITLES = ['Café', 'Cafe\u0301', 'Åse', 'A\u030ase', 'office', 'o\ufb03ce']
from title_outline_interop import SCRIPT



def digest(data):
    return hashlib.sha256(data).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, default=ROOT/'target/release/deckforge')
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--inside', action='store_true')
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=True)
    if not args.inside:
        subprocess.run(['unshare', '--user', '--map-root-user', '--net', '--', sys.executable,
                        str(Path(__file__).resolve()), '--inside', '--binary', str(binary),
                        '--output', str(out)], check=True)
        return
    report = {'binary_sha256': digest(binary.read_bytes()), 'phases': [],
              'private_home_network_desktop': True, 'usb_access': False}
    with private_desktop(ROOT, out), tempfile.TemporaryDirectory(prefix='df-outline-') as tmp:
        root = Path(tmp)
        profile = root/'shaping.streamDeckProfile'
        archive = root/'export.streamDeckProfile'
        pid = '11111111-1111-4111-8111-111111111111'
        page = '22222222-2222-4222-8222-222222222222'
        pin = '33333333-3333-4333-8333-333333333333'
        prefix = pid+'.sdProfile/'
        buf = io.BytesIO()
        Image.new('RGB', (144, 144), 'white').save(buf, format='PNG')
        original = buf.getvalue()
        with zipfile.ZipFile(profile, 'w', zipfile.ZIP_DEFLATED) as z:
            z.writestr(prefix+'manifest.json', json.dumps({'Name': 'Title shaping', 'Version': '2.0',
                'Device': {'Model': '20GBD9901', 'UUID': ''},
                'Pages': {'Current': page, 'Default': pin, 'Pages': [page]}}))
            actions = {}
            for index, title in enumerate(TITLES):
                state = {'Title': title, 'FontFamily': 'DejaVu Sans', 'FontSize': 24,
                         'TitleAlignment': 'middle', 'TitleColor': '#ffffff', 'Image': 'white.png',
                         'Future': {'keep': 42}}
                state['OutlineThickness'] = 4
                actions[f'{index%4},{index//4}'] = {'UUID': 'com.elgato.streamdeck.system.text',
                    'States': [state], 'Settings': {'pastedText': 'unused', 'isTypingMode': False, 'outlineProbe': index}}
            z.writestr(prefix+'Profiles/'+page+'/manifest.json', json.dumps({
                'Controllers': [{'Type': 'Keypad', 'Actions': actions}]}))
            z.writestr(prefix+'Profiles/'+page+'/white.png', original)
            z.writestr(prefix+'Profiles/'+pin+'/manifest.json', json.dumps({'Controllers': []}))
        host = Host(binary, [], root/'state', out/'host.log').ready()
        try:
            host.post({'command': 'import_profile', 'path': str(profile)})
            images, counts = [], []
            slots = sorted(host.state()['slots'], key=lambda s: s['index'])
            assert len(slots) == 6
            for slot in slots:
                index = slot['settings']['outlineProbe']
                im = Image.open(io.BytesIO(base64.b64decode(slot['preview']))).convert('RGB')
                im.save(out/f'title-{index}.png')
                images.append(digest(im.tobytes()))
                counts.append(sum(min(p) < 220 for p in im.get_flattened_data()))
            report.update(pixel_hashes=images, non_white_pixels=counts)
            report['equivalent_pairs'] = [images[i] == images[i+1] for i in [0, 2, 4]]
            (out/'comparison.json').write_text(json.dumps(report, indent=2)+'\n')
            assert all(report['equivalent_pairs']), report['equivalent_pairs']
        finally:
            host.stop()
        profile.unlink()  # Restart/export must use the host's retained original asset.
        for phase in ['edit', 'restart']:
            script = root/'native.js'
            proof = root/(phase+'.json')
            script.write_text(SCRIPT.replace('__PHASE__', json.dumps(phase))
                              .replace('__EXPORT__', json.dumps(str(archive))))
            env = environment(root)
            env.update(DECKFORGE_WEBVIEW_TEST_SCRIPT=str(script),
                       DECKFORGE_WEBVIEW_TEST_RESULT=str(proof),
                       DECKFORGE_CAPTURE=str(out/(phase+'.png')))
            with (out/(phase+'.log')).open('w') as log:
                process = subprocess.Popen([str(binary), 'desktop', '--simulate', '--state',
                                            str(root/'state'), '--port', '0'], env=env,
                                           stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
                try:
                    code = process.wait(timeout=35)
                    value = result(proof)
                    assert code == 0 and value, (code, value, (out/(phase+'.log')).read_text()[-3000:])
                    for index, frame in enumerate(value['result'].pop('draft_frames', [])):
                        (out/f'font-{index}.png').write_bytes(base64.b64decode(frame.split(',')[-1]))
                    report['phases'].append(value['result'])
                finally:
                    cleanup(process)
        found = {}
        with zipfile.ZipFile(archive) as z:
            for name in z.namelist():
                if not name.endswith('manifest.json'):
                    continue
                for controller in json.loads(z.read(name)).get('Controllers', []):
                    for action in controller.get('Actions', {}).values():
                        index = action.get('Settings', {}).get('outlineProbe')
                        if index is not None:
                            found[index] = action
            assert set(found) == set(range(6))
            for index, action in found.items():
                state = action['States'][0]
                assert state['OutlineThickness'] == 4, (index, state)
                assert state['Title'] == TITLES[index], 'Shaping must not normalize saved title text'
                assert state['Future'] == {'keep': 42}
                assert action['Settings'] == {'pastedText': 'unused', 'isTypingMode': False, 'outlineProbe': index}
            assert any(z.read(name) == original for name in z.namelist() if name.endswith('.png'))
        report.update(export_preserves_original_unicode_unknown_fields_and_source_png=True, ok=True)
    (out/'proof.json').write_text(json.dumps(report, indent=2)+'\n')
    print('PASS accented/ligature title shaping, native font edits, restart and original Unicode/artwork export')


if __name__ == '__main__':
    main()
