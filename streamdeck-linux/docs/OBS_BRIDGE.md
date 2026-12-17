# Plugin setup and native Linux OBS

Open **Plugins > Configure** beside a plugin. Choose a settings page if the
plugin supplies more than one, then **Open plugin settings**. This uses the
plugin's own property inspector and works before assigning a key.

Shared settings, including authentication saved with the Stream Deck global
settings API, persist normally. The setup action exists only while its window is
open. Its action-specific settings are temporary. Configure an assigned key to
save selections such as its OBS scene. Setup never inserts a key or sends a key
press, and render/feedback messages for the temporary context never reach hardware.
Plugins can also save their own private data as usual. A plugin without a property
inspector has no setup page to open. This does not make Windows/macOS executables
Linux-compatible.

## OBS

The Elgato OBS Studio plugin uses the `streamdeck-obs` protocol and an OBS-side
module. OBS's standard WebSocket server on port 4455 is a different protocol.
The Plugins row's Connected label means the plugin has registered with Deckforge;
it does not indicate an OBS connection. Deckforge maps this plugin's declared
`obs64.exe` and `com.obsproject.obs-studio` subscriptions to the native `obs`
executable, so it receives the launch event needed to start connecting. Explicit
user mappings, including an empty mapping, take precedence. For a custom OBS
executable, edit the plugin's **Monitored applications** mappings.

For native OBS, open **Plugins > OBS Studio > Configure > Install OBS bridge**.
Fully quit and reopen OBS when convenient, then use **Check OBS connection**.
Installation never starts, stops, restarts or changes scenes in OBS. The check
performs a read-only version exchange with the bridge over loopback.
The bridge itself provides scene, source, audio, recording, streaming and other
OBS operations to the existing Elgato plugin. Isolated integration tests verify connection, scene enumeration/switching,
source visibility, mute, absolute volume and dB adjustment. A configured profile
runs the unchanged official plugin through real host key/dial events: visibility,
mute, dial volume and dial mute change private OBS state, and OBS changes update
the deck feedback. Every changed fixture value is restored. This does not cover
every OBS action, live output, Flatpak or physical device control. Recording,
replay, media and filter checks are described below.

The native module installs per user under
`$XDG_CONFIG_HOME/obs-studio/plugins/StreamDeckPlugin`, defaulting to
`~/.config/obs-studio/plugins/StreamDeckPlugin`. Pre-existing unmanaged or modified
installations are preserved. Reinstalling the same managed build is harmless.
A different installed build is left untouched and reported for manual removal.
Remove only this directory to uninstall this bridge while OBS is closed.

