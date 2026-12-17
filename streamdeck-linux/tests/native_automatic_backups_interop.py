#!/usr/bin/env python3
"""Real scheduled worker, native policy controls, managed retention/review and restart."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import select
import subprocess
import sys
import tempfile
import time
from system_interop import Host
from native_editor_interop import cleanup, result

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = r'''
const b=window.deckforge,api=p=>b.request('profile_backups',p),phase=__PHASE__;
const pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(fn,label)=>{for(let i=0;i<400;i++){const value=await fn();if(value)return value;await pause(50)}throw Error('Timeout '+label+' '+(document.querySelector('[role=alert]')?.textContent||''))};
if(!(await b.request('snapshot')).simulate)throw Error('Private simulation required');
const status=await until(async()=>{const s=await api({operation:'automatic_status'});return s.last_success&&s.backups.length&&s},'real scheduled copy');
await until(()=>document.body.textContent.includes('Scheduled fixture profile'),'saved profile rendered');
const launcher=await until(()=>[...document.querySelectorAll('button')].find(e=>e.textContent.trim()==='Profile backups…'),'backup launcher');launcher.click();
const dialog=await until(()=>document.querySelector('dialog[open]'),'backup dialog');
const button=name=>[...dialog.querySelectorAll('button')].find(e=>e.textContent.trim()===name);
const schedule=await until(()=>dialog.querySelector('[aria-label="Backup schedule"]'),'schedule control');
if(phase==='configure'){
 if(!status.backups.some(e=>e.reason==='scheduled'))throw Error('Background scheduler did not run');
 schedule.value='1';schedule.dispatchEvent(new Event('change',{bubbles:true}));
 const retain=dialog.querySelector('[aria-label="Automatic backup retention"]');retain.value='5';retain.dispatchEvent(new Event('change',{bubbles:true}));
 button('Save backup settings').click();
 await until(async()=>{const s=await api({operation:'automatic_status'});return s.preferences.enabled&&s.preferences.interval_hours===1&&s.preferences.retain===5},'saved policy');
 await until(()=>!button('Back up saved profiles now').disabled,'backup control ready');
 const count=(await api({operation:'automatic_status'})).backups.length;
 button('Back up saved profiles now').click();
 await until(async()=>(await api({operation:'automatic_status'})).backups.length>count,'manual snapshot');
 for(let i=0;i<5;i++)await api({operation:'automatic_run'});
 await until(()=>[...dialog.querySelectorAll('button')].filter(e=>e.textContent==='Review backup').length===5,'retained list');
 return {phase,scheduled:true,policy_saved:true,manual_copy:true,retained:(await api({operation:'automatic_status'})).backups.length};
}
if(!status.preferences.enabled||status.preferences.retain!==5||status.backups.length!==5)throw Error('Policy or retention did not survive restart');
await until(()=>button('Review backup'),'backup list');button('Review backup').click();
await until(()=>dialog.textContent.includes('Review replacement'),'review');
const confirm=dialog.querySelector('input[type=checkbox]');if(!confirm||confirm.checked)throw Error('Managed copy bypassed restore consent');
if(!button('Restore profiles').disabled)throw Error('Restore enabled without consent');
return {phase,restart_policy:true,review_requires_confirmation:true,profiles:(await b.request('snapshot')).profiles?.length};
'''


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, default=Path('target/release/deckforge'))
    parser.add_argument('--output', type=Path, default=Path('target/profile-backups/scheduler-native'))
    parser.add_argument('--inside', action='store_true')
    args=parser.parse_args();args.binary=args.binary.resolve();args.output=args.output.resolve();args.output.mkdir(parents=True,exist_ok=True)
    if not args.inside:
        (args.output/'proof.json').unlink(missing_ok=True)
        subprocess.run(['unshare','--user','--map-root-user','--net','--',sys.executable,str(Path(__file__).resolve()),
                        '--inside','--binary',str(args.binary),'--output',str(args.output)],check=True,timeout=100)
        return
    subprocess.run(['ip','link','set','lo','up'],check=True)
    with tempfile.TemporaryDirectory(prefix='df-scheduled-backup-') as directory:
        root=Path(directory)
        for key in ['HOME','XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_STATE_HOME','XDG_CACHE_HOME','XDG_RUNTIME_DIR']:
            folder=root/key;folder.mkdir(mode=0o700);os.environ[key]=str(folder)
        os.environ.update(DBUS_SESSION_BUS_ADDRESS='unix:path='+str(root/'absent-bus'),NO_AT_BRIDGE='1',GDK_BACKEND='x11')
        os.environ.pop('WAYLAND_DISPLAY',None);os.environ.pop('AT_SPI_BUS_ADDRESS',None)
        state=root/'state'
        seed=Host(args.binary,[],state,args.output/'seed.log').ready()
        seed.post({'command':'profile_create','name':'Scheduled fixture profile'})
        seed.stop()
        original=json.loads((state/'session.json').read_text())
        policy_path=state/'profile-backups/policy.json'
        policy=json.loads(policy_path.read_text());policy['preferences']={'enabled':True,'interval_hours':24,'retain':0};policy['last_success']=0
        policy_path.write_text(json.dumps(policy))
        read,write=os.pipe()
        with (args.output/'xvfb.log').open('w') as display_log:
            display=subprocess.Popen([str(ROOT/'target/x11-layouts/tools/usr/bin/Xvfb'),'-displayfd',str(write),'-screen','0','1280x1000x24','-nolisten','tcp','-noreset'],pass_fds=(write,),stdout=display_log,stderr=display_log)
            os.close(write)
            try:
                assert select.select([read],[],[],8)[0];os.environ['DISPLAY']=':'+os.read(read,100).decode().strip();os.close(read)
                phases=[]
                for phase in ['configure','review']:
                    script=root/(phase+'.js');script.write_text(SCRIPT.replace('__PHASE__',json.dumps(phase)))
                    report=args.output/(phase+'.json');report.unlink(missing_ok=True)
                    env={**os.environ,'DECKFORGE_WEBVIEW_TEST_SCRIPT':str(script),'DECKFORGE_WEBVIEW_TEST_RESULT':str(report),
                         'DECKFORGE_CAPTURE':str(args.output/(phase+'.png'))}
                    with (args.output/(phase+'.log')).open('w') as log:
                        app=subprocess.Popen([str(args.binary),'desktop','--simulate','--state',str(state)],env=env,stdout=log,stderr=log)
                        try:
                            deadline=time.monotonic()+35
                            while not result(report):
                                assert app.poll() is None and time.monotonic()<deadline,'Native backup fixture stopped or timed out'
                                time.sleep(.05)
                            phases.append(result(report)['result']);assert app.wait(timeout=30)==0,(args.output/(phase+'.log')).read_text()[-2000:]
                        finally:
                            cleanup(app)
                            (args.output/(phase+'-policy.json')).write_text(policy_path.read_text())
                final=json.loads((state/'session.json').read_text())
                assert final['library']['profiles']==original['library']['profiles']
                assert final['globals']==original['globals']
                assert len(list((state/'profile-backups').glob('*.streamDeckProfilesBackup')))==5
                proof={'host_sha256':hashlib.sha256(args.binary.read_bytes()).hexdigest(),'phases':phases,
                       'actual_scheduled_worker':True,'native_policy_and_backup_controls':True,'retention':5,
                       'restore_consent_preserved':True,'profile_content_unchanged':True,'private_home_network_x11':True,'usb_used':False}
                (args.output/'proof.json').write_text(json.dumps(proof,indent=2)+'\n')
            finally:display.terminate();display.wait(timeout=5)
    print('PASS: scheduled worker, native schedule/retention/manual controls, managed restore review and restart.')


if __name__=='__main__':main()
