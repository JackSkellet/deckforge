// Evaluate actual vendor classes with a deterministic clock; no OBS or network.
const fs=require('node:fs'),path=require('node:path'),vm=require('node:vm'),assert=require('node:assert/strict');
function probe(root){
 const pending=new Map();let next=1,calls=0;
 const window={setTimeout(fn,delay){const id=next++;pending.set(id,{fn,delay});return id},clearTimeout(id){pending.delete(id)},clearInterval(){}};
 const context=vm.createContext({window,EventTarget,Event,console,config:{obs_connection_attempt_delay:250}});
 vm.runInContext(fs.readFileSync(path.join(root,'source/obs.js'),'utf8')+';globalThis.Obs=OBS;',context);
 vm.runInContext(fs.readFileSync(path.join(root,'source/main.js'),'utf8')+';globalThis.Plugin=plugin;',context);
 const obs=Object.assign(Object.create(context.Obs.prototype),{_connection_tries:40,_tryconnect:undefined,_probing_obs:false,_ws:null,_initializing:false,connect(){calls++}});
 const ctr={_obs:obs,log(){}};
 obs.try_connect();const aged=[...pending.values()][0].delay;
 obs.try_connect();const duplicateTimers=pending.size;
 obs.cancel_try_connect();const remainingAfterCancel=pending.size;
 pending.clear();obs._connection_tries=40;context.Plugin.prototype._applicationDidLaunch.call(ctr,{preventDefault(){}});
 const launch=[...pending.values()][0].delay;
 for(const {fn} of [...pending.values()])fn();pending.clear();
 const retryEnabledAfterFire=!!obs._tryconnect;
 const delays=[];
 for(const retries of [0,1,7,40,100000]){pending.clear();obs._connection_tries=retries;obs.try_connect();delays.push([...pending.values()][0].delay)}
 obs.cancel_try_connect();
 return {aged,duplicateTimers,remainingAfterCancel,launch,retryEnabledAfterFire,delays,calls};
}
const before=probe(process.argv[2]),after=probe(process.argv[3]);
assert.equal(before.aged,10250);assert.equal(before.launch,10250);assert.equal(before.duplicateTimers,2);assert.equal(before.remainingAfterCancel,1);
assert.equal(after.aged,2000);assert.equal(after.launch,250);assert.equal(after.duplicateTimers,1);assert.equal(after.remainingAfterCancel,0);
assert.deepEqual(after.delays,[250,500,2000,2000,2000]);assert(after.retryEnabledAfterFire);assert.equal(after.calls,1);
console.log(JSON.stringify({before,after,ok:true},null,2));
