#!/usr/bin/env python3
"""Original Spotify cloud actions with populated synthetic HTTP and private MPRIS."""
import argparse,hashlib,json,os,shutil,subprocess,sys,tempfile,threading,time
from pathlib import Path
import dbus
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib
from spotify_linux_interop import Player
from system_interop import Host
from feedback_interop import badge_pixels,preview

TRACK='A'*22;PLAYLIST='B'*22
MOCK=r'''
const fs=require('node:fs');
const trackId='A'.repeat(22),playlistId='B'.repeat(22),queueId='C'.repeat(22);
const artist={id:'D'.repeat(22),type:'artist',name:'Fixture artist',uri:'spotify:artist:'+'D'.repeat(22),images:[]};
const album={id:'E'.repeat(22),type:'album',name:'Fixture album',uri:'spotify:album:'+'E'.repeat(22),images:[],artists:[artist],release_date:'2026-01-01'};
const track={id:trackId,type:'track',name:'Fixture track',uri:'spotify:track:'+trackId,artists:[artist],album,duration_ms:120000,is_playable:true,explicit:false};
const queued={...track,id:queueId,uri:'spotify:track:'+queueId,name:'Fixture queued track'};
const device={id:'fixture-device',name:'Fixture player',type:'Computer',is_active:true,is_restricted:false,volume_percent:50,supports_volume:true};
const remote={...device,id:'fixture-speaker',name:'Fixture speaker',type:'Speaker',is_active:false};let activeDevice=device.id;
const playlist={id:playlistId,type:'playlist',name:'Fixture playlist',uri:'spotify:playlist:'+playlistId,images:[],owner:{id:'fixture-account',display_name:'Fixture account'},collaborative:false,public:false,snapshot_id:'fixture-snapshot',tracks:{total:0,href:'https://api.spotify.com/v1/playlists/'+playlistId+'/tracks'}};
const otherPlaylist={...playlist,id:'F'.repeat(22),name:'Another playlist',uri:'spotify:playlist:'+'F'.repeat(22)};
let liked=false,member=false;
const record=row=>fs.appendFileSync(process.env.SPOTIFY_CLOUD_REQUESTS,JSON.stringify(row)+'\n');
const page=items=>({items,next:null,previous:null,total:items.length,limit:50,offset:0});
globalThis.fetch=async(input,options={})=>{
 const url=new URL(typeof input==='string'?input:input.url??String(input)),method=options.method??'GET';
 if(url.href==='https://accounts.spotify.com/api/token'){
  const form=new URLSearchParams(options.body);if(form.get('grant_type')!=='refresh_token')throw Error('Unexpected token grant');
  record({method,path:url.pathname,grant:form.get('grant_type')});
  return Response.json({access_token:'fixture-access-token-0000000002',refresh_token:'fixture-refresh-token-0000000002',expires_in:3600,token_type:'Bearer'});
 }
 const body=options.body?JSON.parse(options.body):undefined;
 const row={method,path:url.pathname,query:Object.fromEntries(url.searchParams),...(body?{body}:{})};record(row);
 if(url.origin!=='https://api.spotify.com')throw Error('Unexpected cloud fixture origin');
 const p=url.pathname;
 if(method==='GET'){
  if(p==='/v1/search'){
   const query=url.searchParams.get('q');
   if(query==='slow')while(!fs.existsSync(process.env.SPOTIFY_SEARCH_RELEASE))await new Promise(r=>setTimeout(r,20));
   record({search_return:query});
   return Response.json(url.searchParams.get('type')==='playlist'?{playlists:page([otherPlaylist,playlist])}:{tracks:page([{...(query==='latest'?queued:track),name:query==='latest'?'Latest result':'Old result'}])});
  }
  if(p==='/v1/me')return Response.json({id:'fixture-account',display_name:'Fixture account',product:'premium'});
  if(p==='/v1/me/player')return Response.json({device:{...(activeDevice===device.id?device:remote),is_active:true},item:track,context:{type:'playlist',uri:playlist.uri},is_playing:true,progress_ms:12000,shuffle_state:false,repeat_state:'off',currently_playing_type:'track',actions:{disallows:{}}});
  if(p==='/v1/me/player/devices')return Response.json({devices:[device,remote].map(d=>({...d,is_active:d.id===activeDevice}))});
  if(p==='/v1/me/player/queue')return Response.json({currently_playing:track,queue:[queued]});
  if(p==='/v1/me/player/recently-played')return Response.json({...page([{track,played_at:'2026-10-15T12:00:00Z',context:null}]),cursors:{}});
  if(p==='/v1/me/playlists')return Response.json(page([otherPlaylist,playlist]));
  if(p==='/v1/me/tracks')return Response.json(page(liked?[{track,added_at:'2026-10-15T12:00:00Z'}]:[]));
  if(p==='/v1/me/library/contains'||p==='/v1/me/tracks/contains')return Response.json([liked]);
  if(p==='/v1/me/top/tracks')return Response.json(page([track]));
  if(['/v1/me/top/artists','/v1/me/albums','/v1/me/shows','/v1/me/audiobooks'].includes(p))return Response.json(page([]));
  if(p==='/v1/me/following')return Response.json({artists:{...page([]),cursors:{}}});
  if(p==='/v1/tracks/'+trackId)return Response.json(track);
  if(p==='/v1/playlists/'+otherPlaylist.id)return Response.json({...otherPlaylist,tracks:page([])});
  if(p==='/v1/playlists/'+playlistId)return Response.json({...playlist,tracks:page(member?[{track}]:[])});
  if(p==='/v1/playlists/'+playlistId+'/tracks'||p==='/v1/playlists/'+playlistId+'/items')return Response.json(page(member?[{track}]:[]));
 }
 if(p==='/v1/me/library'&&method==='PUT'&&fs.existsSync(process.env.SPOTIFY_CLOUD_EXPIRE)){
  fs.unlinkSync(process.env.SPOTIFY_CLOUD_EXPIRE);record({rejected:401,...row});return Response.json({error:{status:401,message:'Fixture token expired'}},{status:401});
 }
 if(p==='/v1/me/library'&&['PUT','DELETE'].includes(method)){record({accepted:true,...row});liked=method==='PUT';return new Response(null,{status:204})}
 if((p==='/v1/playlists/'+playlistId+'/tracks'||p==='/v1/playlists/'+playlistId+'/items')&&['POST','DELETE'].includes(method)){
  if(method==='POST'&&fs.existsSync(process.env.SPOTIFY_CLOUD_DENY)){record({rejected:403,...row});return Response.json({error:{status:403,message:'Fixture playlist is read-only'}},{status:403})}
  record({accepted:true,...row});member=method==='POST';return Response.json({snapshot_id:'fixture-updated'})}
 if(p==='/v1/me/player'&&method==='PUT'){activeDevice=body.device_ids[0];record({accepted:true,...row});return new Response(null,{status:204})}
 if(p==='/v1/me/player/play'&&method==='PUT'){record({accepted:true,...row});return new Response(null,{status:204})}
 record({unexpected:true,...row});throw Error('Unexpected cloud fixture request '+method+' '+p);
};
'''

