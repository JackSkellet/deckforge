#!/usr/bin/env python3
"""Production clipboard restore under a private, PID-checked Xvfb server."""
import argparse,json,os,select,subprocess,tempfile,hashlib
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--test-binary',type=Path,required=True)
p.add_argument('--output',type=Path,default=Path('target/clipboard-restore/x11'))
p.add_argument('--xvfb',type=Path,default=Path('target/x11-layouts/tools/usr/bin/Xvfb'))
a=p.parse_args();a.output.mkdir(parents=True,exist_ok=True)
with tempfile.TemporaryDirectory(prefix='deckforge-x11-clipboard-') as d:
 root=Path(d);(root/'runtime').mkdir(mode=0o700);(root/'auth').touch();env=os.environ.copy()
 for key in ['DISPLAY','WAYLAND_DISPLAY','WAYLAND_SOCKET']:env.pop(key,None)
 env.update(XDG_RUNTIME_DIR=str(root/'runtime'),XAUTHORITY=str(root/'auth'),DECKFORGE_PRIVATE_X11_CLIPBOARD=d)
 read,write=os.pipe()
 with (a.output/'xvfb.log').open('w') as log:
  server=subprocess.Popen([str(a.xvfb.resolve()),'-displayfd',str(write),'-screen','0','800x600x24','-nolisten','tcp','-noreset','-ac'],pass_fds=(write,),env=env,stdout=log,stderr=log)
  os.close(write)
  try:
   assert select.select([read],[],[],5)[0],'Xvfb startup timed out'
   number=os.read(read,100).decode().strip();assert number.isdigit();os.close(read)
   env.update(DISPLAY=':'+number,DECKFORGE_PRIVATE_X11_PID=str(server.pid))
   result=subprocess.run([str(a.test_binary.resolve()),'private_x11_clipboard_restore','--ignored','--nocapture'],env=env,capture_output=True,text=True,timeout=20)
   (a.output/'worker.log').write_text(result.stdout+'\n'+result.stderr)
   assert result.returncode==0,result.stdout+result.stderr
   proof=json.loads((root/'proof.json').read_text());proof['binary_sha256']=hashlib.sha256(a.test_binary.read_bytes()).hexdigest();(a.output/'proof.json').write_text(json.dumps(proof,indent=2)+'\n')
  finally:server.terminate();server.wait(timeout=5)
print('PASS: production X11 full-format restoration, INCR transfers, queue ownership and external-copy protection.')
