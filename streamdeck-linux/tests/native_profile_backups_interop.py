#!/usr/bin/env python3
"""Native backup review/restore, two devices, owned assets, recovery and restart."""
import argparse,hashlib,json,shutil,subprocess,tempfile,zipfile
from pathlib import Path
from native_editor_interop import cleanup,environment,result,command,wait
from system_interop import Host

SCRIPT=r'''
const b=window.deckforge,cmd=p=>b.request('command',p),api=p=>b.request('profile_backups',p),snapshot=()=>b.request('snapshot'),phase=__PHASE__;
const pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(f,label)=>{for(let i=0;i<240;i++){const v=await f();if(v)return v;await pause(25)}throw Error('Timeout '+label+' '+(document.querySelector('[role=alert]')?.textContent||''))};
const button=name=>[...document.querySelectorAll('button')].find(e=>e.textContent.trim()===name);
const state=await b.request('ui_state_get');
if(!(await snapshot()).simulate)throw Error('Private simulation required');
if(phase==='restart') {
 const exported=await api({operation:'export',path:__REEXPORTED__});
 const read=await api({operation:'inspect',path:__REEXPORTED__});
 if(read.profiles.length!==3||read.profiles.some(p=>p.name==='Remove after backup'))throw Error('Restored library did not survive restart');
 await cmd({command:'device_select',device:'backup-second'});const s=await snapshot();
 if(s.slots.find(s=>s.index===0)?.settings.fixture!=='second')throw Error('Second device settings lost');
 return {phase,profiles:read.profiles.map(p=>p.id),two_devices:true,after_source_deletion:true};
}
if(!state?.formDrafts?.['profile-backup-review']) {
 const exported=await api({operation:'export',path:__BACKUP__});
 if(exported.profiles!==3)throw Error('Not all device profiles were exported');
 await cmd({command:'profile_create',name:'Remove after backup'});
 await until(()=>document.body.textContent.includes('Remove after backup'),'new profile UI');
 const review=await api({operation:'inspect',path:__BACKUP__});
 if(review.current_profiles!==4||review.profiles.length!==3)throw Error('Wrong review counts');
 const current=await b.request('ui_state_get');
 await b.request('ui_state_set',{state:{...current,panel:'backups',formDrafts:{...current.formDrafts,'icon-composer:global':{retained:'unrelated draft'},'profile-backup-review':review}}});
 void b.request('_test_result',{ok:true,result:{phase:'waiting'}});await new Promise(()=>{});
}
await until(()=>document.querySelector('dialog[open]')?.textContent.includes('Review replacement'),'restored native review');
if(document.querySelectorAll('dialog[open]').length!==1)throw Error('Extra dialog covers backup review');
for(const width of ['500px','']) {
 const dialog=document.querySelector('dialog[open]');dialog.style.width=width;await pause(40);
 if(dialog.scrollWidth>dialog.clientWidth+2)throw Error('Backup dialog overflows at '+width);
 for(const e of dialog.querySelectorAll('button')) {const r=e.getBoundingClientRect(),d=dialog.getBoundingClientRect();if(r.right>d.right+1||r.left<d.left-1)throw Error('Backup control overflows');}
}
const confirm=document.querySelector('dialog input[type=checkbox]');
if(confirm.checked||!button('Restore profiles').disabled)throw Error('Review restored stale consent');
const before=await snapshot();if(!before.library.profiles.some(p=>p.name==='Remove after backup'))throw Error('Inspect mutated library');
confirm.click();await until(()=>!button('Restore profiles').disabled,'explicit confirmation');button('Restore profiles').click();
await until(()=>document.querySelector('dialog[open]')?.textContent.includes('Profiles restored. Recovery backup:'),'restore completion');
const after=await snapshot();if(after.library.profiles.some(p=>p.name==='Remove after backup'))throw Error('Restore retained replaced profile');
const ui=await b.request('ui_state_get');if(ui.formDrafts?.['icon-composer:global']?.retained!=='unrelated draft')throw Error('Restore discarded unrelated composer draft');
await api({operation:'export',path:__REEXPORTED__});
const read=await api({operation:'inspect',path:__REEXPORTED__});
if(read.profiles.length!==3)throw Error('Whole library restore incomplete');
return {phase:'restored',profiles:read.profiles.map(p=>p.id),review_recreated:true,consent_required:true,unrelated_draft_retained:true};
'''

