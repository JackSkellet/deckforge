#!/usr/bin/env python3
"""Private host save faults and interrupted writes; no power loss or user state."""
import argparse,concurrent.futures,hashlib,json,os,shutil,signal,subprocess,sys,tempfile,time
from pathlib import Path
from system_interop import Host
ROOT=Path(__file__).resolve().parents[1]
def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def wait(predicate,label):
 end=time.monotonic()+8
 while time.monotonic()<end:
  if predicate():return
  time.sleep(.005)
 raise AssertionError(label)
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,default=ROOT/'target/release/deckforge');p.add_argument('--output',type=Path,required=True);p.add_argument('--inside',action='store_true');p.add_argument('--baseline',action='store_true');p.add_argument('--edit',choices=['profile_rename','profile_create','page_create'],default='profile_rename');a=p.parse_args();binary=a.binary.resolve(strict=True);out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
 if not a.inside:
  subprocess.run(['unshare','--user','--map-root-user','--net','--',sys.executable,str(Path(__file__).resolve()),'--inside','--binary',str(binary),'--output',str(out),'--edit',a.edit]+(['--baseline'] if a.baseline else []),check=True);return
 subprocess.run(['ip','link','set','lo','up'],check=True)
 shim=out/'save-fault.so';subprocess.run(['cc','-shared','-fPIC','-O2','-Wall','-Wextra','-o',str(shim),str(ROOT/'tests/fixtures/session_save_fault.c'),'-ldl'],check=True)
 report={'binary_sha256':digest(binary),'private_home_network':True,'usb_access':False,'edit':a.edit,'cases':[]}
 with tempfile.TemporaryDirectory(prefix='df-save-fault-') as tmp:
  root=Path(tmp);private_shim=root/'save-fault.so';shutil.copy2(shim,private_shim)
  for key in ['HOME','XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_STATE_HOME','XDG_CACHE_HOME','XDG_RUNTIME_DIR']:
   d=root/key;d.mkdir(mode=0o700);os.environ[key]=str(d)
  os.environ.update(DBUS_SESSION_BUS_ADDRESS='unix:path='+str(root/'absent-bus'),NO_AT_BRIDGE='1');os.environ.pop('AT_SPI_BUS_ADDRESS',None)
  modes=['trace'] if a.baseline else ['trace','partial-stop','file-stop','directory-stop','file-error','directory-error']
  for mode in modes:
   case=root/mode;case.mkdir();state=case/'state';arm=case/'arm';hit=case/'hit';trace=case/'trace';saved=state/'session.json'
   os.environ.update(LD_PRELOAD=str(private_shim),DECKFORGE_TEST_SAVE_ROOT=str(state),DECKFORGE_TEST_SAVE_ARM=str(arm),DECKFORGE_TEST_SAVE_HIT=str(hit),DECKFORGE_TEST_SAVE_TRACE=str(trace))
   host=Host(binary,[],state,out/(mode+'-setup.log')).ready()
   try:
    if a.edit=='page_create':host.post({'command':'page_rename','id':host.state()['library']['active_page'],'name':'Before save fault'})
    host.post({'command':'assign','controller':'Keypad','index':0,'uuid':'com.elgato.streamdeck.system.text'});slot=host.state()['slots'][0];host.post({'command':'settings','context':slot['context'],'settings':{'pastedText':'not executed','isTypingMode':False,'keep':42}})
   finally:host.stop()
   data=json.loads(saved.read_text());opaque={'test-only':'opaque-value','large':'x'*262144};data['globals']={'fixture.inactive-plugin':opaque};saved.write_text(json.dumps(data));saved.chmod(0o600)
   host=Host(binary,[],state,out/(mode+'.log')).ready()
   try:
    snapshot=host.state();profile=snapshot['library']['active_profile']
    def get_name(s):
     selected=next(p for p in s['library']['profiles'] if p['id']==s['library']['active_profile'])
     return next(p['name'] for p in selected['pages'] if p['id']==s['library']['active_page']) if a.edit=='page_create' else selected['name']
    old_name=get_name(snapshot);before=digest(saved);arm.write_text(mode)
    request={'command':a.edit,'name':'After save fault'}
    if a.edit=='profile_rename':request['id']=profile
    def send():
     try:host.post(request,expected=400 if mode=='file-error' else 200);return True
     except Exception as error:return {'error':str(error)[:200]}
    with concurrent.futures.ThreadPoolExecutor(max_workers=1) as pool:
     pending=pool.submit(send)
     if mode.endswith('-stop'):
      wait(hit.exists,'Expected save fault hook not reached: '+mode)
      status=Path(f'/proc/{host.process.pid}/status');wait(lambda:'T (stopped)' in status.read_text(),'Host did not stop at hook')
      arm.unlink();os.kill(host.process.pid,signal.SIGKILL);host.process.wait(timeout=3)
     completed=pending.result(timeout=5)
    committed=mode in ['trace','directory-stop','directory-error'];disk=json.loads(saved.read_text());expected='After save fault' if committed else old_name
    assert get_name(disk)==expected,(mode,completed)
    assert disk['globals']['fixture.inactive-plugin']==opaque,mode
    assert not saved.is_symlink() and saved.stat().st_mode&0o777==0o600,mode
    if not committed:assert digest(saved)==before,mode
    lines=trace.read_text().splitlines() if trace.exists() else []
    if mode=='trace' and not a.baseline:assert lines==['file-sync-enter','file-sync-done','directory-sync-enter','directory-sync-done'],lines
    if mode=='directory-error':
     assert get_name(host.state())=='After save fault'
     assert any('directory could not be flushed' in entry for entry in host.state()['logs'])
    if mode=='file-error':
     assert get_name(host.state())==old_name
     assert not list(state.glob('.session-*.tmp')),'Failed save left its temporary file'
    if not mode.endswith('-stop'):assert completed is True,(mode,completed)
    arm.unlink(missing_ok=True)
   finally:
    arm.unlink(missing_ok=True);host.stop()
   restored=Host(binary,[],state,out/(mode+'-restart.log')).ready()
   try:
    snapshot=restored.state();assert get_name(snapshot)==expected
    restored_data=json.loads(saved.read_text());all_slots=[s for p in restored_data['library']['profiles'] for page in p['pages'] for s in page['slots']]
    assert any(s['context']==slot['context'] and s['settings'].get('keep')==42 for s in all_slots)
    assert restored_data['globals']['fixture.inactive-plugin']==opaque
   finally:restored.stop()
   report['cases'].append({'mode':mode,'committed':committed,'restart_name':expected,'opaque_globals_and_action_settings_preserved':True,'sync_trace':lines,'fault_hook':hit.read_text().strip() if hit.exists() else None})
   (out/'progress.json').write_text(json.dumps(report,indent=2)+'\n')
 report['ok']=not a.baseline or report['cases'][0]['sync_trace'][-1]=='directory-sync-done'
 (out/'proof.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report))
if __name__=='__main__':main()
