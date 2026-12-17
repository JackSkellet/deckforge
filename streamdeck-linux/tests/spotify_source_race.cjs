// Replay the actual vendor list-action lifecycle with delayed store readiness.
const fs=require('node:fs'),vm=require('node:vm'),assert=require('node:assert/strict');
async function run(file,replaceOwner){
 const source=fs.readFileSync(file,'utf8'),start=source.indexOf('class WI extends em'),end=source.indexOf('const qI=',start);assert(start>=0&&end>start);
 let ready;const gate=new Promise(r=>ready=r),context=vm.createContext({em:class{},jI:'text',d_:class{reset(){}},ek:{on(){},off(){}},Wg:{on(){},off(){}},jg:{AUTH_CHANGED:'auth'},jb:'state',lb:{ready:gate},clearTimeout});
 vm.runInContext(source.slice(start,end)+';globalThis.ListAction=WI;',context);
 const action=new context.ListAction(),calls=[];
 action.applyOverlay=()=>{};action.onAppearExtra=()=>()=>{};
 action.applySource=(id,settings)=>{action.instances.get(id).settings=settings;calls.push(settings.selectedUri)};
 const ev=uri=>({action:{id:'same-context',isDial:()=>false},payload:{settings:{selectedUri:uri}}});
 const first=action.onWillAppear(ev('old'));
 let second;
 if(replaceOwner){action.onWillDisappear(ev('old'));second=action.onWillAppear(ev('replacement'))}
 else action.onDidReceiveSettings(ev('selected'));
 ready();await first;await second;
 return calls;
}
(async()=>{
 assert.deepEqual(await run(process.argv[2],false),['selected','old']);
 assert.deepEqual(await run(process.argv[3],false),['selected','selected']);
 assert.deepEqual(await run(process.argv[2],true),['old','replacement']);
 assert.deepEqual(await run(process.argv[3],true),['replacement']);
 console.log('PASS: original settings overwrite and stale-owner races reproduced; repaired source retains current selection and skips retired owners.');
})().catch(e=>{console.error(e);process.exit(1)});
