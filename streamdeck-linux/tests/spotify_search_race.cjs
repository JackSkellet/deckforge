const fs=require('node:fs'),vm=require('node:vm'),assert=require('node:assert/strict');
function fixture(file){
 const source=fs.readFileSync(file,'utf8'),start=source.indexOf('async runSearch(e,t){'),end=source.indexOf('isUnconfigured(e){',start);assert(start>=0&&end>start);
 const pending=[],timers=[],writes=[],errors=[];
 const api=vm.runInNewContext('({'+source.slice(start,end)+'})',{jk:{searchList(query){return new Promise(resolve=>pending.push({query,resolve}))}},am:{logger:{info(){},error(...e){errors.push(e)}}},setTimeout:resolve=>timers.push(resolve)});
 api.instances=new Map();api.applySource=(id,value)=>{api.instances.get(id).settings=value};
 const owner=settings=>({settings,action:{setSettings(value){writes.push(value.query)}}});
 return {api,pending,timers,writes,errors,owner};
}
async function reordered(file,replaced){
 const f=fixture(file),old={query:'old'},latest={query:'latest'};f.api.instances.set('id',f.owner(old));const first=f.api.runSearch('id',old);
 if(replaced)f.api.instances.set('id',f.owner(latest));else f.api.instances.get('id').settings=latest;
 const second=f.api.runSearch('id',latest);f.pending[1].resolve([{uri:'latest-result'}]);await second;f.pending[0].resolve([{uri:'old-result'}]);await first;
 assert.deepEqual(f.errors,[]);return f.writes;
}
async function cancelRetry(file){
 const f=fixture(file),old={query:'old'};f.api.instances.set('id',f.owner(old));const task=f.api.runSearch('id',old);f.pending[0].resolve([]);await new Promise(setImmediate);
 assert.equal(f.timers.length,1);f.api.instances.get('id').settings={query:'new'};f.timers[0]();await new Promise(setImmediate);
 if(f.pending[1])f.pending[1].resolve([{uri:'old-result'}]);await task;assert.deepEqual(f.errors,[]);return{calls:f.pending.length,writes:f.writes};
}
(async()=>{
 for(const replaced of [false,true]){assert.deepEqual(await reordered(process.argv[2],replaced),['latest','old']);assert.deepEqual(await reordered(process.argv[3],replaced),['latest'])}
 assert.deepEqual(await cancelRetry(process.argv[2]),{calls:2,writes:['old']});assert.deepEqual(await cancelRetry(process.argv[3]),{calls:1,writes:[]});
 console.log('PASS: original stale search/retired owner/retry reproduced; repaired source ignores stale responses and cancels outdated retries.');
})().catch(e=>{console.error(e);process.exit(1)});
