import assert from 'node:assert/strict';
import {promises as fs} from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import {fileURLToPath} from 'node:url';
import {DisplayManager, parseDetect, parseVcp} from '../plugins/brightness-linux/ddcutil.mjs';

const binary = fileURLToPath(new URL('./fixtures/brightness-ddcutil.mjs', import.meta.url));
const edid = Buffer.alloc(128);
Buffer.from('00ffffffffffff00', 'hex').copy(edid);
edid[10] = 42;
edid[127] = (256 - edid.reduce((a, b) => a + b, 0) % 256) % 256;

async function setup(root) {
  await fs.mkdir(root, {recursive: true});
  await fs.writeFile(path.join(root, 'owned-fixture'), 'Owned test monitors, no hardware');
  await fs.mkdir(path.join(root, 'gpu'), {recursive: true});
  await fs.mkdir(path.join(root, 'drm/card0'), {recursive: true});
  await fs.symlink(path.join(root, 'gpu'), path.join(root, 'drm/card0/device'));
  for (const [index, bus] of [[1, 7], [2, 8]]) {
    const connector = path.join(root, `drm/card0-DP-${index}`);
    await fs.mkdir(connector);
    await fs.writeFile(path.join(connector, 'status'), 'connected\n');
    await fs.writeFile(path.join(connector, 'edid'), edid);
    await fs.mkdir(path.join(root, 'i2c-' + bus));
    await fs.symlink(path.join(root, 'i2c-' + bus), path.join(connector, 'ddc'));
  }
  await fs.chmod(binary, 0o755);
  const config = {monitors: [7, 8].map(bus => ({bus, label: 'DEL:Fixture Monitor:',
    current: {'10': 250, '12': 65}, maximum: {'10': 1000, '12': 100}}))};
  await fs.writeFile(path.join(root, 'config.json'), JSON.stringify(config));
  process.env.DECKFORGE_DDC_FIXTURE = root;
  const manager = new DisplayManager({binary, drmRoot: path.join(root, 'drm')});
  return {config, manager};
}

