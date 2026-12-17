# Newly installed plugins: Linux diagnosis

Investigation on 16 October 2026 covers the three additions found in the saved
plugin registry. Password Generator, Display Brightness and ChatGPT & Codex now
have tested, installed local Linux adaptations. Saved settings and credentials
are intact. Live-provider and physical acceptance remains separate.
The existing five Linux adaptations remain separate.

| Plugin | Observed failure | Repair direction | Evidence boundary |
| --- | --- | --- | --- |
| Password Generator 1.3.0.0 | Missing xclip; inherited output pipes also kept copy completion pending. | Installed local derivative uses bundled wl-copy on Wayland and xclip on X11, ignored output pipes and a five-second setup timeout. | Both original actions pass through the real host on private Wayland and X11 desktops, including restart and error recovery. Installed bytes match tested bytes. User's real clipboard and physical buttons were not exercised. |
| Display Brightness Control 1.1.0.0 | Packaged ddc-node and Koffi addons are Windows-only. | Installed local ddcutil adapter, removed Windows enrichment and retained connector-aware identities. | All three original actions and native inspectors pass with process-level simulated monitors. Raw scaling, dial/touch routing, bounded queues, identity changes and restart checked. Physical DDC behavior remains for user acceptance. |
| ChatGPT & Codex 1.0.0.8 | Original endpoint resolver, CLI services and GUI-control routes reject Linux. | Installed local IPC/discovery/URI/AT-SPI adaptation; preserves all action IDs. | All 13 visible actions have isolated host coverage. Dictate/panel paths additionally drive real Chromium accessibility fixtures. Real ChatGPT protocol/capabilities, microphone and physical hardware acceptance remain unverified. |

## Password Generator

The original Linux branch executes `xclip -selection clipboard`. Neither xclip nor
wl-copy/wl-paste was on the process search path. Deckforge's native clipboard
implementation does not provide those external command-line programs.

The original `copyToClipboard` resolves on the child process's `close` event.
xclip forks a clipboard owner that retains the output pipes. In the isolated
probe, the clipboard bytes were correct but the promise remained pending until
another owner replaced the clipboard. Changing only the subprocess stdio to
`["pipe", "ignore", "ignore"]` made completion prompt while preserving the text.

