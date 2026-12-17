#!/usr/bin/env python3
"""Repair OBS callbacks and reconnect scheduling in an authenticated local plugin copy."""
import argparse,hashlib,importlib.util,json,re
from pathlib import Path
from contextlib import ExitStack

NAME='OBS Studio for Linux'
DESCRIPTION='Local Linux adaptation with repaired recording callbacks and bounded OBS reconnection.'
OLD_DESCRIPTION='Local Linux adaptation with repaired recording pause/resume callbacks.'
PATCHES=[('this.paused = result;', 'this._paused = result;'),('this.paused = !result;', 'this._paused = !result;')]
ENTRY=Path('source/obs_frontend_recording.js')
MARKER='.deckforge-obs-linux.json'
def patched(source):
 if not re.search(r'get paused\(\)\s*{\s*return this\._paused;\s*}',source) or re.search(r'\bset\s+paused\s*\(',source):raise ValueError('Unrecognized OBS paused accessor; no files changed')
 for old,new in PATCHES:
  if source.count(old)!=1:raise ValueError('Unrecognized OBS callback layout; no files changed')
  source=source.replace(old,new)
 return source

def replace_once(source,old,new):
 if source.count(old)!=1:raise ValueError('Unrecognized OBS reconnect layout; no files changed')
 return source.replace(old,new)

def reconnect_sources(plugin):
 source=(plugin/'source/obs.js').read_text()
 source=replace_once(source, 'try_connect() {\n\t\t// TODO: Consider moving this into the parent class.',
  'try_connect() {\n\t\t// Keep one retry scheduled; the handle also enables reconnect after close.\n\t\twindow.clearTimeout(this._tryconnect);')
 source=replace_once(source,'}, config.obs_connection_attempt_delay * (this._connection_tries + 1));',
  '}, Math.min(2000, config.obs_connection_attempt_delay * (this._connection_tries + 1)));')
 main=(plugin/'source/main.js').read_text()
 main=replace_once(main,'if (!this._obs.connected()) {\n\t\t\tthis._obs.try_connect();',
  'if (!this._obs.connected()) {\n\t\t\tthis._obs._connection_tries = 0;\n\t\t\tthis._obs.try_connect();')
 return {'source/obs.js':source,'source/main.js':main}

def digest(path):return hashlib.sha256(path.read_bytes()).hexdigest()

def patch(plugin,reference,original_plugin=None):
 root=Path(__file__).resolve().parents[1]
 spec=importlib.util.spec_from_file_location('spotify_patch',root/'scripts/patch-spotify-linux.py');auth=importlib.util.module_from_spec(spec);spec.loader.exec_module(auth)
 with ExitStack() as stack:
  stage=stack.enter_context(auth.staged_bundle(plugin, plugin.parent))
  marker=json.loads((stage/MARKER).read_text()) if (stage/MARKER).exists() else None
  if marker and marker.get('patch_version')==2:
   hashes=marker.get('sources',{})
   expected={str(ENTRY),'source/obs.js','source/main.js'}
   if set(hashes)==expected and all(digest(stage/name)==value['patched_sha256'] for name,value in hashes.items()):
    print('Identical OBS Linux callback/reconnect repair already installed.');return
   raise ValueError('Existing OBS adaptation differs; no files changed')
  if not marker and original_plugin is not None:raise ValueError('--original-plugin is only for upgrading an existing OBS adaptation')
  if marker and (marker.get('patch_version')!=1 or original_plugin is None or original_plugin==plugin):
   raise ValueError('Upgrade requires the authenticated original via --original-plugin')
  original=stack.enter_context(auth.staged_bundle(original_plugin, plugin.parent)) if marker else stage
  manifest=auth.verify_staged(original, reference)
  if marker:
   if digest(stage/ENTRY)!=marker.get('patched_sha256') or digest(original/ENTRY)!=marker.get('original_sha256'):
    raise ValueError('Existing callback repair or original changed; no files changed')
   if (stage/ENTRY).read_text()!=patched((original/ENTRY).read_text()):raise ValueError('Unrecognized callback repair; no files changed')
   for name in ['source/obs.js','source/main.js']:
    if (stage/name).read_bytes()!=(original/name).read_bytes():raise ValueError('Reconnect source was modified; no files changed')
  changed={str(ENTRY):patched((original/ENTRY).read_text()),**reconnect_sources(original)}
  if manifest.get('UUID')!='com.elgato.obsstudio':raise ValueError('Unexpected plugin identity; no files changed')
  manifest.pop('Files',None);manifest.pop('Marketplace',None);manifest.update(Name=NAME,Description=DESCRIPTION,OS=[{'Platform':'linux','MinimumVersion':'1'}])
  if marker:
   expected={**manifest,'Description':OLD_DESCRIPTION}
   if json.loads((stage/'manifest.json').read_text())!=expected:raise ValueError('Existing adaptation manifest changed; no files changed')
  original_hashes={name:digest(original/name) for name in changed}
  original_manifest_sha256=digest(original/'manifest.json')
  for name,source in changed.items():(stage/name).write_text(source)
  (stage/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
  for file in stage.glob('*.json'):
   if re.fullmatch(r'[a-z]{2}(?:_[A-Z]{2})?\.json',file.name):
    overlay=json.loads(file.read_text());overlay.update(Name=NAME,Description=DESCRIPTION);file.write_text(json.dumps(overlay,indent=2,ensure_ascii=False)+'\n')
  sources={name:{'original_sha256':original_hashes[name],'patched_sha256':digest(stage/name)} for name in changed}
  (stage/MARKER).write_text(json.dumps({'patch_version':2,'sources':sources,'original_version':manifest.get('Version'),'original_manifest_sha256':original_manifest_sha256},indent=2)+'\n')
  backup=auth.publish(stage,plugin,'obs')
 print('Installed OBS Studio for Linux; previous plugin backup:',backup)

if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('plugin',type=Path);p.add_argument('--reference-app',type=Path,required=True);p.add_argument('--original-plugin',type=Path);a=p.parse_args();patch(a.plugin.absolute(),a.reference_app.resolve(strict=True),a.original_plugin.absolute() if a.original_plugin else None)
