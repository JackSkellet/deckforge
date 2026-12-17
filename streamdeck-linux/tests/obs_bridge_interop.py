#!/usr/bin/env python3
"""Run a private OBS under Xvfb and a network namespace. Never contact live OBS."""
import argparse, hashlib, json, os, re, select, shutil, signal, socket, stat, subprocess, sys, tempfile, time
from contextlib import ExitStack
from pathlib import Path

PROBE = r'''
const fs=require('node:fs'),vm=require('node:vm');
globalThis.crypto=require('node:crypto').webcrypto; globalThis.window=globalThis; globalThis.event=undefined; // Node's browser-compatible WebSocket events are required by the vendor client.
const source=process.argv[3];
const files=['config.js','lib/TypedArray.toHex.js','lib/JSON.js','lib/jsonrpc.js','lib/uuid.js','lib/dbfs.js','lib/common.js',
'obs_frontend_recording.js','obs_frontend_replaybuffer.js','obs_frontend_scene.js','obs_frontend_scenecollection.js','obs_frontend_profile.js','obs_frontend_streaming.js','obs_frontend_virtualcam.js','obs_frontend_studiomode.js','obs_frontend_transition.js','obs_frontend.js','obs_scene.js','obs_source.js','obs.js'];
for(const file of files)vm.runInThisContext(fs.readFileSync(source+'/'+file,'utf8'),{filename:file});
vm.runInThisContext(`
const obs=new OBS({log:()=>{},_applicationInfo:{plugin:{version:'3.0.3.31'}}});
const deadline=setTimeout(()=>{console.error('OBS client checks timed out');process.exit(1)},20000);
const call=(method,params)=>new Promise((resolve,reject)=>obs.call(method,(result,error)=>error===undefined&&result!==undefined?resolve(result):reject(Error(error===undefined?'RPC timed out: '+method:JSON.stringify(error))),params,15000));
const until=async(f,label)=>{for(let i=0;i<80;i++){if(await f())return;await new Promise(r=>setTimeout(r,40));}throw Error(label)};
let transitionStops=0;obs.addEventListener('obs.frontend.event.transition.stopped',()=>transitionStops++);
const switchScene=async scene=>{const before=transitionStops;await call('obs.frontend.scene',{scene});await until(async()=>transitionStops>before&&await call('obs.frontend.scene')===scene,'Scene transition did not finish: '+scene)};
obs.addEventListener('open',async()=>{
 try {
  const scenes=await call('obs.frontend.scene.list');
  if(!Array.isArray(scenes)||scenes.length!==2)throw Error('Expected two isolated scenes');
  const before=await call('obs.frontend.scene'),target=scenes.find(s=>s!==before);
  await switchScene(target);await switchScene(before);
  const items=await call('obs.scene.items',{scene:'Deckforge A'}),item=items.find(i=>i.name==='Fixture color');
  if(!item)throw Error('Fixture color scene item missing');
  const ref=['Deckforge A',item.name,item.id],visible=await call('obs.scene.item.visible',{item:ref});
  if(await call('obs.scene.item.visible',{item:ref,visible:!visible})!==!visible)throw Error('Source visibility failed');
  if(await call('obs.scene.item.visible',{item:ref,visible})!==visible)throw Error('Source visibility restore failed');
  const source='Fixture audio',initial=await call('obs.source.state',{source});
  if(!initial.output_flags.audio)throw Error('Fixture source must support real audio');
  const muted=await call('obs.source.state',{source,muted:!initial.audio.muted});
  if(muted.audio.muted!==!initial.audio.muted)throw Error('Mute failed');
  const quieter=await call('obs.source.state',{source,volume:.25});
  if(Math.abs(quieter.audio.volume-.25)>1e-6)throw Error('Volume set failed');
  const adjusted=await call('obs.source.state',{source,volume:{value:3,unit:'dB'}});
  if(adjusted.audio.volume<=quieter.audio.volume)throw Error('Volume adjustment failed');
  const restored=await call('obs.source.state',{source,muted:initial.audio.muted,volume:initial.audio.volume});
  if(restored.audio.muted!==initial.audio.muted||Math.abs(restored.audio.volume-initial.audio.volume)>1e-6)throw Error('Audio restore failed');
  let rejected=false;try{await call('obs.source.state',{source:'Does not exist',muted:true})}catch{rejected=true}
  if(!rejected)throw Error('Missing source did not return an error');
  console.log('DECKFORGE_OBS_PROOF '+JSON.stringify({connected:true,obs_version:obs.obs_version,scenes,before,scene_switch:true,scene_restore:true,source_visibility:true,mute:true,volume_set:true,volume_db_adjust:true,source_state_restored:true,missing_source_error:true,plugin_client:true}));
  clearTimeout(deadline);obs.disconnect();process.exit(0);
 }catch(error){console.error(error);process.exit(1)}
});
obs.connect();
`);
'''
EDITOR = r'''const b=window.deckforge,pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(f,label)=>{for(let i=0;i<250;i++){const v=await f();if(v)return v;await pause(80)}throw Error('Timed out: '+label)};
const plugin=await until(async()=>{const s=await b.request('snapshot');return s.plugins.find(p=>p.id==='com.elgato.obsstudio'&&p.connected)},'OBS plugin');
[...document.querySelectorAll('button')].find(b=>b.textContent.startsWith('Plugins')).click();
const configure=await until(()=>document.querySelector('[aria-label='+JSON.stringify('Configure '+plugin.name)+']'),'Configure');configure.click();
await until(()=>document.body.textContent.includes('OBS 32.2.1 connected'),'bridge status');
await pause(400);await b.request('_test_progress',{stage:'menu'});await pause(900);
const scene=plugin.setup_actions.find(a=>a.uuid==='com.elgato.obsstudio.scene');if(!scene)throw Error('Scene settings missing');
const select=document.querySelector('[aria-label='+JSON.stringify(plugin.name+' settings page')+']');
Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype,'value').set.call(select,scene.uuid);select.dispatchEvent(new Event('change',{bubbles:true}));await pause(100);
[...document.querySelectorAll('button')].find(b=>b.textContent==='Open plugin settings').click();
await until(async()=>{const s=await b.request('snapshot');return s.inspectors.some(i=>i.connected)},'native inspector registration');
await until(async()=>{const s=await b.request('snapshot');return s.logs.some(l=>l.includes('Connected with OBS Studio.'))},'OBS plugin bridge connection');
await pause(2200);await b.request('_test_progress',{stage:'inspector'});await pause(900);
return {plugin_connected:true,bridge_status:true,setup_from_menu:true,native_inspector_registered:true,plugin_backend_connected:true};
'''
ACTIONS = r'''
(async()=>{
const base=process.argv[2],pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(f,label)=>{for(let i=0;i<120;i++){const v=await f();if(v)return v;await pause(60)}throw Error('Timed out: '+label)};
const html=await (await fetch(base)).text(),token=html.match(/const\s+token\s*=\s*["']([^"']+)/)?.[1];
if(!token)throw Error('Private host token missing');
const b={request:async(method,payload)=>{
 const response=await fetch(base+(method==='snapshot'?'/api/state':'/api/control'),method==='snapshot'?{}:{method:'POST',headers:{'Content-Type':'application/json','X-Deckforge-Token':token},body:JSON.stringify(payload)});
 const result=await response.json();if(!response.ok)throw Error('Host command failed: '+JSON.stringify(result));return result;
}};
await until(async()=>{const s=await b.request('snapshot');if(s.simulate!==true)throw Error('USB simulation required');return s.plugins.some(p=>p.id==='com.elgato.obsstudio'&&p.connected)&&s.logs.some(l=>l.includes('Connected with OBS Studio.'))},'OBS plugin connection');
const socket=new WebSocket('ws://127.0.0.1:'+process.argv[3],['streamdeck-obs']);
await new Promise((resolve,reject)=>{socket.onopen=resolve;socket.onerror=()=>reject(Error('Private OBS observer failed'))});
let sequence=0,transitionEnds=0;const pending=new Map();
socket.onmessage=event=>{const data=JSON.parse(event.data);if(data.method==='obs.frontend.event.transition.stopped')transitionEnds++;const entry=pending.get(data.id);if(!entry)return;pending.delete(data.id);clearTimeout(entry.timer);data.error?entry.reject(Error(JSON.stringify(data.error))):entry.resolve(data.result)};
const rpc=(method,params)=>new Promise((resolve,reject)=>{const id='fixture-'+(++sequence),timer=setTimeout(()=>{pending.delete(id);reject(Error('Observer timeout '+method))},3000);pending.set(id,{resolve,reject,timer});socket.send(JSON.stringify({jsonrpc:'2.0',id,method,params}))});
const cmd=p=>b.request('command',p),snap=()=>b.request('snapshot');
const slot=(s,controller,index)=>s.slots.find(a=>a.controller===controller&&a.index===index);
const key=async index=>{await cmd({command:'input',event:'keyDown',index});await cmd({command:'input',event:'keyUp',index})};
const audio=()=>rpc('obs.source.state',{source:'Fixture audio'});
const items=await rpc('obs.scene.items',{scene:'Deckforge A'}),item=items.find(i=>i.name==='Fixture color');
if(!item)throw Error('Native fixture source missing');
const ref=['Deckforge A',item.name,item.id],visible=()=>rpc('obs.scene.item.visible',{item:ref});
const initialAudio=(await audio()).audio,initialVisible=await visible();
const fs=require('node:fs'),outputs=()=>fs.readdirSync(process.argv[4]).filter(name=>name.endsWith('.mkv'));
let recordingFiles=[],replayFiles=[],screenshotFiles=[],chapterFiles=[];
const active=()=>rpc('obs.frontend.recording.active'),replaying=()=>rpc('obs.frontend.replaybuffer.active');
const filter=()=>rpc('obs.source.state',{source:['Fixture audio','Fixture gain']});
const initialFilter=(await filter()).enabled;
const streaming=()=>rpc('obs.frontend.streaming.active'),studio=()=>rpc('obs.frontend.studiomode.active');
const initialStudio=await studio(),initialTransition=await rpc('obs.frontend.transition'),initialProgram=await rpc('obs.frontend.scene',{program:true});
if(await streaming()||initialStudio)throw Error('Private fixture must start with streaming and studio mode disabled');
if(await active()||await replaying())throw Error('Private OBS must start with no output active');
try {
 await until(async()=>slot(await snap(),'Keypad',0)?.title.replace(/\s+/g,' ')===item.name&&slot(await snap(),'Keypad',0)?.state===(initialVisible?0:1),'visibility feedback ready');
 await key(0);await until(async()=>await visible()!==initialVisible,'key changes OBS source visibility');
 await until(async()=>slot(await snap(),'Keypad',0).state===(initialVisible?1:0),'visibility key feedback');
 await key(0);await until(async()=>await visible()===initialVisible,'visibility restored');
 await until(async()=>slot(await snap(),'Keypad',1)?.title.replace(/\s+/g,' ')==='Fixture audio'&&slot(await snap(),'Keypad',1)?.state===(initialAudio.muted?1:0),'mute key feedback ready');
 await key(1);await until(async()=>(await audio()).audio.muted!==initialAudio.muted,'key changes OBS mute');
 await until(async()=>slot(await snap(),'Keypad',1).state===(initialAudio.muted?0:1),'mute key feedback');
 await key(1);await until(async()=>(await audio()).audio.muted===initialAudio.muted,'key restores mute');
 await rpc('obs.source.state',{source:'Fixture audio',volume:.25,muted:false});
 await until(async()=>slot(await snap(),'Encoder',0)?.feedback?.title.replace(/\s+/g,' ')==='Fixture audio','dial feedback ready');
 const before=(await audio()).audio.volume,feedbackBefore=slot(await snap(),'Encoder',0).feedback.value;
 await cmd({command:'input',event:'dialRotate',index:0,ticks:2});
 await until(async()=>(await audio()).audio.volume>before,'dial increases real OBS volume');
 await until(async()=>slot(await snap(),'Encoder',0).feedback.value!==feedbackBefore,'dial feedback changes');
 await cmd({command:'input',event:'dialRotate',index:0,ticks:-2});
 await until(async()=>Math.abs((await audio()).audio.volume-before)<.002,'dial reverses volume');
 await cmd({command:'input',event:'dialDown',index:0});await cmd({command:'input',event:'dialUp',index:0});
 await until(async()=>(await audio()).audio.muted===true,'dial press mutes');
 await until(async()=>slot(await snap(),'Encoder',0).feedback.icon.endsWith('/off.svg'),'dial mute feedback');
 await rpc('obs.source.state',{source:'Fixture audio',muted:false});
 await until(async()=>slot(await snap(),'Encoder',0).feedback.icon.endsWith('/on.svg'),'external mute change updates dial');
 await until(async()=>(await audio()).media.status==='playing'&&slot(await snap(),'Keypad',4).state===0,'media ready');
 await key(4);await until(async()=>(await audio()).media.status==='paused','media key pauses playback');
 await until(async()=>slot(await snap(),'Keypad',4).state===1,'media paused feedback');
 await key(4);await until(async()=>(await audio()).media.status==='playing','media key resumes playback');
 await until(async()=>slot(await snap(),'Keypad',4).state===0,'media playing feedback');
 await until(async()=>slot(await snap(),'Keypad',5).state===(initialFilter?0:1),'filter ready');
 await key(5);await until(async()=>(await filter()).enabled!==initialFilter,'filter key disables filter');
 await until(async()=>slot(await snap(),'Keypad',5).state===(initialFilter?1:0),'filter feedback');
 await key(5);await until(async()=>(await filter()).enabled===initialFilter,'filter restored');
 await until(async()=>slot(await snap(),'Keypad',2).state===1,'record key ready');
 await key(2);await until(active,'record key starts output');
 await until(async()=>slot(await snap(),'Keypad',2).state===0,'recording feedback');
 await pause(500);await key(3);await until(()=>rpc('obs.frontend.recording.paused'),'pause recording');
 await until(async()=>slot(await snap(),'Keypad',3).state===0,'paused feedback');
 await pause(150);await key(3);await until(async()=>!await rpc('obs.frontend.recording.paused'),'resume recording');
 await until(async()=>slot(await snap(),'Keypad',3).state===1,'resumed feedback');
 await pause(800);await key(2);await until(async()=>!await active(),'stop recording');
 await until(async()=>slot(await snap(),'Keypad',2).state===1,'record stopped feedback');
 await until(()=>outputs().length>0,'recording file created');recordingFiles=outputs();
 if(!await rpc('obs.frontend.replaybuffer.enabled'))throw Error('Private replay buffer is not configured');
 await until(async()=>slot(await snap(),'Keypad',6).state===1,'replay key ready');
 await key(6);await until(replaying,'start replay buffer');
 await until(async()=>slot(await snap(),'Keypad',6).state===0&&slot(await snap(),'Keypad',7).state===0,'replay feedback');
 await pause(2500);await key(7);await until(()=>outputs().some(name=>!recordingFiles.includes(name)),'save replay file');
 replayFiles=outputs().filter(name=>!recordingFiles.includes(name));
 await key(6);await until(async()=>!await replaying(),'stop replay buffer');
 await until(async()=>slot(await snap(),'Keypad',6).state===1,'replay stopped feedback');
 await cmd({command:'import_profile',path:process.argv[5]});
 await until(async()=>slot(await snap(),'Keypad',0)?.uuid==='com.elgato.obsstudio.stream'&&slot(await snap(),'Keypad',0).state===1,'second configured profile ready');
 await key(0);await until(streaming,'stream starts to private receiver');
 await until(async()=>slot(await snap(),'Keypad',0).state===0,'streaming key feedback');
 await pause(2000);await key(0);await until(async()=>!await streaming(),'stream stops');
 await until(async()=>slot(await snap(),'Keypad',0).state===1,'stream stopped feedback');
 await key(1);await until(studio,'studio mode enabled');
 await until(async()=>slot(await snap(),'Keypad',1).state===0,'studio feedback');
 await key(2);await until(async()=>(await rpc('obs.frontend.transition')).transition==='Cut','transition selection');
 await until(async()=>slot(await snap(),'Keypad',2).state===0,'transition selection feedback');
 await key(3);await until(async()=>await rpc('obs.frontend.scene',{program:false})==='Deckforge B','preview scene selection');
 if(await rpc('obs.frontend.scene',{program:true})!==initialProgram)throw Error('Preview selection changed program');
 await until(async()=>slot(await snap(),'Keypad',3).state===0,'preview scene feedback');
 const transitioned=transitionEnds;await key(4);await until(async()=>transitionEnds>transitioned&&await rpc('obs.frontend.scene',{program:true})==='Deckforge B','studio transition to program');
 await until(async()=>slot(await snap(),'Keypad',5).state===1,'program scene feedback settled');
 const programTransition=transitionEnds;await key(5);await until(async()=>transitionEnds>programTransition&&await rpc('obs.frontend.scene',{program:true})==='Deckforge A','program scene selection');
 await key(1);await until(async()=>!await studio(),'studio mode disabled');
 await until(async()=>slot(await snap(),'Keypad',1).state===1,'studio disabled feedback');
 const frameBefore=(await rpc('obs.frontend.stats')).framesTotal;await until(async()=>(await rpc('obs.frontend.stats')).framesTotal>=frameBefore+2,'program frames rendered after studio exit');
 if(await rpc('obs.frontend.scene',{program:true})!=='Deckforge A')throw Error('Studio exit changed the restored program');
 const beforeShots=fs.readdirSync(process.argv[4]).filter(name=>name.endsWith('.png'));
 await key(6);await until(()=>fs.readdirSync(process.argv[4]).some(name=>name.endsWith('.png')&&!beforeShots.includes(name)),'program screenshot saved');
 screenshotFiles=fs.readdirSync(process.argv[4]).filter(name=>name.endsWith('.png')&&!beforeShots.includes(name));
 const beforeLong=outputs();
 await until(async()=>slot(await snap(),'Keypad',7).state===1,'guarded record key ready');
 await key(7);await pause(3100);if(await active()||outputs().length!==beforeLong.length)throw Error('Short press activated guarded recording');
 await cmd({command:'input',event:'keyDown',index:7});await pause(3100);await until(active,'long press starts recording');await cmd({command:'input',event:'keyUp',index:7});
 await until(async()=>slot(await snap(),'Keypad',7).state===0,'long press recording feedback');
 await cmd({command:'input',event:'keyDown',index:7});await pause(3100);await until(async()=>!await active(),'long press stops recording');await cmd({command:'input',event:'keyUp',index:7});
 await until(async()=>slot(await snap(),'Keypad',7).state===1,'long press stopped feedback');
 await until(()=>outputs().some(name=>!beforeLong.includes(name)),'guarded recording file created');recordingFiles.push(...outputs().filter(name=>!beforeLong.includes(name)));
 await cmd({command:'import_profile',path:process.argv[6]});
 await until(async()=>slot(await snap(),'Keypad',0)?.uuid==='com.elgato.obsstudio.profile','chapter configured profile ready');
 await key(0);await until(async()=>await rpc('obs.frontend.profile')==='Chapters','OBS recording profile switch');
 await until(async()=>slot(await snap(),'Keypad',0).state===0,'profile selected feedback');
 await key(4);await until(async()=>await rpc('obs.frontend.scenecollection')==='Alternate','scene collection switch');
 await until(async()=>slot(await snap(),'Keypad',4).state===0,'collection selected feedback');
 await key(5);await until(async()=>await rpc('obs.frontend.scenecollection')==='Untitled','scene collection restored');
 await until(async()=>slot(await snap(),'Keypad',5).state===0,'collection restored feedback');
 await key(2);await until(active,'chapter recording starts');
 await until(async()=>slot(await snap(),'Keypad',3).state===0,'chapter key enabled during recording');
 await pause(600);await key(3);await pause(600);await key(3);await pause(600);
 await key(2);await until(async()=>!await active(),'chapter recording stops');
 await until(async()=>slot(await snap(),'Keypad',3).state===1,'chapter key disabled after recording');
 chapterFiles=fs.readdirSync(process.argv[4]).filter(name=>name.endsWith('.mp4'));
 if(chapterFiles.length!==1)throw Error('Expected one private Hybrid MP4 output');
 await key(1);await until(async()=>await rpc('obs.frontend.profile')==='Test','OBS profile restored');
 await until(async()=>slot(await snap(),'Keypad',1).state===0,'restored profile feedback');
 await cmd({command:'import_profile',path:process.argv[7]});
 await until(async()=>slot(await snap(),'Keypad',0)?.settings?.action==='play_stop','media variants configured');
 await until(async()=>(await audio()).media.status==='playing'&&/^\d+:\d{2}$/.test(slot(await snap(),'Keypad',0)?.title??''),'count-up media title');
 await until(async()=>/^-\d+:\d{2}$/.test(slot(await snap(),'Keypad',1)?.title??''),'countdown media title');
 const initialTitle=slot(await snap(),'Keypad',0).title;
 await until(async()=>slot(await snap(),'Keypad',0).title!==initialTitle,'count-up advances');
 await key(0);await until(async()=>(await audio()).media.status==='stopped','play-stop stops media');
 await key(0);await until(async()=>(await audio()).media.status==='playing','play-stop restarts stopped media');
 await until(async()=>(await audio()).media.time[0]>1500,'media progressed before restart');
 await key(1);await until(async()=>(await audio()).media.time[0]<800,'play-restart resets position');
 await key(2);await until(async()=>(await audio()).media.status==='stopped','stop-only action stops');
 await key(2);await pause(250);if((await audio()).media.status!=='stopped')throw Error('Stop-only toggled playback');
 await key(1);await until(async()=>(await audio()).media.status==='playing','play-restart starts stopped media');
 const multiFinished=async()=>until(async()=>(await snap()).multi_runs.length===0,'Multi Action completed');
 await key(3);await until(async()=>(await audio()).media.status==='paused','Multi Action explicit pause');await multiFinished();
 await key(3);await multiFinished();await pause(250);if((await audio()).media.status!=='paused')throw Error('Repeated Multi Action pause toggled playback');
 await key(4);await until(async()=>(await audio()).media.status==='playing','Multi Action explicit play');await multiFinished();
 await key(4);await multiFinished();await pause(250);if((await audio()).media.status!=='playing')throw Error('Repeated Multi Action play toggled playback');
 await key(5);await until(async()=>(await audio()).media.status==='stopped','Multi Action explicit stop');await multiFinished();
 await key(6);await until(async()=>(await audio()).media.status==='playing','Multi Action explicit restart');await multiFinished();
 await until(async()=>(await audio()).media.time[0]>1500,'media progressed before Multi Action restart');
 await key(6);await until(async()=>(await audio()).media.time[0]<800,'Multi Action restart resets position');await multiFinished();
 if(process.argv[8]){
  await until(async()=>slot(await snap(),'Keypad',7)?.uuid==='com.elgato.obsstudio.virtualcam'&&slot(await snap(),'Keypad',7).state===1,'virtual camera action ready');
  if(await rpc('obs.frontend.virtualcam.active'))throw Error('Private OBS already has a virtual camera output');
  await key(7);await until(()=>rpc('obs.frontend.virtualcam.active'),'virtual camera starts');
  await until(async()=>slot(await snap(),'Keypad',7).state===0,'virtual camera active feedback');await pause(300);
  await require('node:util').promisify(require('node:child_process').execFile)('ffmpeg',['-nostdin','-hide_banner','-loglevel','error','-f','v4l2','-i',process.argv[8],'-frames:v','1','-y',process.argv[4]+'/virtual-camera.png'],{timeout:10000});
  await key(7);await until(async()=>!await rpc('obs.frontend.virtualcam.active'),'virtual camera stops');
  await until(async()=>slot(await snap(),'Keypad',7).state===1,'virtual camera stopped feedback');
 }
 const errors=(await snap()).logs.filter(l=>l.includes('SDK command rejected')||l.includes('caused exception'));if(errors.length)throw Error(errors.join('\n'));
} catch(error) {
 console.error('Action check failed:',error);const state=await snap();console.error(JSON.stringify({slots:state.slots.map(s=>({uuid:s.uuid,controller:s.controller,index:s.index,title:s.title,state:s.state,settings:s.settings,feedback:s.feedback})),logs:state.logs}));throw error;
} finally {
 if(process.argv[8]&&await rpc('obs.frontend.virtualcam.active'))await rpc('obs.frontend.virtualcam.stop');
 if(await streaming())await rpc('obs.frontend.streaming.stop');
 if(await studio()!==initialStudio)await rpc('obs.frontend.studiomode',{enabled:initialStudio});
 await rpc('obs.frontend.transition',initialTransition);
 await rpc('obs.frontend.scene',{program:true,scene:initialProgram});
 if(await active())await rpc('obs.frontend.recording.stop');
 if(await replaying())await rpc('obs.frontend.replaybuffer.stop');
 await rpc('obs.source.media',{source:'Fixture audio',action:'play'});
 await rpc('obs.source.state',{source:['Fixture audio','Fixture gain'],enabled:initialFilter});
 await rpc('obs.source.state',{source:'Fixture audio',volume:initialAudio.volume,muted:initialAudio.muted});
 await rpc('obs.scene.item.visible',{item:ref,visible:initialVisible});socket.close();
}

console.log('DECKFORGE_OBS_ACTION_PROOF '+JSON.stringify({key_visibility:true,key_mute:true,dial_volume:true,dial_mute:true,live_feedback:true,external_change_feedback:true,source_state_restored:true,configured_profile_import:true,media_pause_resume:true,filter_toggle:true,recording_pause_resume_stop:true,replay_start_save_stop:true,recording_files:recordingFiles,replay_files:replayFiles,local_stream_start_stop:true,studio_toggle:true,preview_program_selection:true,studio_transition:true,transition_selection:true,screenshot_files:screenshotFiles,guarded_record_short_cancel:true,guarded_record_long_start_stop:true,no_callback_exceptions:true,obs_profile_switch:true,obs_collection_switch:true,media_stop_restart_modes:true,media_timer_titles:true,media_multi_desired_states:true,chapter_files:chapterFiles,virtual_camera_start_stop:!!process.argv[8]}));
process.exit(0);
})().catch(error=>{console.error(error);process.exit(1)});
'''

