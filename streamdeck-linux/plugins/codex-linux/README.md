# ChatGPT & Codex for Linux

Local adaptation of the authenticated 1.0.0.8 Marketplace plugin. All 13 visible
action identities have isolated coverage through Deckforge, synthetic desktop/CLI
services and real Chromium accessibility fixtures. Live accounts, microphone
capture, physical buttons and long-running acceptance remain separate.

Implemented:

- Linux uses the owned private `${CODEX_HOME}/ipc/ipc.sock`, with the original
  socket type, ownership and permission checks applied before connecting.
- CLI discovery prefers `/usr/lib/chatgpt/resources/codex`, then the corresponding
  `/opt/ChatGPT` or `/opt/chatgpt` resource path, or the explicit absolute
  `CODEX_STREAM_DECK_LINUX_CLI` path. It rejects symlinks, unsafe ownership/modes,
  unrelated executables and stalled version checks. It does not search PATH.
- Linux is admitted to the original model/skill capability and usage services.
  Existing IPC version negotiation, stdio initialization and request handling
  remain in the vendor implementation.

The bundled `bin/bootstrap.js` remains the manifest entrypoint. Its SHA-256 is
918ebc97826d4f94e45f59861b4a81424fdd6ebcfc5f155c4a2f42c8324e4cf3.
The original implementation `bin/plugin.js` has SHA-256
799a9a85c0a68e90149549fa0ff9d78aeb504f7e78e7ff99f1a5036186f0544b.
Do not confuse these hashes when checking a supplied package.

`scripts/stage-codex-linux.py` authenticates the original package, checks the
implementation pin, and requires a new separate output directory. It preserves
all action identities, inspectors and macOS/Windows branches. The generated
manifest identifies a local Linux candidate and does not retain Marketplace
signature claims.

Tests:

- `tests/codex_linux_discovery_test.mjs` checks executable selection and rejection.
- `tests/codex_linux_transport_interop.py` runs the complete staged plugin through
  Deckforge with a private Unix socket and synthetic stdio app-server. It verifies
  unsafe-socket rejection, initialization, fragmented frames, reconnection and
  CLI chat/model/usage requests. `--actions --inspectors` additionally tests Send
  Prompt, Steer, Stop, Run Skill, Model, Effort and Speed against one synthetic
  chat, with exact owner/target checks and newer authoritative state. An ack
  without a new state reports failure. Original native Model/Run Skill inspectors
  load catalogs and save their selections. No real chats, account APIs or app
  socket are used.
- `desktop-routes.mjs` is wired into Linux Activity, New Chat and the app-foreground
  helper. Activity sends an explicit host ID, then asks the exact owner for its
  current following state. Only a matching owner/chat/host reply in the same
  connection generation, with the selection still current, permits clearing
  unread state. New Chat opens the blank composer route; its result records
  dispatch rather than a thread-state confirmation. Existing macOS/Windows
  branches remain unchanged.
- `tests/codex_linux_routes_test.mjs` checks wrong-owner/host/chat replies,
  superseded selections, disconnection, timeouts and failed dispatch. Full host
  tests additionally verify actual unread retention/clearing, New Chat opener
  failure, Power rotation/press/touch and Usage refresh with fake desktop tools.

Dictate and Toggle Panel use the app's own English accessibility controls. The
helper verifies process ownership/executable identity, one active app window and
one app document. It rejects ambiguous, disabled, hidden or changing controls.
Dictate stops and inserts text; it never invokes Transcribe and send. Unknown or
expired readback is not reported as successful completion. Polls coalesce and
mutations serialize; uncertain operations are not automatically repeated.

Bottom/Review toggles verify pressed-state changes. Terminal/Files/Browser use the
owned panel launcher and its controlled menu. Terminal and Browser create new
sessions and verify a selected-tab transition linked to a visible panel. Files
can reuse its singleton, in which case the result reports menu dispatch rather
than inventing a tab transition. Missing destination menus, single-action
launchers without an identifiable destination, and unavailable controls refuse
the operation. Side chat remains unsupported by the upstream action.

Requires Python GI/AT-SPI, an accessible active English ChatGPT window, and the
registered desktop URL handler. Default expected app executable is
`/usr/lib/chatgpt/ChatGPT`; `CODEX_STREAM_DECK_APP_EXECUTABLE` supports an alternate
absolute installation path. The helper reads control metadata, not chat bodies
or composer text. A read-only live prerequisite probe found no unique active
expected app window at that moment; actual app accessibility/capability remains
part of user acceptance. The accessibility fixtures explicitly enable Chromium
accessibility and do not prove a real session exposes it by default.

The verified candidate is `target/codex-linux/verified-candidate/`; the combined
receipt is `target/codex-linux/validation.json`. `scripts/install-codex-linux.py`
rebuilds from the authenticated original, requires exact equality with the tested
candidate's code/helpers/inspector, and backs up the complete original before
an atomic directory replacement. No profiles or global settings are rewritten.
The optional absolute `CODEX_STREAM_DECK_XDG_MIME` and
`CODEX_STREAM_DECK_XDG_OPEN` paths support alternate desktop-tool locations and
isolated process fixtures. Defaults use `/usr/bin/xdg-mime` and `/usr/bin/xdg-open`.
No desktop registration is changed. Owner-following confirmation is not a direct
OS-window-focus observation; physical/user desktop acceptance remains separate.

The registered handler is `chatgpt.desktop`. Its local sidebar wrapper currently
falls back to the official `/usr/lib/chatgpt/ChatGPT` because its saved base hash
does not match the current app. The separate `/opt/codex-desktop` installation is
not a suitable discovery default. Static routes were checked in the official
26.1007.71326 artifact. Details are in `target/codex-linux/ui-routes/findings.md`.
Global dictation's Linux paste helper is explicitly unsupported; availability of
composer recording still needs investigation. This does not establish that all
dictation is impossible on Linux.

The private desktop IPC protocol comes from the supplied plugin. The CLI uses
the separately documented [Codex app-server protocol](https://learn.chatgpt.com/docs/app-server).
These are distinct transports; a successful handshake does not prove an action.

Native validation: `tests/codex_accessibility_interop.py --plugin <candidate>`.
The private DBus activation environment is updated before clients start; the test
asserts host accessibility sockets stay unchanged. An early exploratory probe
reused the host socket path; the affected accessibility service was repaired and
the isolated suite rerun with the invariant. `accessibility.py` also preflights an
unreachable bus with recoverable Gio errors, avoiding libatspi's process abort.