The probe used [Arch's xclip 0.13-6 package](https://archlinux.org/packages/extra/x86_64/xclip/),
verified against its detached signature and the installed Arch public keyring.
The initial helper probes used private HOME/XDG, network isolation and private
Xvfb. They did not read or write the real clipboard.

### Installed repair

`scripts/patch-random-linux.py` authenticates the original bundle and accepts only
the supported source shape and pinned clipboard binaries. The local derivative
bundles xclip and [wl-clipboard 1:2.3.0-1](https://archlinux.org/packages/extra/x86_64/wl-clipboard/).
Both packages' detached signatures were checked using the installed Arch public
keyring. The tools are private to the plugin; no system package or PATH change
is needed. A Wayland session selects wl-copy, otherwise an X11 session selects
xclip. Unsupported sessions fail explicitly. A five-second subprocess timeout
prevents an unavailable desktop from leaving the action pending indefinitely.

`tests/random_linux_interop.py` runs the complete vendor action code through the
real Deckforge host, with private Xvfb and private KWin Wayland sessions in a
network namespace. Password character rules, v4/v7 UUIDs, repeated copying, exact
UTF-8, invalid settings, missing tools, stalled tools, recovery and settings after
restart pass. Successful action completion took 41–81 ms in this run. Generated
values were not logged. The original property inspector files remain identical;
this test sets their settings through the host API, not by clicking the UI.

Installed backend SHA-256:
`e842fa66ddc494bfa346c56bf15936b8a8d449942e463309bc087594103b38f5`.
Evidence: `target/random-linux/interop/proof.json` and
`target/random-linux/install.json`. The authenticated original is saved at
`~/.local/share/deckforge/plugin-backups/random-20261016T014233260682Z`.
Session and plugin-data bytes/modes stayed unchanged. Deckforge was not restarted;
quit and reopen it to activate the repair. This is a local x86_64 Arch adaptation,
not a claim of support on every compositor or distribution.

## Display Brightness Control

The requested Linux npm package is absent from the registry. Supplying a single
native addon would also leave the packaged Windows-only Koffi dependency and
Windows monitor-enrichment code unresolved.

The plugin needs a small asynchronous backend: enumerate displays, read brightness
and contrast, and write their raw values. Feature numbers 16 and 18 become
hexadecimal `10` and `12` for [ddcutil](https://www.ddcutil.com/command_getvcp/).
The existing code scales percentages using each monitor's actual maximum.

The vendor identity algorithm also merges identical EDIDs without unique serials,
and uses enumeration order when EDID is absent. Those defects were reproduced in
the controlled service probe; they are not a claim about the user's actual monitor
layout. The Linux adapter preserves connector-aware identity, validates it
before writes, bounds subprocess work and reports unsupported controls as errors.

### Installed repair

`plugins/brightness-linux/ddcutil.mjs` implements the used DisplayManager/Display
contract with argument-array subprocesses. It discovers valid DDC monitors,
associates their bus numbers with connected DRM connectors and identifies them
using GPU location, connector and base EDID. Bus/card enumeration changes retain
IDs; identical no-serial monitors remain distinct. Unmapped or ambiguous displays
are excluded. Moving a monitor to another physical port requires reselection.
Without EDID, the adapter uses the connector plus detected label and repeats
detection before operating; identical replacements cannot be distinguished.

Reads accept only valid continuous feature records. Writes validate the current
monitor identity and actual raw maximum, then use ddcutil verification. Commands
are serialized per bus. Pending repeated writes keep the newest requested value,
preventing dial bursts from building an unbounded queue. Each subprocess has a
timeout. The patch removes the complete Windows FFI/enrichment block and redirects
the vendor service's stable-ID logic to the Linux display identity.

`tests/brightness_ddcutil_test.mjs` exercises actual subprocesses with fake DDC
responses, including malformed/unsupported data, permission errors, timeout,
replacement/disconnected monitors, bus/card renumbering, missing EDID, raw maxima
of 1000, bounded bursts and serialization. `tests/brightness_linux_interop.py`
authenticates and patches a private original copy, then runs all original actions
through Deckforge with two simulated monitors. All three native WebKit inspectors
list/select both monitors; injected DOM drivers operate the original controls.
Brightness/contrast buttons, grouped dial adjustments, mode switch, touch/hold,
and saved selections after restart pass. Startup, assigning actions and restart
produce no monitor writes. No physical DDC reads/writes or USB inputs were used.

Installed backend SHA-256:
`0df2c8232be7637d2c2580c3a51906aa5dd9325e1b7a8841ea8cfc99cd3a9046`.
Adapter SHA-256:
`f4328ce66e5d5e98dd2ee194b12a80b1d7f2f366af4dee78caeb7460197ac8d6`.
Evidence: `target/brightness-linux/interop/proof.json`, `install.json` in its
parent directory and `target/new-plugin-compat/brightness/backend-test.log`.
Original backup: `~/.local/share/deckforge/plugin-backups/brightness-20261016T015240292763Z`.
Session/plugin-data bytes and modes stayed unchanged; original UI/artwork files
are identical. The running app was not restarted. Local prerequisite checks found
ddcutil 3.0.2, loaded i2c-dev and read/write permission on all 15 I2C device nodes.
This does not establish a particular monitor's DDC/CI support or response.

## ChatGPT & Codex

The transport's macOS path is `${CODEX_HOME}/ipc/ipc.sock`; Linux currently returns
unavailable before attempting a connection. A Linux route must also enable the
existing Unix socket ownership, type and permission checks. Simply changing the
platform branch would bypass the macOS-only security gate.

Transport is only one layer. Linux CLI discovery, model/skill catalogs, usage
queries and URI opening need adaptation. New Chat, Dictate and Toggle Panel use
AppleScript/native macOS helpers or Windows UI Automation and need separate Linux
implementations. Hidden legacy no-op actions are intentional upstream behavior;
Deckforge already respects their `VisibleInActionsList` flags.

### Staged transport and CLI implementation

`scripts/stage-codex-linux.py` now creates an authenticated, separate candidate
under `target/codex-linux/candidate/`. It retains the original socket checks on
Linux, reports the transport accurately and adds desktop-associated CLI discovery.
Discovery uses known resource paths or an explicit absolute override, validates
ownership/modes/symlinks and waits for a bounded successful Codex version result.
Linux is enabled in the original capabilities and usage services. No generic
platform spoofing or GUI-gate bypass is used.

The complete adapted plugin passes `tests/codex_linux_transport_interop.py` through
the real Deckforge host. A private socket begins with unsafe permissions and
receives no connection; correcting permissions allows initialization. Fragmented
frames and reconnection pass. A separate synthetic executable receives CLI
initialize/initialized, thread/list, model/list, account/read and rate-limit
requests. The fixture also observes permissionProfile/list, which it currently
rejects as unsupported. This proves requests reach the services, not that every
catalog or action UI is complete. Executable rejection/timeout cases pass in
`tests/codex_linux_discovery_test.mjs`.

Initial receipt: `target/codex-linux/transport/proof.json`. No real app socket,
chats or account APIs were exercised. That initial receipt is superseded by
the combined current-source validation in `target/codex-linux/validation.json`.

The expanded `--actions --inspectors` test now passes seven original controls:
Send Prompt, Steer, Stop, Run Skill, Model, Effort and Speed. The synthetic desktop
checks exact chat/owner routing, applies each mutation and emits a newer revision.
A successful reply without an authoritative follow-up correctly produces a prompt
failure. Original native Model and Run Skill inspectors load both catalogs and
save selections. All of this uses owned fixtures; real-app acceptance remains open.

Current registered-app checks corrected discovery to prefer
`/usr/lib/chatgpt/resources/codex`. The separate `/opt/codex-desktop` package is a
different installation. The registered sidebar wrapper currently falls back to
the official app because its base-version predicate fails; no launcher was run.

Bounded static analysis of official 26.1007.71326 establishes launch, new-composer
and thread URI routes, including explicit hostId. Those routes are now integrated
in the separate Linux candidate. Activity checks a fresh exact-owner/chat/host
following reply and unchanged selection/connection before clearing unread state.
Missing confirmation preserves unread state. New Chat dispatches the blank
composer route and reports opener failures; it does not submit a prompt. Power
dial effort/combined-preset rotation, press/touch speed toggling and Usage refresh
also pass through the original plugin with synthetic services. Current evidence
includes `target/codex-linux/final-interop/proof.json`.

Panel commands exist internally, but no external plugin route was found.
Global-dictation paste explicitly fails on Linux; the composer has a distinct
accessible recording control. See `target/codex-linux/ui-routes/findings.md`, with
source ranges and REA summary ev_47a67b4fced2c0a6f5ef69fb0a6cf5496b02e97e8e16f737b476243841a1757f.

### Installed accessibility implementation

`plugins/codex-linux/accessibility.py` checks executable/PID/start-time ownership,
one active frame and one app document, then invokes exact English controls via
AT-SPI. It does not request composer/chat text interfaces. Dictate start requires
observed recording; Stop uses the insert control, never Transcribe and send.
Unknown/error/expired processing readback no longer becomes an invented idle
success. Disabled, hidden, ambiguous and moved-window controls refuse actions.

Bottom/Review toggles verify pressed-state changes. Destination actions use the
launcher's controlled menu, accept exact labels with recognized shortcut suffixes,
and verify stable tab/panel links. Terminal and Browser create new sessions. Files
may reuse its singleton and then reports menu-dispatch evidence only. An ambiguous
or menu-less single-action launcher is refused instead of guessing its destination.
The Node bridge serializes mutations, coalesces polling and bounds child processes.

`tests/codex_accessibility_interop.py --plugin <candidate>` exercises the original
plugin through Deckforge and real Chromium/AT-SPI in private Xvfb, DBus, HOME and
network namespaces. All five supported panel targets and Dictate pass; refusal,
focus-change, missing-readback and no-send checks pass. The exact vendor processing
watcher has a controlled-clock regression test in `tests/codex_dictation_watch.cjs`.
Native receipt: `target/codex-linux/a11y/verified-interop/proof.json`.

An early exploratory test inherited the host runtime directory in its private
DBus activation environment and replaced the desktop accessibility socket path.
The running accessibility service was narrowly restarted and its socket connection
verified. Tests now update the private activation environment before starting
clients and assert host socket inodes/timestamps remain unchanged. The corrected
suite passes. No ChatGPT control or microphone was invoked on the real desktop.
`target/codex-linux/a11y/bus-repair.json` records the incident and repair.

The real bundled CLI reports 0.162.0-alpha.17.2. A read-only accessibility status
probe found no uniquely active expected app window at that moment; no control was
invoked. English labels, desktop accessibility exposure and app capability remain
runtime prerequisites. The fixture explicitly enables Chromium accessibility and
does not prove the real app does so by default.

Installed backend SHA-256:
`df43f5ffb69271ece2fa0742345ed4da7241590d70c36cce9e92a7c097dbd334`.
Install receipt: `target/codex-linux/install.json`. Original backup:
`~/.local/share/deckforge/plugin-backups/codex-20261016T030954902515Z`.
The installer rebuilt from the authenticated original and matched the tested
code/helpers/inspector before replacement. Session/plugin-data bytes and modes
were unchanged. Deckforge was not restarted; quit and reopen it to load the repair.

Manifest entrypoint clarification: the earlier inventory's SHA918ebc97... belongs
to `bin/bootstrap.js`. The implementation being adapted is `bin/plugin.js`,
SHA799a9a85c0a68e90149549fa0ff9d78aeb504f7e78e7ff99f1a5036186f0544b.
Both files pass the original authenticated required-file checks. This is not an
upstream update or unexplained installed-file modification.

## Evidence

Authenticated manifests and hashes, redacted observations, exact-source probes
and receipts are under `target/new-plugin-compat/`. The combined receipt is
`investigation.json`; per-plugin findings are in `brightness/` and `codex/`.
Random's control and candidate receipts are `random/proof.json` and
`random/candidate-proof.json`.

REA parsed the supplied backend files as inert source. Full semantic analysis of
Brightness and Codex exhausted the worker heap, so those results are explicitly
partial. Brightness has additional bounded-subset REA evidence. Static analysis
and controlled probes do not establish physical or real-account acceptance.

## Later user clarifications

GitHub Utilities2.3.0.0 and UDP1.3.0.0 were added during the investigation. The user
reported both working, so further investigations were stopped. No GitHub defect
was confirmed and no credentials/API operations were used. UDP's recorded low-port
bind errors describe earlier configurations, not its current working state. Its
installed backend and UI files match the authenticated manifest BLAKE3 hashes.

A later font report matched a UDP key with an empty Title and saved23pt Bold style.
The visible received-message label comes from the plugin's fixed15px SVG text.
Native testing confirms Deckforge's separate Title size/family controls work.
See [action appearance](APPEARANCE.md). No UDP networking or plugin code was changed.