def obs_window_visible(display):
    # Startup complete precedes ingest-service initialization and mapping the main
    # Qt window. Check only this fixture's private X server; no desktop input.
    import ctypes as c
    class Attributes(c.Structure):
        _fields_=[(n,c.c_int) for n in ('x','y','width','height','border_width','depth')]+[
            ('visual',c.c_void_p),('root',c.c_ulong),('class_',c.c_int),('bit_gravity',c.c_int),('win_gravity',c.c_int),('backing_store',c.c_int),
            ('backing_planes',c.c_ulong),('backing_pixel',c.c_ulong),('save_under',c.c_int),('colormap',c.c_ulong),('map_installed',c.c_int),('map_state',c.c_int),
            ('all_event_masks',c.c_long),('your_event_mask',c.c_long),('do_not_propagate_mask',c.c_long),('override_redirect',c.c_int),('screen',c.c_void_p)]
    x=c.CDLL('libX11.so.6');P=c.c_void_p;U=c.c_ulong
    for name,args,result in [('XOpenDisplay',[c.c_char_p],P),('XDefaultRootWindow',[P],U),('XQueryTree',[P,U,c.POINTER(U),c.POINTER(U),c.POINTER(c.POINTER(U)),c.POINTER(c.c_uint)],c.c_int),('XGetWindowAttributes',[P,U,c.POINTER(Attributes)],c.c_int),('XFetchName',[P,U,c.POINTER(c.c_char_p)],c.c_int),('XFree',[P],c.c_int),('XCloseDisplay',[P],c.c_int)]:
        f=getattr(x,name);f.argtypes=args;f.restype=result
    d=x.XOpenDisplay(display.encode())
    if not d:return False
    try:
        root=U();parent=U();children=c.POINTER(U)();count=c.c_uint()
        if not x.XQueryTree(d,x.XDefaultRootWindow(d),c.byref(root),c.byref(parent),c.byref(children),c.byref(count)):return False
        try:
            for i in range(count.value):
                attr=Attributes();title=c.c_char_p()
                if x.XGetWindowAttributes(d,children[i],c.byref(attr)) and attr.map_state==2 and x.XFetchName(d,children[i],c.byref(title)):
                    name=title.value or b'';x.XFree(title)
                    if name.startswith(b'OBS '):return True
        finally:
            if children:x.XFree(children)
        return False
    finally:x.XCloseDisplay(d)

