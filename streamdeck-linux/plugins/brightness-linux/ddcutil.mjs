import {execFile} from 'node:child_process';
import {promises as fs} from 'node:fs';
import path from 'node:path';
import {createHash} from 'node:crypto';

// ddc-node's small used subset. Never load a native addon or Windows FFI.
const queues = new Map();
function enqueue(bus, key, work) {
  let queue = queues.get(bus);
  if (!queue) queues.set(bus, queue = {running: false, pending: new Map()});
  const existing = queue.pending.get(key);
  if (existing) {
    existing.work = work; // Retain only the latest pending value for a feature.
    return existing.promise;
  }
  if (queue.pending.size >= 8) return Promise.reject(new Error('Monitor command queue is full'));
  const item = {work};
  item.promise = new Promise((resolve, reject) => Object.assign(item, {resolve, reject}));
  queue.pending.set(key, item);
  if (!queue.running) {
    queue.running = true;
    void (async () => {
      while (queue.pending.size) {
        const [key, item] = queue.pending.entries().next().value;
        queue.pending.delete(key);
        try { item.resolve(await item.work()); } catch (error) { item.reject(error); }
      }
      queues.delete(bus);
    })();
  }
  return item.promise;
}

// Enqueue each detect behind active bus operations and hold later I/O behind it.
let detectBarrier = Promise.resolve();
const busOperations = new Set();

function exclusiveDetect(work) {
  const result = Promise.allSettled([detectBarrier, ...busOperations]).then(work);
  detectBarrier = result.catch(() => {});
  return result;
}

function busOperation(work) {
  const result = detectBarrier.then(work);
  busOperations.add(result);
  const finished = () => busOperations.delete(result);
  result.then(finished, finished);
  return result;
}

export function parseDetect(output) {
  const displays = [];
  for (const block of output.split(/(?=^Display \d+\s*$|^Invalid display\s*$)/m)) {
    if (!/^Display \d+\s*$/m.test(block)) continue;
    const match = block.match(/^\s*I2C bus:\s*\/dev\/i2c-(\d+)\s*$/m);
    const label = block.match(/^\s*Monitor:\s*(.+)\s*$/m)?.[1]?.trim();
    if (!match || !label) continue;
    const bus = Number(match[1]);
    if (!Number.isInteger(bus) || bus < 0 || bus > 65535 || displays.some(d => d.bus === bus))
      throw new Error('Ambiguous or invalid DDC bus enumeration');
    displays.push({bus, label});
  }
  return displays;
}

export function parseVcp(output, code) {
  const rows = output.trim().split(/\r?\n/).map(row => row.trim()).filter(Boolean);
  const match = rows.length === 1 && rows[0].match(/^VCP ([0-9A-Fa-f]{2}) C (\d+) (\d+)$/);
  if (!match || parseInt(match[1], 16) !== code)
    throw new Error('Monitor returned an unsupported or malformed continuous feature');
  const currentValue = Number(match[2]), maximumValue = Number(match[3]);
  if (!Number.isInteger(currentValue) || !Number.isInteger(maximumValue) || maximumValue < 1 ||
      maximumValue > 65535 || currentValue < 0 || currentValue > maximumValue)
    throw new Error('Monitor returned an invalid feature range');
  return {type: 0, currentValue, maximumValue};
}

function feature(code) {
  if (code !== 16 && code !== 18) throw new Error('Only brightness and contrast are supported');
  return code.toString(16);
}
const hash = value => createHash('sha256').update(value).digest('hex');

export class DisplayManager {
  constructor({binary = process.env.DECKFORGE_BRIGHTNESS_DDCUTIL || '/usr/bin/ddcutil',
               drmRoot = process.env.DECKFORGE_BRIGHTNESS_DRM_ROOT || '/sys/class/drm',
               timeout = 5000} = {}) {
    if (!path.isAbsolute(binary) || !path.isAbsolute(drmRoot)) throw new Error('DDC paths must be absolute');
    this.binary = binary;
    this.drmRoot = drmRoot;
    this.timeout = timeout;
  }

  run(args, timeout = this.timeout) {
    return new Promise((resolve, reject) => {
      execFile(this.binary, ['--noconfig', '--disable-udf', ...args], {
        env: {...process.env, LC_ALL: 'C'}, timeout, killSignal: 'SIGKILL', maxBuffer: 65536,
      }, (error, stdout, stderr) => {
        if (!error) return resolve(stdout);
        let message = 'DDC command failed; check the monitor connection and DDC/CI support';
        if (error.code === 'ENOENT') message = 'ddcutil is missing; install it or set DECKFORGE_BRIGHTNESS_DDCUTIL';
        else if (error.code === 'EACCES' || /permission denied|operation not permitted/i.test(stderr + stdout))
          message = 'DDC access denied; check permissions on the monitor I2C device';
        else if (error.killed || error.signal === 'SIGKILL') message = 'DDC command timed out';
        reject(new Error(message));
      });
    });
  }

