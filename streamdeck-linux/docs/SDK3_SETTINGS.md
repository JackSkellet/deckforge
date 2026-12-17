# SDK 3 settings compatibility

Elgato's [SDK 3 upgrade guide](https://docs.elgato.com/streamdeck/sdk/releases/upgrading/v3/)
changes the default settings-event lifecycle. Settings reads should resolve
without firing change callbacks; inspector writes should fire them. This relies
on message IDs and requires Stream Deck 7.1 or later. The npm package version and
manifest SDKVersion are different: this fixture uses SDK 3.0.0 with SDKVersion 2.

`tests/sdk3_settings_interop.py` runs two generated plugins importing the unchanged
published SDK. Both connect to the real host. Native WebKit inspectors write
action and global settings through their separate registration identities.

The passing fixture covers:

- Concurrent action/global reads and twelve distinct global reply IDs per plugin.
- Independent nested objects returned from the SDK's action-settings cache.
- No settings-change callbacks from reads or plugin writes.
- One action/global callback for each inspector write, with the expected values.
- Separate global settings for two plugins, preserved after host restart.

The action cache is cleared once before concurrent reads to exercise the wire
request. This is test orchestration; the SDK implementation is unchanged. The
receipt records source-file hashes before/after, the dependency lock, SDK
integrity, host binary and observed event counts. Receipt directory:
`target/plugin-compatibility/sdk3-settings/`.

Prepare the pinned dependencies and run:

```sh
mkdir -p target/sdk3
cp tests/fixtures/sdk3/package.json tests/fixtures/sdk3/package-lock.json target/sdk3/
npm ci --prefix target/sdk3 --ignore-scripts --no-audit --no-fund
python tests/sdk3_settings_interop.py
```

Requires the existing release host, Node 20.5.1 or newer, Linux user/network
namespaces and `target/x11-layouts/tools/usr/bin/Xvfb`. Networking, HOME, XDG paths
and display are private; D-Bus points to an absent private endpoint. USB is
simulated. No live plugin or user settings are changed.

No production fix was needed for these cases. This does not establish every SDK3
API, legacy-settings mode, Neo rendering, malformed-input handling, crash recovery
or physical device behavior. Those need evidence appropriate to each path.

## Failed-save handling, 16 October 2026

Backend and inspector settings writes now publish their notifications only after
a successful session replacement. If writing/flushing/publishing fails first,
the host restores the previous action/global settings, including nested parent
records and the absence of an unset global record. This prevents failed writes
from leaking into later host reads or another save. A directory-flush error after
replacement preserves the committed value and logs the durability limitation.

The existing unchanged-SDK3 fixture passes through this writer, including native
inspectors, isolated plugins and restart. Focused host tests inject failed
publication on both sender paths and assert unchanged memory, canonical data and
notification queues. Protocol correlation IDs and event semantics are unchanged;
this does not add a write acknowledgment to the SDK. See
[session save recovery](PROFILE_BACKUPS.md#session-save-recovery-16-october-2026).