def validate_virtual_camera(device):
    assert re.fullmatch(r'/dev/video[0-9]+',str(device)), 'Use an explicit /dev/videoN test device'
    assert Path('/sys/module/v4l2loopback').exists(), 'v4l2loopback is not loaded; local administrator setup is required'
    info=Path('/sys/class/video4linux')/device.name
    assert '/virtual/' in str(info.resolve()) and (info/'name').read_text().strip()=='Deckforge test camera', 'Refusing a camera not explicitly labelled Deckforge test camera'
    assert stat.S_ISCHR(device.stat().st_mode) and os.access(device,os.R_OK|os.W_OK), 'Test camera must be readable/writable by this user'
    consumers=subprocess.run(['fuser',str(device)],capture_output=True,text=True)
    assert consumers.returncode==1, 'Test camera is already open or its consumers cannot be checked'


def isolate_video_device(root, device, cleanup, name=None):
    # Root in a private user AND mount namespace; never mask the host /dev.
    assert all(os.environ.get('DECKFORGE_OBS_PARENT_'+kind.upper()) and os.readlink('/proc/self/ns/'+kind)!=os.environ['DECKFORGE_OBS_PARENT_'+kind.upper()] for kind in ['user','mnt']), 'Private user/mount namespaces required'
    subprocess.run(['mount','--make-rprivate','/'],check=True)
    private=root/'private-dev';private.mkdir()
    name=name or device.name;assert re.fullmatch(r'video[0-9]+',name)
    for source,target_name in [(Path('/dev')/n,n) for n in ['null','zero','random','urandom']]+[(device,name)]:
        target=private/target_name;target.touch()
        subprocess.run(['mount','--bind',str(source),str(target)],check=True)
        cleanup.callback(subprocess.run,['umount',str(target)],check=True)
    shm=private/'shm';shm.mkdir()
    subprocess.run(['mount','-t','tmpfs','-o','mode=1777,size=256m','tmpfs',str(shm)],check=True)
    cleanup.callback(subprocess.run,['umount',str(shm)],check=True)
    (private/'fd').symlink_to('/proc/self/fd')
    for number,label in enumerate(['stdin','stdout','stderr']):(private/label).symlink_to('/proc/self/fd/'+str(number))
    subprocess.run(['mount','--rbind',str(private),'/dev'],check=True)
    cleanup.callback(subprocess.run,['umount','/dev'],check=True)
    for alias in ['null','zero','random','urandom',name,'shm']:
        cleanup.callback(subprocess.run,['umount','/dev/'+alias],check=True)
    assert [p.name for p in Path('/dev').glob('video*')]==[name]


