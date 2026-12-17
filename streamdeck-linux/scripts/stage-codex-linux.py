#!/usr/bin/env python3
"""Stage an authenticated Codex plugin Linux candidate for isolated validation.

This is not an installer. GUI-dependent actions still need Linux adapters.
"""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import shutil

ORIGINAL = '799a9a85c0a68e90149549fa0ff9d78aeb504f7e78e7ff99f1a5036186f0544b'
PREFIX = ('import {discoverLinuxCli as deckforgeLinuxCli} from "./linux-discovery.mjs";\n'
          'import {openSelectedChat as deckforgeOpenChat, openDesktopRoute as deckforgeOpenDesktop} from "./desktop-routes.mjs";\n'
          'import {toggleDictation as deckforgeDictate, readCaptureState as deckforgeReadCapture, dictationKnown as deckforgeDictationKnown, dictationAvailability as deckforgeDictationAvailability, togglePanel as deckforgePanel, panelSupported as deckforgePanelSupported} from "./accessibility.mjs";\n')
PATCHES = [
    ('if("darwin"===e){const e=n();return{platform:"macos",path:null!=e&&w.isAbsolute(t)?w.join(t,"ipc","ipc.sock"):null,available:null!=e&&w.isAbsolute(t),appIdentity:"unified-chatgpt"}}',
     'if("darwin"===e||"linux"===e){const s=n();return{platform:"linux"===e?"linux":"macos",path:null!=s&&w.isAbsolute(t)?w.join(t,"ipc","ipc.sock"):null,available:null!=s&&w.isAbsolute(t),appIdentity:"unified-chatgpt"}}'),
    ('"macos"===this.endpoint.platform&&!this.isEndpointSafe(this.endpoint.path)',
     '["macos","linux"].includes(this.endpoint.platform)&&!this.isEndpointSafe(this.endpoint.path)'),
    ('"macos"===this.endpoint.platform?"unix-domain-socket":"unavailable"',
     '["macos","linux"].includes(this.endpoint.platform)?"unix-domain-socket":"unavailable"'),
    ('if("darwin"===t){const e=[["macos-system-codex",',
     'if("linux"===t){await u("linux-desktop",0,()=>deckforgeLinuxCli(n),!1)}else if("darwin"===t){const e=[["macos-system-codex",'),
    ('"darwin"!==t&&"win32"!==t?p="unsupported-platform"',
     '"darwin"!==t&&"win32"!==t&&"linux"!==t?p="unsupported-platform"'),
    ('"win32"!==this.platform&&"darwin"!==this.platform)return Promise.resolve()',
     '"win32"!==this.platform&&"darwin"!==this.platform&&"linux"!==this.platform)return Promise.resolve()'),
    ('isSupportedPlatform(){return"win32"===this.platform||"darwin"===this.platform}',
     'isSupportedPlatform(){return["win32","darwin","linux"].includes(this.platform)}'),
    ('const u=P$.foregroundTask(a);if(u.ok)',
     'const u="linux"===process.platform?await deckforgeOpenChat(P$,a,{stillSelected:()=>{const e=this.sharedSelection.snapshot().identity;return e?.hostId===a.hostId&&e.taskId===a.taskId}}):P$.foregroundTask(a);if(u.ok)'),
    ('function uC(e=process.platform){return"darwin"===e||"win32"===e}',
     'function uC(e=process.platform){return["darwin","win32","linux"].includes(e)}'),
    ('async function hC(e=oC,t=process.platform,n=hb,i=iC){',
     'async function hC(e=oC,t=process.platform,n=hb,i=iC){if("linux"===t)return deckforgeOpenDesktop("new-chat");'),
    ('async function Xx(e=process.platform,t={}){',
     'async function Xx(e=process.platform,t={}){if("linux"===e)return deckforgeOpenDesktop("launch");'),
    ('function Nb(e=process.platform){return"darwin"===e||"win32"===e}',
     'function Nb(e=process.platform){return["darwin","win32","linux"].includes(e)}'),
    ('async function Wb(e=process.platform,t=Ob,n=hb,i=Eb,s=db,o=Kw,r=Ob){',
     'async function Wb(e=process.platform,t=Ob,n=hb,i=Eb,s=db,o=Kw,r=Ob){if("linux"===e)return deckforgeDictate();'),
    ('new kP(void 0,void 0,void 0,"win32"===process.platform',
     'new kP(void 0,void 0,void 0,"linux"===process.platform?deckforgeReadCapture:"win32"===process.platform'),
    ('function kC(e=process.platform){return"darwin"===e||"win32"===e}',
     'function kC(e=process.platform){return["darwin","win32","linux"].includes(e)}'),
    ('function IC(e,t=process.platform){return"darwin"===t||("win32"===t&&void 0===e.destination||!1)}',
     'function IC(e,t=process.platform){return"linux"===t?deckforgePanelSupported(e):"darwin"===t||("win32"===t&&void 0===e.destination||!1)}'),
    ('async function $C(e,t=process.platform){',
     'async function $C(e,t=process.platform){if("linux"===t)return deckforgePanel(e);'),
    ('controlState(e,t=!1){return(n={available:this.dictationAvailable()&&!t,',
     'controlState(e,t=!1){return(n={available:this.dictationAvailable()&&!t&&("linux"!==this.platform||deckforgeDictationKnown()),'),
    ('const o=this.capture.get(e)??"idle";if("stopping"===o)continue;let r=o;',
     'const o=this.capture.get(e)??"idle";if("stopping"===o)continue;if("linux"===this.platform){const t=this.snapshotFor(e);if(t)try{await this.render(i,this.visibleSettingsFor(e)??{},t)}catch{}}let r=o;'),
    ('s("processing","idle","reader-failed","failure"),t="unknown"',
     's("processing","linux"===this.platform?"unknown":"idle","reader-failed","failure"),t="unknown"'),
    ('"transcribing"===t&&Date.now()<i?a():o("idle")',
     '"linux"===this.platform?("idle"===t?o("idle"):Date.now()<i?a():(this.cancelProcessingWatch(e.id),s("processing","unknown","reader-unconfirmed","failure"),void this.refreshAction(e.id))):"transcribing"===t&&Date.now()<i?a():o("idle")'),
    ('"processing"===this.capture.get(e.id)?(s("processing","idle","watch-failed","failure"),await o("idle"))',
     '"processing"===this.capture.get(e.id)?("linux"===this.platform?(this.cancelProcessingWatch(e.id),s("processing","unknown","watch-failed","failure"),this.refreshAction(e.id)):(s("processing","idle","watch-failed","failure"),await o("idle")))'),
    ('"processing"===this.capture.get(e.id)&&this.capture.set(e.id,"idle"),s("processing","idle","timer-failed","failure")',
     '"linux"!==this.platform&&"processing"===this.capture.get(e.id)&&this.capture.set(e.id,"idle"),s("processing","linux"===this.platform?"unknown":"idle","timer-failed","failure")'),
    ('xC="Needs Windows or macOS"',
     'xC="linux"===process.platform?"Needs a supported ChatGPT desktop app":"Needs Windows or macOS"'),
    ('function AC(e,t,n=process.platform,i={}){',
     'function AC(e,t,n=process.platform,i={}){if("linux"===n&&["dictate","toggle-panel"].includes(e))return{requirements:[{id:"linux-accessibility",label:"Visible English ChatGPT controls",state:"dictate"===e?deckforgeDictationAvailability():"checking",remedy:"Open one active ChatGPT window with desktop accessibility available. Controls are checked when used."}],notes:["dictate"===e?"Dictates into the visible composer. Stopping inserts text and never sends it.":"Panel destinations use the app menu. Terminal and Browser can create new sessions; Files can reuse its tab."]};'),
]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def patched(source):
    for old, new in PATCHES:
        if source.count(old) != 1:
            raise ValueError('Unrecognized Codex source boundary: ' + old[:65])
        source = source.replace(old, new)
    return PREFIX + source


