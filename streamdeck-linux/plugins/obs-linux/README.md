# OBS Studio for Linux callback and reconnect repair

This local adaptation preserves the original OBS Studio 3.0.3.31 plugin's 19
action identifiers and inspectors. It repairs two recording callbacks that assign
to the read-only `paused` getter. In the native runtime those assignments throw,
leaving the pause/resume promises unresolved even though OBS events can update
the key independently. Both callbacks now update `_paused`, as the getter expects.

Patch version 2 also resets stale connection attempts when OBS launches, caps the
retry wait at two seconds and keeps only one scheduled retry. A late OBS launch
therefore does not inherit an indefinitely growing wait. The expired timer handle
still enables the original reconnect-after-close path. Cancelling a scheduled
retry no longer leaves an older duplicate queued.

Install from an authenticated original package:

```sh
python scripts/patch-obs-linux.py /path/to/com.elgato.obsstudio.sdPlugin --reference-app /path/to/reference-app
```

The installer authenticates the original manifest and required file hashes,
checks the exact accessor/callback layout, stages the replacement, and keeps the
complete original in the sibling `plugin-backups` directory. The derivative is
explicitly named **OBS Studio for Linux**. Its manifest and locale labels change;
original package integrity metadata is removed only from this local derivative.
General host package verification is unchanged. A marker records original and
patched source hashes. Repeating the same installation is a no-op; unfamiliar or
modified layouts are refused. Upgrading the version 1 callback repair additionally
requires `--original-plugin /path/to/authenticated/original/backup`. The installer
authenticates that original and verifies the existing callback repair, untouched
connection sources and derivative manifest before staging version 2. Fresh and
upgraded installs produce identical derivatives. The complete predecessor is
retained for rollback. Existing profile settings are not changed.

Restart the plugin or reopen Deckforge to activate the installed files. To roll
back, stop the plugin, move the adaptation aside, restore the complete backup at
the original plugin path, then restart it. The native OBS bridge is separate and
is unchanged by this repair.

`tests/obs_linux_callbacks.cjs ORIGINAL PATCHED` reproduces both original thrown
assignments/unresolved promises and verifies the repaired state, notifications and
resolved replies. `tests/obs_bridge_interop.py --vendor PATH --reference-app PATH`
also exercises the actual plugin in native WebKit against private OBS, Xvfb and
an isolated network namespace. The latest receipt is
`target/plugin-compatibility/obs-stream-studio/proof.json`; callback, static-analysis
and installation receipts are in `target/plugin-compatibility/obs-callbacks/`.

Verified controls include scene/source/audio, recording pause/resume/stop, replay,
media play/pause, filters, private RTMP streaming, studio/preview/program selection,
transitions, screenshots, guarded recording presses, profile/collection switching
and named chapter markers in Hybrid MP4. A dedicated v4l2loopback device also
passes Virtual Camera start/stop and real frame capture with physical cameras hidden. Encoded outputs, chapter metadata and
nonblank screenshot/stream pixels are checked. This does not establish all action
variants, Flatpak, live service accounts or physical deck acceptance. See
[OBS bridge documentation](../../docs/OBS_BRIDGE.md).

## Reconnect verification, 16 October 2026

`tests/obs_linux_reconnect.cjs` evaluates the actual classes with a controlled
clock. The original schedules 10,250 ms after 40 failed attempts and can retain two
retry timers; cancelling only removes the latest. Version2 schedules at most 2,000 ms,
resets to 250 ms on launch, retains one timer and cancels that pending timer cleanly.

`tests/obs_reconnect_interop.py` loads the actual plugin in Deckforge's hidden
WebKit runtime, including its original worker-backed timers. Private loopback SDK
and `streamdeck-obs` servers complete the plugin's version/loaded handshake. With
40 seeded stale retries, launch-to-connected fell from 10,707 ms to 706 ms. A forced
socket loss with 40 seeded retries reconnected in 2,454 ms, including the port and
open-handshake delays. These are isolated measurements, not promises about OBS
startup duration. No live OBS scenes, service accounts or user settings are used.

`tests/obs_linux_patch.py` verifies authenticated fresh/upgrade equivalence,
idempotence, modified-source refusal and original-tree preservation. The recording
callback regression also passes. Evidence: `target/obs-reconnect/`.
