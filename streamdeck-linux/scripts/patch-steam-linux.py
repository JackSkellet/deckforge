#!/usr/bin/env python3
"""Add Linux activity observation to an authenticated local Steam Hub bundle."""
import argparse,hashlib,importlib.util,json,shutil
from pathlib import Path

PREFIX='import {steamLinux as deckforgeSteamLinux} from "./steam-linux.mjs";\n'
PATCHES=[
 ('async function Jb(){if("win32"!==process.platform)return new Map;', 'async function Jb(){if("linux"===process.platform){const states=await deckforgeSteamLinux.states(async()=>(await Ry()).map(e=>({appId:e.appId,flags:My(e.state,"StateFlags")})));Kb={at:Date.now(),states};return states}if("win32"!==process.platform)return new Map;'),
 ('async function ay(){try{', 'async function ay(){if("linux"===process.platform)return deckforgeSteamLinux.running();try{'),
 ('void 0===U_&&"win32"===process.platform&&', 'void 0===U_&&["win32","linux"].includes(process.platform)&&'),
 ('void 0===z_&&"win32"===process.platform&&', 'void 0===z_&&["win32","linux"].includes(process.platform)&&'),
]
def patched(source):
 for old,new in PATCHES:
  if source.count(old)!=1:raise ValueError('Unsupported Steam Hub bundle; no files changed: '+old[:70])
  source=source.replace(old,new)
 return PREFIX+source

def patch(plugin,reference):
 root=Path(__file__).resolve().parents[1]
 shim=root/'plugins/steam-linux/steam-linux.mjs'
 spec=importlib.util.spec_from_file_location('spotify_patch',root/'scripts/patch-spotify-linux.py');auth=importlib.util.module_from_spec(spec);spec.loader.exec_module(auth)
 with auth.staged_bundle(plugin, plugin.parent) as stage:
  entry=stage/'bin/plugin.js'
  source=entry.read_text()
  if source.startswith(PREFIX):
   if all(new in source for _,new in PATCHES) and (entry.parent/shim.name).read_bytes()==shim.read_bytes():
    print('Identical Steam Hub Linux adaptation already installed.');return
   raise ValueError('Existing adaptation differs; restore its backup before updating.')
  manifest=auth.verify_staged(stage, reference)
  if manifest.get('UUID')!='com.unai-gonzalez.steam-hub' or manifest.get('CodePath')!='bin/plugin.js':raise ValueError('Unexpected Steam Hub identity or entrypoint')
  original_sha256=hashlib.sha256(entry.read_bytes()).hexdigest()
  entry.write_text(patched(entry.read_text()))
  shutil.copy2(shim,entry.parent/shim.name)
  manifest.pop('Files',None);manifest.pop('Marketplace',None)
  manifest.update(Name='Steam Hub for Linux',Description='Local Linux activity adaptation of the installed Steam Hub plugin.',OS=[{'Platform':'linux','MinimumVersion':'1'}])
  (stage/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
  (stage/'.deckforge-steam-linux.json').write_text(json.dumps({'original_sha256':original_sha256,'adaptation_sha256':hashlib.sha256(shim.read_bytes()).hexdigest()},indent=2)+'\n')
  backup=auth.publish(stage,plugin,'steam-hub')
 print('Installed Steam Hub for Linux. Authenticated original backup:',backup)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('plugin',type=Path);p.add_argument('--reference-app',type=Path,required=True);a=p.parse_args();patch(a.plugin.absolute(),a.reference_app.resolve(strict=True))