def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--plugin',type=Path,required=True);p.add_argument('--inside',action='store_true');p.add_argument('--output',type=Path,default=Path('target/plugin-compatibility/spotify-cloud'));a=p.parse_args();project=Path(__file__).resolve().parents[1];plugin=a.plugin.resolve();output=a.output.resolve();output.mkdir(parents=True,exist_ok=True);(output/'proof.json').unlink(missing_ok=True)
 if not a.inside:
  subprocess.run(['unshare','--user','--map-root-user','--net','dbus-run-session','--',sys.executable,str(Path(__file__).resolve()),'--inside','--plugin',str(plugin),'--output',str(output)],check=True);return
 subprocess.run(['ip','link','set','lo','up'],check=True);nodes=list((Path.home()/'.nvm/versions/node').glob('v*/bin/node'))
 DBusGMainLoop(set_as_default=True);bus=dbus.SessionBus();service=Player(bus);service.values['Metadata']['xesam:url']=dbus.String('spotify:track:'+TRACK);loop=GLib.MainLoop();worker=threading.Thread(target=loop.run,daemon=True);worker.start();host=None
 try:
  with tempfile.TemporaryDirectory(prefix='spotify-cloud-') as directory:
   root=Path(directory);private=root/'plugins'/plugin.name;shutil.copytree(plugin,private)
   for f in private.rglob('*.log'):f.unlink()
   mock=root/'mock.cjs';mock.write_text(MOCK);requests=root/'requests.jsonl'
   for node in nodes:os.environ['DECKFORGE_NODE'+node.parent.parent.name.split('.')[0][1:]]=str(node)
   os.environ.update(HOME=str(root/'home'),NODE_OPTIONS='--require='+str(mock),SPOTIFY_CLOUD_REQUESTS=str(requests),SPOTIFY_CLOUD_EXPIRE=str(root/'expire-once'),SPOTIFY_CLOUD_DENY=str(root/'deny-write'),SPOTIFY_SEARCH_RELEASE=str(root/'release-search'))
   for key in ['XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_STATE_HOME','XDG_CACHE_HOME']:os.environ[key]=str(root/key)
   state=root/'state';state.mkdir();(state/'session.json').write_text(json.dumps({'slots':[],'globals':{'com.elgato.spotify':{'spotifyAccountId':'fixture-account','spotifyAuthToken':{'access_token':'fixture-access-token-0000000001','refresh_token':'fixture-refresh-token-0000000001','expiresAt':int(time.time()*1000)+3600000,'token_type':'Bearer'}}}}))
   def rows():return [json.loads(l) for l in requests.read_text().splitlines()] if requests.exists() else []
   def saw(method,path):return [r for r in rows() if r.get('method')==method and r.get('path')==path and (method=='GET' or r.get('accepted'))]
   def until(fn,label):
    deadline=time.monotonic()+12
    while time.monotonic()<deadline:
     if fn():return
     time.sleep(.05)
    raise AssertionError(label)
   def key(index):host.post({'command':'input','event':'keyDown','index':index});host.post({'command':'input','event':'keyUp','index':index})
   try:
    host=Host(project/'target/release/deckforge',[private],state,output/'host.log').ready();host.wait(lambda s:any(p['id']=='com.elgato.spotify' and p['connected'] for p in s['plugins']),'Spotify cloud fixture registered')
    cases=[('like',{}),('add-to',{'collectionType':'spotify:playlist:'+PLAYLIST}),('play-collection',{'collectionType':'playlists','selectedUri':'spotify:playlist:'+PLAYLIST,'spotifyDeviceId':'fixture-device'})]
    for index,(action,settings) in enumerate(cases):
     host.post({'command':'assign','controller':'Keypad','index':index,'uuid':'com.elgato.spotify.'+action});slot=next(s for s in host.state()['slots'] if s['controller']=='Keypad' and s['index']==index);host.post({'command':'settings','context':slot['context'],'settings':settings})
    until(lambda:saw('GET','/v1/me/library/contains') or saw('GET','/v1/me/tracks/contains'),'membership query for current MPRIS track')
    (root/'expire-once').touch()
    key(0);until(lambda:saw('PUT','/v1/me/library'),'Like key saves current track');assert saw('PUT','/v1/me/library')[-1]['query']['uris']=='spotify:track:'+TRACK
    assert sum(r.get('grant')=='refresh_token' for r in rows())==1,'Expired write did not refresh exactly once'
    host.wait(lambda s:next(a for a in s['slots'] if a['controller']=='Keypad' and a['index']==0)['state']==1,'liked feedback')
    key(0);until(lambda:saw('DELETE','/v1/me/library'),'Like key removes current track')
    until(lambda:saw('GET','/v1/playlists/'+PLAYLIST+'/tracks') or saw('GET','/v1/playlists/'+PLAYLIST+'/items'),'owned playlist membership loaded')
    (root/'deny-write').touch();key(1)
    until(lambda:any(r.get('rejected')==403 for r in rows()),'permission error response')
    host.wait(lambda s:next(a for a in s['slots'] if a['controller']=='Keypad' and a['index']==1)['state']==0,'failed playlist write rolls back key state')
    host.wait(lambda s:badge_pixels(preview(next(a for a in s['slots'] if a['controller']=='Keypad' and a['index']==1)),'alert')>30,'permission error shows key alert')
    (root/'deny-write').unlink()
    key(1);until(lambda:saw('POST','/v1/playlists/'+PLAYLIST+'/tracks') or saw('POST','/v1/playlists/'+PLAYLIST+'/items'),'Add To key writes playlist')
    add=next(r for r in rows() if r.get('method')=='POST' and r.get('accepted'));assert add['body']['uris']==['spotify:track:'+TRACK]
    host.wait(lambda s:next(a for a in s['slots'] if a['controller']=='Keypad' and a['index']==1)['state']==1,'playlist membership feedback')
    key(1);until(lambda:saw('DELETE','/v1/playlists/'+PLAYLIST+'/tracks') or saw('DELETE','/v1/playlists/'+PLAYLIST+'/items'),'Add To key removes membership')
    key(2);until(lambda:saw('PUT','/v1/me/player/play'),'Play Collection dispatches selected playlist')
    playback=saw('PUT','/v1/me/player/play')[-1];assert playback['body']['context_uri']=='spotify:playlist:'+PLAYLIST;assert playback['query']['device_id']=='fixture-device'
    def assign(index,action,settings,controller='Keypad'):
     host.post({'command':'assign','controller':controller,'index':index,'uuid':'com.elgato.spotify.'+action})
     item=next(s for s in host.state()['slots'] if s['controller']==controller and s['index']==index)
     host.post({'command':'settings','context':item['context'],'settings':settings});return item['context']
    def getslot(index,controller='Keypad'):return next(s for s in host.state()['slots'] if s['controller']==controller and s['index']==index)
    def dial(index,ticks=0):
     if ticks:host.post({'command':'input','event':'dialRotate','index':index,'ticks':ticks})
     else:host.post({'command':'input','event':'dialDown','index':index});host.post({'command':'input','event':'dialUp','index':index})
    assign(0,'queue',{},'Encoder')
    until(lambda:saw('GET','/v1/me/player/queue'),'populated queue read')
    until(lambda:bool(getslot(0,'Encoder').get('feedback')),'queue dial feedback')
    time.sleep(.3);before_play=len(saw('PUT','/v1/me/player/play'));dial(0,1);time.sleep(.1);dial(0)
    until(lambda:len(saw('PUT','/v1/me/player/play'))>before_play,'queue dial selects second entry')
    queued_play=saw('PUT','/v1/me/player/play')[-1];assert queued_play['body']['offset']['uri']=='spotify:track:'+'C'*22,queued_play
    assign(1,'transfer-playback',{},'Encoder');assign(4,'transfer-playback',{'spotifyDeviceId':'fixture-device'})
    until(lambda:'Fixture speaker' in json.dumps(getslot(1,'Encoder').get('feedback',{})),'Connect dial lists inactive device')
    dial(1);until(lambda:saw('PUT','/v1/me/player'),'Connect dial transfer request')
    assert saw('PUT','/v1/me/player')[-1]['body']['device_ids']==['fixture-speaker']
    key(4);until(lambda:len(saw('PUT','/v1/me/player'))>=2,'Connect key transfer request')
    assert saw('PUT','/v1/me/player')[-1]['body']['device_ids']==['fixture-device']
    search=assign(3,'search',{'query':'slow','searchType':'track','spotifyDeviceId':'fixture-device'})
    until(lambda:any(r.get('path')=='/v1/search' and r.get('query',{}).get('q')=='slow' for r in rows()),'delayed search started')
    host.post({'command':'settings','context':search,'settings':{'query':'latest','searchType':'track','spotifyDeviceId':'fixture-device'}})
    until(lambda:getslot(3)['settings'].get('selectedUri')=='spotify:track:'+'C'*22,'latest search results stored')
    (root/'release-search').touch();until(lambda:any(r.get('search_return')=='slow' for r in rows()),'older search completed');time.sleep(.2)
    assert getslot(3)['settings']['query']=='latest','Older search replaced the current query'
    assert getslot(3)['settings']['selectedUri']=='spotify:track:'+'C'*22,'Older search replaced selected result'
    before_play=len(saw('PUT','/v1/me/player/play'));key(3);until(lambda:len(saw('PUT','/v1/me/player/play'))>before_play,'search key starts selected result')
    assert saw('PUT','/v1/me/player/play')[-1]['body']['uris'][0]=='spotify:track:'+'C'*22
    assert not any(r.get('unexpected') for r in rows()),rows()
    (output/'proof.json').write_text(json.dumps({'bundle_sha256':hashlib.sha256((private/'bin/plugin.js').read_bytes()).hexdigest(),'populated_account_and_two_playlists':True,'like_unlike_requests_and_feedback':True,'playlist_add_remove_requests_and_feedback':True,'selected_playlist_playback_request':True,'expired_write_refresh_retry':True,'permission_error_rolls_back_with_alert':True,'retry_after_permission_error':True,'queue_dial_jump':True,'connect_dial_and_key_transfer':True,'latest_search_wins':True,'search_result_playback':True,'private_dbus_and_network':True,'live_account_accessed':False},indent=2)+'\n')
   finally:
    if host:host.stop();host=None
    (output/'requests.json').write_text(json.dumps(rows(),indent=2)+'\n')
    for i,f in enumerate(root.rglob('*.log')):shutil.copy2(f,output/f'plugin-{i}.log')
 finally:
  if host:host.stop()
  loop.quit();worker.join(timeout=2)
 print('PASS: original Spotify Like, Add To, playlist playback, queue dial, Connect transfers, latest Search, token retry and denied-write rollback against private fixtures.')
if __name__=='__main__':main()
