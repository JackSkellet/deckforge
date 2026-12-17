import assert from 'node:assert/strict';
import {statusLevel,blend} from '../plugins/bluetooth-compat/motion.mjs';
const a={kind:'device'};assert.equal(statusLevel(a,false,0),0);assert.equal(statusLevel(a,true,10),0);assert.equal(statusLevel(a,true,212.5),.875);assert.equal(statusLevel(a,true,415),1);assert.equal(a.transition,undefined);
assert.equal(statusLevel(a,false,500),1);const between=statusLevel(a,false,600);assert.equal(statusLevel(a,true,600),between,'Interrupted fade must be continuous');assert.equal(statusLevel(a,true,1005),1);
const busy={kind:'device',busy:true,busySince:0};for(const [time,expected] of [[0,0],[330,.5],[660,1],[990,.5],[1320,0]])assert.equal(statusLevel(busy,false,time),expected);
assert.equal(statusLevel(busy,true,1400,false),1);assert.equal(busy.transition,undefined);assert.equal(busy.lit,undefined);
const radio={kind:'radio'};statusLevel(radio,false,0);statusLevel(radio,true,1);assert.equal(radio.transition.duration,360);assert.equal(statusLevel(radio,true,361),1);
assert.equal(blend('#000000','#ffffff',.5),'#808080');
console.log('PASS: bounded fades, continuous reversal, pending pulse, disabled motion and color interpolation.');
