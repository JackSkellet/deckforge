import {promises as fs} from 'node:fs';
import path from 'node:path';
import {execFile} from 'node:child_process';

const candidates = [
  '/usr/lib/chatgpt/resources/codex',
  '/opt/ChatGPT/resources/codex',
  '/opt/chatgpt/resources/codex',
];

// Choose a desktop-associated CLI, never whichever unrelated command is on PATH.
// An explicit path supports alternate installs and private integration fixtures.
export async function discoverLinuxCli(env = process.env) {
  const override = env.CODEX_STREAM_DECK_LINUX_CLI;
  const paths = override ? [override] : candidates;
  let reason = 'not-found', count = 0;
  for (const executable of paths) {
    count++;
    try {
      if (!path.isAbsolute(executable) || !(await trustedExecutable(executable))) {
        reason = 'untrusted';
        continue;
      }
      await version(executable);
      return {path: executable, reason: 'selected', candidateCount: count, matchCount: 1};
    } catch (error) {
      reason = error.code === 'ENOENT' ? 'not-found' : 'untrusted';
    }
  }
  return {path: null, reason, candidateCount: count, matchCount: 0};
}

export async function trustedExecutable(executable) {
  if (!path.isAbsolute(executable) || typeof process.getuid !== 'function') return false;
  const uid = process.getuid();
  const rootUid = (await fs.lstat('/')).uid;
  let current = path.normalize(executable), first = true;
  while (true) {
    const stat = await fs.lstat(current);
    // In a user namespace the real root owner can be represented as an unmapped
    // UID. Admit only the exact filesystem anchors, never arbitrary directories
    // with that UID. Normal desktop ownership checks are unchanged.
    const rootAnchor = (current === '/' || current === '/tmp') && stat.uid === rootUid;
    if (stat.isSymbolicLink() || (!rootAnchor && ![0, uid].includes(stat.uid))) return false;
    if (first) {
      if (!stat.isFile() || !(stat.mode & 0o111) || (stat.mode & 0o022)) return false;
    } else {
      if (!stat.isDirectory()) return false;
      // Root-owned sticky directories allow private owned fixtures under /tmp.
      if ((stat.mode & 0o022) && !((stat.uid === 0 || rootAnchor) && (stat.mode & 0o1000))) return false;
    }
    if (current === path.dirname(current)) return true;
    current = path.dirname(current);
    first = false;
  }
}

function version(executable) {
  return new Promise((resolve, reject) => {
    execFile(executable, ['--version'], {
      timeout: 2000, killSignal: 'SIGKILL', maxBuffer: 4096, env: {...process.env, LC_ALL: 'C'},
    }, (error, stdout) => {
      if (error) reject(error);
      else if (!/^codex(?:-cli)? \d+\.\d+/m.test(stdout)) reject(new Error('Not a Codex CLI'));
      else resolve();
    });
  });
}
