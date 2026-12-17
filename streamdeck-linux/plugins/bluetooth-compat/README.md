# Bluetooth for Linux

Independent BlueZ implementation for Deckforge. No Windows helper, Wine, vendor
JavaScript, or vendor artwork is shipped. The original Bluetooth Buddy action
identifiers are retained so saved profiles keep working. This is a Deckforge
replacement, not an official FlowKits release.

## Actions

- **Bluetooth Device:** connect/disconnect a paired device. Settings retain
  `address`, `deviceName`, `customLabel`, `showLabel`, and `showBattery`.
- **Bluetooth Radio:** toggle adapter power. With multiple adapters, an enabled
  adapter makes the next toggle turn all adapters off.
- **Disconnect All:** disconnect connected paired devices.
- **Bluetooth Battery:** rotate or tap to browse paired devices; press the dial
  to connect/disconnect. `pinnedAddress` locks the display to one device.

Battery percentages are shown only when BlueZ exposes `org.bluez.Battery1`.
Missing values are labelled unavailable. Devices must first be paired through
Linux Bluetooth settings. Adapter/device errors appear in the settings panel
and produce a key alert. Shared icon/background/text colors use the original
global `theme` fields and apply to all keys and dials. The Linux defaults remain
unchanged when no custom theme is saved. Pending device operations pulse, and connection/radio changes fade. Motion can
be disabled in the shared appearance settings; artwork remains independent.

## Requirements and install

Requires Node.js 24, Python 3, `busctl`, a running BlueZ system service, and the
user session's existing permission to control Bluetooth. There are no npm or
pip dependencies. Reads poll BlueZ every two seconds; commands use its D-Bus
methods directly without a shell.

From the repository root:

```sh
python scripts/install-bluetooth-compat.py
```

The installer verifies the known original package or a previously installed
replacement, stages the new files, and moves the previous whole folder into
Deckforge's `plugin-backups` directory. It prints the exact backup path. Restart
the plugin from Deckforge's plugin manager after installing. Saved profile
settings live in Deckforge and are retained. Marketplace updates may replace
this independent implementation; rerun the installer only for a supported
original version.

To roll back, disable the plugin, move the current folder aside, restore the
printed backup to its original `com.flowkits.bluetooth.sdPlugin` location, and
enable the plugin again. Preserve both copies until the restored version has
been checked.

## Verification

```sh
python tests/bluetooth_compat_test.py
python tests/bluetooth_plugin_interop.py
node tests/bluetooth_native_pi.cjs /path/to/deckforge
```

The helper tests cover BlueZ inventory, device removal, command errors, radio
power, and backup handling. The integration fixture drives the real Deckforge
host and plugin with simulated Bluetooth devices. Native inspector tests use
the actual WebKit helper for all four settings panels. These fixtures do not
prove a physical device accepted a connect/disconnect request.


## Shared colors (1.0.1)

Every inspector includes Icon, Background and Text controls with keyboard-editable
hex values, native color pickers and Reset colors. These are shared across this
plugin's four actions. The backend supports the original `get-theme` / `set-theme`
messages and preserves unknown global/theme fields. Reset removes only the three
known color overrides. Invalid colors fall back safely when imported, and invalid
new edits are rejected without partially applying the theme. Inactive custom
icons blend toward the selected background; default Linux colors are preserved.

The independent Linux artwork is retained. This is settings/protocol compatibility,
not pixel-identical vendor artwork. Radio and Disconnect All keys no longer show
an unrelated first device's battery percentage; battery belongs to device actions.
No Bluetooth command is sent when changing colors.

`tests/bluetooth_theme_test.mjs` checks defaults, validation, reset, opaque fields
and inactive tint. `tests/bluetooth_theme_interop.py` exercises the real host and
native inspector protocol with a simulated helper, verifies all four rendered
backgrounds plus icon/text pixels, rejects an invalid edit, and restores the theme
after host restart. `tests/bluetooth_native_pi.cjs` checks the actual native forms,
color changes/reset, invalid-input explanation and a 300px-wide content layout for
all four inspectors. The existing helper/installer and action integration tests
also pass. Receipts/images are under `target/plugin-compatibility/bluetooth-theme/`.


## Status motion (1.0.2)

The original backend uses a pending-operation pulse and short device/radio fades.
The Linux replacement now supplies equivalent status feedback on Device and Radio
keys: a 1.32-second pending pulse, roughly 0.4/0.3-second connection changes and a
0.36-second radio fade. The shapes remain Deckforge's own artwork. A single timer
runs only while a visible action is moving; it stops when idle, removed, disabled
or shutting down. Battery Dial and Disconnect All retain their static feedback.

**Animate connection status** is shared across the plugin and saved as
`animateStatus`; disabling it preserves immediate state feedback. Theme changes
and reset retain this preference and unrelated global settings. Settings changes
replace the action's runtime owner, so an old command's failure cannot alert the
newly configured action. The underlying Bluetooth operation is not cancelled.

`tests/bluetooth_motion_test.mjs` covers pulse/fade timing, smooth reversal and
motion disabled. `tests/bluetooth_motion_interop.cjs NODE24_EXECUTABLE` runs the
actual backend with a delayed private helper and checks changing frames, idle/
removal cleanup, preference persistence and stale-error ownership. Existing action,
helper, theme and all four native-inspector suites pass. The first direct backend
probe used Node20 and failed before startup; the test now requires Node24 explicitly.
Receipts: `target/plugin-compatibility/bluetooth-motion/`. No real Bluetooth writes
or physical display tests were performed.
