#!/usr/bin/env python3
"""Native public catalog check with fixture plugins, private HOME/XDG/Xvfb and no D-Bus.

Uses real anonymous catalog/session endpoints. No user plugins, accounts, USB,
package downloads or installation. The generated backends only idle.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import select
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = r'''
const pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(fn,label)=>{for(let i=0;i<300;i++){const x=await fn();if(x)return x;await pause(50)}throw Error('Timeout '+label)};
const b=window.deckforge;
if(!(await b.request('snapshot')).simulate)throw Error('Simulation required');
const button=(root,name)=>[...root.querySelectorAll('button')].find(x=>x.textContent.trim()===name);
(await until(()=>button(document,'Preferences'),'preferences')).click();
const dialog=await until(()=>document.querySelector('dialog[open]'),'dialog');
(await until(()=>button(dialog,'Marketplace'),'tab')).click();
const check=await until(()=>button(dialog,'Check plugin updates'),'update control');
const before=await b.request('snapshot');
check.click();
const result=await until(async()=>{const s=await b.request('snapshot');return s.marketplace.updates.checked_at&&!s.marketplace.updates.busy&&s},'catalog result');
const rows=result.marketplace.updates.plugins;
if(rows.length!==3)throw Error('Unexpected inventory '+rows.length);
const obs=rows.find(x=>x.id==='com.elgato.obsstudio'),random=rows.find(x=>x.id==='io.viaduct.generate-random'),local=rows.find(x=>x.id==='org.deckforge.fixture.unlisted');
if(obs?.status!=='update_available'||!obs.url?.startsWith('https://marketplace.elgato.com/product/'))throw Error('OBS mapping/version failed');
if(!['current','update_available'].includes(random?.status))throw Error('Padded version comparison failed');
if(local?.status!=='not_listed'||local.url!==null)throw Error('Unlisted plugin incorrectly matched');
const section=await until(()=>dialog.querySelector('[aria-label="Plugin updates"]'),'update section');
await until(()=>section.textContent.includes('Newer catalog version available')&&section.textContent.includes('No matching Marketplace listing'),'rendered results');
if(button(section,'Install update'))throw Error('Catalog check bypassed review');
if(JSON.stringify(before.plugins.map(p=>[p.id,p.version,p.path]))!==JSON.stringify(result.plugins.map(p=>[p.id,p.version,p.path])))throw Error('Inventory changed');
if(result.marketplace.pending||result.marketplace.review)throw Error('Read-only check staged an install');
section.scrollIntoView({block:'start'});
return {native_control:true,anonymous_catalog:true,rows,read_only:true,account_download:false};
'''

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary',type=Path,default=ROOT/'target/release/deckforge')
    parser.add_argument('--output',type=Path,required=True)
    args=parser.parse_args();binary=args.binary.resolve(strict=True);out=args.output.resolve();out.mkdir(parents=True,exist_ok=True)
    node=shutil.which('node');assert node
    with tempfile.TemporaryDirectory(prefix='deckforge-catalog-native-') as tmp:
        root=Path(tmp);env=os.environ.copy()
        for key in ['HOME','XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_STATE_HOME','XDG_CACHE_HOME','XDG_RUNTIME_DIR']:
            path=root/key;path.mkdir(mode=0o700);env[key]=str(path)
        env.update(DBUS_SESSION_BUS_ADDRESS='unix:path='+str(root/'absent-bus'),NO_AT_BRIDGE='1',GSETTINGS_BACKEND='memory',GDK_BACKEND='x11',DECKFORGE_NODE20=node)
        for key in ['WAYLAND_DISPLAY','AT_SPI_BUS_ADDRESS','DECKFORGE_CAPTURE','DECKFORGE_WEBVIEW_TEST_SCRIPT','DECKFORGE_WEBVIEW_TEST_RESULT']:env.pop(key,None)
        plugins=[];hashes={}
        for identifier,version in [('com.elgato.obsstudio','0.0.0'),('io.viaduct.generate-random','1.3.0.0'),('org.deckforge.fixture.unlisted','1')]:
            plugin=root/(identifier+'.sdPlugin');plugin.mkdir()
            (plugin/'manifest.json').write_text(json.dumps({'UUID':identifier,'Name':'Fixture '+identifier,'Version':version,'CodePath':'idle.mjs','Nodejs':{'Version':'20'},'Actions':[]}))
            (plugin/'idle.mjs').write_text('setInterval(()=>{},1000);\n')
            plugins.extend(['--plugin',str(plugin)])
            for file in plugin.iterdir(): hashes[file]=hashlib.sha256(file.read_bytes()).hexdigest()
        script=root/'probe.js';script.write_text(SCRIPT);report=out/'result.json';report.unlink(missing_ok=True)
        env.update(DECKFORGE_WEBVIEW_TEST_SCRIPT=str(script),DECKFORGE_WEBVIEW_TEST_RESULT=str(report),DECKFORGE_CAPTURE=str(out/'native.png'))
        read,write=os.pipe()
        with (out/'xvfb.log').open('w') as log:
            display=subprocess.Popen([str(ROOT/'target/x11-layouts/tools/usr/bin/Xvfb'),'-displayfd',str(write),'-screen','0','1400x1100x24','-nolisten','tcp','-noreset'],pass_fds=(write,),stdout=log,stderr=log,env=env)
            os.close(write)
            try:
                assert select.select([read],[],[],8)[0];env['DISPLAY']=':'+os.read(read,100).decode().strip();os.close(read)
                with (out/'host.log').open('w') as hostlog:
                    run=subprocess.run([str(binary),'desktop','--simulate','--port','0','--state',str(root/'state'),*plugins],env=env,stdout=hostlog,stderr=hostlog,timeout=40)
                assert run.returncode==0,(out/'host.log').read_text()[-2000:]
                proof=json.loads(report.read_text());assert proof['ok'],proof
                assert all(hashlib.sha256(p.read_bytes()).hexdigest()==h for p,h in hashes.items())
                (out/'proof.json').write_text(json.dumps({'ok':True,'binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'private_home_xdg_xvfb':True,'absent_dbus':True,'real_anonymous_catalog':True,'plugin_files_unchanged':True,'result':proof['result']},indent=2)+'\n')
            finally:
                display.terminate();display.wait(timeout=5)
    print('PASS native Marketplace update check; public catalog, unchanged fixture plugins')

if __name__=='__main__':main()
