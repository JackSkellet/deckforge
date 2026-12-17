// Replay the actual callback class with asynchronous RPC responses, no OBS or host access.
const fs=require('node:fs'),vm=require('node:vm'),assert=require('node:assert/strict');
async function probe(file) {
 const source=fs.readFileSync(file,'utf8'),errors=[],commands=[];
 const context=vm.createContext({Event,EventTarget,Promise,Error});
 vm.runInContext(source+';globalThis.Recording=obs_frontend_recording;',context);
 const obs={connected:()=>true,addEventListener(){},call(method,callback){commands.push(method);queueMicrotask(()=>{try{callback(true)}catch(error){errors.push(String(error))}})}};
 const recording=new context.Recording(obs);let events=0;recording.addEventListener('status',()=>events++);
 const wait=p=>Promise.race([p.then(value=>({settled:true,value})),new Promise(r=>setTimeout(()=>r({settled:false}),30))]);
 recording._active=true;recording._paused=false;const pause=await wait(recording.pause());const paused=recording.paused;
 recording._paused=true;const resume=await wait(recording.unpause());
 return {pause,resume,paused,final:recording.paused,events,errors,commands};
}
(async()=>{
 const before=await probe(process.argv[2]);assert.equal(before.pause.settled,false);assert.equal(before.resume.settled,false);assert.equal(before.errors.length,2);assert(before.errors.every(e=>e.includes('getter')));
 const after=await probe(process.argv[3]);assert.deepEqual(after.pause,{settled:true,value:true});assert.deepEqual(after.resume,{settled:true,value:true});assert.equal(after.paused,true);assert.equal(after.final,false);assert.equal(after.events,2);assert.deepEqual(after.errors,[]);assert.deepEqual(after.commands,['obs.frontend.recording.pause','obs.frontend.recording.unpause']);
 console.log(JSON.stringify({original_readonly_assignment_errors:before.errors.length,original_callbacks_unsettled:true,repaired_callbacks_settle:true,repaired_state_and_notifications:true}));
})().catch(error=>{console.error(error);process.exit(1)});