def stage(plugin, reference, destination):
    if (destination.exists() or destination.is_symlink() or destination.resolve().is_relative_to(plugin.resolve())
            or plugin.resolve().is_relative_to(destination.resolve())):
        raise ValueError('Use a new separate candidate directory')
    root = Path(__file__).resolve().parents[1]
    spec = importlib.util.spec_from_file_location('spotify_patch', root / 'scripts/patch-spotify-linux.py')
    auth = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(auth)
    destination.parent.mkdir(parents=True, exist_ok=True)
    with auth.staged_bundle(plugin, destination.parent) as staged:
        manifest = auth.verify_staged(staged, reference)
        if (manifest.get('UUID') != 'com.elgato.openai-codex' or manifest.get('Version') != '1.0.0.8'
                or manifest.get('CodePath') != 'bin/bootstrap.js'):
            raise ValueError('Unexpected Codex plugin identity/version/entrypoint')
        if digest(staged / 'bin/plugin.js') != ORIGINAL:
            raise ValueError('Unrecognized Codex plugin backend')
        changed = patched((staged / 'bin/plugin.js').read_text())
        (staged / 'bin/plugin.js').write_text(changed)
        shutil.copy2(root / 'plugins/codex-linux/discovery.mjs', staged / 'bin/linux-discovery.mjs')
        for name in ['desktop-routes.mjs', 'accessibility.mjs', 'accessibility.py']:
            shutil.copy2(root / 'plugins/codex-linux' / name, staged / 'bin' / name)
        inspector = staged / 'ui/property-inspector.html'
        html = inspector.read_text()
        for old, new in [
            ('dictate: ["Dictates into ChatGPT or Codex."],',
             'dictate: ["Controls the visible English ChatGPT composer through desktop accessibility. Stop inserts the transcript; it never sends."],'),
            ('"Review and Files close if they are already open."',
             '"Bottom and Review toggle visibility. Terminal and Browser create sessions; Files can reuse its tab. Unavailable or ambiguous controls are refused."'),
        ]:
            if html.count(old) != 1:
                raise ValueError('Unrecognized Codex inspector note')
            html = html.replace(old, new)
        inspector.write_text(html)
        manifest.pop('Files', None)
        manifest.pop('Marketplace', None)
        manifest.update(Name='ChatGPT & Codex Linux candidate', OS=[{'Platform': 'linux', 'MinimumVersion': '1'}])
        (staged / 'manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')
        receipt = {'original_sha256': ORIGINAL, 'patched_sha256': digest(staged / 'bin/plugin.js'),
                   'discovery_sha256': digest(staged / 'bin/linux-discovery.mjs'),
                   'routes_sha256': digest(staged / 'bin/desktop-routes.mjs'),
                   'accessibility_js_sha256': digest(staged / 'bin/accessibility.mjs'),
                   'accessibility_py_sha256': digest(staged / 'bin/accessibility.py'), 'installed': False}
        (staged / '.deckforge-codex-linux.json').write_text(json.dumps(receipt, indent=2) + '\n')
        staged.rename(destination)
    return receipt


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('plugin', type=Path)
    parser.add_argument('--reference-app', type=Path, required=True)
    parser.add_argument('--destination', type=Path, required=True)
    args = parser.parse_args()
    print(json.dumps(stage(args.plugin.absolute(), args.reference_app.resolve(strict=True),
                           args.destination.absolute()), indent=2))
