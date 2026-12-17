import assert from 'node:assert/strict';
import { mkdtemp, mkdir, writeFile, symlink, rm, readFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { once } from 'node:events';
import { spawn } from 'node:child_process';
import path from 'node:path';
import vm from 'node:vm';
import { SteamLinuxState } from '../plugins/steam-linux/steam-linux.mjs';
const root = await mkdtemp(path.join(tmpdir(), 'deckforge-steam-proc-'));
const proc = async (pid, fields, executable='game', state='S') => {
  const dir = path.join(root, String(pid)); await mkdir(dir);
  await writeFile(path.join(dir, 'stat'), `${pid} (fixture name) ${[state,...Array(18).fill('0'),'1234'].join(' ')}\n`);
  await writeFile(path.join(dir,'environ'), fields);
  await symlink('/fixture/'+executable,path.join(dir,'exe'));
};
try {
 await proc(1,'SteamAppId=424242\0SteamGameId=999999\0SECRET=must-not-appear\0');
 await proc(2,'SteamGameId=565656\0');
 await proc(3,'SteamAppId=not-a-number\0');
 await proc(4,'SteamAppId=777777\0','game','Z');
 await proc(5,'SteamAppId=0\0','steam');
 const helper=new SteamLinuxState({procRoot:root,cacheMs:0});
 assert.deepEqual([...await helper.states()].sort(),[['424242',{running:true,updating:false}],['565656',{running:true,updating:false}]]);
 assert.equal(await helper.running(),true);
 const manifests = async()=>[
  {appId:'424242',flags:260}, {appId:'101',flags:258},
  {appId:'102',flags:6}, {appId:'103',flags:1026},
  {appId:'104',flags:772}, {appId:'105',flags:-1},
  {appId:'106',flags:2**32+256}, {appId:'107',flags:256.5},
  {appId:'bad',flags:256}, {appId:'108',flags:'256'},
 ];
 const updating=await helper.states(manifests);
 assert.deepEqual(updating.get('424242'),{running:true,updating:true});
 assert.deepEqual(updating.get('101'),{running:false,updating:true});
 for(const id of ['102','103','104','105','106','107','108','bad'])assert.equal(updating.has(id),false);
 assert.equal((await helper.states(async()=>[])).get('424242').updating,false,'Completed update must clear without mutating process cache');

 const other=new SteamLinuxState({procRoot:root,uid:process.getuid()+1,cacheMs:0});assert.equal((await other.states()).size,0);
 await rm(path.join(root,'1'),{recursive:true});await rm(path.join(root,'5'),{recursive:true});
 assert.equal((await helper.states()).has('424242'),false);assert.equal(await helper.running(),false);assert.equal((await helper.states(manifests)).has('101'),false,'Stale flags without Steam must not show Updating');
 // Actual owned process environment, through the normal /proc path.
 const id='2147483001';const child=spawn('/usr/bin/sleep',['30'],{env:{PATH:'/usr/bin',SteamAppId:id},stdio:'ignore'});
 try { await once(child,'spawn'); const actual=new SteamLinuxState({cacheMs:0});assert.equal((await actual.states()).get(id)?.running,true);child.kill('SIGTERM');await once(child,'exit');assert.equal((await actual.states()).has(id),false); }
 finally { if(child.exitCode===null && child.signalCode===null){child.kill();await once(child,'exit');} }
 if(process.argv[2]) {
  const source=await readFile(process.argv[2],'utf8');
  const start=source.indexOf('async function Jb()'),end=source.indexOf('function ey()',start);
  assert(start>=0 && end>start);const original=source.slice(start,end);
  const old=vm.runInNewContext(original+';Jb()', {process:{platform:'linux'},Map});assert.equal((await old).size,0,'Original Linux gap must reproduce');
  const prefix='async function Jb(){if("win32"!==process.platform)return new Map;';
  const changed=original.replace(prefix,'async function Jb(){if("linux"===process.platform){const states=await deckforgeSteamLinux.states(async()=>(await Ry()).map(e=>({appId:e.appId,flags:My(e.state,"StateFlags")})));Kb={at:Date.now(),states};return states}if("win32"!==process.platform)return new Map;');
  const sandbox={process:{platform:'linux'},Map,Date,deckforgeSteamLinux:helper,Kb:undefined};
  const fixed=await vm.runInNewContext(changed+';Jb()',sandbox);assert.equal(fixed.get('565656').running,true);assert.equal(sandbox.Kb.states,fixed);
  const timers=source.slice(source.indexOf('const B_=1e3'),source.indexOf('let W_='));
  for(const linux of [false,true]) {
   let intervals=0,timeouts=0;const code=linux?timers.replaceAll('"win32"===process.platform','["win32","linux"].includes(process.platform)'):timers;
   vm.runInNewContext(code+';F_(()=>{});G_(()=>{});',{process:{platform:'linux'},Set,Date,O_:()=>undefined,setInterval:()=>{intervals++;return{unref(){}}},setTimeout:()=>{timeouts++;return{unref(){}}}});
   assert.equal(intervals,linux?1:0);assert.equal(timeouts,linux?1:0);
  }
 }
 console.log('PASS: active/queued/paused/completed/offline update states, same-user Linux game/client lifecycle, ID validation, zombies, real owned process, original Linux gap and guarded timer/state fixes.');
} finally {await rm(root,{recursive:true,force:true});}
