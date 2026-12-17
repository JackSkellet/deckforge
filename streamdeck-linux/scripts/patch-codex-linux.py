#!/usr/bin/env python3
"""Adapt an authenticated installed Codex plugin for Linux; preserve the original."""
import argparse,hashlib,importlib.util,json,shutil
from pathlib import Path

ORIGINAL='799a9a85c0a68e90149549fa0ff9d78aeb504f7e78e7ff99f1a5036186f0544b'
ENDPOINT='if("darwin"===e){const e=n();return{platform:"macos",path:null!=e&&w.isAbsolute(t)?w.join(t,"ipc","ipc.sock"):null,available:null!=e&&w.isAbsolute(t),appIdentity:"unified-chatgpt"}}'
LINUX_ENDPOINT='if("darwin"===e||"linux"===e){const i=n();return{platform:e==="linux"?"linux":"macos",path:null!=i&&w.isAbsolute(t)?w.join(t,"ipc","ipc.sock"):null,available:null!=i&&w.isAbsolute(t),appIdentity:"unified-chatgpt"}}'
PATCHES=[
 (ENDPOINT,LINUX_ENDPOINT,1),
 ('"macos"===this.endpoint.platform','["macos","linux"].includes(this.endpoint.platform)',2),
 ('async function jy(e={}){','async function jy(e={}){if((e.platform??process.platform)==="linux"){if(nv(e.env??process.env))return null;return (await import("./linux-discovery.mjs")).discover(e.env??process.env);}',1),
]
def patched(source):
 for old,new,count in PATCHES:
  if source.count(old)!=count:raise ValueError('Unrecognized Codex plugin build; no files changed: '+old[:60])
  source=source.replace(old,new)
 return source

def install(plugin,reference,target=None):
 root=Path(__file__).resolve().parents[1]
 spec=importlib.util.spec_from_file_location('spotify_patch', root/'scripts/patch-spotify-linux.py')
 auth=importlib.util.module_from_spec(spec)
 spec.loader.exec_module(auth)
 target=target or plugin
 if target!=plugin and (target.exists() or target.is_symlink() or target.resolve().is_relative_to(plugin.resolve())):
  raise ValueError('Use a new separate staging destination')
 shim=root/'plugins/codex-linux/linux-discovery.mjs'
 with auth.staged_bundle(plugin, target.parent) as stage:
  manifest=auth.verify_staged(stage, reference)
  entry=stage/'bin/plugin.js'
  original_sha256=hashlib.sha256(entry.read_bytes()).hexdigest()
  if original_sha256!=ORIGINAL:raise ValueError('Unrecognized Codex plugin backend; restore the authenticated original')
  if manifest.get('UUID')!='com.elgato.openai-codex':raise ValueError('Unexpected plugin identity')
  entry.write_text(patched(entry.read_text()))
  shutil.copy2(shim,entry.parent/shim.name)
  manifest.pop('Files',None);manifest.pop('Marketplace',None)
  manifest['Name']='ChatGPT & Codex for Linux';manifest['Description']='Local Linux adaptation of the installed Elgato ChatGPT & Codex plugin.'
  manifest['OS']=[{'Platform':'linux','MinimumVersion':'0'}]
  (stage/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
  backup=None
  if target==plugin:
   backup=auth.publish(stage,plugin,'codex')
  else:
   stage.rename(target)
 return {'status':'installed','target':str(target),'backup':str(backup) if backup else None,'original_sha256':original_sha256}
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('plugin',type=Path);p.add_argument('--reference-app',type=Path,required=True);p.add_argument('--target',type=Path);a=p.parse_args()
 print(json.dumps(install(a.plugin.absolute(),a.reference_app.resolve(),a.target.absolute() if a.target else None),indent=2))