def inside(project, bundle, vendor, output, reference=None, virtualcam=None):
    subprocess.run(['ip','link','set','lo','up'],check=True)
    processes=[]
    with tempfile.TemporaryDirectory(prefix='deckforge-obs-test-') as d, ExitStack() as mounts:
        root=Path(d)
        if virtualcam:isolate_video_device(root,virtualcam,mounts)
        config=root/'config'; plugin=config/'obs-studio/plugins/StreamDeckPlugin'
        (plugin/'bin/64bit').mkdir(parents=True)
        shutil.copy2(bundle/'StreamDeckPlugin.so',plugin/'bin/64bit/StreamDeckPlugin.so')
        shutil.copytree(bundle/'data',plugin/'data')
        (config/'obs-studio/basic/profiles/Test').mkdir(parents=True)
        (config/'obs-studio/global.ini').write_text('[General]\nFirstRun=true\n[Basic]\nProfile=Test\nProfileDir=Test\nSceneCollection=Test\nSceneCollectionFile=Test\n[BasicWindow]\nShowWhatsNew=false\n')
        (config/'obs-studio/basic/profiles/Test/basic.ini').write_text('[General]\nName=Test\n[Audio]\nDesktopDevice1=disabled\nDesktopDevice2=disabled\nAuxDevice1=disabled\nAuxDevice2=disabled\nAuxDevice3=disabled\n[Video]\nBaseCX=640\nBaseCY=360\nOutputCX=640\nOutputCY=360\nFPSType=0\nFPSCommon=10\n')
        recordings=root/'recordings';recordings.mkdir()
        profile_config=config/'obs-studio/basic/profiles/Test/basic.ini'
        profile_config.write_text(profile_config.read_text()+f'\n[Output]\nMode=Advanced\nFilenameFormatting=Fixture-%CCYY-%MM-%DD-%hh-%mm-%ss\n[AdvOut]\nRecType=Standard\nRecFilePath={recordings}\nRecFormat2=mkv\nRecEncoder=obs_x264\nRecAudioEncoder=ffmpeg_aac\nRecTracks=1\nRecRB=true\nRecRBTime=2\nRecRBSize=16\nEncoder=obs_x264\n')
        (profile_config.parent/'recordEncoder.json').write_text(json.dumps({'rate_control':'CRF','crf':30,'preset':'ultrafast','keyint_sec':1}))
        (profile_config.parent/'streamEncoder.json').write_text(json.dumps({'rate_control':'CBR','bitrate':500,'preset':'ultrafast','keyint_sec':1}))
        with socket.socket() as reserve:reserve.bind(('127.0.0.1',0));rtmp_port=reserve.getsockname()[1]
        (profile_config.parent/'service.json').write_text(json.dumps({'type':'rtmp_custom','settings':{'server':f'rtmp://127.0.0.1:{rtmp_port}/live','key':'fixture','use_auth':False}}))

        chapter_config=profile_config.parent.parent/'Chapters';shutil.copytree(profile_config.parent,chapter_config)
        (chapter_config/'basic.ini').write_text(profile_config.read_text().replace('Name=Test','Name=Chapters').replace('RecFormat2=mkv','RecFormat2=hybrid_mp4').replace('RecRB=true','RecRB=false'))
        scenes=config/'obs-studio/basic/scenes';scenes.mkdir(parents=True)
        import wave
        audio=root/'silence.wav'
        with wave.open(str(audio),'wb') as wav:
            wav.setnchannels(2);wav.setsampwidth(2);wav.setframerate(48000);wav.writeframes(bytes(48000*4*60))
        sources=[
            {'name':'Fixture color','id':'color_source','versioned_id':'color_source_v3','settings':{'color':4286611711,'width':320,'height':180}},
            {'name':'Fixture audio','id':'ffmpeg_source','versioned_id':'ffmpeg_source','settings':{'is_local_file':True,'local_file':str(audio),'looping':True},'volume':1.0,'muted':False,'mixers':0,'filters':[{'name':'Fixture gain','id':'gain_filter','versioned_id':'gain_filter','enabled':True,'settings':{'db':-3.0}}]},
            {'name':'Deckforge A','id':'scene','versioned_id':'scene','settings':{'items':[{'name':'Fixture color','id':1,'visible':True},{'name':'Fixture audio','id':2,'visible':True}]}},
            {'name':'Deckforge B','id':'scene','versioned_id':'scene','settings':{'items':[]}},
        ]
        (scenes/'Untitled.json').write_text(json.dumps({'name':'Untitled','current_scene':'Deckforge A','current_program_scene':'Deckforge A','scene_order':[{'name':n} for n in ['Deckforge A','Deckforge B']],'sources':sources}))
        alternate=json.loads((scenes/'Untitled.json').read_text());alternate['name']='Alternate'
        (scenes/'Alternate.json').write_text(json.dumps(alternate))
        # OBS 32.2.1 uses FirstRun=true to mean its initial wizard has already run.
        (config/'obs-studio/user.ini').write_text('[General]\nFirstRun=true\n[Basic]\nProfile=Test\nProfileDir=Test\nSceneCollection=Untitled\nSceneCollectionFile=Untitled\n')
        runtime=root/'run';runtime.mkdir(mode=0o700)
        env={**os.environ,'HOME':str(root),'XDG_CONFIG_HOME':str(config),'XDG_DATA_HOME':str(root/'data'),'XDG_CACHE_HOME':str(root/'cache'),'XDG_RUNTIME_DIR':str(runtime),'QT_QPA_PLATFORM':'xcb','LIBGL_ALWAYS_SOFTWARE':'1','PULSE_SERVER':'unix:'+str(root/'no-pulse'),'PIPEWIRE_REMOTE':'no-pipewire'}
        env.pop('WAYLAND_DISPLAY',None);env.pop('DBUS_SESSION_BUS_ADDRESS',None)
        if virtualcam:
            guards=root/'no-privilege';guards.mkdir();block=guards/'pkexec';block.write_text('#!/bin/sh\nexit 1\n');block.chmod(0o755)
            env['PATH']=str(guards)+':'+env['PATH']
        with (output/'obs.log').open('w') as log,(output/'rtmp-receiver.log').open('w') as receiver_log:
            try:
                receiver=subprocess.Popen(['ffmpeg','-nostdin','-hide_banner','-loglevel','warning','-listen','1','-timeout','180','-i',f'rtmp://127.0.0.1:{rtmp_port}/live/fixture','-map','0','-c','copy','-f','flv','-y',str(recordings/'received.flv')],env=env,stdout=receiver_log,stderr=receiver_log,start_new_session=True);processes.append(receiver)
                for _ in range(100):
                    assert receiver.poll() is None,'Private RTMP receiver exited'
                    if any(line.split()[1]==f'0100007F:{rtmp_port:04X}' and line.split()[3]=='0A' for line in Path('/proc/net/tcp').read_text().splitlines()[1:]):break
                    time.sleep(.02)
                else:raise RuntimeError('Private RTMP receiver did not listen')
                read,write=os.pipe()
                xvfb=subprocess.Popen([str(project/'target/x11-layouts/tools/usr/bin/Xvfb'),'-displayfd',str(write),'-screen','0','1280x900x24','-nolisten','tcp','-noreset'],pass_fds=(write,),stdout=log,stderr=log);processes.append(xvfb);os.close(write)
                number=b'';display_deadline=time.monotonic()+5
                while not number.endswith(b'\n'):
                    assert select.select([read],[],[],max(0,display_deadline-time.monotonic()))[0],'Xvfb display announcement timed out'
                    chunk=os.read(read,100);assert chunk,'Xvfb closed its display announcement pipe';number+=chunk
                    assert len(number)<100,'Invalid Xvfb display announcement'
                os.close(read);assert number.strip().isdigit();env['DISPLAY']=':'+number.decode().strip()
                obs=subprocess.Popen(['obs','--multi','--disable-updater','--disable-shutdown-check','--disable-missing-files-check'],env=env,stdout=log,stderr=log,start_new_session=True);processes.append(obs)
                for _ in range(300):
                    text=(output/'obs.log').read_text()
                    if '==== Startup complete' in text:
                        if obs_window_visible(env['DISPLAY']):break
                    if obs.poll() is not None:raise RuntimeError('Private OBS exited; inspect obs.log')
                    time.sleep(.1)
                else:raise RuntimeError('Private OBS startup timeout; inspect obs.log')
                probe=root/'probe.cjs';probe.write_text(PROBE)
                result=subprocess.run(['node','--experimental-websocket',str(probe),str(project/'frontend/node_modules/ws'),str(vendor/'source')],capture_output=True,text=True,timeout=25,env=env)
                (output/'client.log').write_text(result.stdout+result.stderr)
                if result.returncode:
                    subprocess.run(['import','-window','root',str(output/'failure.png')],env=env,timeout=5,check=False)
                result.check_returncode()
                line=next(l for l in result.stdout.splitlines() if l.startswith('DECKFORGE_OBS_PROOF '))
                status=json.loads(subprocess.check_output([str(project/'target/release/deckforge'),'obs-bridge'],env=env,text=True))
                assert status['connection']['obs_version'] and status['installed'],status
                proof=json.loads(line.split(' ',1)[1]);proof['deckforge_status']=status['connection'];proof.update(network_namespace=True,user_obs_touched=False,bridge_sha256=hashlib.sha256((bundle/'StreamDeckPlugin.so').read_bytes()).hexdigest())
                marker=vendor/'.deckforge-obs-linux.json'
                proof['plugin_identity']={'path':str(vendor),'recording_source_sha256':hashlib.sha256((vendor/'source/obs_frontend_recording.js').read_bytes()).hexdigest(),'local_adaptation':json.loads(marker.read_text()) if marker.exists() else None}
                if reference:
                    state=root/'deckforge-state';state.mkdir()
                    (state/'session.json').write_text(json.dumps({'slots':[], 'reference_app':str(reference), 'plugins':[str(vendor)]}))
                    script=root/'editor.js';script.write_text(EDITOR)
                    editor_proof=root/'editor-proof.json'
                    editor_env={**env,'GDK_BACKEND':'x11','WEBKIT_DISABLE_COMPOSITING_MODE':'1','DECKFORGE_WEBVIEW_TEST_SCRIPT':str(script),'DECKFORGE_WEBVIEW_TEST_RESULT':str(editor_proof)}
                    with (output/'editor.log').open('w') as editor_log:
                        editor=subprocess.Popen([str(project/'target/release/deckforge'),'desktop','--simulate','--state',str(state)],env=editor_env,stdout=editor_log,stderr=editor_log,start_new_session=True)
                        processes.append(editor); captured=set()
                        deadline=time.monotonic()+65
                        while time.monotonic()<deadline:
                            lines=(output/'editor.log').read_text()
                            for stage in ['menu','inspector']:
                                if stage not in captured and '"stage":"'+stage+'"' in lines:
                                    subprocess.run(['import','-window','root',str(output/(stage+'.png'))],env=env,check=True,timeout=5);captured.add(stage)
                            if editor_proof.exists(): break
                            if editor.poll() is not None: raise RuntimeError('Editor exited during OBS setup')
                            time.sleep(.1)
                        assert editor_proof.exists(), 'OBS editor timeout'
                        editor_result=json.loads(editor_proof.read_text());assert editor_result['ok'],editor_result
                        proof['native_plugin_setup']=editor_result['result']
                    editor.terminate();editor.wait(timeout=5)

                    # The editor deliberately forbids arbitrary WebSockets. Keep that
                    # policy intact: drive the same controller via its explicit test
                    # diagnostics server and observe OBS from a separate Node process.
                    actions_state=root/'action-state';actions_state.mkdir()
                    (actions_state/'session.json').write_text(json.dumps({'slots':[],'reference_app':str(reference),'plugins':[str(vendor)]}))
                    import zipfile
                    configured=root/'obs-actions.streamDeckProfile'
                    def action(uuid,settings):return {'UUID':uuid,'Settings':settings,'States':[{},{}]}
                    profile={'Name':'Private OBS compatibility','Controllers':[
                        {'Type':'Keypad','Actions':{'0,0':action('com.elgato.obsstudio.source',{'collection':'Untitled','scene':'Deckforge A','sceneitemscene':'Deckforge A','sceneitemid':1,'sceneitemname':'Fixture color'}),'1,0':action('com.elgato.obsstudio.mixeraudio',{'source':'Fixture audio','type':'mute','mode':'toggle','style':'static'})}},
                        {'Type':'Encoder','Actions':{'0,0':action('com.elgato.obsstudio.mixeraudio.volume',{'source':'Fixture audio','step':1})}},
                    ]}
                    profile['Controllers'][0]['Actions'].update({
                        '2,0':action('com.elgato.obsstudio.record',{'longpress':False}),
                        '3,0':action('com.elgato.obsstudio.record.pause',{}),
                        '0,1':{'UUID':'com.elgato.obsstudio.source.media','Settings':{'source':'Fixture audio','action':'play_pause','countdown':'none'},'States':[{}, {}, {}, {}]},
                        '1,1':action('com.elgato.obsstudio.filter.state',{'source':'Fixture audio','filter':'Fixture gain'}),
                        '2,1':action('com.elgato.obsstudio.replaybuffer',{}),
                        '3,1':action('com.elgato.obsstudio.replaybuffer.save',{}),
                    })
                    with zipfile.ZipFile(configured,'w') as archive:archive.writestr('manifest.json',json.dumps(profile))
                    second=root/'obs-studio-stream.streamDeckProfile'
                    profile2={'Name':'Private OBS studio and stream','Controllers':[{'Type':'Keypad','Actions':{
                        '0,0':action('com.elgato.obsstudio.stream',{'longpress':False}),
                        '1,0':action('com.elgato.obsstudio.studiomode',{}),
                        '2,0':action('com.elgato.obsstudio.transition',{'transition':'Cut','duration':0}),
                        '3,0':action('com.elgato.obsstudio.scene',{'scene':'Deckforge B','target':'preview'}),
                        '0,1':action('com.elgato.obsstudio.transitionstudio',{}),
                        '1,1':action('com.elgato.obsstudio.scene',{'scene':'Deckforge A','target':'program'}),
                        '2,1':action('com.elgato.obsstudio.screenshot',{}),
                        '3,1':action('com.elgato.obsstudio.record',{'longpress':True}),
                    }},profile['Controllers'][1]]}
                    with zipfile.ZipFile(second,'w') as archive:archive.writestr('manifest.json',json.dumps(profile2))
                    third=root/'obs-chapters.streamDeckProfile'
                    profile3={'Name':'Private OBS chapters and profiles','Controllers':[{'Type':'Keypad','Actions':{
                        '0,0':action('com.elgato.obsstudio.profile',{'profile':'Chapters'}),
                        '1,0':action('com.elgato.obsstudio.profile',{'profile':'Test'}),
                        '2,0':action('com.elgato.obsstudio.record',{'longpress':False}),
                        '3,0':action('com.elgato.obsstudio.record.addchapter',{'name':'Fixture chapter','autonumber':True}),
                        '0,1':action('com.elgato.obsstudio.scenecollection',{'collection':'Alternate'}),
                        '1,1':action('com.elgato.obsstudio.scenecollection',{'collection':'Untitled'}),
                    }}]}
                    with zipfile.ZipFile(third,'w') as archive:archive.writestr('manifest.json',json.dumps(profile3))
                    fourth=root/'obs-media-variants.streamDeckProfile'
                    def media_action(mode,countdown='none',**extra):
                        return {'UUID':'com.elgato.obsstudio.source.media','Settings':{'source':'Fixture audio','action':mode,'countdown':countdown},'States':[{}, {}, {}, {}],**extra}
                    media_keys={'0,0':media_action('play_stop','up'),'1,0':media_action('play_restart','down'),'2,0':media_action('stop')}
                    for key,desired in [('3,0',1),('0,1',0),('1,1',2),('2,1',3)]:
                        media_keys[key]={'UUID':'com.elgato.streamdeck.multiactions.routine','States':[{}],'Actions':[{'Actions':[media_action('play_pause',OverrideState=desired)]}]}
                    if virtualcam:media_keys['3,1']=action('com.elgato.obsstudio.virtualcam',{'longpress':False})
                    profile4={'Name':'Private OBS media variants','Controllers':[{'Type':'Keypad','Actions':media_keys}]}
                    with zipfile.ZipFile(fourth,'w') as archive:archive.writestr('manifest.json',json.dumps(profile4))
                    with (output/'actions-host.log').open('w') as host_log:
                        host=subprocess.Popen([str(project/'target/release/deckforge'),'serve','--simulate','--state',str(actions_state),'--profile',str(configured),'--port','0'],env={**env,'GDK_BACKEND':'x11','WEBKIT_DISABLE_COMPOSITING_MODE':'1'},stdout=host_log,stderr=host_log,start_new_session=True);processes.append(host)
                        for _ in range(200):
                            match=re.search(r'Editor (http://127\.0\.0\.1:\d+)',(output/'actions-host.log').read_text())
                            if match:break
                            assert host.poll() is None,'Private action host exited'
                            time.sleep(.05)
                        assert match,'Private action host did not listen'
                        action_script=root/'actions.cjs';action_script.write_text(ACTIONS)
                        checked=subprocess.run(['node','--experimental-websocket',str(action_script),match.group(1),str(status['connection']['port']),str(recordings),str(second),str(third),str(fourth),*([str(virtualcam)] if virtualcam else [])],env=env,capture_output=True,text=True,timeout=120)
                        (output/'actions-client.log').write_text(checked.stdout+checked.stderr)
                        if checked.returncode:
                            subprocess.run(['import','-window','root',str(output/'actions-failure.png')],env=env,timeout=5,check=False)
                            shutil.copy2(profile_config,output/'fixture-basic.ini')
                        checked.check_returncode()
                        line=next(l for l in checked.stdout.splitlines() if l.startswith('DECKFORGE_OBS_ACTION_PROOF '))
                        proof['plugin_actions']=json.loads(line.split(' ',1)[1])
                        receiver.wait(timeout=10);proof['private_rtmp_receiver_exit_code']=receiver.returncode
                        files=proof['plugin_actions']['recording_files']+proof['plugin_actions']['replay_files']+proof['plugin_actions']['chapter_files']+['received.flv']
                        videos=[]
                        for name in files:
                            assert Path(name).name==name,'Output escaped private recording directory'
                            file=recordings/name;assert file.is_file() and file.stat().st_size>0
                            media=json.loads(subprocess.check_output(['ffprobe','-v','error','-show_entries','format=duration:stream=codec_type,codec_name,width,height:chapter=start_time,end_time:chapter_tags=title','-of','json',str(file)],text=True))
                            assert any(stream.get('codec_type')=='video' and stream.get('width')==640 and stream.get('height')==360 for stream in media['streams']),media
                            assert float(media['format']['duration'])>0,media
                            artifact=output/'media'/name;artifact.parent.mkdir(exist_ok=True);shutil.copy2(file,artifact)
                            if name in proof['plugin_actions']['chapter_files']:
                                chapters=media.get('chapters',[]);titles=[c.get('tags',{}).get('title') for c in chapters]
                                assert 'Fixture chapter 1' in titles and 'Fixture chapter 2' in titles,media
                                points=[float(c['start_time']) for c in chapters if c.get('tags',{}).get('title','').startswith('Fixture chapter')]
                                assert len(points)==2 and 0<points[0]<points[1]<float(media['format']['duration']),media
                            videos.append({'name':name,'artifact':str(artifact),'bytes':file.stat().st_size,'sha256':hashlib.sha256(file.read_bytes()).hexdigest(),'probe':media})
                        proof['validated_private_outputs']=videos
                        from PIL import Image
                        screenshots=[]
                        for name in proof['plugin_actions']['screenshot_files']:
                            assert Path(name).name==name;file=recordings/name
                            artifact=output/'media'/name;shutil.copy2(file,artifact)
                            with Image.open(artifact) as image:
                                assert image.size==(640,360),image.size
                                assert max(high for _,high in image.convert('RGB').getextrema())>40,'Screenshot is blank'
                            screenshots.append({'name':name,'artifact':str(artifact),'sha256':hashlib.sha256(file.read_bytes()).hexdigest(),'size':[640,360]})
                        assert screenshots;proof['validated_screenshots']=screenshots
                        import io
                        decoded=subprocess.check_output(['ffmpeg','-v','error','-i',str(recordings/'received.flv'),'-frames:v','1','-f','image2pipe','-vcodec','png','-'])
                        with Image.open(io.BytesIO(decoded)) as image:assert max(high for _,high in image.convert('RGB').getextrema())>40,'Received stream is blank'
                        (output/'stream-frame.png').write_bytes(decoded);proof['received_stream_frame_validated']=True
                        if virtualcam:
                            camera=recordings/'virtual-camera.png';artifact=output/'virtual-camera.png';shutil.copy2(camera,artifact)
                            with Image.open(camera) as frame:
                                assert frame.size==(640,360);assert max(high for _,high in frame.convert('RGB').getextrema())>40,'Virtual camera frame is blank'
                            with Image.open(camera) as frame,Image.open(output/'stream-frame.png') as program:
                                frame=frame.convert('RGB');program=program.convert('RGB')
                                for point in [(16,16),(300,160),(400,200),(600,340)]:
                                    pixel=frame.getpixel(point);reference=program.getpixel(point)
                                    assert (max(pixel)>40)==(max(reference)>40),'Virtual camera spatial pattern differs from the private program'
                                    if max(pixel)>40:assert pixel[0]>pixel[1]+60 and pixel[0]>pixel[2]+60
                                    else:assert max(pixel)<=5
                            proof['virtual_camera_frame']={'artifact':str(artifact),'sha256':hashlib.sha256(camera.read_bytes()).hexdigest(),'size':[640,360],'physical_video_devices_hidden':True,'program_spatial_pattern_verified':True}




                (output/'proof.json').write_text(json.dumps(proof,indent=2)+'\n')
            finally:
                for process in reversed(processes):
                    if process.poll() is None:
                        process.terminate()
                        try:process.wait(timeout=5)
                        except subprocess.TimeoutExpired:process.kill();process.wait()
    print('PASS: private OBS bridge scene/visibility/mute/volume commands.'+(' Plugin media/filter, recording/replay, private streaming, studio/transition, screenshot, held controls, profile/collection switches and chapter metadata; outputs verified.' if reference else '')+' No live OBS access.')

