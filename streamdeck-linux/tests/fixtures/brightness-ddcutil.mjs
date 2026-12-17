#!/usr/bin/node
// Process-level DDC fixture. Never opens /dev/i2c or real sysfs.
import fs from 'node:fs';
import path from 'node:path';
const root = process.env.DECKFORGE_DDC_FIXTURE;
if (!root || !fs.existsSync(path.join(root, 'owned-fixture'))) throw Error('Missing private DDC fixture');
const config = JSON.parse(fs.readFileSync(path.join(root, 'config.json')));
const args = process.argv.slice(2);
if (args.shift() !== '--noconfig' || args.shift() !== '--disable-udf' || process.env.LC_ALL !== 'C')
  throw Error('DDC safety arguments or locale missing');
const command = args[0], bus = args.includes('--bus') ? Number(args[args.indexOf('--bus') + 1]) : null;
const log = (phase, extra = {}) => fs.appendFileSync(path.join(root, 'calls.jsonl'), JSON.stringify({phase, command, bus, args, pid: process.pid, ...extra}) + '\n');
log('start');
try {
  if (config.delay) await new Promise(resolve => setTimeout(resolve, config.delay));
  if (config.failure) {
    process.stderr.write(config.failure);
    process.exitCode = 1;
  } else if (command === 'detect') {
    console.log(config.detectOutput ?? config.monitors.map((m, i) => `Display ${i + 1}\n  I2C bus: /dev/i2c-${m.bus}\n  Monitor: ${m.label}`).join('\n\n'));
  } else {
    const monitor = config.monitors.find(m => m.bus === bus);
    if (!monitor) throw Error('Fixture monitor disconnected');
    const code = args[1];
    if (!['10', '12'].includes(code)) throw Error('VCP code must be hexadecimal 10 or 12');
    const current = path.join(root, `${bus}-${code}.txt`);
    if (command === 'getvcp') {
      if (!args.includes('--terse')) throw Error('Expected terse VCP output');
      const value = fs.existsSync(current) ? Number(fs.readFileSync(current)) : monitor.current[code];
      console.log(config.vcpOutput ?? `VCP ${code} C ${value} ${monitor.maximum[code]}`);
    } else if (command === 'setvcp') {
      if (!args.includes('--verify')) throw Error('Expected verified writes');
      const value = Number(args[2]);
      if (!Number.isInteger(value) || value < 0 || value > monitor.maximum[code]) throw Error('Invalid raw write');
      fs.writeFileSync(current, String(value));
      log('write', {value, code});
    } else throw Error('Unexpected fixture command');
  }
} finally { log('end'); }
