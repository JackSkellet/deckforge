#!/usr/bin/env python3
"""Imported title outlines, native font edits, restart and lossless artwork export.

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
WIDTHS = [0, 1, 4, 2, -1, None]
SCRIPT = r'''
const b=window.deckforge, cmd=p=>b.request('command',p), snap=()=>b.request('snapshot');
const pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(f,label)=>{for(let i=0;i<160;i++){const v=await f();if(v)return v;await pause(35)}throw Error(label)};
const check=(ok,label)=>{if(!ok)throw Error(label)};
const key=async index=>(await snap()).slots.find(s=>s.controller==='Keypad'&&s.index===index);
const button=text=>[...document.querySelectorAll('button')].find(e=>e.textContent.trim()===text&&!e.disabled);
const field=label=>[...document.querySelectorAll('.appearance-options label')].find(e=>e.querySelector('span')?.textContent===label)?.querySelector('input,select');
function set(input,value){Object.getOwnPropertyDescriptor(input.tagName==='SELECT'?HTMLSelectElement.prototype:HTMLInputElement.prototype,'value').set.call(input,String(value));input.dispatchEvent(new Event(input.tagName==='SELECT'?'change':'input',{bubbles:true}));}
await until(async()=>{const s=await snap();check(s.simulate,'Simulation required');return s.slots.length===6},'imported profile');
const current=await key(2);
check(current.appearance.title_parameters.outlineThickness===4,'Imported outline lost');
if(__PHASE__==='edit'){
 document.querySelectorAll('.deck-key')[2].click();
 await until(async()=>(await b.request('ui_state_get'))?.selected?.index===2,'selected key');
 const details=await until(()=>document.querySelector('.appearance-options'),'appearance');
 if(!details.open)details.querySelector('summary').click();
 await until(()=>field('Font family')?.querySelector('option[value="DejaVu Serif"]'),'font list');
 async function settled(size,family,previous){
  await until(async()=>{const u=await b.request('ui_state_get');const drafts=Object.values(u?.drafts??{});return drafts.some(d=>d?.appearanceEdits?.[0]?.title_parameters?.fontSize===size&&(!family||d?.appearanceEdits?.[0]?.title_parameters?.fontFamily===family))},'font draft retained');
  return until(()=>{const img=document.querySelector('.selected-art[aria-busy="false"] img[alt="Draft appearance preview"]');return img?.complete&&img.naturalWidth>0&&img.src!==previous&&img.src},'completed changed font preview');
 }
 set(field('Font size'),18);
 const smaller=await settled(18,null,null);
 set(field('Font family'),'DejaVu Serif');
 const serif=await settled(18,'DejaVu Serif',smaller);
 check((await key(2)).preview===current.preview,'Unsaved draft changed key');
 (await until(()=>button('Save changes'),'Save')).click();
 const saved=await until(async()=>{const s=await key(2);return s.appearance.title_parameters.fontSize===18&&s.appearance.title_parameters.fontFamily==='DejaVu Serif'&&s},'saved font edit');
 check(saved.appearance.title_parameters.outlineThickness===4,'Font edit discarded outline');
 check(saved.preview!==current.preview,'Saved title did not redraw');
 return {font_size_and_family_change_pixels:true,outline_preserved_on_font_edit:true,draft_frames:[smaller,serif],usb_access:false};
}
check(current.appearance.title_parameters.fontSize===18&&current.appearance.title_parameters.fontFamily==='DejaVu Serif','Font edit lost on restart');
await cmd({command:'export_profile',path:__EXPORT__});
return {restart_preserved:true,usb_access:false};
'''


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
        profile = root/'outline.streamDeckProfile'
        archive = root/'export.streamDeckProfile'
        pid = '11111111-1111-4111-8111-111111111111'
        page = '22222222-2222-4222-8222-222222222222'
        pin = '33333333-3333-4333-8333-333333333333'
        prefix = pid+'.sdProfile/'
        buf = io.BytesIO()
        Image.new('RGB', (144, 144), 'white').save(buf, format='PNG')
        original = buf.getvalue()
        with zipfile.ZipFile(profile, 'w', zipfile.ZIP_DEFLATED) as z:
            z.writestr(prefix+'manifest.json', json.dumps({'Name': 'Title outlines', 'Version': '2.0',
                'Device': {'Model': '20GBD9901', 'UUID': ''},
                'Pages': {'Current': page, 'Default': pin, 'Pages': [page]}}))
            actions = {}
            for index, width in enumerate(WIDTHS):
                state = {'Title': 'READ', 'FontFamily': 'DejaVu Sans', 'FontSize': 24,
                         'TitleAlignment': 'middle', 'TitleColor': '#ffffff', 'Image': 'white.png',
                         'Future': {'keep': 42}}
                if width is not None:
                    state['OutlineThickness'] = width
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
                im.save(out/f'outline-{index}.png')
                images.append(digest(im.tobytes()))
                counts.append(sum(min(p) < 220 for p in im.get_flattened_data()))
            report.update(pixel_hashes=images, non_white_pixels=counts)
            assert len(set(images[:3])) == 3 and counts[2] > counts[1] > counts[0] == 0, report
            assert images[3] == images[4] == images[5], 'Default and negative width differ'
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
                expected = 2 if WIDTHS[index] is None else WIDTHS[index]
                assert state['OutlineThickness'] == expected, (index, state)
                assert state['Future'] == {'keep': 42}
                assert action['Settings'] == {'pastedText': 'unused', 'isTypingMode': False, 'outlineProbe': index}
            assert any(z.read(name) == original for name in z.namelist() if name.endswith('.png'))
        report.update(export_preserves_widths_unknown_fields_and_source_png=True, ok=True)
    (out/'proof.json').write_text(json.dumps(report, indent=2)+'\n')
    print('PASS outline contrast, defaults, native font edits, restart and original artwork export')


if __name__ == '__main__':
    main()
