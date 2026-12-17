#!/usr/bin/env python3
"""Native clipboard restore preference toggle, delay and restart."""
import argparse,hashlib,json,subprocess,tempfile
from pathlib import Path
from native_editor_interop import cleanup,environment,result

SCRIPT=r'''
const pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(f,label)=>{for(let i=0;i<170;i++){const v=await f();if(v)return v;await pause(30)}throw Error('Timeout: '+label)};
const snapshot=()=>window.deckforge.request('snapshot');
const button=name=>[...document.querySelectorAll('button')].find(b=>b.textContent.trim()===name);
(await until(()=>button('Preferences'),'preferences')).click();
(await until(()=>button('Startup & about'),'startup tab')).click();
const toggle=()=>[...document.querySelectorAll('label')].find(l=>l.textContent.includes('Restore clipboard after Text actions'))?.querySelector('input[type=checkbox]');
await until(toggle,'restore toggle');
if(__PHASE__==='edit'){
 if((await snapshot()).clipboard_restore.enabled)throw Error('New session restore must default off');
 toggle().click();await until(async()=>(await snapshot()).clipboard_restore.enabled,'enabled');
 const input=[...document.querySelectorAll('label.field')].find(l=>l.textContent.includes('Clipboard restore delay'))?.querySelector('input');
 input.focus();Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(input,'450');input.dispatchEvent(new Event('input',{bubbles:true}));input.blur();
 await until(async()=>(await snapshot()).clipboard_restore.delay_ms===450,'delay saved');
}
const state=await snapshot();if(!state.clipboard_restore.enabled||state.clipboard_restore.delay_ms!==450||!toggle().checked)throw Error('Restoration preferences did not persist');
return {phase:__PHASE__,preferences:state.clipboard_restore,actionsExecuted:false};
'''

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,default=Path('target/release/deckforge'));p.add_argument('--output',type=Path,default=Path('target/clipboard-restore/native'));a=p.parse_args();a.output.mkdir(parents=True,exist_ok=True);binary=a.binary.resolve();reports=[]
    with tempfile.TemporaryDirectory(prefix='deckforge-native-restore-') as d:
        root=Path(d)
        for phase in ['edit','restart']:
            script=root/'test.js';script.write_text(SCRIPT.replace('__PHASE__',json.dumps(phase)));proof=root/'proof.json';proof.unlink(missing_ok=True);env=environment(root)
            env.update(DECKFORGE_WEBVIEW_TEST_SCRIPT=str(script),DECKFORGE_WEBVIEW_TEST_RESULT=str(proof),DECKFORGE_CAPTURE=str(a.output.resolve()/(phase+'.png')))
            with (a.output/(phase+'.log')).open('w') as log:
                process=subprocess.Popen([str(binary),'desktop','--simulate','--state',str(root/'state'),'--port','0'],env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
                try:
                    code=process.wait(timeout=30);report=result(proof);assert code==0 and report and report.get('ok'),report;reports.append(report)
                finally:cleanup(process)
    (a.output/'native.json').write_text(json.dumps({'tested_binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'reports':reports,'actions_executed':False,'usb_access':False},indent=2)+'\n')
    print('PASS: native clipboard restore opt-in, delay, save/restart. No clipboard or OS actions executed.')

if __name__=='__main__':main()