Flatpak OBS needs a bridge built for its runtime. The native installer does not
modify it. The [Linux bridge project](https://github.com/LinuxGamesTV/streamdeck-obs-linux-plugin2)
provides a separate Flatpak route; it has not been validated here.

## Building and distribution

Requirements: Git, CMake, Ninja, a C++17 compiler, native OBS development headers
and CMake packages, and Qt6 Core/Widgets development files.

```sh
python scripts/build-obs-bridge.py
python scripts/install-desktop.py --binary target/release/deckforge --without-bundled-plugins
```

The first command builds `target/release/obs-bridge`. The desktop installer stages
that package under the user's Deckforge data directory, making **Install OBS
bridge** available. For a command-line install/check, use `deckforge obs-bridge
--install` or `deckforge obs-bridge`. Neither starts OBS.

To include it in a distribution, pass `--with-obs-bridge` to
`scripts/build-distribution.py`. It is optional because OBS/Qt ABI compatibility
is distribution-dependent; rebuild against the destination's native OBS/Qt when
needed. Compilation here used OBS 32.2.1 and Qt 6.12 on x86_64 Linux.

The module is built from [Elgato's GPL-3.0-or-later source](https://github.com/elgatosf/streamdeck-obs-plugin2)
at commit `fcddcde567bdeafd235829d4fe8519894b158e29`, version 5.5.4.
The Linux CMake wrapper in `scripts/obs-bridge` replaces missing upstream build
files and adjusts the optional frontend-library probe to `libobs-frontend-api.so`.
All other source and protocol handlers are upstream. The upstream checkout is
kept clean; the adjusted translation unit is generated in the build directory.
The bridge package carries its licenses, pinned build metadata, checksum, and
complete corresponding source including submodules and the Linux build wrapper.
The main Deckforge host remains separately licensed under MIT.

## Validation

`tests/plugin_setup_interop.py` exercises real native HTML plugin/inspector
helpers, bidirectional messages, global persistence and temporary settings with
no assigned keys. `tests/obs_bridge_interop.py` uses private OBS configuration,
Xvfb and an isolated network namespace. It runs the selected OBS
plugin's JavaScript protocol classes with browser-compatible Node
WebSocket events and ordinary Node timers. It also checks Deckforge's bridge
status request. The optional `--reference-app PATH` argument also runs the installed protected
OBS plugin and opens its original Scene inspector through the real Plugins menu,
using only an empty temporary Deckforge session. The reference is read through
the normal authenticated manifest reader. This does not validate account login
for unrelated plugins.

Run the OBS test with `python tests/obs_bridge_interop.py`; it requires Linux user
and network namespaces, `ip`, native OBS, Node with `--experimental-websocket`,
the built bridge and the installed OBS plugin's source files. Its Xvfb executable
comes from `target/x11-layouts/tools/usr/bin/Xvfb`, as used by the native drag tests.
No connection to the user's running OBS instance is possible inside that network
namespace. The test changes and restores only its generated private sources, scenes and outputs.

## Action compatibility checkpoint, 15 October 2026

`target/plugin-compatibility/obs-actions/proof.json` records the extended test.
The fixture creates a color source and a generated silent WAV source, disables
physical audio devices/mixes, and runs in its own network namespace and Xvfb.
It imports a two-state key profile with the original action identifiers and
settings. The unchanged protected plugin runs in its normal native HTML helper.
A separate protocol client observes actual OBS state after each simulated input.
The native Plugins > Configure and original inspector check remains included.

The original OBS plugin's IAction class leaves its didReceiveSettings listener
commented out. Use **Plugin settings** for live edits; a saved configured profile
is also read on activation. A direct edit in Deckforge's generic settings form
alone is not evidence that this plugin consumed the change.

The fixture now waits for the mapped OBS main window, not only the early
Startup complete log. OBS can still be initializing ingest services at that log.
Vendor RPC timeout callbacks contain two undefined values; the test rejects
that response rather than treating it as success. Scene checks wait for the
transition-stopped event before requesting the next scene. These are test
corrections; no production bridge or plugin files changed in this checkpoint.

Streaming, screenshots, chapter markers, studio transitions, hotkeys and other
unexercised actions remain open. Recording/replay and selected media/filter modes
now have the additional acceptance evidence below. The native editor's restriction on arbitrary
WebSocket connections remains intact; action tests use the explicitly enabled
diagnostics controller in a separate simulated host.

## Recording, replay, media and filters, 15 October 2026

The unchanged original plugin now passes actual host-input checks for:

- Recording start, pause, resume and stop, with matching key-state feedback.
- Replay-buffer start, save and stop, with matching key-state feedback.
- A local media source's play/pause toggle and feedback.
- Enabling/disabling an existing source filter and feedback.

The fixture uses a generated silent WAV, a color source and a gain filter. It
selects software x264 recording and a two-second replay buffer in a private OBS
profile. Both outputs are temporary MKV files; ffprobe verifies nonempty encoded
640×360 video with a positive duration. Successful output files and their hashes
are retained under `target/plugin-compatibility/obs-output-actions/media/` and
`proof.json`. The existing scene/visibility/audio checks remain in the same run.

This is real OBS and real plugin code with simulated deck inputs. All network
traffic stays in the private namespace, physical audio devices/mixes are disabled,
and no live OBS scenes, recordings, streams or settings are changed. No production
bridge/plugin patch was required for the verified controls.

Fixture corrections are recorded separately from compatibility defects. OBS32.2.1
uses `user.ini` General/FirstRun=true to mean the first-run wizard has completed;
false opens the wizard and blocks output start. This was confirmed with a private
window capture and the [versioned OBS startup source](https://github.com/obsproject/obs-studio/blob/32.2.1/frontend/widgets/OBSBasic.cpp).
The fixture waits for a complete newline-terminated Xvfb display announcement,
and closes its completed native setup editor before the action phase.

Streaming, virtual-camera operation, other media modes, long-press behavior,
Multi Action variants and physical controls still require their own checks.
The recording test covers ordinary presses with longpress=false. Filter state
is verified; audible DSP processing is outside that check.


## Streaming, studio controls and recording callbacks, 15 October 2026

The latest fixture runs the explicitly labeled local **OBS Studio for Linux**
adaptation. It adds verified stream start/stop against an FFmpeg RTMP receiver
inside the private network namespace, studio toggling, independent preview/program
selection, transition selection and execution, a nonblank 640×360 screenshot,
and guarded recording short-press cancellation/long-press start and stop. Earlier
source/audio/recording/replay/media/filter checks also pass. Retained recording,
replay and streamed files pass ffprobe; a decoded stream frame has nonblank pixels.
The private receiver exits successfully. Its demuxer logs an input/output warning
when OBS disconnects, but the captured FLV decodes correctly.

This expanded run exposed a defect in the original recording client: pause and
resume callbacks write to the read-only `paused` getter. The RPC dispatcher catches
the exceptions, leaving promises pending; independent OBS events had allowed the
previous action tests to pass. The [local repair](../plugins/obs-linux/README.md)
changes both writes to `_paused`. A focused replay demonstrates the original
failure and repaired completion. The native integration also rejects callback
exceptions in logs and passes with the repair. Previous unchanged-plugin receipts
remain valid for their observed state changes, but did not establish callback
completion. No bridge rebuild was required.

The adaptation preserves all 19 action UUIDs and settings. Its source hash is
`a0e0637fa953092a9c807e5a916270e3b54fa03f4a244a2d2c7a5688b19e4e3c`.
Original authenticated source hash:
`5da42f49e85224c3fd5145e718df36e2e3b595eb70b83efa8914b8c27a627c25`.
Installed backup: `plugin-backups/obs-20261015T190204395089Z`.
Private state bytes/modes were preserved and running applications were not
restarted. Restart the plugin or reopen Deckforge for activation.

Receipts: `target/plugin-compatibility/obs-stream-studio/proof.json` and
`target/plugin-compatibility/obs-callbacks/`. The completed run's provenance labels
were corrected afterward to identify the adaptation; acceptance results were
unchanged. Future runs record source identity directly. REA's inert JavaScript
analysis is retained as a compact summary with explicit incomplete-graph limits;
the concrete defect is established by source and runtime callback replay.

The fixture waits for completed transitions and rendered frames before screenshot
capture, avoiding a blank-frame timing race. All sources, profiles, credentials,
output destinations and networking are private. Chapter controls, additional media
and Multi Action variants, virtual-camera dependencies, Flatpak and physical input
still need separate acceptance checks.


## Profile/collection switching and chapters, 15 October 2026

The expanded private fixture verifies the original Profile and Scene Collection
keys, their active-state feedback, and restoration of the starting choices. A
second private OBS profile uses Hybrid MP4. Recording starts through the original
Record action; two Chapter Marker presses create auto-numbered names. The chapter
key is enabled while recording and disabled after stop.

The retained MP4 contains `Fixture chapter 1` at 0.500 seconds and `Fixture chapter 2`
at 1.100 seconds, in a 1.813-second video. ffprobe checks both names, strictly
increasing timestamps within the recording, and the encoded 640×360 video stream.
This exercises the native bridge's optional chapter API through real plugin input,
not just a successful RPC reply. The installed bridge and local callback repair
needed no further changes. Existing controls pass in the same run.

Receipt and encoded files: `target/plugin-compatibility/obs-chapters/`. The chapter
file is `media/Fixture-2026-10-15-21-28-31.mp4`, SHA-256
`9a5311ea8b8fb4308c9c12224ec0bd6af0f2cc723407a82af3b774e961e979c9`.
Profiles, collections, media and network are all private; user OBS was untouched.
The output format follows [OBS's chapter-capable Hybrid MP4 contract](https://obsproject.com/kb/hybrid-mp4).

Remaining OBS acceptance includes additional media and Multi Action variants,
virtual-camera dependencies, Flatpak and physical controls. Profile/collection
rename, removal and active-output rejection paths have not been established by
this switch-and-restore check. The fixture does not test chapters in split files,
replay buffers, other muxers or other OBS versions.


## Media modes and explicit Multi Action states, 15 October 2026

The private source is now a generated 60-second silent WAV. An additional imported
profile verifies Play/Stop, Play/Restart and Stop-only behavior alongside the
existing Play/Pause check. Restart resets an advancing media position; repeating
Stop-only leaves playback stopped. Count-up and countdown titles render in the
original format, and the count-up title advances.

Four Multi Action keys wrap the original media action with OverrideState 0/1/2/3.
The fixture verifies Play, Pause, Stop and Restart against actual OBS state.
Repeated Play and Pause preserve the requested state; Restart resets position.
Each repeat waits until the host's `multi_runs` array is empty, so it cannot pass
merely by cancelling an unfinished sequence. This corrects an early test draft
that looked for a nonexistent top-level `multi_running` field. The corrected full
fixture was rerun and passed. No production implementation changed.

Receipt: `target/plugin-compatibility/obs-media/proof.json`. Previous control and
encoded-output checks remain in this run. No live media, audio device, OBS account,
network destination or physical deck was used. This covers the media action's
Multi Action state meanings, not every other OBS action's sequence behavior,
playlist navigation, long-duration timer boundaries or visible video-source
rendering. Virtual-camera/Flatpak/physical checks remain separate.


## Virtual Camera output, 15 October 2026

The installed v4l2loopback0.15.4 module matched kernel7.3.0-rc6-2-cachyos-rc but
was initially unloaded. The user loaded a dedicated device77 labelled
`Deckforge test camera` after the noninteractive sudo check required a password.
No module/package or boot configuration was installed or changed by the fixture.

`tests/obs_bridge_interop.py --virtualcam-device /dev/video77 --reference-app PATH`
now supports real Virtual Camera acceptance. Preflight requires the explicit test
label, a virtual character device, read/write access and no detected consumer.
The fixture creates private user/mount/network namespaces and exposes only that
video device in its private `/dev`. Physical cameras are hidden. A private pkexec
guard prevents the fixture from loading a driver or opening a privilege prompt
if the module disappears. It starts and stops the original Virtual Camera action,
checks its key feedback, and captures a real frame through FFmpeg/V4L2.

The run passed on native OBS32.2.1 and the installed bridge. The640×360 frame
matches the generated program's red rectangle/black background; no physical
camera is opened. Exact color equality with the separate RTMP decode is not
claimed: sampled RGB values differed by up to13 levels. This check establishes
frame flow and spatial content, not colorimetry equivalence. Output frame SHA-256:
`2e31d8a624786aaad63e1ec10aa6faccd1c27c6e2c79829f1f83bf3117dbd293`.

Receipts: `target/plugin-compatibility/obs-virtualcam/`. Postflight found no process
using device77 and the original four physical video nodes unchanged. The camera
output is stopped; the user-loaded driver/device remain available for this boot.
No live OBS session was contacted and no production plugin/bridge fix was needed.

`tests/obs_virtualcam_isolation.py` separately verifies the mount guard, character
binds and cleanup with `/dev/null` as a synthetic video alias; that isolation test
alone is not evidence of actual camera frames. The real-output receipt above is.
The Linux dependency matches the [OBS troubleshooting guide](https://obsproject.com/kb/virtual-camera-troubleshooting)
and the [versioned native output source](https://github.com/obsproject/obs-studio/blob/32.2.1/plugins/linux-v4l2/v4l2-output.c).
Other loopback versions, busy/removed devices, Flatpak, downstream camera apps and
physical deck input remain separate acceptance cases.

## Plugin reconnect waits, 16 October 2026

The Linux OBS adaptation now bounds its retry wait to 2 seconds, resets stale retry
history on `applicationDidLaunch`, and replaces any previously scheduled retry.
This fixes long `Waiting for OBS` delays after repeated failures and ensures
cancelling a scheduled retry removes it. Original port probing, loaded/version
handshake and reconnect after socket close remain in use. The19 action IDs and
pause/resume repair are preserved.

The native bridge connection check, Deckforge plugin registration and the OBS
plugin's own WebSocket connection are separate states. A healthy bridge or a
registered plugin alone does not prove that the inspector has connected to OBS.
The new test observes the actual plugin's completed connection through hidden
WebKit and its original worker timers, in a private network/home/Xvfb setup.
40 seeded failures reproduce 10,707 ms before and 706 ms after an OBS launch event;
forced socket loss reconnects in 2,454 ms. No live OBS process is restarted.

Installation uses an authenticated original package, guarded version 1→2 upgrade,
full predecessor backup and source-hash receipt. Profile/credential files remain
unchanged. Restart the OBS plugin or Deckforge to activate the files. See the
[adaptation and test details](../plugins/obs-linux/README.md#reconnect-verification-16-october-2026).
