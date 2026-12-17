import assert from 'node:assert/strict';
import {pathToFileURL} from 'node:url';
import path from 'node:path';
async function fixture(file){
 const {SpotifyLinuxController}=await import(pathToFileURL(path.resolve(file)));let volume=.5,fail=false;
 const player=new SpotifyLinuxController({execute:async(_,args)=>{
  if(args.includes('get-property')){const atRead=volume;await new Promise(r=>setTimeout(r,5));return{stdout:JSON.stringify({data:atRead})}}
  if(args.includes('set-property')){await new Promise(r=>setTimeout(r,5));if(fail){fail=false;throw Error('fixture write failed')}volume=Number(args.at(-1));return{stdout:''}}
  throw Error('Unexpected command');
 }});
 return{player,volume:()=>volume,fail:()=>{fail=true}};
}
const old=await fixture(process.argv[2]);await Promise.all(Array.from({length:5},()=>old.player.changeVolume(5)));assert.equal(old.volume(),.55,'Original overlapping reads must lose increments');
const fixed=await fixture(process.argv[3]);assert.deepEqual(await Promise.all(Array.from({length:5},()=>fixed.player.changeVolume(5))),[55,60,65,70,75]);assert.equal(fixed.volume(),.75);
assert.deepEqual(await Promise.all([fixed.player.changeVolume(5),fixed.player.setVolume(20),fixed.player.changeVolume(10)]),[80,20,30]);assert.equal(fixed.volume(),.3);
fixed.fail();const retry=await Promise.allSettled([fixed.player.setVolume(40),fixed.player.changeVolume(5)]);assert.equal(retry[0].status,'rejected');assert.deepEqual(retry[1],{status:'fulfilled',value:35});assert.equal(fixed.volume(),.35);
console.log('PASS: lost volume increments reproduced; ordered relative/absolute writes and recovery after a failed write.');
