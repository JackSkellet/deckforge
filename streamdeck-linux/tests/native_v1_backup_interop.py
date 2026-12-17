#!/usr/bin/env python3
"""Generated v1 backup: native restore, title rendering, navigation and restart.

Private HOME, network namespace and X server; no plugins, device or account access.
These are evidence-based synthetic fixtures, not vendor-produced backups.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import select
import subprocess
import sys
import tempfile
import zipfile
from native_editor_interop import cleanup, result

ROOT = Path(__file__).resolve().parents[1]
ID = '81111111-1111-4111-8111-111111111111'
SECOND = '82222222-2222-4222-8222-222222222222'
FOLDER = '83333333-3333-4333-8333-333333333333'
SCRIPT = r'''
const b=window.deckforge,api=p=>b.request('profile_backups',p),cmd=p=>b.request('command',p),snap=()=>b.request('snapshot');
const pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(f,label)=>{for(let i=0;i<400;i++){const v=await f();if(v)return v;await pause(25)}throw Error('Timeout '+label)};
if(!(await snap()).simulate)throw Error('Private simulation required');
if(__RESTORE__){
 const review=await api({operation:'inspect',path:__SOURCE__});
 if(review.profiles.length!==1||review.profiles[0].warning_count<1)throw Error('Migration review missing');
 const dialog=await until(()=>document.querySelector('dialog[open]')?.textContent.includes('Review replacement')&&document.querySelector('dialog[open]'),'native restore review');
 const restore=()=>[...dialog.querySelectorAll('button')].find(e=>e.textContent.trim()==='Restore profiles');
 const consent=dialog.querySelector('input[type="checkbox"]');
 if(consent.checked||!restore().disabled)throw Error('Restore skipped explicit consent');
 consent.click();await until(()=>!restore().disabled,'enabled restore');restore().click();
 await until(()=>dialog.textContent.includes('Profiles restored. Recovery backup:'),'completed restore');
 dialog.querySelector('[aria-label="Close Profile backups"]').click();
 await until(()=>!document.querySelector('dialog[open]'),'closed backup dialog');
}
await until(()=>document.body.textContent.includes('Legacy native fixture'),'rendered restored profile');
const first=(await snap()).library.active_page;
const tap=async index=>{await cmd({command:'input',event:'keyDown',index});await cmd({command:'input',event:'keyUp',index});};
await tap(2);await until(async()=>(await snap()).library.active_page===__SECOND__,'legacy Next link');
await tap(0);await until(async()=>(await snap()).library.active_page===first,'Previous page');
await tap(1);await until(async()=>{const s=await snap();return s.library.active_page===__FOLDER__&&s.library.folder_depth===1},'legacy folder');
await tap(0);await until(async()=>{const s=await snap();return s.library.active_page===first&&s.library.folder_depth===0},'folder return');
const slot=(await snap()).slots.find(s=>s.index===0);
const font=slot.appearance.title_parameters;
if(slot.title!=='Old title'||font.fontFamily!=='DejaVu Serif'||font.fontSize!==24||font.fontStyle!=='Bold')throw Error('Legacy title style lost');
(await until(()=>document.querySelector('.deck-key'),'first key')).click();
const options=await until(()=>document.querySelector('.appearance-options'),'appearance section');if(!options.open)options.querySelector('summary').click();
await until(()=>document.querySelector('.selected-art[aria-busy="false"] img')?.complete,'rendered migrated title');
await api({operation:'export',path:__EXPORT__});
return {first_page:first,font,legacy_navigation:true,native_restore_consent:__RESTORE__,original_source_required:__RESTORE__,usb_access:false};
'''


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, default=ROOT/'target/release/deckforge')
    parser.add_argument('--output', type=Path, default=ROOT/'target/profile-backups/v1-native')
    parser.add_argument('--inside', action='store_true')
    args = parser.parse_args()
    binary, out = args.binary.resolve(), args.output.resolve()
    out.mkdir(parents=True, exist_ok=True)
    if not args.inside:
        (out/'proof.json').unlink(missing_ok=True)
        subprocess.run(['unshare','--user','--map-root-user','--net','--',sys.executable,str(Path(__file__).resolve()),
                        '--inside','--binary',str(binary),'--output',str(out)],check=True,timeout=120)
        return
    subprocess.run(['ip','link','set','lo','up'],check=True)
    with tempfile.TemporaryDirectory(prefix='df-v1-backup-') as directory:
        root = Path(directory)
        for key in ['HOME','XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_STATE_HOME','XDG_CACHE_HOME','XDG_RUNTIME_DIR']:
            folder=root/key;folder.mkdir(mode=0o700);os.environ[key]=str(folder)
        os.environ.update(DBUS_SESSION_BUS_ADDRESS='unix:path='+str(root/'absent-bus'),NO_AT_BRIDGE='1',GDK_BACKEND='x11')
        os.environ.pop('WAYLAND_DISPLAY',None);os.environ.pop('AT_SPI_BUS_ADDRESS',None)
        source, exported, state = root/'legacy.streamDeckProfilesBackup',root/'export.streamDeckProfilesBackup',root/'state'
        prefix=ID+'.sdProfile/'
        original=json.dumps({'Version':'1.0','Name':'Legacy native fixture','DeviceModel':'20GBD9901','DeviceUUID':'',
            'Actions':{'0,0':{'UUID':'com.elgato.streamdeck.system.text','Settings':{'text':'never executed'},
                'States':[{'Title':'Old title','FFamily':'DejaVu Serif','FSize':18,'FStyle':'Bold','TitleShow':'show','TitleAlignment':'middle'}]},
                '1,0':{'UUID':'com.elgato.streamdeck.profile.openchild','Settings':{'ProfileUUID':FOLDER}},
                '2,0':{'UUID':'com.elgato.streamdeck.page.next','Settings':{'ProfileUUID':SECOND}}}},indent=2).encode()
        with zipfile.ZipFile(source,'w',zipfile.ZIP_DEFLATED) as archive:
            archive.writestr(prefix+'manifest.json',original)
            archive.writestr(prefix+f'Profiles/{SECOND}.sdProfile/manifest.json',json.dumps({'Actions':{'0,0':{'UUID':'com.elgato.streamdeck.page.previous'}}}))
            archive.writestr(prefix+f'Profiles/{FOLDER}.sdProfile/manifest.json',json.dumps({'Actions':{'0,0':{'UUID':'com.elgato.streamdeck.profile.backtoparent'}}}))
            archive.writestr(prefix+'unknown.bin',b'original unknown bytes')
        source_hash=hashlib.sha256(source.read_bytes()).hexdigest()
        read,write=os.pipe()
        with (out/'xvfb.log').open('w') as display_log:
            display=subprocess.Popen([str(ROOT/'target/x11-layouts/tools/usr/bin/Xvfb'),'-displayfd',str(write),'-screen','0','1280x1000x24','-nolisten','tcp','-noreset'],pass_fds=(write,),stdout=display_log,stderr=display_log)
            os.close(write)
            try:
                assert select.select([read],[],[],8)[0]
                os.environ['DISPLAY']=':'+os.read(read,100).decode().strip();os.close(read)
                phases=[]
                for phase in ['restore','restart']:
                    script=root/(phase+'.js')
                    code=SCRIPT.replace('__RESTORE__',json.dumps(phase=='restore')).replace('__SOURCE__',json.dumps(str(source))).replace('__EXPORT__',json.dumps(str(exported))).replace('__SECOND__',json.dumps(SECOND)).replace('__FOLDER__',json.dumps(FOLDER))
                    script.write_text(code);proof=root/(phase+'.json')
                    env={**os.environ,'DECKFORGE_WEBVIEW_TEST_SCRIPT':str(script),'DECKFORGE_WEBVIEW_TEST_RESULT':str(proof),'DECKFORGE_CAPTURE':str(out/(phase+'.png'))}
                    with (out/(phase+'.log')).open('w') as log:
                        app=subprocess.Popen([str(binary),'desktop','--simulate','--state',str(state),'--port','0'],env=env,stdout=log,stderr=log)
                        try:
                            assert app.wait(timeout=50)==0,(out/(phase+'.log')).read_text()[-3000:]
                            phases.append(result(proof)['result'])
                        finally:cleanup(app)
                    with zipfile.ZipFile(exported) as archive:
                        blobs=[archive.read(name) for name in archive.namelist()]
                        assert original in blobs and b'original unknown bytes' in blobs
                    if phase=='restore':
                        assert hashlib.sha256(source.read_bytes()).hexdigest()==source_hash
                        source.unlink()
                assert phases[0]['first_page']==phases[1]['first_page']
                assert list((state/'profile-recovery').glob('*.streamDeckProfilesBackup'))
                proof={'ok':True,'host_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'phases':phases,
                       'original_bytes_preserved':True,'recovery_created':True,'private_home_network_x11':True,'vendor_generated_backup':False}
                (out/'proof.json').write_text(json.dumps(proof,indent=2)+'\n')
            finally:display.terminate();display.wait(timeout=5)
    print('PASS native v1 backup restore, page/folder navigation, fonts, export and restart after source deletion')


if __name__ == '__main__':
    main()
