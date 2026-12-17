#!/usr/bin/env python3
"""Round-trip the Disconnect value saved by the actual native inspector."""
import argparse,hashlib,json,subprocess,tempfile,zipfile
from pathlib import Path
from system_interop import Host

ID='com.elgato.discord.channel.voice'
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--ui-proof',type=Path,required=True);p.add_argument('--binary',type=Path,default=Path('target/release/deckforge'));p.add_argument('--package',type=Path,default=Path('target/release/discord-for-deckforge.streamDeckPlugin'));p.add_argument('--output',type=Path,default=Path('target/plugin-compatibility/discord-stats/disconnect.json'));a=p.parse_args()
ui=json.loads(a.ui_proof.read_text());assert ui['ok'];settings=next(row['settings'] for row in ui['reports'] if row['action']==ID);assert settings['channel']=='[leave]'
def walk(value):
 if isinstance(value,dict):
  yield value
  for child in value.values():yield from walk(child)
 elif isinstance(value,list):
  for child in value:yield from walk(child)
def exported(path):
 with zipfile.ZipFile(path) as z:
  return [v['Settings'] for name in z.namelist() if name.endswith('manifest.json') for v in walk(json.loads(z.read(name))) if v.get('UUID')==ID and 'Settings' in v]
with tempfile.TemporaryDirectory(prefix='deckforge-disconnect-') as d:
 root=Path(d);subprocess.run([str(a.binary.resolve()),'install',str(a.package.resolve()),'--destination',str(root/'plugins')],check=True,capture_output=True)
 plugin=root/'plugins/com.elgato.discord.sdPlugin';legacy={'server':'g1','channel':'','icon':'static','legacy':True}
 host=Host(a.binary.resolve(),[plugin],root/'first',root/'first.log')
 try:
  host.ready();host.wait(lambda s:any(p['id']=='com.elgato.discord' and p['connected'] for p in s['plugins']),'native plugin registration')
  for index,value in enumerate([settings,legacy]):
   host.post({'command':'assign','controller':'Keypad','index':index,'uuid':ID});context=next(s['context'] for s in host.state()['slots'] if s['controller']=='Keypad' and s['index']==index)
   host.post({'command':'settings','context':context,'settings':value})
  first=root/'first.streamDeckProfile';host.post({'command':'export_profile','path':str(first)})
  values=exported(first);assert settings in values and legacy in values
 finally:host.stop()
 for phase in ['import','restart']:
  host=Host(a.binary.resolve(),[plugin] if phase=='import' else [],root/'second',root/(phase+'.log'))
  try:
   host.ready()
   if phase=='import':host.post({'command':'import_profile','path':str(first)})
   state=host.wait(lambda s:len([v for v in s['slots'] if v['uuid']==ID])==2,'both Disconnect records')
   values=[v['settings'] for v in state['slots'] if v['uuid']==ID];assert settings in values and legacy in values
   final=root/(phase+'.streamDeckProfile');host.post({'command':'export_profile','path':str(final)});values=exported(final);assert settings in values and legacy in values
  finally:host.stop()
 assert not list(root.glob('*/plugin-data/*/discord-auth.json')),'Profile operations must not create account credentials'
proof={'native_ui_saved_original_sentinel':True,'new_and_legacy_values_preserved':True,'export_import_restart_reexport':True,'unknown_fields_retained':True,'package_sha256':hashlib.sha256(a.package.read_bytes()).hexdigest(),'ui_proof_sha256':hashlib.sha256(a.ui_proof.read_bytes()).hexdigest(),'official_app_import_tested':False,'live_discord_used':False,'usb_used':False}
a.output.parent.mkdir(parents=True,exist_ok=True);a.output.write_text(json.dumps(proof,indent=2)+'\n');print('PASS: native inspector Disconnect value, original-format export/import/restart/re-export, legacy values and unknown fields. No Discord account or USB.')