async function main() {
  if (process.argv[2] === '--setup') {
    const {manager} = await setup(path.resolve(process.argv[3]));
    const displays = await manager.collect();
    console.log(JSON.stringify({ids: displays.map(d => d.displayId), binary, drmRoot: manager.drmRoot}));
    return;
  }
  const root = await fs.mkdtemp(path.join(os.tmpdir(), 'deckforge-ddc-'));
  try {
    const {config, manager} = await setup(root);
    const save = () => fs.writeFile(path.join(root, 'config.json'), JSON.stringify(config));
    const calls = async () => (await fs.readFile(path.join(root, 'calls.jsonl'), 'utf8')).trim().split('\n').map(JSON.parse);
    let displays = await manager.collect();
    assert.equal(displays.length, 2);
    const ids = displays.map(d => d.displayId);
    assert.notEqual(ids[0], ids[1], 'identical no-serial displays must stay distinct');
    assert.equal((await calls()).filter(c => c.phase === 'write').length, 0, 'discovery must not write');
    assert.deepEqual(await displays[0].getVcpFeature(16), {type: 0, currentValue: 250, maximumValue: 1000});
    await displays[0].setVcpFeature(16, 500);
    assert.equal((await displays[0].getVcpFeature(16)).currentValue, 500);
    await displays[1].setVcpFeature(18, 42);
    assert.equal((await displays[1].getVcpFeature(18)).currentValue, 42);
    await assert.rejects(displays[0].setVcpFeature(16, 1001), /maximum/);
    await assert.rejects(displays[0].setVcpFeature(16, 1.5), /integer/);
    assert.throws(() => displays[0].getVcpFeature(0x60), /Only brightness/);
    for (const output of ['VCP 10 ERR', 'VCP 10 SNC x01', 'VCP 12 C 1 100', 'VCP 10 C 101 100',
      'VCP 10 C 0 0', 'VCP 10 C 1 999999', 'VCP 10 C 5 100\nVCP 10 C 8 100']) {
      assert.throws(() => parseVcp(output, 16));
    }
    assert.equal(parseDetect('Invalid display\n I2C bus: /dev/i2c-99\n Monitor: Fake:invalid:').length, 0);
    config.vcpOutput = 'VCP 12 ERR'; await save();
    await assert.rejects(displays[0].getVcpFeature(18), /unsupported/);
    delete config.vcpOutput;
    config.failure = 'Permission denied private fixture'; await save();
    await assert.rejects(displays[0].getVcpFeature(16), /access denied/);
    delete config.failure;
    config.delay = 1000; await save();
    manager.timeout = 120;
    await assert.rejects(displays[0].getVcpFeature(16), /timed out/);
    manager.timeout = 5000;
    delete config.delay; await save();
    assert.equal((await displays[0].getVcpFeature(16)).currentValue, 500);
    // Bus renumbering and card renumbering preserve connector identity.
    await fs.mkdir(path.join(root, 'i2c-17'));
    const ddc = path.join(root, 'drm/card0-DP-1/ddc');
    await fs.unlink(ddc); await fs.symlink(path.join(root, 'i2c-17'), ddc);
    config.monitors[0].bus = 17; config.monitors.reverse(); await save();
    await assert.rejects(displays[0].setVcpFeature(16, 300), /connection changed/);
    displays = await manager.collect();
    assert.deepEqual(displays.map(d => d.displayId).sort(), [...ids].sort());
    for (const suffix of ['', '-DP-1', '-DP-2'])
      await fs.rename(path.join(root, 'drm/card0' + suffix), path.join(root, 'drm/card9' + suffix));
    displays = await manager.collect();
    assert.deepEqual(displays.map(d => d.displayId).sort(), [...ids].sort());
    const first = displays.find(d => d.index === 17);
    // Same bus, different EDID: stale actions must not write to a replacement.
    const replacement = Buffer.from(edid); replacement[10]++;
    replacement[127] = (replacement[127] + 255) % 256;
    await fs.writeFile(path.join(root, 'drm/card9-DP-1/edid'), replacement);
    await assert.rejects(first.setVcpFeature(16, 300), /connection changed/);
    await fs.writeFile(path.join(root, 'drm/card9-DP-1/edid'), edid);
    config.delay = 35; await save();
    const writesBefore = (await calls()).filter(c => c.phase === 'write').length;
    await Promise.all(Array.from({length: 100}, (_, i) => first.setVcpFeature(16, i)));
    assert.equal((await first.getVcpFeature(16)).currentValue, 99);
    const writes = (await calls()).filter(c => c.phase === 'write').length - writesBefore;
    assert(writes <= 2, 'dial bursts should keep only current and latest pending writes');
    const busy = new Set();
    // Ignore the deliberately killed timeout subprocess, which cannot emit end.
    for (const call of (await calls()).filter(c => c.bus === 17 && c.phase !== 'write')) {
      if (call.phase === 'start') { assert(!busy.has(call.bus), 'same-bus processes overlapped'); busy.add(call.bus); }
      else busy.delete(call.bus);
    }
    assert.equal(busy.size, 0);
    await fs.writeFile(path.join(root, 'drm/card9-DP-1/edid'), Buffer.alloc(0));
    delete config.delay; await save();
    const noEdid = (await manager.collect()).find(d => d.index === 17);
    await noEdid.setVcpFeature(16, 45);
    config.monitors.find(m => m.bus === 17).label = 'DEL:Replacement monitor:'; await save();
    await assert.rejects(noEdid.setVcpFeature(16, 55), /identity changed/);
    await assert.rejects(new DisplayManager({binary: path.join(root, 'missing'), drmRoot: manager.drmRoot}).collect(), /missing/);
    console.log('PASS: real subprocess parsing, raw scales, identity/reorder/disconnect checks, errors, timeout, bounded dial bursts and per-bus serialization. No hardware accessed.');
  } finally { await fs.rm(root, {recursive: true, force: true}); }
}
await main();
