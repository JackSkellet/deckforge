// Prefer the desktop app's matching CLI, then a verified executable on PATH.
import {lstat} from 'node:fs/promises';
import {join,resolve,isAbsolute} from 'node:path';
import {execFile} from 'node:child_process';
import {promisify} from 'node:util';
const execute=promisify(execFile);
let cached;
export async function discover(environment=process.env) {
  const paths=['/usr/lib/chatgpt/resources/codex','/opt/ChatGPT/resources/codex','/opt/Codex/resources/codex'];
  for(const folder of (environment.PATH||'').split(':'))if(isAbsolute(folder))paths.push(join(folder,'codex'));
  for(const candidate of paths) {
    try {
      const file=resolve(candidate), uid=process.getuid();
      let current='/', trusted=true;
      const components=['/',...file.split('/').filter(Boolean)];
      for(const [index, name] of components.entries()) {
        current=join(current,name);
        const info=await lstat(current);
        const leaf=index===components.length-1;
        if(info.isSymbolicLink() || (info.mode&0o022) || ![0,uid].includes(info.uid) ||
           (leaf ? !info.isFile() || !(info.mode&0o111) : !info.isDirectory())) {
          trusted=false;
          break;
        }
      }
      if(!trusted)continue;
      if(cached===file)return file;
      const {stdout}=await execute(file,['--version'],{timeout:3000,killSignal:'SIGKILL',maxBuffer:4096,env:environment});
      if(!/^codex-cli\s+\d+\.\d+/m.test(stdout))continue;
      cached=file;return file;
    }catch{}
  }
  return null;
}
