#!/usr/bin/env python3
"""Failed canvas edits through a private real host; no action execution."""
import argparse,hashlib,json,os,shutil,subprocess,sys,tempfile
from pathlib import Path
from system_interop import Host
ROOT=Path(__file__).resolve().parents[1]
TEXT='com.elgato.streamdeck.system.text'
def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def summary(s):return {'library':s['library'],'history':s['history'],'slots':[{k:v[k] for k in ['context','uuid','settings','preview']} for v in s['slots']]}
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,default=ROOT/'target/release/deckforge');p.add_argument('--output',type=Path,required=True);p.add_argument('--inside',action='store_true');p.add_argument('--baseline',action='store_true');a=p.parse_args();binary=a.binary.resolve(strict=True);out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
 if not a.inside:subprocess.run(['unshare','--user','--map-root-user','--net','--',sys.executable,str(Path(__file__).resolve()),'--inside','--binary',str(binary),'--output',str(out)]+(['--baseline'] if a.baseline else []),check=True);return
 subprocess.run(['ip','link','set','lo','up'],check=True);report={'binary_sha256':digest(binary),'private_home_network':True,'usb_access':False,'cases':[]}
 with tempfile.TemporaryDirectory(prefix='df-canvas-fault-') as tmp:
  root=Path(tmp);shim=root/'fault.so';subprocess.run(['cc','-shared','-fPIC','-O2','-o',str(shim),str(ROOT/'tests/fixtures/session_save_fault.c'),'-ldl'],check=True)
  for key in ['HOME','XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_STATE_HOME','XDG_CACHE_HOME','XDG_RUNTIME_DIR']:
   folder=root/key;folder.mkdir(mode=0o700);os.environ[key]=str(folder)
  os.environ.update(DBUS_SESSION_BUS_ADDRESS='unix:path='+str(root/'absent-bus'),NO_AT_BRIDGE='1');os.environ.pop('AT_SPI_BUS_ADDRESS',None);os.environ.pop('DISPLAY',None);os.environ.pop('WAYLAND_DISPLAY',None)
  for case in ['assign-empty','replace','remove','settings','settings_patch']:
   folder=root/case;folder.mkdir();state=folder/'state';arm=folder/'arm';trace=folder/'trace';os.environ.update(LD_PRELOAD=str(shim),DECKFORGE_TEST_SAVE_ROOT=str(state),DECKFORGE_TEST_SAVE_ARM=str(arm),DECKFORGE_TEST_SAVE_TRACE=str(trace))
   host=Host(binary,[],state,out/(case+'.log')).ready()
   try:
    host.post({'command':'assign','controller':'Keypad','index':0,'uuid':TEXT});s=host.state()['slots'][0];host.post({'command':'settings','context':s['context'],'settings':{'keep':42,'pastedText':'not executed','isTypingMode':False}})
    before=summary(host.state());saved=digest(state/'session.json');arm.write_text('file-error')
    requests={'assign-empty':{'command':'assign','controller':'Keypad','index':1,'uuid':TEXT},'replace':{'command':'assign','controller':'Keypad','index':0,'uuid':TEXT},'remove':{'command':'remove','context':s['context']},'settings':{'command':'settings','context':s['context'],'settings':{'keep':99}},'settings_patch':{'command':'settings_patch','context':s['context'],'base':before['slots'][0]['settings'],'settings':{**before['slots'][0]['settings'],'keep':99}}}
    host.post(requests[case],expected=400);after=summary(host.state());assert digest(state/'session.json')==saved
    report['cases'].append({'case':case,'memory_unchanged':before==after,'canonical_file_unchanged':True,'temporary_files_cleaned':not list(state.glob('.session-*.tmp'))})
   finally:arm.unlink(missing_ok=True);host.stop()
 report['ok']=all(c['memory_unchanged'] and c['temporary_files_cleaned'] for c in report['cases']);(out/'proof.json').write_text(json.dumps(report,indent=2)+'\n')
 if not a.baseline:assert report['ok'],report['cases']
 print(json.dumps(report))
if __name__=='__main__':main()
