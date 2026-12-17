# Display Brightness Control for Linux

Local adaptation of the authenticated 1.1.0.0 plugin. The three original action
UUIDs, inspectors and brightness/contrast controls are retained. The Windows-only
ddc-node/Koffi imports and Windows monitor enrichment are replaced by `ddcutil`.
The patch script saves the entire original before installing the derivative.

The backend enumerates DDC displays, matches their I2C buses to connected DRM
connectors, reads continuous VCP features 10/12 and writes their raw values.
It retains ddcutil write verification, checks actual maxima and rechecks connector
and EDID identity before writes. Monitor IDs include GPU location, connector and
base EDID. Duplicate no-serial displays stay distinct and bus/card enumeration
changes do not change IDs. Moving a monitor to another physical port does change
its ID, requiring reselection in the inspector. Without EDID, the detection label
and connector identify it, and detection is repeated before each operation.
Identical replacements without distinguishable EDIDs cannot be told apart.

Commands are serialized per bus, with bounded pending work. Repeated pending
writes for the same feature keep the latest requested value. Reads and writes
have five-second subprocess limits; discovery has a fifteen-second limit. Errors
remain errors, including unsupported contrast, permissions and disconnection.
Unmapped or ambiguous connectors are excluded from controllable displays.

Requires `ddcutil` at `/usr/bin/ddcutil`, readable DRM sysfs and access to the
monitor's `/dev/i2c-*` device. Enable DDC/CI in the monitor's own menu. This adapter
does not modify device permissions or load kernel modules. The optional absolute
paths `DECKFORGE_BRIGHTNESS_DDCUTIL` and `DECKFORGE_BRIGHTNESS_DRM_ROOT` support
alternate installations and isolated fixtures. No shell command strings are used.

Protocol references: [detect](https://www.ddcutil.com/command_detect/),
[getvcp](https://www.ddcutil.com/command_getvcp/),
[setvcp](https://www.ddcutil.com/command_setvcp/),
[I2C permissions](https://www.ddcutil.com/i2c_permissions/).

Actual monitor behavior and physical dial acceptance require user testing.