def main():
    p=argparse.ArgumentParser(description=__doc__);project=Path(__file__).resolve().parents[1]
    p.add_argument('--bundle',type=Path,default=project/'target/release/obs-bridge')
    p.add_argument('--vendor',type=Path,default=Path.home()/'.local/share/deckforge/plugins/com.elgato.obsstudio.sdPlugin')
    p.add_argument('--reference-app',type=Path,help='Also exercise the installed protected plugin and its real native inspector')
    p.add_argument('--output',type=Path,default=project/'target/obs-interop');p.add_argument('--inside',action='store_true')
    p.add_argument('--virtualcam-device',type=Path,help='Optional idle v4l2loopback device labelled Deckforge test camera; physical video devices are hidden')
    a=p.parse_args()
    if a.virtualcam_device:
        assert a.reference_app,'Virtual camera acceptance requires the real plugin phase'
        validate_virtual_camera(a.virtualcam_device)
    a.output.mkdir(parents=True,exist_ok=True)
    if not a.inside:
        for name in ['proof.json','menu.png','inspector.png']:(a.output/name).unlink(missing_ok=True)
    if not a.inside:
        env=os.environ.copy()
        if a.virtualcam_device:
            for kind in ['user','mnt']:env['DECKFORGE_OBS_PARENT_'+kind.upper()]=os.readlink('/proc/self/ns/'+kind)
        return subprocess.run(['unshare','--user','--map-root-user','--net',*(['--mount'] if a.virtualcam_device else []),sys.executable,str(Path(__file__).resolve()),'--inside','--bundle',str(a.bundle.resolve()),'--vendor',str(a.vendor.resolve()),'--output',str(a.output.resolve()),*(['--reference-app',str(a.reference_app.resolve())] if a.reference_app else []),*(['--virtualcam-device',str(a.virtualcam_device)] if a.virtualcam_device else [])],env=env,check=True)
    inside(project,a.bundle.resolve(),a.vendor.resolve(),a.output.resolve(),a.reference_app,a.virtualcam_device)
if __name__=='__main__':main()
