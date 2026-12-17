// Actual Node backend + private protocol/helper; no Bluetooth/host access.
const fs=require('node:fs'),path=require('node:path'),os=require('node:os'),assert=require('node:assert/strict'),{spawn,execFileSync}=require('node:child_process'),{WebSocketServer}=require('../frontend/node_modules/ws');
assert.match(execFileSync(process.argv[2],['--version'],{encoding:'utf8'}),/^v24\./,'Pass the Node24 executable required by the plugin');
const root=path.resolve(__dirname,'..'),temp=fs.mkdtempSync(path.join(os.tmpdir(),'bluetooth-motion-')),plugin=path.join(temp,'plugin');fs.cpSync(path.join(root,'plugins/bluetooth-compat'),plugin,{recursive:true});
const output=path.join(root,'target/plugin-compatibility/bluetooth-motion');fs.mkdirSync(output,{recursive:true});fs.rmSync(path.join(output,'proof.json'),{force:true});
fs.writeFileSync(path.join(plugin,'fk-bt-helper.py'),`#!/usr/bin/python3
import json,sys,time
from pathlib import Path
root=Path(__file__).parent
connected=True
radio='on'
def send(value):print(json.dumps(value),flush=True)
def snapshot():
 send({'type':'radio','state':radio})
 send({'type':'snapshot','devices':[{'id':'one','address':'aa:bb','name':'Fixture device','connected':connected,'battery':50}]})
snapshot()
for line in sys.stdin:
 m=json.loads(line)
 if m['cmd']=='refresh':snapshot();continue
 time.sleep(.7)
 if (root/'fail').exists():send({'type':'result','reqId':m['reqId'],'ok':False,'error':'Fixture failure'});continue
 if m['cmd']=='radio':radio='off' if radio=='on' else 'on'
 else:connected=m['cmd']=='connect'
 send({'type':'result','reqId':m['reqId'],'ok':True});snapshot()
`);fs.chmodSync(path.join(plugin,'fk-bt-helper.py'),0o755);
const frames=[],alerts=[];let ws,child,globals={future:{kept:true}},ready=false;
const server=new WebSocketServer({host:'127.0.0.1',port:0});const send=m=>ws.send(JSON.stringify(m)),pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(fn,label)=>{for(let i=0;i<150;i++){if(fn())return;await pause(20)}throw Error('Timeout '+label)};
const appear=(context,kind)=>send({event:'willAppear',action:'com.flowkits.bluetooth.'+kind,context,payload:{settings:{address:'aa:bb'}}});
server.on('connection',socket=>{ws=socket;ws.on('message',data=>{const m=JSON.parse(data);if(m.event==='getGlobalSettings'){send({event:'didReceiveGlobalSettings',payload:{settings:globals}});ready=true}if(m.event==='setGlobalSettings')globals=m.payload;if(m.event==='setImage')frames.push({context:m.context,svg:Buffer.from(m.payload.image.split(',')[1],'base64').toString()});if(m.event==='showAlert')alerts.push(m.context);});});
(async()=>{
 await new Promise(r=>server.once('listening',r));child=spawn(process.argv[2],['plugin.mjs','-port',String(server.address().port),'-pluginUUID','fixture','-registerEvent','registerPlugin'],{cwd:plugin,stdio:['ignore','ignore','pipe']});let errors='';child.stderr.on('data',b=>errors+=b);await until(()=>ready,'globals');appear('key','device');appear('radio','radio');await pause(500);
 const keyFrames=()=>frames.filter(f=>f.context==='key');let count=keyFrames().length;await pause(200);assert.equal(keyFrames().length,count,'Idle plugin kept animating');
 send({event:'keyDown',context:'key'});await until(()=>keyFrames().some(f=>f.svg.includes('Working')),'pending status');await pause(350);assert(new Set(keyFrames().slice(count).map(f=>f.svg)).size>=3,'Pending status did not animate');await pause(850);
 count=keyFrames().length;await pause(200);assert.equal(keyFrames().length,count,'Transition did not settle');
 let radioFrames=frames.filter(f=>f.context==='radio').length;send({event:'keyDown',context:'radio'});await pause(1150);assert(new Set(frames.filter(f=>f.context==='radio').slice(radioFrames).map(f=>f.svg.match(/stroke="(#[0-9a-f]+)"/i)?.[1])).size>=3,'Radio did not fade');
 send({event:'sendToPlugin',context:'key',payload:{action:'set-animation',enabled:false}});await until(()=>globals.animateStatus===false,'disabled motion saved');assert.equal(globals.future.kept,true);
 radioFrames=frames.filter(f=>f.context==='radio').length;send({event:'keyDown',context:'radio'});await pause(1100);assert(new Set(frames.filter(f=>f.context==='radio').slice(radioFrames).map(f=>f.svg.match(/stroke="(#[0-9a-f]+)"/i)?.[1])).size<=2,'Disabled motion emitted intermediate colors');
 send({event:'sendToPlugin',context:'key',payload:{action:'set-animation',enabled:true}});await until(()=>globals.animateStatus===true,'motion reenabled');fs.writeFileSync(path.join(plugin,'fail'),'');send({event:'keyDown',context:'key'});await pause(80);send({event:'willDisappear',context:'key'});await pause(80);count=keyFrames().length;await pause(250);assert.equal(keyFrames().length,count,'Removed context still animates');appear('key','device');await pause(650);assert.equal(alerts.length,0,'Old request alerted replacement action');
 const done=new Promise(r=>child.once('exit',r));child.kill('SIGTERM');await done;child=null;
 fs.writeFileSync(path.join(output,'proof.json'),JSON.stringify({pending_pulse:true,radio_fade:true,idle_stops:true,motion_preference:true,removed_context_stops:true,replaced_context_ignores_old_error:true,owned_backend_shutdown:true,real_bluetooth_writes:false},null,2)+'\n');
 console.log('PASS: real backend motion, bounded idle/removal cleanup, disable preference and stale-operation ownership.');
})().catch(e=>{console.error(e);process.exitCode=1}).finally(()=>{child?.kill();for(const c of server.clients)c.terminate();server.close();fs.rmSync(temp,{recursive:true,force:true})});
