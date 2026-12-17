// Linux process observation for a local Steam Hub derivative. No Steam actions are sent.
import { open, readdir, readFile, readlink, stat } from 'node:fs/promises';
import { constants } from 'node:fs';
import path from 'node:path';

const appId = /^[1-9][0-9]{0,9}$/;
const stamp = text => {
  const fields = text.slice(text.lastIndexOf(')') + 2).trim().split(/\s+/);
  return fields[0] === 'Z' || fields[0] === 'X' ? undefined : fields[19];
};
async function environment(file) {
  const handle = await open(file, constants.O_RDONLY | constants.O_NOFOLLOW);
  try {
    const bytes = Buffer.alloc(128 * 1024 + 1);
    const { bytesRead } = await handle.read(bytes, 0, bytes.length, 0);
    if (bytesRead === bytes.length) return undefined;
    // Retain only these two non-secret identifiers. Never log the environment.
    const matches = new Map();
    for (const field of bytes.subarray(0, bytesRead).toString('utf8').split('\0')) {
      const separator = field.indexOf('=');
      const name = field.slice(0, separator);
      if (name === 'SteamAppId' || name === 'SteamGameId') matches.set(name, field.slice(separator + 1));
    }
    const id = matches.get('SteamAppId') ?? matches.get('SteamGameId');
    return appId.test(id ?? '') ? id : undefined;
  } finally { await handle.close(); }
}

export class SteamLinuxState {
  constructor({ procRoot = '/proc', uid = process.getuid(), cacheMs = 2000 } = {}) {
    this.procRoot = procRoot; this.uid = uid; this.cacheMs = cacheMs;
  }
  async snapshot() {
    if (this.cached && Date.now() - this.cached.at < this.cacheMs) return this.cached;
    if (this.pending) return this.pending;
    this.pending = this.scan().then(value => (this.cached = value)).finally(() => { this.pending = undefined; });
    return this.pending;
  }
  async scan() {
    const entries = (await readdir(this.procRoot)).filter(name => /^[1-9][0-9]*$/.test(name));
    if (entries.length > 32768) throw new Error('Steam process inventory exceeds limit');
    const states = new Map(); let steamRunning = false; let index = 0;
    const inspect = async () => {
      while (index < entries.length) {
        const directory = path.join(this.procRoot, entries[index++]);
        try {
          if ((await stat(directory)).uid !== this.uid) continue;
          const before = stamp(await readFile(path.join(directory, 'stat'), 'utf8'));
          if (!before) continue;
          const executable = path.basename((await readlink(path.join(directory, 'exe'))).replace(/ \(deleted\)$/, ''));
          const id = await environment(path.join(directory, 'environ')).catch(error => {
            if (error.code !== 'EIO' && error.code !== 'EINVAL') throw error;
          });
          const after = stamp(await readFile(path.join(directory, 'stat'), 'utf8'));
          if (before !== after) continue;
          if (executable === 'steam') steamRunning = true;
          if (id) states.set(id, { running: true, updating: false });
        } catch (error) {
          // Exited, inaccessible or sandboxed processes do not expose reliable state.
          if (!['ENOENT', 'EACCES', 'EPERM', 'ESRCH', 'ELOOP'].includes(error.code)) throw error;
        }
      }
    };
    await Promise.all(Array.from({ length: Math.min(8, entries.length) }, inspect));
    return { states, steamRunning, at: Date.now() };
  }
  async states(readManifests) {
    const snapshot = await this.snapshot();
    const states = new Map(snapshot.states);
    // Manifests can retain update flags after Steam exits. Require a live client.
    // UpdateRequired/UpdateStarted alone also describe queued or paused work.
    if (snapshot.steamRunning && readManifests) {
      for (const { appId: id, flags } of await readManifests()) {
        if (!appId.test(id ?? '') || !Number.isInteger(flags) || flags < 0 || flags > 0xffffffff) continue;
        if ((flags & 256) && !(flags & 512)) {
          states.set(id, { running: states.get(id)?.running ?? false, updating: true });
        }
      }
    }
    return states;
  }
  async running() { return (await this.snapshot()).steamRunning; }
}
export const steamLinux = new SteamLinuxState();