def main():
 project=Path(__file__).resolve().parents[1];parser=argparse.ArgumentParser();parser.add_argument('--binary',type=Path,default=project/'target/release/deckforge');parser.add_argument('--output',type=Path,required=True);a=parser.parse_args();binary=a.binary.resolve();out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
 reports=[]
 with tempfile.TemporaryDirectory(prefix='deckforge-backup-native-') as d:
  root=Path(d);state=root/'state';backup=root/'all.streamDeckProfilesBackup';again=root/'again.streamDeckProfilesBackup';source=root/'source.streamDeckProfile'
  shutil.copy2(project/'tests/fixtures/official-profiles/sdp.streamDeckProfile',source)
  with zipfile.ZipFile(source) as archive:assets={name:archive.read(name) for name in archive.namelist() if name.endswith('.png')}
  seed=Host(binary,[],state,root/'seed.log').ready()
  try:
   seed.post({'command':'import_profile','path':str(source)})
   seed.post({'command':'device_add','device':'backup-second','model':'plus'})
   seed.post({'command':'device_select','device':'backup-second'})
   seed.post({'command':'assign','controller':'Keypad','index':0,'uuid':'com.elgato.streamdeck.system.website'})
   slot=seed.state()['slots'][0];seed.post({'command':'settings','context':slot['context'],'settings':{'path':'https://example.invalid/never-executed','fixture':'second'}})
  finally:seed.stop()
  source.unlink()
  saved=json.loads((state/'session.json').read_text());expected_ids={p['id'] for p in saved['library']['profiles']};assert len(expected_ids)==3
  saved['globals']['private.fixture']={'token':'never-copy-account-session'};(state/'session.json').write_text(json.dumps(saved))
  for phase in ['restore','restart']:
   script=root/'test.js';proof=root/'proof.json';proof.unlink(missing_ok=True)
   script.write_text(SCRIPT.replace('__PHASE__',json.dumps(phase)).replace('__BACKUP__',json.dumps(str(backup))).replace('__REEXPORTED__',json.dumps(str(again))))
   env=environment(root);env.update(DECKFORGE_WEBVIEW_TEST_SCRIPT=str(script),DECKFORGE_WEBVIEW_TEST_RESULT=str(proof),DECKFORGE_CAPTURE=str(out/(phase+'.png')))
   with (out/(phase+'.log')).open('w') as log:
    process=subprocess.Popen([str(binary),'desktop','--simulate','--state',str(state),'--port','0'],env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
    try:
     if phase=='restore':
      wait(lambda:result(proof,'waiting'),'backup review preparation')
      command(binary,state,'hide');wait(lambda:not command(binary,state,'status')['window_open'],'native review hidden');command(binary,state,'show')
     assert process.wait(timeout=50)==0,(out/(phase+'.log')).read_text()[-4000:]
     got=result(proof);assert got, (out/(phase+'.log')).read_text()[-4000:];assert set(got['result']['profiles'])==expected_ids;reports.append(got['result'])
    finally:cleanup(process)
   saved=json.loads((state/'session.json').read_text());assert saved['globals']['private.fixture']=={'token':'never-copy-account-session'}
   with zipfile.ZipFile(again) as archive:
    blobs=[archive.read(name) for name in archive.namelist() if not name.endswith('/')]
    assert all(content in blobs for content in assets.values()),'Original profile artwork lost'
    assert not any(b'never-copy-account-session' in b for b in blobs),'Account global leaked into backup'
   if phase=='restore':
    recovery=list((state/'profile-recovery').glob('*.streamDeckProfilesBackup'));assert len(recovery)==1
    info=json.loads(subprocess.check_output([str(binary),'profile-backup',str(recovery[0])],text=True));assert any(p['name']=='Remove after backup' for p in info['profiles'])
    backup.unlink();again.unlink()
 report={'ok':True,'host_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'phases':reports,'original_artwork_bytes':True,'private_globals_preserved_and_excluded':True,'recovery_verified':True,'native_file_picker_tested':False,'usb_access':False};(out/'proof.json').write_text(json.dumps(report,indent=2)+'\n');print('PASS native profile backup review, all-device restore, recovery, assets and restart')
if __name__=='__main__':main()
