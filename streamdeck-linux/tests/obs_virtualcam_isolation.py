#!/usr/bin/env python3
"""Validate private video-device exposure without loading a driver or using a camera."""
import json,os,subprocess,sys,tempfile
from pathlib import Path
from contextlib import ExitStack
from obs_bridge_interop import isolate_video_device

project=Path(__file__).resolve().parents[1]
if '--inside' in sys.argv:
 with tempfile.TemporaryDirectory(prefix='obs-dev-isolation-') as directory,ExitStack() as cleanup:
  isolate_video_device(Path(directory),Path('/dev/null'),cleanup,name='video77')
  assert [p.name for p in Path('/dev').glob('video*')]==['video77']
  assert Path('/dev/null').is_char_device() and Path('/dev/video77').is_char_device()
  fd=os.open('/dev/video77',os.O_RDWR);os.close(fd)
else:
 before=sorted(str(p) for p in Path('/dev').glob('video*'));loaded=Path('/sys/module/v4l2loopback').exists()
 env=os.environ.copy()
 for kind in ['user','mnt']:env['DECKFORGE_OBS_PARENT_'+kind.upper()]=os.readlink('/proc/self/ns/'+kind)
 # The helper refuses to act in this process's existing namespace.
 os.environ.update({k:v for k,v in env.items() if k.startswith('DECKFORGE_OBS_PARENT_')})
 with tempfile.TemporaryDirectory(prefix='obs-dev-guard-') as directory,ExitStack() as cleanup:
  try:isolate_video_device(Path(directory),Path('/dev/null'),cleanup,name='video77')
  except AssertionError as error:assert 'Private user/mount' in str(error)
  else:raise AssertionError('Isolation helper accepted the parent namespace')
 subprocess.run(['unshare','--user','--map-root-user','--mount',sys.executable,str(Path(__file__).resolve()),'--inside'],env=env,check=True)
 assert before==sorted(str(p) for p in Path('/dev').glob('video*'))
 assert loaded==Path('/sys/module/v4l2loopback').exists()
 output=project/'target/plugin-compatibility/obs-virtualcam';output.mkdir(parents=True,exist_ok=True)
 (output/'isolation-proof.json').write_text(json.dumps({'private_user_and_mount_namespaces':True,'parent_namespace_guard':True,'only_test_video_alias_exposed':True,'character_device_bind_opened':True,'parent_devices_and_module_state_unchanged':True,'source_device':'/dev/null','actual_camera_frames_tested':False},indent=2)+'\n')
 print('PASS: mount isolation/cleanup and parent guard; no camera or module touched.')
