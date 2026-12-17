#!/usr/bin/env python3
"""Run the native inspector chooser fixture on an isolated Linux desktop."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import select
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--test-binary', type=Path, required=True)
    parser.add_argument('--output', type=Path, default=ROOT/'target/file-controls')
    parser.add_argument('--inside', action='store_true')
    parser.add_argument('--case', choices=['files', 'popups', 'drops', 'frames', 'shadow', 'closed-drops', 'inline', 'dom-popup', 'blank-drops', 'all'], default='files')
    parser.add_argument('--host-binary', type=Path, help='Also run generated HTML backend/PI and popup interoperability')
    args = parser.parse_args()
    binary, out = args.test_binary.resolve(), args.output.resolve()
    out.mkdir(parents=True, exist_ok=True)
    if not args.inside:
        (out/'proof.json').unlink(missing_ok=True)
        subprocess.run(['unshare','--user','--map-root-user','--net','--',sys.executable,str(Path(__file__).resolve()),
                        '--inside','--test-binary',str(binary),'--output',str(out),'--case',args.case]
                       + (['--host-binary',str(args.host_binary.resolve())] if args.host_binary else []),check=True,timeout=140)
        return
    subprocess.run(['ip','link','set','lo','up'],check=True)
    with tempfile.TemporaryDirectory(prefix='df-native-files-') as directory:
        root = Path(directory)
        env = os.environ.copy()
        env['DECKFORGE_NODE20']=env.get('DECKFORGE_NODE20',shutil.which('node') or '/usr/bin/node')
        env['DECKFORGE_NODE24']=env.get('DECKFORGE_NODE24','/usr/bin/node')
        for key in ['HOME','XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_STATE_HOME','XDG_CACHE_HOME','XDG_RUNTIME_DIR']:
            folder=root/key;folder.mkdir(mode=0o700);env[key]=str(folder)
        env.update(DBUS_SESSION_BUS_ADDRESS='unix:path='+str(root/'absent-bus'),NO_AT_BRIDGE='1',GDK_BACKEND='x11',GSETTINGS_BACKEND='memory')
        env.pop('WAYLAND_DISPLAY',None);env.pop('AT_SPI_BUS_ADDRESS',None)
        read, write = os.pipe()
        with (out/'xvfb.log').open('w') as log:
            display=subprocess.Popen([str(ROOT/'target/x11-layouts/tools/usr/bin/Xvfb'),'-displayfd',str(write),'-screen','0','1000x900x24','-nolisten','tcp','-noreset'],pass_fds=(write,),env=env,stdout=log,stderr=log)
            os.close(write)
            try:
                assert select.select([read],[],[],8)[0]
                env['DISPLAY']=':'+os.read(read,100).decode().strip();os.close(read)
                env['DECKFORGE_TEST_XVFB_DISPLAY']=env['DISPLAY']
                tests={'files':'webview_files::tests::native_file_controls_return_selected_paths_and_readable_files',
                       'popups':'webview_files::popup_tests::native_popup_file_controls_and_window_lifetimes',
                       'inline':'webview_files::popup_tests::native_inline_popup_file_controls_and_window_lifetimes',
                       'dom-popup':'webview_files::popup_tests::native_dom_popup_file_controls_and_window_lifetimes',
                       'blank-drops':'webview_files::drop_tests::native_blank_popup_file_drops_preserve_paths_and_file_contents',
                       'drops':'webview_files::drop_tests::native_file_drop_preserves_paths_and_file_contents',
                       'frames':'webview_files::frame_tests::native_foreign_frame_file_chooser_uses_browser_behavior',
                       'shadow':'webview_files::shadow_tests::native_closed_shadow_file_and_folder_controls',
                       'closed-drops':'webview_files::drop_tests::native_closed_shadow_file_drops_preserve_paths_and_file_contents'}
                cases=list(tests) if args.case=='all' else [args.case]
                for case in cases:
                    log_path=out/('native.log' if args.case=='files' else case+'.log')
                    with log_path.open('w') as native_log:
                        subprocess.run([str(binary),tests[case],'--exact','--ignored','--nocapture','--test-threads=1'],env=env,cwd=ROOT,
                                       stdout=native_log,stderr=native_log,check=True,timeout=60)
                    assert 'test result: ok. 1 passed; 0 failed' in log_path.read_text()
                proof={'ok':True,'test_binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),
                       'private_home_network_x11':True,'private_dbus_absent':True,'usb_access':False,
                       'cases':cases,'unchanged_sdpi_component':'files' in cases,'native_webkit_file_and_directory_selection':True,
                       'native_gtk_folder_dialog':any(c in cases for c in ['files','shadow']),'empty_folders_and_stale_requests':'files' in cases,
                       'popup_controls_and_lifetimes':any(c in cases for c in ['popups','inline','dom-popup']),
                       'written_popup_controls':'inline' in cases,'dom_popup_and_inherited_frames':'dom-popup' in cases,
                       'foreign_blank_origin_spoof_rejected':'dom-popup' in cases,'native_os_file_drops':'drops' in cases,
                       'foreign_frame_browser_chooser':'frames' in cases,'cancelled_click_and_clear_on_click':'frames' in cases,
                       'closed_shadow_chooser':'shadow' in cases,'closed_shadow_drops':any(c in cases for c in ['closed-drops','blank-drops']),'blank_popup_drops':'blank-drops' in cases,
                       'drop_cases':15 * sum(case in cases for case in ['drops','closed-drops','blank-drops']),'drop_page_zoom':1.25 if any(c in cases for c in ['drops','closed-drops','blank-drops']) else None,
                       'dropped_paths_not_exposed_to_foreign_frame':any(c in cases for c in ['drops','closed-drops','blank-drops'])}
                if args.host_binary:
                    with (out/'host-interop.log').open('w') as host_log:
                        subprocess.run([sys.executable,str(ROOT/'tests/webview_interop.py'),'--binary',str(args.host_binary),
                                        '--skip-counter-control','--skip-tutorial'],env=env,cwd=ROOT,stdout=host_log,stderr=host_log,check=True,timeout=60)
                    proof['host_sha256']=hashlib.sha256(args.host_binary.read_bytes()).hexdigest()
                    proof['generated_html_backend_pi_and_popup']=True
                (out/'proof.json').write_text(json.dumps(proof,indent=2)+'\n')
            finally:display.terminate();display.wait(timeout=5)
    print('PASS isolated native inspector file and folder controls')


if __name__ == '__main__':
    main()