  async connectors() {
    const result = [];
    for (const name of await fs.readdir(this.drmRoot)) {
      const match = name.match(/^(card\d+)-(.+)$/);
      if (!match) continue;
      const directory = path.join(this.drmRoot, name);
      try {
        if ((await fs.readFile(path.join(directory, 'status'), 'utf8')).trim() !== 'connected') continue;
        const gpu = await fs.realpath(path.join(this.drmRoot, match[1], 'device'));
        const buses = new Set();
        try {
          const bus = path.basename(await fs.realpath(path.join(directory, 'ddc'))).match(/^i2c-(\d+)$/);
          if (bus) buses.add(Number(bus[1]));
        } catch { /* DisplayPort AUX may instead expose a child I2C device. */ }
        for (const child of await fs.readdir(directory)) {
          const bus = child.match(/^i2c-(\d+)$/);
          if (bus) buses.add(Number(bus[1]));
        }
        const edid = await fs.readFile(path.join(directory, 'edid'));
        if (edid.length && (edid.length < 128 || edid.subarray(0, 8).toString('hex') !== '00ffffffffffff00' ||
            edid.subarray(0, 128).reduce((sum, byte) => sum + byte, 0) % 256 !== 0)) continue;
        result.push({name, connector: `${gpu}:${match[2]}`, buses, edid: edid.subarray(0, 128)});
      } catch { /* Disconnected, unreadable or disappearing connector. */ }
    }
    return result;
  }

  async detect() {
    return enqueue(this.binary + ':detect', 'detect', () => exclusiveDetect(async () =>
      parseDetect(await this.run(['detect', '--brief'], Math.max(this.timeout, 15000)))));
  }

  async collect() {
    return enqueue(this.binary + ':collect', 'collect', async () => {
      const rows = await this.detect(), connectors = await this.connectors(), displays = [];
      for (const row of rows) {
        const matching = connectors.filter(connector => connector.buses.has(row.bus));
        if (matching.length !== 1) continue;
        const connector = matching[0];
        // Multiple valid buses for the same physical connector are ambiguous.
        if (rows.filter(other => connector.buses.has(other.bus)).length !== 1) continue;
        displays.push(new Display(this, row, connector));
      }
      if (rows.length && !displays.length)
        throw new Error('DDC monitors could not be matched to stable DRM connectors');
      return displays;
    });
  }
}

class Display {
  constructor(manager, row, connector) {
    this.manager = manager;
    this.row = row;
    this.connector = connector;
    this.index = row.bus;
    this.backend = 'ddcutil';
    this.edidData = connector.edid;
    this.displayId = 'ddcutil:' + hash(connector.connector + ':' +
      (connector.edid.length ? connector.edid.toString('hex') : row.label));
    const [manufacturer, model, ...serial] = row.label.split(':');
    this.manufacturerId = manufacturer;
    this.modelName = model || 'DDC display';
    this.serialNumber = serial.join(':');
    if (connector.edid.length) {
      this.modelId = connector.edid.readUInt16LE(10);
      this.serial = connector.edid.readUInt32LE(12);
      this.manufactureWeek = connector.edid[16];
      this.manufactureYear = connector.edid[17] + 1990;
    }
  }

  async validate() {
    const matching = (await this.manager.connectors()).filter(c => c.buses.has(this.row.bus));
    if (matching.length !== 1 || matching[0].connector !== this.connector.connector ||
        !matching[0].edid.equals(this.connector.edid))
      throw new Error('Monitor connection changed; wait for monitor discovery before retrying');
    if (!this.edidData.length) {
      const row = (await this.manager.detect()).find(row => row.bus === this.row.bus);
      if (!row || row.label !== this.row.label) throw new Error('Monitor identity changed');
    }
  }

  getVcpFeature(code) {
    const hex = feature(code);
    return enqueue(this.manager.binary + ':' + this.row.bus, this.displayId + ':get:' + code, async () => {
      await this.validate();
      return parseVcp(await busOperation(() => this.manager.run(['getvcp', hex, '--terse', '--bus', String(this.row.bus)])), code);
    });
  }

  setVcpFeature(code, value) {
    const hex = feature(code);
    if (!Number.isInteger(value) || value < 0 || value > 65535)
      return Promise.reject(new Error('Monitor value must be an unsigned 16-bit integer'));
    return enqueue(this.manager.binary + ':' + this.row.bus, this.displayId + ':set:' + code, async () => {
      await this.validate();
      // Check the actual maximum before writing, retaining raw-value semantics.
      const current = parseVcp(await busOperation(() => this.manager.run(['getvcp', hex, '--terse', '--bus', String(this.row.bus)])), code);
      if (value > current.maximumValue) throw new Error('Requested value exceeds the monitor maximum');
      await this.validate();
      await busOperation(() => this.manager.run(['setvcp', hex, String(value), '--bus', String(this.row.bus), '--verify']));
    });
  }
}
