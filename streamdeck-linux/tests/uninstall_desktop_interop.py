#!/usr/bin/env python3
"""Installer/uninstaller ownership tests plus an isolated real desktop install/removal."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
from system_interop import Host

ROOT=Path(__file__).resolve().parents[1]
def load(name,path):
 spec=importlib.util.spec_from_file_location(name,path);module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module);return module
UNINSTALL=load('uninstall',ROOT/'scripts/uninstall-desktop.py')
INSTALL=load('install',ROOT/'scripts/install-desktop.py')
def env(root):
 values={}
 for key in ['HOME','XDG_DATA_HOME','XDG_CONFIG_HOME','XDG_CACHE_HOME','XDG_STATE_HOME','XDG_RUNTIME_DIR']:
  path=root/key;path.mkdir(mode=0o700,exist_ok=True);values[key]=str(path)
 values.update(DBUS_SESSION_BUS_ADDRESS='unix:path='+str(root/'absent-bus'),NO_AT_BRIDGE='1')
 return values

def seed(root):
 source=root/'source';source.write_bytes(b'fixture executable')
 with patch('sys.argv',['install','--binary',str(source),'--without-bundled-plugins']),patch.object(INSTALL.subprocess,'run',return_value=subprocess.CompletedProcess([],0,'','')),patch.object(INSTALL.shutil,'which',return_value=None):INSTALL.main()
 return UNINSTALL.locations()

class UninstallTests(unittest.TestCase):
 def test_exact_associations_leave_other_apps_sections_comments_and_crlf(self):
  original='# keep\r\n[Default Applications]\r\nx=other.desktop;deckforge.desktop;last.desktop;\r\ny=deckforge.desktop;\r\nz=my-deckforge.desktop;\r\n[Other]\r\nx=deckforge.desktop;\r\n[Added Associations]\r\nx=deckforge.desktop;other.desktop;\r\n'
  self.assertEqual(UNINSTALL.remove_associations(original),'# keep\r\n[Default Applications]\r\nx=other.desktop;last.desktop;\r\nz=my-deckforge.desktop;\r\n[Other]\r\nx=deckforge.desktop;\r\n[Added Associations]\r\nx=other.desktop;\r\n')
 def test_receipt_cannot_redirect_uninstall_to_an_unrelated_file(self):
  with tempfile.TemporaryDirectory() as tmp:
   root=Path(tmp)
   with patch.dict(os.environ,env(root)):
    data,_,files=seed(root);receipt=data/'deckforge/install-receipt.json';record=json.loads(receipt.read_text());victim=root/'unrelated';victim.write_text('keep');record['files'][str(victim)]=record['files'].pop(str(files[0]));receipt.write_text(json.dumps(record))
    with self.assertRaises(ValueError):UNINSTALL.prepare()
    self.assertEqual(victim.read_text(),'keep');self.assertTrue(files[0].exists())
 def test_modified_file_symlink_and_custom_startup_are_preserved(self):
  with tempfile.TemporaryDirectory() as tmp:
   root=Path(tmp)
   with patch.dict(os.environ,env(root)):
    data,config,files=seed(root);files[2].write_text('custom desktop');files[3].unlink();victim=root/'image';victim.write_text('unrelated');files[3].symlink_to(victim)
    startup=config/'autostart/deckforge.desktop';startup.parent.mkdir();startup.write_text('[Desktop Entry]\nName=Custom startup\nExec=custom\n')
    with patch('sys.argv',['uninstall','--apply']),patch.object(UNINSTALL,'running',return_value=False),patch.object(UNINSTALL,'refresh',return_value=[]):self.assertEqual(UNINSTALL.main(),2)
    self.assertEqual(files[2].read_text(),'custom desktop');self.assertTrue(files[3].is_symlink());self.assertEqual(victim.read_text(),'unrelated');self.assertIn('Custom startup',startup.read_text());self.assertTrue(files[1].exists());self.assertTrue((data/'deckforge/install-receipt.json').exists())
 def test_running_application_blocks_all_mutations(self):
  with tempfile.TemporaryDirectory() as tmp:
   root=Path(tmp)
   with patch.dict(os.environ,env(root)):
    data,_,files=seed(root);before={p:p.read_bytes() for p in files}
    with patch('sys.argv',['uninstall','--apply']),patch.object(UNINSTALL,'running',return_value=True),self.assertRaises(ValueError):UNINSTALL.main()
    self.assertTrue(all(p.read_bytes()==b for p,b in before.items()));self.assertTrue((data/'deckforge/install-receipt.json').exists())
 def test_changed_plan_rejected_before_any_removal(self):
  with tempfile.TemporaryDirectory() as tmp:
   root=Path(tmp)
   with patch.dict(os.environ,env(root)):
    _,_,files=seed(root);prepared=UNINSTALL.prepare();files[2].write_text('changed after review')
    with patch('sys.argv',['uninstall','--apply']),patch.object(UNINSTALL,'prepare',return_value=prepared),patch.object(UNINSTALL,'running',return_value=False),self.assertRaises(ValueError):UNINSTALL.main()
    self.assertTrue(all(p.exists() for p in files))
 def test_real_process_identity_is_detected_without_reading_arguments(self):
  with tempfile.TemporaryDirectory() as tmp:
   executable=Path(tmp)/'deckforge';shutil.copy2('/usr/bin/sleep',executable);process=subprocess.Popen([str(executable),'20'])
   try:self.assertTrue(UNINSTALL.running(executable))
   finally:process.terminate();process.wait(timeout=5)

def actual(binary,output,installer):
 with tempfile.TemporaryDirectory(prefix='df-clean-uninstall-') as tmp:
  root=Path(tmp);environment={**os.environ,**env(root)}
  environment.pop('AT_SPI_BUS_ADDRESS',None)
  with (output/'actual-install.log').open('w') as log:subprocess.run([sys.executable,str(installer),'--binary',str(binary),'--without-bundled-plugins'],env=environment,stdout=log,stderr=log,check=True,timeout=60)
  home=Path(environment['HOME']);data=Path(environment['XDG_DATA_HOME']);config=Path(environment['XDG_CONFIG_HOME']);exe=home/'.local/bin/deckforge';helper=home/'.local/bin/deckforge-uninstall'
  assert subprocess.check_output([str(exe),'--version'],env=environment,text=True).startswith('deckforge ')
  state=data/'deckforge'
  with patch.dict(os.environ,environment):
   host=Host(exe,[],state,output/'seed-host.log').ready()
   try:
    host.post({'command':'profile_create','name':'Retained uninstall fixture'})
    blocked=subprocess.run([str(helper),'--apply'],env=environment,capture_output=True,text=True)
    assert blocked.returncode!=0 and 'Quit Deckforge' in blocked.stderr
    assert exe.is_file()
   finally:host.stop()
  credentials=state/'plugin-data/example/private.json';credentials.parent.mkdir(parents=True,exist_ok=True);credentials.write_text('{"fixture":"preserve"}');credentials.chmod(0o600)
  rollback=exe.with_name('deckforge.previous');rollback.write_bytes(b'old rollback')
  subprocess.run([str(exe),'startup','enable','--state',str(state),'--simulate'],env=environment,check=True,capture_output=True)
  associations=config/'mimeapps.list';associations.write_text('[Default Applications]\nx-scheme-handler/streamdeck=deckforge.desktop;other.desktop;\ntext/plain=editor.desktop;\n[Added Associations]\napplication/x-streamdeck-profile=deckforge.desktop;\n')
  protected={p:(p.read_bytes(),p.stat().st_mode&0o777) for p in [state/'session.json',credentials,rollback]}
  receipt=json.loads((state/'install-receipt.json').read_text());owned=[Path(p) for p in receipt['files']];before={p:p.read_bytes() for p in [*owned,associations,config/'autostart/deckforge.desktop']}
  plan=json.loads(subprocess.check_output([str(helper)],env=environment,text=True));assert not plan['applied'];assert all(p.read_bytes()==b for p,b in before.items())
  report=json.loads(subprocess.check_output([str(helper),'--apply'],env=environment,text=True));assert report['applied'] and not report['preserve'];assert all(not p.exists() for p in owned)
  assert not (state/'install-receipt.json').exists();assert all((p.read_bytes(),p.stat().st_mode&0o777)==value for p,value in protected.items())
  assert 'Hidden=true' in (config/'autostart/deckforge.desktop').read_text();text=associations.read_text();assert 'deckforge.desktop' not in text and 'other.desktop;' in text and 'editor.desktop;' in text
  assert len(report['configuration_backups'])==2
  # Reinstall from the distribution source recreates the launcher without touching saved data.
  with (output/'actual-reinstall.log').open('w') as log:subprocess.run([sys.executable,str(installer),'--binary',str(binary),'--without-bundled-plugins'],env=environment,stdout=log,stderr=log,check=True,timeout=60)
  assert all((p.read_bytes(),p.stat().st_mode&0o777)==value for p,value in protected.items())
  result={'ok':True,'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'preview_read_only':True,'owned_files_removed':len(owned),'saved_data_preserved':True,'other_associations_preserved':True,'managed_startup_disabled':True,'configuration_backups':2,'reinstall':exe.is_file(),'private_home_xdg_absent_dbus':True}
  (output/'proof.json').write_text(json.dumps(result,indent=2)+'\n')

def main():
 parser=argparse.ArgumentParser();parser.add_argument('--binary',type=Path,default=ROOT/'target/release/deckforge');parser.add_argument('--output',type=Path,default=ROOT/'target/desktop-uninstall');parser.add_argument('--installer',type=Path,default=ROOT/'scripts/install-desktop.py');args=parser.parse_args();args.output.mkdir(parents=True,exist_ok=True)
 suite=unittest.defaultTestLoader.loadTestsFromTestCase(UninstallTests);result=unittest.TextTestRunner(verbosity=2).run(suite)
 if not result.wasSuccessful():raise SystemExit(1)
 actual(args.binary.resolve(),args.output.resolve(),args.installer.resolve());print('PASS isolated install, preview, uninstall and retained state')
if __name__=='__main__':main()
