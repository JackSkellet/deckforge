#!/usr/bin/env python3
"""Original Spotify PKCE and native callback/persistence with synthetic HTTP replies."""
import argparse, hashlib, json, os, select, shutil, subprocess, sys, tempfile, time
from pathlib import Path
from native_editor_interop import cleanup, wait

PLUGIN='com.elgato.spotify'
BEGIN=r'''
const fs=require('node:fs'),vm=require('node:vm'),crypto=require('node:crypto'),assert=require('node:assert/strict');
const source=fs.readFileSync(process.argv[2],'utf8');
const start=source.indexOf('async beginAuthorization(){'),end=source.indexOf('async completeAuthorization(',start);
assert(start>=0&&end>start);
const literal=name=>JSON.parse(source.match(new RegExp('(?:const |,)'+name+'=("[^"\\n]+"|\\[[^\\]]+\\])'))[1]);
let settings,url;
const owner=vm.runInNewContext('({'+source.slice(start,end)+'})',{ne:crypto,URLSearchParams,Ng:'spotifyAuthVerifier',Mg:'spotifyAuthState',kg:literal('kg'),_g:literal('_g'),Sg:literal('Sg'),bg:async v=>{settings=v},am:{system:{openUrl:async v=>{url=v}}}});
owner.getLogger=()=>({info(){}});
(async()=>{await owner.beginAuthorization();const u=new URL(url);assert.equal(u.origin,'https://accounts.spotify.com');assert.equal(u.pathname,'/authorize');assert.equal(u.searchParams.get('code_challenge_method'),'S256');assert.equal(u.searchParams.get('code_challenge'),crypto.createHash('sha256').update(settings.spotifyAuthVerifier).digest('base64url'));assert.equal(u.searchParams.get('state'),settings.spotifyAuthState);assert.equal(u.searchParams.get('redirect_uri'),'streamdeck://plugins/message/com.elgato.spotify/auth');fs.writeFileSync(process.argv[3],JSON.stringify(settings));})().catch(e=>{console.error(e);process.exitCode=1});
'''
PRELOAD=r'''
const fs=require('node:fs'),assert=require('node:assert/strict');
const record=v=>fs.appendFileSync(process.env.SPOTIFY_AUTH_EVENTS,JSON.stringify(v)+'\n');
const initial=JSON.parse(fs.readFileSync(process.env.SPOTIFY_AUTH_SETTINGS,'utf8'));
globalThis.fetch=async(input,options={})=>{
 const url=new URL(typeof input==='string'?input:input.url??String(input));
 if(url.href==='https://accounts.spotify.com/api/token'){
  const body=new URLSearchParams(options.body),grant=body.get('grant_type');
  assert.equal(options.method,'POST');
  if(grant==='authorization_code'){
   assert.equal(body.get('code'),'fixture-code');assert.equal(body.get('code_verifier'),initial.spotifyAuthVerifier);
   assert.equal(body.get('redirect_uri'),'streamdeck://plugins/message/com.elgato.spotify/auth');
  }else{assert.equal(grant,'refresh_token');assert.equal(body.get('refresh_token'),'fixture-refresh-token-0000000001')}
  record({kind:'token',grant});
  return new Response(JSON.stringify({access_token:'fixture-access-token-0000000001',refresh_token:grant==='refresh_token'?'fixture-refresh-token-0000000002':'fixture-refresh-token-0000000001',expires_in:3600,token_type:'Bearer',scope:'user-read-private playlist-read-private'}),{status:200,headers:{'Content-Type':'application/json'}});
 }
 if(url.origin==='https://api.spotify.com'&&(options.method??'GET')==='GET'){
  record({kind:'api',path:url.pathname});
  if(url.pathname==='/v1/me')return Response.json({id:'deckforge-fixture',display_name:'Fixture account',product:'premium'});
  if(url.pathname==='/v1/me/following')return Response.json({artists:{items:[],next:null,total:0,cursors:{}}});
  if(url.pathname==='/v1/me/player')return new Response(null,{status:204});
  if(url.pathname==='/v1/me/player/devices')return Response.json({devices:[]});
  if(url.pathname==='/v1/me/player/queue')return Response.json({currently_playing:null,queue:[]});
  if(url.pathname==='/v1/me/player/recently-played')return Response.json({items:[],next:null,cursors:{}});
  if(['/v1/me/playlists','/v1/me/tracks','/v1/me/albums','/v1/me/shows','/v1/me/audiobooks','/v1/me/top/tracks','/v1/me/top/artists'].includes(url.pathname))return Response.json({items:[],next:null,total:0,limit:50,offset:0});
 }
 record({kind:'unexpected',origin:url.origin,path:url.pathname,method:options.method??'GET'});
 throw Error('Unexpected synthetic Spotify request');
};
'''

