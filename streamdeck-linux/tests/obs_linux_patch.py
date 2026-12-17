#!/usr/bin/env python3
"""Authenticated fresh/upgrade installs, idempotence and edited-source refusal."""
import argparse,hashlib,importlib.util,json,shutil,tempfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def files(root):return {str(p.relative_to(root)):hashlib.sha256(p.read_bytes()).hexdigest() for p in root.rglob('*') if p.is_file()}
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--original',type=Path,required=True);p.add_argument('--current',type=Path,required=True);p.add_argument('--reference-app',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
 spec=importlib.util.spec_from_file_location('obs_patch',ROOT/'scripts/patch-obs-linux.py');patch=importlib.util.module_from_spec(spec);spec.loader.exec_module(patch)
 with tempfile.TemporaryDirectory(prefix='df-obs-patcher-') as tmp:
  root=Path(tmp);fresh=root/'fresh/plugins/obs';upgrade=root/'upgrade/plugins/obs';shutil.copytree(a.original,fresh);shutil.copytree(a.current,upgrade)
  source_before=files(a.original);current_before=files(a.current)
  untouched=files(fresh)
  try:patch.patch(fresh,a.reference_app,a.original)
  except ValueError:pass
  else:raise AssertionError('Original override accepted for an unrelated fresh target')
  assert files(fresh)==untouched
  patch.patch(fresh,a.reference_app);patch.patch(upgrade,a.reference_app,a.original)
  assert files(fresh)==files(upgrade),'Fresh and upgraded derivatives differ'
  ready=files(upgrade);backup_dirs=set((upgrade.parent.parent/'plugin-backups').iterdir())
  patch.patch(upgrade,a.reference_app,a.original);assert files(upgrade)==ready;assert set((upgrade.parent.parent/'plugin-backups').iterdir())==backup_dirs
  modified=upgrade/'source/obs.js';modified.write_text(modified.read_text()+'\n// unrecognized edit\n');before=files(upgrade)
  try:patch.patch(upgrade,a.reference_app,a.original)
  except ValueError:pass
  else:raise AssertionError('Modified derivative was overwritten')
  assert files(upgrade)==before
  legacy=root/'modified/plugins/obs';shutil.copytree(a.current,legacy);modified=legacy/'source/main.js';modified.write_text(modified.read_text()+'\n// unrecognized edit\n');before=files(legacy)
  try:patch.patch(legacy,a.reference_app,a.original)
  except ValueError:pass
  else:raise AssertionError('Modified legacy source was overwritten')
  assert files(legacy)==before
  assert source_before==files(a.original) and current_before==files(a.current)
  # Deliberately mismatch a source anchor; no permissive replacement allowed.
  bad=root/'bad';shutil.copytree(a.original,bad);f=bad/'source/obs.js';f.write_text(f.read_text().replace('try_connect() {','try_connect_changed() {'))
  try:patch.reconnect_sources(bad)
  except ValueError:pass
  else:raise AssertionError('Unknown method layout accepted')
 report={'ok':True,'authenticated_fresh_and_upgrade_identical':True,'idempotent':True,'modified_v1_v2_refused_without_mutation':True,'unknown_method_refused':True,'original_and_current_sources_unchanged':True}
 a.output.parent.mkdir(parents=True,exist_ok=True);a.output.write_text(json.dumps(report,indent=2)+'\n');print('PASS OBS adaptation installer guards and preservation')
if __name__=='__main__':main()
