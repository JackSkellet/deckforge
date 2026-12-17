#!/usr/bin/env python3
"""Actual OBS plugin hidden WebKit retries against private SDK/OBS protocol servers."""
import argparse,hashlib,json,subprocess,sys,tempfile
from pathlib import Path
from native_action_wheel_interop import private_desktop
ROOT=Path(__file__).resolve().parents[1]
RUNNER=r'''
const fs=require('node:fs'),path=require('node:path'),cp=require('node:child_process'),assert=require('node:assert/strict');
const {WebSocketServer}=require(process.argv[2]);
const [binary,before,after,out]=process.argv.slice(3);
async function run(plugin,name,patched){
 const root=path.join(out,name);fs.mkdirSync(root,{recursive:true});fs.cpSync(path.join(plugin,'source'),path.join(root,'source'),{recursive:true});
 const entry=path.join(root,'source/main.html');
 const injected=`<script>
const originalConnect=connectElgatoStreamDeckSocket;
connectElgatoStreamDeckSocket=(...args)=>{
 originalConnect(...args);const o=instance._obs;o._connection_tries=40;
 const diag=new WebSocket('ws://127.0.0.1:'+args[0]);
 diag.onopen=()=>diag.send(JSON.stringify({diagnostic:'ready'}));
 diag.onmessage=e=>{if(e.data==='seed-reconnect'){o._connection_tries=40;diag.send(JSON.stringify({diagnostic:'seeded'}))}};
 o.addEventListener('open',()=>diag.send(JSON.stringify({diagnostic:'connected',tries:o._connection_tries,loaded:o._obs_loaded,connected:o.connected()})));
};</script>`;
 fs.writeFileSync(entry,fs.readFileSync(entry,'utf8').replace('</body>',injected+'</body>'));
 let sdk,obs,child,timer,diag,sdkClient,remote,start,phase=0,latencies=[],connections=0,finished=false;
 try{
  const done=new Promise((resolve,reject)=>{
   timer=setTimeout(()=>reject(Error('Native OBS retry timeout: '+name)),16000);
   function launch(){if(!diag||!sdkClient||start)return;start=Date.now();sdkClient.send(JSON.stringify({event:'applicationDidLaunch',payload:{application:'obs64.exe'}}));}
   obs=new WebSocketServer({host:'127.0.0.1',port:28186,handleProtocols:protocols=>protocols.has('streamdeck-obs')?'streamdeck-obs':false});
   obs.on('error',reject);obs.on('connection',ws=>{remote=ws;connections++;setTimeout(()=>{if(ws.readyState===1)ws.send(JSON.stringify({jsonrpc:'2.0',method:'obs.frontend.event.loaded',params:{}}))},20);ws.on('message',buf=>{const m=JSON.parse(buf);if(m.id!==undefined)ws.send(JSON.stringify({jsonrpc:'2.0',id:m.id,result:m.method==='version'?{semver:[5,5,4,0],obsver:'32.2.1-fixture'}:m.method.endsWith('.list')?[]:false}))});});
   sdk=new WebSocketServer({host:'127.0.0.1',port:0});sdk.on('error',reject);
   sdk.on('connection',ws=>ws.on('message',buf=>{
    const m=JSON.parse(buf);
    if(m.event==='registerPlugin'){sdkClient=ws;launch()}
    if(m.diagnostic==='ready'){diag=ws;launch()}
    if(m.diagnostic==='seeded'){start=Date.now();remote.close()}
    if(m.diagnostic==='connected'){
     if(!m.connected||!m.loaded||m.tries!==0)return reject(Error('OBS handshake incomplete'));
     latencies.push(Date.now()-start);
     if(!patched||phase===1){finished=true;resolve();return}
     phase=1;diag.send('seed-reconnect');
    }
    if(m.event==='getGlobalSettings')ws.send(JSON.stringify({event:'didReceiveGlobalSettings',payload:{settings:{}}}));
   }));
   sdk.on('listening',()=>{
    const fd=fs.openSync(path.join(root,'helper.log'),'w');
    child=cp.spawn(binary,['webview','--path',entry,'--root',root,'--port',String(sdk.address().port),'--uuid','private-obs-'+name,'--register-event','registerPlugin','--info',JSON.stringify({application:{language:'en',version:'7.6.0',platform:'linux'},plugin:{version:'3.0.3.31'}})],{stdio:['ignore',fd,fd]});fs.closeSync(fd);child.on('exit',code=>{if(!finished)reject(Error('Native helper exited '+code))});
   });
  });
  await done;
  if(patched){assert(latencies[0]<2000,latencies);assert(latencies[1]<4000,latencies);assert.equal(connections,2)}
  else assert(latencies[0]>=10000,latencies);
  return {name,launch_to_connected_ms:latencies[0],...(patched?{closed_socket_to_reconnected_ms:latencies[1]}:{}),connections,real_native_webkit:true,original_worker_timers:true,private_protocol_servers:true};
 }finally{
  finished=true;clearTimeout(timer);
  if(child){const stopped=new Promise(r=>child.once('exit',r));child.kill('SIGTERM');if(child.exitCode===null)await stopped;}
  for(const server of [sdk,obs])if(server){for(const ws of server.clients)ws.terminate();await new Promise(r=>server.close(r));}
 }
}
(async()=>{const phases=[await run(before,'before',false),await run(after,'after',true)];fs.writeFileSync(path.join(out,'native-proof.json'),JSON.stringify({ok:true,phases},null,2)+'\n');console.log(JSON.stringify(phases));})().catch(e=>{console.error(e);process.exitCode=1});
'''
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,default=ROOT/'target/release/deckforge');p.add_argument('--before',type=Path,required=True);p.add_argument('--after',type=Path,required=True);p.add_argument('--output',type=Path,required=True);p.add_argument('--inside',action='store_true');a=p.parse_args()
 binary=a.binary.resolve(strict=True);before=a.before.resolve(strict=True);after=a.after.resolve(strict=True);out=a.output.resolve();out.mkdir(parents=True,exist_ok=True)
 if not a.inside:
  subprocess.run(['unshare','--user','--map-root-user','--net','--',sys.executable,str(Path(__file__).resolve()),'--inside','--binary',str(binary),'--before',str(before),'--after',str(after),'--output',str(out)],check=True);return
 with private_desktop(ROOT,out),tempfile.TemporaryDirectory(prefix='df-obs-retry-') as tmp:
  script=Path(tmp)/'runner.cjs';script.write_text(RUNNER)
  subprocess.run(['/usr/bin/node',str(script),str(ROOT/'frontend/node_modules/ws'),str(binary),str(before),str(after),str(out)],check=True,timeout=40)
 report=json.loads((out/'native-proof.json').read_text());report.update(binary_sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),plugin_sources={name:hashlib.sha256((after/'source'/name).read_bytes()).hexdigest() for name in ['obs.js','main.js','obs_frontend_recording.js']},private_home_network_desktop=True,user_obs_touched=False)
 (out/'proof.json').write_text(json.dumps(report,indent=2)+'\n')
 print('PASS native OBS launch retry reset and bounded reconnect after socket loss')
if __name__=='__main__':main()