def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--plugin',type=Path,required=True);p.add_argument('--inside',action='store_true');p.add_argument('--output',type=Path,default=Path('target/plugin-compatibility/spotify-auth'));a=p.parse_args();project=Path(__file__).resolve().parents[1];binary=project/'target/release/deckforge';a.plugin=a.plugin.resolve();output=a.output.resolve();output.mkdir(parents=True,exist_ok=True);(output/'proof.json').unlink(missing_ok=True)
 if not a.inside:
  subprocess.run(['unshare','--user','--map-root-user','--net','dbus-run-session','--',sys.executable,str(Path(__file__).resolve()),'--inside','--plugin',str(a.plugin),'--output',str(output)],check=True);return
 subprocess.run(['ip','link','set','lo','up'],check=True)
 nodes=list((Path.home()/'.nvm/versions/node').glob('v*/bin/node'))
 with tempfile.TemporaryDirectory(prefix='spotify-auth-') as directory:
  root=Path(directory);plugin=root/'plugins'/a.plugin.name;shutil.copytree(a.plugin,plugin)
  for old in plugin.rglob('*.log'):old.unlink()
  begin=root/'begin.cjs';begin.write_text(BEGIN);settings=root/'settings.json'
  subprocess.run(['node',str(begin),str(plugin/'bin/plugin.js'),str(settings)],check=True)
  initial=json.loads(settings.read_text());state=root/'state';state.mkdir();session=state/'session.json'
  session.write_text(json.dumps({'slots':[],'plugins':[str(plugin)],'globals':{PLUGIN:initial}}))
  preload=root/'preload.cjs';preload.write_text(PRELOAD);events=root/'events.jsonl'
  env={**os.environ,'HOME':str(root/'home'),'NODE_OPTIONS':'--require='+str(preload),'SPOTIFY_AUTH_SETTINGS':str(settings),'SPOTIFY_AUTH_EVENTS':str(events),'GDK_BACKEND':'x11','WEBKIT_DISABLE_COMPOSITING_MODE':'1'}
  for key in ['XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_STATE_HOME','XDG_CACHE_HOME']:env[key]=str(root/key)
  runtime=root/'run';runtime.mkdir(mode=0o700);env['XDG_RUNTIME_DIR']=str(runtime)
  for key in ['WAYLAND_DISPLAY','DECKFORGE_WEBVIEW_TEST_SCRIPT','DECKFORGE_WEBVIEW_TEST_RESULT']:env.pop(key,None)
  for node in nodes:env['DECKFORGE_NODE'+node.parent.parent.name.split('.')[0][1:]]=str(node)
  read,write=os.pipe();xvfb=subprocess.Popen([str(project/'target/x11-layouts/tools/usr/bin/Xvfb'),'-displayfd',str(write),'-screen','0','1024x768x24','-nolisten','tcp'],pass_fds=(write,),stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL);os.close(write)
  number=b''
  while not number.endswith(b'\n'):
   assert select.select([read],[],[],5)[0],'Xvfb timeout';number+=os.read(read,100)
  os.close(read);env['DISPLAY']=':'+number.decode().strip()
  process=None
  def rows():return [json.loads(l) for l in events.read_text().splitlines()] if events.exists() else []
  def logs():return '\n'.join(f.read_text(errors='replace') for f in root.rglob('*.log'))
  def status():
   result=subprocess.run([str(binary),'window','status','--state',str(state)],env=env,capture_output=True,text=True,timeout=4)
   return json.loads(result.stdout) if result.returncode==0 else None
  def globals():return json.loads(session.read_text()).get('globals',{}).get(PLUGIN,{})
  def launch(uri):
   return subprocess.Popen([str(binary),'desktop','--simulate','--state',str(state),'--uri',uri],env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
  prefix='streamdeck://plugins/message/'+PLUGIN+'/auth?streamdeck=hidden&code=fixture-code&state='
  try:
   with (output/'native.log').open('w') as log:
    process=launch(prefix+'wrong-state')
    wait(status,'native callback endpoint')
    wait(lambda:'PKCE state mismatch' in logs(),'original plugin rejects wrong state')
    assert not rows(),'Wrong-state callback reached token service'
    assert not globals().get('spotifyAuthToken')
    for suffix,error in [('error=access_denied','Spotify authorization failed'),('state='+initial['spotifyAuthState'],'Missing `code` in deep-link callback')]:
     rejected=subprocess.run([str(binary),'desktop','--simulate','--state',str(state),'--uri','streamdeck://plugins/message/'+PLUGIN+'/auth?streamdeck=hidden&'+suffix],env=env,capture_output=True,text=True,timeout=5)
     assert rejected.returncode==0,rejected.stderr
     wait(lambda:error in logs(),'original auth rejection: '+error)
     assert not rows(),'Rejected callback contacted token service'

    call=subprocess.run([str(binary),'desktop','--simulate','--state',str(state),'--uri',prefix+initial['spotifyAuthState']],env=env,capture_output=True,text=True,timeout=5);assert call.returncode==0,call.stderr
    wait(lambda:globals().get('spotifyAccountId')=='deckforge-fixture','synthetic account resolved')
    wait(lambda:any(r.get('path')=='/v1/me/playlists' for r in rows()),'original playlist bootstrap')
    assert globals()['spotifyAuthToken']['refresh_token']=='fixture-refresh-token-0000000001'
    assert not any(r['kind']=='unexpected' for r in rows()),rows()
    cleanup(process);process=None
    saved=json.loads(session.read_text());saved['globals'][PLUGIN]['spotifyAuthToken']['expiresAt']=0;session.write_text(json.dumps(saved))
    process=launch('streamdeck://plugins/message/'+PLUGIN+'?streamdeck=hidden')
    wait(lambda:globals().get('spotifyAuthToken',{}).get('refresh_token')=='fixture-refresh-token-0000000002','expired token restored and refreshed after restart')
    time.sleep(1)
    assert globals()['spotifyAccountId']=='deckforge-fixture'
    assert [r['grant'] for r in rows() if r['kind']=='token']==['authorization_code','refresh_token']
    assert not any(r['kind']=='unexpected' for r in rows()),rows()
    cleanup(process);process=None
   # These are synthetic identities. Still check native host diagnostics do not
   # echo callback/state/token material; plugin settings intentionally persist it.
   native=(output/'native.log').read_text();assert all(secret not in native for secret in [initial['spotifyAuthState'],initial['spotifyAuthVerifier'],'fixture-code','fixture-access-token-0000000001','fixture-refresh-token-0000000001'])
   (output/'requests.json').write_text(json.dumps(rows(),indent=2)+'\n')
   (output/'proof.json').write_text(json.dumps({'bundle_sha256':hashlib.sha256((plugin/'bin/plugin.js').read_bytes()).hexdigest(),'pkce_begin_source_replay':True,'native_wrong_state_rejected':True,'denied_and_missing_code_rejected':True,'native_valid_callback':True,'synthetic_profile_and_playlist_bootstrap':True,'token_persistence_and_restart_refresh':True,'host_log_redaction':True,'network_namespace':True,'real_spotify_contacted':False,'user_state_touched':False},indent=2)+'\n')
  finally:
   if process is not None:cleanup(process)
   cleanup(xvfb)
   for i,f in enumerate(root.rglob('*.log')):shutil.copy2(f,output/f'plugin-{i}.log')
 print('PASS: original Spotify PKCE, native callback validation, synthetic account bootstrap, persistence and restart refresh. No live account accessed.')
if __name__=='__main__':main()
