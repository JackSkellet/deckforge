// Execute the exact staged vendor watcher with a controlled clock and reader.
const fs = require('node:fs');
const vm = require('node:vm');
const assert = require('node:assert/strict');
const source = fs.readFileSync(process.argv[2], 'utf8');
const start = source.indexOf('beginProcessingWatch(e,t){');
const end = source.indexOf('appMissing(e){', start);
assert(start >= 0 && end > start);
const method = source.slice(start, end);
async function check(platform, status, elapsed, expected) {
  let now = 0, next = null, refreshed = 0;
  const records = [];
  const context = vm.createContext({
    Date: {now: () => now},
    setTimeout: fn => { next = fn; return {unref() {}}; }, clearTimeout() {},
    mg: {alias: () => 'fixture', record: (...args) => records.push(args)},
  });
  const Type = vm.runInContext(`(class {${method}})`, context);
  const object = new Type();
  Object.assign(object, {
    platform, capture: new Map([['fixture', 'processing']]), processingWatch: new Map(),
    readCaptureState: async () => { if (status === 'throw') throw Error('fixture failure'); return status; },
    cancelProcessingWatch() {}, snapshotFor: () => null, render: async () => {}, refreshAction: () => refreshed++,
  });
  object.beginProcessingWatch({id: 'fixture', device: {id: 'fixture-device'}}, {});
  now = elapsed; assert(next); next();
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(object.capture.get('fixture'), expected, `${platform}/${status}/${elapsed}`);
  if (platform === 'linux' && expected === 'processing') {
    assert(!records.some(row => row[3]?.outcome === 'success' && row[3]?.state?.to === 'idle'));
    if (elapsed > 20000) assert.equal(refreshed, 1);
  }
}
(async () => {
  for (const status of ['unknown', 'throw', 'transcribing']) {
    await check('linux', status, 1000, 'processing');
    await check('linux', status, 21000, 'processing');
  }
  await check('linux', 'idle', 1000, 'idle');
  await check('linux', 'capturing', 1000, 'listening');
  await check('darwin', 'unknown', 1000, 'idle');
  await check('win32', 'idle', 1000, 'idle');
  console.log('PASS: Linux watcher never invents idle on unknown/error/expired transcription; observed idle/recording and existing other-platform behavior preserved.');
})().catch(error => { console.error(error); process.exitCode = 1; });
