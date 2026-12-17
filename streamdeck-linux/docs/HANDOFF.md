# Installed: container save completion and Bluetooth volume sync, 24 October 2026

The user authorized finishing the blocked changes and installing them. The
16 October pause below is historical and no longer blocks this installation.

- Fixed Dial Stack saves to notify retained visible descendants when their
  settings change. The existing nested-grandchild regression now passes without
  recreating plugin contexts. Existing Multi Action notification behavior is unchanged.
- Added System → Sync Bluetooth volume. Sends the default Bluetooth output's
  current volume directly through BlueZ absolute-volume control, including when
  the cached value already matches. Does not reconnect or change system mute.
- Validation: cargo fmt; cargo clippy --all --workspace clean; serial full Rust
  suite passed (882 unit + 4 integration, 36 ignored). The initial parallel run
  hit two automatic-backup lock conflicts; the serial run passed both. Native
  editor save-failure/retry/restart and seven container save-failure cases passed
  against the installed release hash. The preceding 24 frontend tests/build
  remain valid because this follow-up did not change frontend sources.
- Installed using scripts/install-desktop.py --without-bundled-plugins. Installer
  created the profile backup and preserved session/plugin-data contents. Previous
  executable remains at ~/.local/bin/deckforge.previous. Gracefully quit the old
  app, then launched the installed build with the existing user state.
- Native app proof confirms the action is rendered under System on the physical
  Plus session (simulate=false). Installed-binary action execution in a temporary
  simulated key sent sync to Kjetil’s Pro3 at 49%, preserving default output,
  channel volumes and mute. The real app remains open on the installed build.
- Evidence: target/bluetooth-sync-install/{install.json,live-proof.json,
  sync-proof.json,process/proof.json,native/proof.json}. Test and build logs:
  /tmp/deckforge-install-{clippy,tests-serial,build}.log.

Installed SHA: 7c0812ea1f95f1a5fda4dc44e3c50c5469c54ec77d8f9e95526302c311a96f08
Rollback SHA: 1c92e6b0156479ff463b8a16be377f5461b8e2f76540d89da2bce78169bfdba8

---

# Session paused by user: unfinished container transactions, 16 October 2026

User explicitly ended this session. Goal is being paused; do not resume work
without a new user instruction. No container update was installed this turn.
Installed binary SHA: 1c92e6b0156479ff463b8a16be377f5461b8e2f76540d89da2bce78169bfdba8.

Unfinished source changes are preserved in the dirty worktree:
- library.rs adds commit_library_change_with, an infallible post-commit/pre-refresh
  callback retaining old visible slots for balanced cancellation.
- children.rs adds commit_container_change: stage typed candidate and ancestor raw
  records, then reuse library publication. Multi/Stack/Wheel/Trigger/Key Logic save
  methods defer cancellations until publication; Multi lifecycle uses shared refresh.
- Tests: host/container_transactions.rs, container_transaction_interop.py and
  native_container_transactions_interop.py. All seven installed-baseline container
  saves changed memory after forced file-fsync failure. Candidate process test
  preserves memory/file data for all seven. Active-run/hold matrix, balanced Multi
  notifications and nested-wheel ancestor propagation tests passed.
- Candidate release433b240eca179bf1f5dca329512f1d6ca1ba00a815ff70bb988b9253fc48778d
  is TEST ONLY, not installed. Multi/Stack/Trigger process suites, native Key Logic,
  Multi completion and Action Wheel checks passed in private environments.
- Native container fault/retry fixture initially used Counter, which correctly
  opts out of Multi Actions. It now uses a generated eligible action with unchanged
  SDK2.0.4. A stale React draft race was corrected by waiting for the saved Delay
  row before adding the SDK child. Check target/container-transactions/native.log
  for the latest result before repeating that run.
- Newly added regression root_stack_edit_notifies_changed_visible_grandchild_without_recreating_it
  tests a remaining notification gap: save_stack currently notifies direct children
  only, so editing a nested wheel child's settings through the outer stack does not
  notify that retained grandchild. Latest invocation log:
  target/container-transactions/notification-before.log. No notification fix applied.
  Next proposed work was a shared visible old/new child-settings notification helper,
  preserving Multi's existing direct-child notification policy, with focused tests.
- Last tool session56558 was that finite regression invocation. Inspect its result
  before resuming; do not assume it passed. No persistent monitor or REA session was
  started. Prior REA agents are completed.
- Do not install this candidate until the remaining notification issue, native
  fault/retry result and final affected checks are resolved. Preserve unrelated edits.

All tests used private state/network/Xvfb and simulated hardware. User profiles,
credentials, live app and OBS repair were not changed this turn. Previous installed
checkpoint and rollback details follow.

---

# Latest checkpoint: canvas edit transactions installed, 16 October 2026

Goal ACTIVE. Previous turn was progress: library edit transactions installed.
This turn extends save-before-live-effects to root canvas assignment/removal and
editor settings. Raw container saves and combined multi-request Save batches
remain separate. Exclusions and physical/long-running acceptance unchanged.

Installed/tested SHA 1c92e6b0156479ff463b8a16be377f5461b8e2f76540d89da2bce78169bfdba8.
Rollback: /home/jack/.local/bin/deckforge.before-canvas-transactions-20261016T135916185555Z
Rollback SHA 8cb3e06b9e964d759fadd74230ca7bd896a5e918d99fae61faf8d73b49d04165.
Pre-update backup: /home/jack/.local/share/deckforge/profile-backups/automatic-1792159156-2ec3771b-e111-472a-a9a8-36215e3d1850.streamDeckProfilesBackup
SHA ae2a206d92c6101c2ada73fae7a381e8e8616af6a04d2019cf3aaf24e1b03749 (504109 bytes).
Session/plugin-data hashes+modes, backup preferences and live app PID/starttimes
unchanged. All six ownership receipt hashes verified; OBS patch v2 sources/marker
retained. --without-bundled-plugins. No restart, commit or push. Receipt
 target/canvas-transactions/install.json; app restart activates it.

Implementation:
- Host::assign syncs current device projections, constructs/validates the new slot,
  places it in a cloned library, then calls the existing commit_library_change
  with forced refresh. Remove stages removal similarly. The shared commit method
  is now pub(super); no new transaction framework or saved schema was introduced.
- Invalid or failed publication leaves actions, previews, held controls, inspectors,
  pending wheel child pulses and history untouched. Success releases old input,
  closes departed inspectors and emits disappear/appear only after publication.
- Editor settings/settings_patch reuse persist_action_settings, preserving live
  field merging and rollback of parent raw records. Open Application holds and
  pending dial-shortcut cancellation now happen after settings publication.
  Cleanup error after commit is reported as saved-but-cleanup-failed; settings
  notifications still reflect committed values. This does not make a multi-command
  settings+appearance Save one filesystem transaction.

Evidence:
- tests/canvas_transaction_interop.py injects file-fsync EIO in a private real host.
  Installed8cb3... baseline changed memory/history for all5 cases (empty assignment,
  replacement, removal, settings, settings_patch) despite unchanged canonical file.
  Final build preserves both and cleans its temporary files. before/final proofs.
- host/canvas_transactions.rs has a7-case failure matrix covering frames, holds,
  inspectors and active wheel pulses, plus successful balanced replacement and
  failed other-device replacement. All3 tests pass. The original matrix fixture
  needed a connected fake plugin sender before starting its wheel pulse; that
  fixture error was corrected before final verification. Real-process baseline
  independently establishes the product failures.
- tests/native_canvas_transactions_interop.py uses unchanged official Counter and
  private native WebKit. Failed Save leaves live increment1, draft3 and history
  unchanged; retry succeeds and Counter increments by3. Empty assignment, held
  replacement, ignored late release, removal/Undo identity and restart pass.
  Native screenshot reviewed. Original Counter bundle hash remains
  ed811db422fb0f281a92223ac3934ccf8749126fcc9a9d389b3773c5273bce81.
- Native injection uses the test-only session_save_fault.c shim and existing
  _test_progress IPC records to synchronously arm/clear before IPC reply. The
  shim watches only its explicit test-progress env mode and never reads session
  contents. Editor connect-src none remains intact. An initial localhost-fetch
  fixture was rejected by that CSP; no product policy was relaxed.
- Counter increments on keyUp; keyDown starts its1500ms hold timer. The fixture
  now checks the unchanged count while held instead of expecting an immediate
  increment, then verifies replacement release handling.
- History18, appearance17, wheel13, Open Application2 and library9 related host
  tests pass. Clippy all-targets -Dwarnings, optimized build, Python compile and
  git diff --check pass. Final test-only additions do not change product binary.
- Both process and native proof hashes match installed1c92e6.... Private HOME/XDG,
  network namespace, Xvfb for UI, absent DBus/NO_AT_BRIDGE, simulated devices.
  No user's desktop pointer, clipboard, account or real USB action exercised.
- Earlier durability and library-transaction evidence remains applicable; their
  production implementation did not change except exposing the commit helper.

Docs updated: PROFILE_BACKUPS.md canvas recovery, UNDO_REDO.md per-command boundary,
FEATURE_PARITY checkpoint. No new REA/subagent work; prior sessions remain closed.
Next useful audit: save_multi/save_stack/save_wheel/save_trigger raw-container
editing still has cancellation/publication ordering to examine. Generic refresh
already cancels changed wheel/trigger children; study that path before duplicating
cleanup. Install-time profile batches and other unrelated mutations also remain.
Do not repeat completed root-canvas/SDK settings tests absent a relevant change.

---

# Latest checkpoint: library edit transactions installed, 16 October 2026

Goal ACTIVE. Previous turn was progress: session save recovery installed. This
turn stages structural library edits and navigation before live effects, and
extends that boundary to SDK lazy profile switching. Full parity and unrelated
mutation paths remain open; exclusions/user physical/soak boundaries unchanged.

Installed/tested SHA 8cb3e06b9e964d759fadd74230ca7bd896a5e918d99fae61faf8d73b49d04165.
Rollback: /home/jack/.local/bin/deckforge.before-library-transactions-20261016T131808298189Z
Rollback SHA 19198c6667506cad3d304e021dad3894bf332d0268d934ae425798487f32f1d7.
Pre-update backup: /home/jack/.local/share/deckforge/profile-backups/automatic-1792156688-570c7caf-aba8-45b6-a95e-1f0723ebcfc4.streamDeckProfilesBackup
SHA 0402ab115b748b51a86bbb4f9abaa40151a83cd09eca7b04e4b084d7b5cb8600 (504104 bytes).
Saved session/plugin-data hashes+modes, backup preferences and live app PID/start
unchanged. All six ownership receipt hashes verified. OBS patch v2 marker/sources
unchanged. --without-bundled-plugins. No restart, commit or push. Receipt
 target/library-transactions/install.json; app restart activates it.

Implementation:
- src/host/library.rs extracts pure Library::navigate_profile/navigate_page planning.
  Host selection/folder-back and structural library_command paths clone a synced
  canonical graph, edit the clone, then use the existing profile commit boundary.
- commit_library_change validates the graph/visible projection and stages cursors /
  folder paths before persist. Failed publication restores library, slots, routing
  and canonical-update mode without input/lifecycle/render changes. Profile-copy
  and smart-import callers retain their existing commit_profile_change wrapper.
- Structural edits force a postcommit refresh even if navigation IDs stay the
  same, so page indicators and pin visibility redraw. Navigation also refreshes
  when only folder depth changes. refresh_page_impl(false) avoids a second save
  after lifecycle publication. Ordinary refresh_page callers retain prior behavior.
- Covered: profile create/delete/select, page create/duplicate/delete/move/select,
  folder create/back, pin and pin exclusions. Renames retain last turn's focused
  rollback. Profile duplication keeps its existing transactional copy path.
- SDK first declared-profile switch now stages prepared profile/source binding /
  cursor, validates target/page, and commits once. Failure removes only its newly
  prepared uncommitted owned archive; original package stays intact. SDK return
  to previous profile clears previous-reference in the same staged commit.
  Read-only/owner/device/model/page validation is preserved.

Evidence:
- Baseline13-case failure matrix reproduced graph changes in every case, with
  releases/lifecycle/history leakage on many. target/library-transactions/before.log.
  Final matrix preserves full library JSON, navigation, held inputs, history and
  disk; no plugin events on failure. Cross-device failure keeps both projections /
  holds. Success saves cursor/folder cache and releases before willDisappear.
- First-use SDK import separately reproduced a leaked profile/binding/source after
  failure (sdk-before.log); final test restores graph and removes uncommitted copy.
- Final library9, history18, transfer30, smart-profile14, folder11, device-pool5,
  export13 +2 original-installer fixtures, controller-background3 tests pass.
  Clippy all-targets -Dwarnings, optimized builds, whitespace checks pass.
- tests/session_save_interop.py now accepts --edit profile_create/page_create in
  addition to default profile_rename. Both creation modes pass all6 interruption /
  syscall fault scenarios (12 cases); globals and prior action settings survive
  even when they move off the active page. Normal command trace is one ordered
  file+directory sync, not a second save after refresh. No physical power loss.
- New tests/native_library_transactions_interop.py exercises actual create,
  duplicate/delete dialogs, Move page left and Undo/Redo; command-driven folder /
  pin navigation; page indicator redraw with unchanged active page; profile cursor,
  full restart and byte-exact original PNG export after source deletion. Native
  final screenshot reviewed. Initial harness selected a profile aria-current
  instead of page; selector is now scoped to .page-tabs.
- Existing native pin-exclusion controls and folder-auto-exit/unchanged Counter
  suites pass with restart/export, countdown, short/held/adapted Back and release
  guards. Native artifacts under native, pin_exclusions, folder_exit.
- Native/UI/fault tests ran build745056a7d4c75f12f47542ca8661fb5eeb383203827500b3c47a8d596463e063.
  Later product edits were confined to plugin_switch_profile. Exact comparison
  against library-ui-verified.rs confirms all other library source bytes unchanged.
  Those unaffected results are reused, not claimed rerun on final binary.
- Final8cb3... passes unchanged official LightsOut (actual SVG/state behavior), SDK
  lazy install, read-only checks, switch/return/cursor, invalid owner/device/context /
  page rejection and restart without duplicate bundles. bundled/proof.json matches
  installed SHA; aggregate final/proof.json records reused evidence explicitly.
- All process/native fixtures private HOME/XDG/network/Xvfb, absent DBus and no live
  USB/user desktop actions. Final source/installed file receipts verified.

Docs: PROFILE_BACKUPS.md library transactions, UNDO_REDO.md direct-edit failure
handling, FEATURE_PARITY checkpoint. Previous REA sessions remain closed; no new
subagent. Next useful audit: canvas assignment/removal and other editor mutations
still call ordinary refresh before save; install-time bundled-profile batches and
unrelated device/plugin mutation paths were not made transactional by this change.
Do not repeat finished library/SDK profile tests absent a relevant change.

---

# Latest checkpoint: session save recovery installed, 16 October 2026

Goal ACTIVE. Previous turn was progress: feedback font weights installed. This
turn fixes canonical save publication and focused failed-write rollback paths.
Broader mutation-failure/reliability coverage remains open. Exclusions and user
physical/long-running acceptance boundaries are unchanged.

Installed/tested SHA 19198c6667506cad3d304e021dad3894bf332d0268d934ae425798487f32f1d7.
Rollback: /home/jack/.local/bin/deckforge.before-session-saves-20261016T124134416786Z
Rollback SHA 322955dfb40ed2b51502605a2b8c9774f64cc81b68d4a0283ee65db884e83f03.
Pre-update backup: /home/jack/.local/share/deckforge/profile-backups/automatic-1792154494-a32e7d14-3017-4bf3-8343-b4c89fa6d440.streamDeckProfilesBackup
SHA 537cc62bc9ed9de9d151fe43885940d623838a1e5c3659db544731918edacb60 (504111 bytes).
Session/plugin-data hashes+modes, backup preferences and live app PID/starttimes
unchanged. All six ownership receipt hashes verified; OBS patch v2 files retained.
--without-bundled-plugins. No restart, commit or push. Receipt
 target/session-save/install.json; next app restart activates it.

Findings and changes:
- Host::persist reused a fixed state.tmp path, following an existing symlink and
  retaining its permissions. Baseline unit redirected a write into an unrelated
  test file. File fsync was present but parent-directory fsync was absent; real
  installed baseline trace confirms file-sync-enter/file-sync-done only.
- src/host.rs now opens the parent before publication, creates a unique0600
  .session-*.tmp via NamedTempFile, writes/flushes all JSON, atomically persists,
  then flushes the parent. Legacy session.tmp is ignored, not removed or followed.
- Rename is the commit point. Earlier failures return Err; RAII removes the owned
  temporary file. Directory fsync error AFTER rename logs a durability warning and
  returns committed success, avoiding caller rollback to stale memory while disk
  contains the new snapshot. Consecutive identical warnings are deduplicated.
- Source contract: Linux fsync manual requires separate directory flushing for
  directory entries. https://man7.org/linux/man-pages/man2/fsync.2.html
- Fault testing also exposed existing in-memory rollback gaps. Backend and PI
  setSettings/setGlobalSettings now use shared host/settings.rs helpers, restoring
  old settings (or absence) and nested parent raw records on pre-commit failure.
  Notifications remain after successful publication. Setup-only PI settings stay
  transient. Protocol IDs/event semantics are unchanged.
- host/library.rs profile/page rename paths restore old names and canonical device
  graph on failed persistence. Failed renames no longer create Undo entries. This
  is focused coverage, not a blanket rollback implementation for every mutation.

Evidence:
- target/session-save/before.log: fixed-temp symlink bug reproduced.
  before/proof.json: actual old host322955df... has no directory flush syscall.
- tests/session_save_interop.py + tests/fixtures/session_save_fault.c inject faults
  only into an owned simulated serve process on a private network/home. Test-only
  LD_PRELOAD shim is not shipped/linked into Deckforge. It records syscall stages,
  injects EIO and SIGSTOP; the harness SIGKILLs only its stopped child.
- Final six cases pass: normal ordered file+directory flush; partial-write kill;
  post-file-flush/pre-publish kill; post-publish/pre-directory-flush kill; file
  fsync EIO; directory fsync EIO. Restart yields complete old/new canonical data,
  preserved action settings and262KiB opaque plugin globals. File errors leave
  byte-identical old session and restored host name. Postcommit directory failure
  retains new memory/disk plus warning. target/session-save/final/proof.json.
- This does not drop kernel disk caches or simulate hardware power loss. Abrupt
  termination may leave private orphan temporary files; restart ignores them.
- Fixture corrections: LD_PRELOAD splits whitespace, so copy shim to its owned
  /tmp directory rather than loading it from the repository's spaced path. Legacy
  HTTP control does not route Controller-only font_preferences; use profile_rename
  for the syscall fault test. Rustix rename bypasses libc interception, so stop at
  file/directory fsync boundaries instead. No runtime product failpoints added.
- Failed-save tests cover both SDK senders, action/global settings, absent globals,
  parent raw graph after nested child failure, profile/page names/history, private
  permissions and cleanup after publication failure. Baseline SDK test failed
  with new in-memory settings after write error; final tests pass.
- Focused results: failed-save prefix4 plus nested1, private-save1; history18,
  inspectors3, settings2, backups9, font preferences2 and device pool5 pass. Earlier
  session_ sweep passed15 with1 explicitly ignored live-desktop observation.
- Unchanged SDK3 fixture passes native inspectors, concurrent correlated reads,
  cache independence, opposite-side events, two-plugin isolation and restart.
  Native history fixture passes unchanged Counter updates, grouped Save, Undo/Redo,
  text/dirty guards and restart in private Xvfb/DBus-absent environment.
  SDK3 proof and native-history/native.json match installed19198c....
- Clippy all-targets -Dwarnings, optimized build, Python compile and whitespace
  checks pass. Tests added after release build are cfg(test) only; product code
  matches the tested release. No live app/provider/USB/clipboard was exercised.

Docs: PROFILE_BACKUPS.md session-save section, SDK3_SETTINGS.md failed-save
handling, FEATURE_PARITY OS-05 updated. No new REA/subagent work; prior sessions
remain closed. Next: continue auditing concrete unverified mutation failures or
another parity gap. In particular do not assume profile/page creation/deletion or
all editor mutation paths gained rollback just because settings/rename now do.

---

# Latest checkpoint: SDK feedback font weights installed, 16 October 2026

Goal ACTIVE. Previous turn was progress: custom plugin drop widgets installed.
This turn replaces the feedback renderer's regular/bold threshold with numeric
font matching. Full parity and existing exclusions/acceptance boundaries remain.

Installed/tested SHA 322955dfb40ed2b51502605a2b8c9774f64cc81b68d4a0283ee65db884e83f03.
Rollback: /home/jack/.local/bin/deckforge.before-feedback-weights-20261016T121712871722Z
Rollback SHA d17fde183727de9f3bb15446bf0bbc6ad9dbfc723ff6edb5f64f193b589eb999.
Pre-update backup: /home/jack/.local/share/deckforge/profile-backups/automatic-1792153033-f40258b1-fef5-48ce-ac26-303111d8cb7e.streamDeckProfilesBackup
SHA d3f59beb6c2039d37c02ad8326fe75f67f5e796a614156e9b11eb8eb07954226 (504107 bytes).
Session/plugin-data hashes+modes, backup preferences and live app process unchanged.
All six ownership receipt hashes verified. OBS patch v2 marker/source hashes also
unchanged. --without-bundled-plugins. No restart, commit or push. Receipt
 target/feedback-weight/install.json; app restart activates it.

Contract and implementation:
- Official SDK layout text weight is a whole number100..1000. Public docs and
  schema expose size/weight; arbitrary pixmap mode/border properties are not part
  of that published contract, so those were not invented as missing requirements.
  https://docs.elgato.com/streamdeck/sdk/references/layouts/#text
- src/render.rs formerly selected regular for<600 and bold for>=600. Baseline
  unit and unchanged-SDK process fixture show weights200/400 identical.
- Renderer::feedback_font retains direct configured regular400/bold700 paths;
  other weights share existing bounded font discovery/cache and validated file
  loading. The current feedback font's typographic-family/name metadata provides
  the matching family, rather than its full style-specific font name.
- resolve_font_weight shares the title font resolver with optional numeric weight
  cache keys. Existing title style matching/overrides are unchanged. Fallback
  fonts remain available, and no SDK settings or saved style values are rewritten.
- src/appearance.rs shares family escaping and calls existing libfontconfig's
  FcWeightFromOpenTypeDouble through a small scalar-only FFI declaration. The
  library was already a runtime dependency via GTK. This uses the platform's
  mapping including intermediate450→90, instead of passing CSS/OpenType weights
  directly as Fontconfig weights. Native header/constants and primary fcweight.c
  checked: https://github.com/fontconfig/fontconfig/blob/main/src/fcweight.c
- Input defaults/clamping remain Linux policy; variable-axis interpolation and
  exact Windows typography remain open. Closest available supported faces are
  used; this does not manufacture every weight or change global key preferences.

Validation:
- target/feedback-weight/before.log and before/comparison.json reproduce old
  behavior. Summed body intensity200/400/700 was151036/151036/255345; final is
 80485/151036/255345. Common regular/bold pixels remain unchanged.
- tests/feedback_weight_interop.py sends11 numeric weights via unchanged SDK2.0.4,
  checks title override/neighbors, native frames after full host restart, and
  exported13pt DejaVuSerif user style/settings. Final/native200/400/700 images
  visually reviewed. Slowest isolated requested weight update0.0841seconds.
- Existing layout_text_interop --native passes clip/ellipsis/fade, three canonical
  accent pairs, unchanged neighbors and long input.1/16-line timings0.0414/0.0215s.
  Evidence target/feedback-weight/overflow; no broad real-time latency guarantee.
- Rust render25, appearance21 (including model+host), host display9 pass. New tests
  cover light/regular/bold faces, title override priority, common-face fast paths,
  OpenType conversion and escaped font-family expressions. Clippy all-targets
  -Dwarnings, optimized build and git diff --check pass.
- All process/native proof hashes match installed322955df.... Private HOME/XDG /
  network/Xvfb, absent DBus/NO_AT_BRIDGE and simulated hardware. No live provider,
  user's clipboard, app restart or physical USB action. No frontend code changed;
  unchanged webview/plugin lifecycle evidence remains applicable.

Docs updated in APPEARANCE.md and FEATURE_PARITY.md. No native REA or subagent
needed for this published contract. Existing REA sessions remain closed. Next:
another concrete parity gap, without repeating completed fonts/drop/OBS work.

---

# Latest checkpoint: custom plugin file-drop widgets installed, 16 October 2026

Goal ACTIVE. Previous turn was progress: OBS reconnect repair installed. This
turn adds a verified custom-drop subset to native plugin file controls. Whole
parity remains incomplete; strict hover/trust frameworks and directory drops
remain explicit boundaries, as do the user's existing exclusions.

Installed/tested host SHA d17fde183727de9f3bb15446bf0bbc6ad9dbfc723ff6edb5f64f193b589eb999.
Rollback: /home/jack/.local/bin/deckforge.before-custom-drops-20261016T120533999576Z
Rollback SHA 157a33087d4479d1ea44c9d179c0c982a3dab71e23e5a3605738870db5b77cc0.
Pre-update backup: /home/jack/.local/share/deckforge/profile-backups/automatic-1792152334-e9b8ac12-f56c-482a-9525-0da4ee1bc497.streamDeckProfilesBackup
SHA 2e67fb1f07d6b29fa867b8cab432294cb46eef4a24a20a1f39b9daf50bdecb6b (504101 bytes).
Session/plugin-data hashes+modes, backup preferences and running app process
unchanged. All six ownership receipt hashes verified. Existing OBS patch v2
marker and all3 repaired sources unchanged. --without-bundled-plugins. No restart,
commit or push. Receipt target/custom-drop/install.json; app restart activates it.

Finding and implementation:
- Real GTK custom div drop baseline received zero Files and only string URI/HTML
  items. New tests first caught an empty FileList, not merely missing full paths.
  Baseline target/custom-drop/before/drops.log.
- WebKitGTK2.54.1 DataTransfer.cpp allowsFileAccess explicitly disables disk-file
  drag access on GTK/WPE. Primary source:
  https://raw.githubusercontent.com/WebKit/WebKit/webkitgtk-2.54.1/Source/WebCore/dom/DataTransfer.cpp
  Do not globally enable that policy or synthesize file contents.
- src/webview_files.js beginDrop now resolves a private local element, preserving
  foreign-frame refusal. Normal file-input routing stays unchanged. Custom targets
  get the existing native one-use, five-second, document-bound dropped-path token.
  On the trusted native drop, a hidden input uses showPicker through that token;
  WebKit creates real Files. A replayed DragEvent supplies those Files to the
  original custom target, then the temporary input is removed.
- Replay is explicitly untrusted. Coordinates/buttons/modifiers and bubbling /
  composed flags are retained. Same-document/connected-target/newer-drop guards
  prevent stale delivery. No File.path extension was invented.
- A WeakMap associates chooser-approved File identities with paths. Reordering
  same-name files and assigning/copying their FileList retains correct input.value
  paths. A freshly constructed File with the same name has no path association.
  Existing values/reset/type/folder invalidation and native selection checks stay.
- Owning-window drop listener is restored by watchRoot after document.open/write;
  closed-root hit testing uses remembered roots. No browser-wide file permission,
  filesystem reader, synthetic file contents or persistent schema was added.

Validation:
- src/webview_files/drop_tests.rs now performs15 actual GTK drags per run: original
  input/shadow/frame/cancel/folder cases plus root/shadow/local-frame custom zones
  and a foreign custom zone. Reordered duplicate names, copied FileLists, fabricated
  same-name replacements, contents/paths and untrusted replay are asserted.
- drops, closed-drops and blank-drops pass:45 actual OS drags at125% zoom. The blank
  popup additionally rewrites itself with document.open/write in its OWN timer
  context. Parent-driven document.open changes its URL to the parent's private
  URL; the first strengthened harness failed that URL assertion, so it now uses
  an own-realm timer as earlier popup tests already established.
- Existing ordinary chooser/SDPI/folder and foreign-frame browser chooser suites
  pass. Drop-token document/expiry/single-use unit test passes.
- Release generated HTML backend, native PI and popup interop passes via
  tests/native_file_controls_interop.py --case files --host-binary. Release proof
  SHA matches installed d17fde.... All fixtures use private HOME/XDG/network/Xvfb,
  absent DBus/NO_AT_BRIDGE and no live USB/user desktop pointer.
- Aggregate target/custom-drop/final/proof.json. Adapter source SHA
  36d4087a046d1c647037ffa1b61049e815216fe0d11cc68cba0a5c84b153f572.
  Cases under target/custom-drop/{drops,closed-drops,blank-drops,files,frames,release}.
  Final test-only popup rewrite rebuilt the test binary; earlier unaffected cases
  use the same unchanged adapter source. No redundant reruns needed.
- Clippy all-targets -Dwarnings, optimized build, Node JS syntax and diff whitespace
  checks pass. Rust changes after release build are comments and cfg(test) fixture
  strengthening only; shipped product logic is unchanged.

Remaining boundaries:
- A widget must accept native URI-list drag to reach the handoff. Frameworks
  requiring File items/types during hover still need work. isTrusted=true-only
  widgets cannot use the replay. Custom directory enumeration, declarative closed
  roots, unusual propagation and Wayland/manual gestures are not covered.
- No current installed plugin was specifically proven to use this widget pattern;
  this is broader inspector platform compatibility established by browser/GTK
  tests. Current10-plugin inventory and prior acceptance remain applicable.

Next: another concrete gap or stated custom-drop boundary, without inventing
vendor requirements. Prior REA sessions remain closed; no subagent this turn.

---

# Latest checkpoint: OBS reconnect repair installed, 16 October 2026

Goal ACTIVE. Previous turn was progress: Action Wheel backdrop blur installed.
This turn returns to installed plugin compatibility and fixes the still-present
unbounded OBS retry scheduling. No host renderer/UI changes this turn. Full parity
and user physical/long-running/provider boundaries remain incomplete.

Host unchanged: 157a33087d4479d1ea44c9d179c0c982a3dab71e23e5a3605738870db5b77cc0.
Installed OBS plugin: /home/jack/.local/share/deckforge/plugins/com.elgato.obsstudio.sdPlugin, adaptation patch version2.
Complete previous derivative rollback: /home/jack/.local/share/deckforge/plugin-backups/obs-20261016T114632173377Z
Pre-update saved-library backup: /home/jack/.local/share/deckforge/profile-backups/automatic-1792151191-925cd53a-ad14-422c-b91a-6ab04a60fb58.streamDeckProfilesBackup
SHA 517855f3295fd2a86add8a62722bbe09523a843109f303838c4dab23f5ebd35a.
Session/plugin-data hashes+modes and backup preferences unchanged. Running OBS and
Deckforge PID/starttimes unchanged. Entire installed plugin tree equals the tested
staged derivative. Receipt target/obs-reconnect/install.json. No restart, commit
or push. Restart OBS plugin or Deckforge activates the new files.

Finding and implementation:
- Inventory confirmed the same10 installed plugins; GitHub Utilities/UDP remain
  user-reported working. Current installed OBS obs.js still used250*(tries+1),
  while main.js launch handling did not reset stale tries. Prior OBS memory notes
  located the mechanism and old fixture; current source and new isolation tests
  independently revalidated it. Do not treat old live logs as current observations.
- scripts/patch-obs-linux.py patch version2 retains the original recording pause/
  resume _paused repair, caps scheduled retry delay to2000ms, clears a prior retry
  timer before rescheduling, and resets _connection_tries on applicationDidLaunch.
- Preserve expired _tryconnect handle as the original reconnect-enabled flag;
  clearing it after firing would break _on_close's existing retry path. Port
  staggering and loaded/version handshake remain unchanged. This does not claim
  broader cancellation of already-started pending WebSockets.
- Guarded upgrade requires --original-plugin pointing to authenticated original
  backup obs-20261015T190204395089Z. Validates old callback/source hashes, callback
  derivation, original connection files and version1 derivative manifest. Fresh
  installs authenticate original directly. Unknown/modified layouts refuse before
  writes. Version2 marker records original/patched hashes of all3 affected sources.
  Idempotence verifies those hashes. Stage then rename, with full predecessor and
  failed-rename rollback. A final guard rejects --original-plugin for fresh targets.

Installed source hashes:
- source/obs.js: fe561092e6b915a2b2a0cdb279d5f0b823a301f3f9616205557df9fde1a58b16
- source/main.js: ca5a3ca490abb9743dcfe2136ce9bd06e20f19951b0faedd4ef4d84bc48f50fe
- source/obs_frontend_recording.js: a0e0637fa953092a9c807e5a916270e3b54fa03f4a244a2d2c7a5688b19e4e3c

Evidence:
- tests/obs_linux_reconnect.cjs evaluates actual vendor classes with controlled
  timers: before40 attempts→10250ms, duplicate timers2, cancellation leaves1;
  after→2000ms, launch resets250ms, one timer, cancellation leaves0. Retry-enabled
  flag survives firing. target/obs-reconnect/timers.json.
- tests/obs_reconnect_interop.py loads actual plugin sources in hidden native
  WebKit with original worker timers. Private SDK+streamdeck-obs WebSocket servers
  finish version/loaded handshake.40 seeded stale attempts:10707ms baseline versus
 706ms patched launch. Forced socket loss after reseeding40 reconnects2454ms.
  Exactly1/2 connections observed for baseline/patched cases. Target
  obs-reconnect/native/proof.json records tested plugin hashes and host SHA.
  Only copied main.html receives diagnostic hooks; production sources are not
  replaced by mocks. Server is a protocol fixture, not a live OBS instance.
- Private HOME/XDG/network/Xvfb and absent DBus/NO_AT_BRIDGE; no user OBS, scenes,
  clipboard, hardware or account requests. This is transport/retry evidence,
  not a rerun of all19 actions. Earlier private real-OBS action checks remain
  applicable to unchanged action/bridge code.
- tests/obs_linux_callbacks.cjs still passes original failure and repaired pause/
  resume promises/state/notifications. callbacks.json.
- tests/obs_linux_patch.py passes authenticated fresh/upgrade tree equivalence,
  idempotence/no additional backup, modified v1/v2 refusal without mutation,
  unexpected method refusal, original/current source preservation and invalid
  original override refusal. installer-proof.json. After production update this
  fixture uses the retained version1 rollback as --current.
- Python compile, Node syntax and git diff --check pass. No Cargo build needed;
  installed host157a3308... and previous host tests remain valid.

Docs updated in plugins/obs-linux/README.md, OBS_BRIDGE.md and compatibility ledger.
Memory files were read for task history only and were not changed. Native REA
sessions from previous work remain closed. Next: another concrete plugin/UI/OS
parity gap; do not repeat completed OBS retry or graphics work without new evidence.

---

# Latest checkpoint: Action Wheel backdrop blur installed, 16 October 2026

Goal ACTIVE. Previous turn was progress: accented/ligature text shaping installed.
This turn closes the omitted side-card backdrop blur using static native evidence
and native Linux tests. Exclusions/deferred work and physical/long-running user
acceptance remain unchanged. Do not mark the full parity goal complete.

Installed/tested SHA 157a33087d4479d1ea44c9d179c0c982a3dab71e23e5a3605738870db5b77cc0.
Rollback: /home/jack/.local/bin/deckforge.before-wheel-blur-20261016T113851238554Z
Rollback SHA 12d5911f0aa3d9cbe9b2fe16d716690f88ef016db00c5ead33a46908fdfee57a.
Pre-update backup: /home/jack/.local/share/deckforge/profile-backups/automatic-1792150731-8500b819-0528-4499-8ea9-a7fe84365a14.streamDeckProfilesBackup
SHA 65a585132065e85ef9cce157145bb3edad7bb13a1e9af4fd676527d9248bc2c3 (504105 bytes).
Session/plugin-data hashes+modes, backup preferences and running process unchanged;
all six ownership receipt hashes verified. --without-bundled-plugins. No restart,
commit or push. Receipt target/wheel-blur/install.json; quit/reopen activates it.

Native investigation (backup_transaction; REA skill authorized independent work):
- target/wheel-blur/native-reference/findings.md, rea-bundle.json and
  analysis-snapshot.json exported; owned session CLOSED. Exact same7.6 executable
  SHA2963df27b13f97e5736e3f931348d89d2f693109f3cb9dc3c9899300e35ea9e3.
- Layout/update2c5d30: two children enable BOTH inset54px crops x43/103,y15;
  three+ enable x21/125,y15. Zero/one none. Each rounded clip radius9, z1–4.
- Full/incremental compositor5a7650/5a7b60 obtains exact lower-z crop, starts
  opaque black, no radius expansion. Element painter5add30 blurs crop then clips
  before own-element opacity/content. Normal child cards at z11–19 remain sharp.
-5bd2d0/5bd4a0/5bc7a0/5bd7e0/5be4d0: sigma16 → radii15,15,16; H,H,H,V,V,V;
  reflect101 edges; all4 straight ARGB32 channels rounded after each pass.
  Exact right reflection is2*width-2-i. Blur regions stay fixed during carousel;
  animation z20/hole-10 retains backdrops below z10 while excluding static cards.
- image0.25.10 fast_blur differs (radii15/15/17, clamp, alternating H/V), so it is
  not the final implementation. Qt antialiasing and higher-level device scaling
  remain boundaries; no Windows runtime pixel claim.

Implementation: src/host/wheel.rs paint_backdrops runs once before the static /
carousel branch. Exact54px crops are composed over black, filtered with a small
wheel-local sliding-window helper, rounded and overlaid at full opacity. No new
library, cache or saved fields. All horizontal passes precede vertical passes.
Foreground card opacity, press scale, artwork and selection/input remain separate.

Validation:
- Installed baseline12d5911... retained stripe contrast101 behind every sampled
  two-/three-child side card. target/wheel-blur/before/comparison.json.
- tests/wheel_blur_interop.py final contrast1/2/1, selected red artwork and outside
  pixels unchanged. Four imported wheels cover1/2/3 children and both2-child
  selections. Native WebKit/restart frames identical; export preserves unknown
  fields and byte-exact original artwork after source archive deletion.
- Native Counter wheel fixture passes9carousel frames/9press frames, settling,
  selection/Show/options/library-drop/input and restart. target/wheel-blur/wheel.
- Before/after200x100 strip images plus native.png visually reviewed. Private
  HOME/XDG/network/Xvfb, absent DBus and simulated USB. No live app/clipboard actions.
- Wheel host13 + animation4 tests pass. New tests cover exact crop/rounded bounds,
  no blur0/1, transparent hidden RGB, and reference-filter checksum. Independent
  slow convolution in target/wheel-blur/kernel_reference.py gives
  282ed548e3bb177f3bc433c17a23ad67b1c8608d699a632a1745dd466daa0700.
  All possible31/33-byte window sums prove integer rounding equals native f32 rule.
- Clippy all-targets -Dwarnings, optimized build and git diff --check pass. Final
  native/process proofs match installed157a3308.... Existing title/SDK export
  evidence remains applicable; no unrelated renderer/frontend code changed.
- Corrected stale WHEEL_ANIMATION.md text claiming press return phase was pending;
  that was already implemented. Updated parity row and backdrop documentation.

Next: another concrete UI/plugin/OS parity gap. Do not repeat finished wheel
blur/press/carousel or title-shaping investigations without new evidence.

---

# Latest checkpoint: accented title and feedback shaping installed, 16 October 2026

Goal ACTIVE. Previous goal turn was progress: title outlines installed. This turn
reproduces and fixes character-at-a-time rendering of combining accents/ligatures.
Arabic remains excluded; no UI localization or paragraph bidi work was added.
Full parity, physical acceptance and long-running user acceptance remain open.

Installed/tested SHA 12d5911f0aa3d9cbe9b2fe16d716690f88ef016db00c5ead33a46908fdfee57a.
Rollback: /home/jack/.local/bin/deckforge.before-title-shaping-20261016T112451005377Z
Rollback SHA 5775b88cab9840a6cce976e86522e475e2e6be5defce158417f67f40ee1cf8ee.
Pre-update backup: /home/jack/.local/share/deckforge/profile-backups/automatic-1792149891-fbfa3b92-8522-40ce-b9e4-25a946bd2ab2.streamDeckProfilesBackup
SHA b8d67339cb593550104c6731c289b583b5f2fcd12cd1eed325892a1aa001947e (504106 bytes).
Session/plugin-data hashes+modes, backup preferences and running process unchanged;
all six ownership receipt hashes verified. --without-bundled-plugins. No restart,
commit or push. Receipt target/title-shaping/install.json; quit/reopen activates it.

Implementation:
- src/render.rs Typeface retains Harfrust ShaperData beside the existing source
  bytes/index and Fontdue rasterizer. Direct harfrust0.12 reuses the already locked
  SVG dependency. Each horizontal line shapes once into glyph IDs, x/y offsets,
  advances and UTF-8 cluster boundaries. Fontdue metrics/rasterize_indexed and
  ttf-parser outline paths consume those same glyph IDs/positions.
- Key titles, styled feedback titles and ordinary feedback text share shaping.
  Font-provided kerning/substitution replaces character iteration. Synthetic
  italic outlines include mark baseline offsets. Underline, title style, opacity,
  clipping, outline defaults and saved data contracts remain intact.
- Ellipsis chooses complete shaped clusters with bounded binary search and shapes
  the prefix with its ellipsis. No detached combining mark or split ffi ligature.
  Existing text bounds/offscreen culling remain; saved title text is never Unicode
  normalized or replaced with glyph/ellipsis data.
- Single horizontal LTR run remains the existing layout policy. Per-character
  fallback, mixed-script segmentation, paragraph bidi and Windows pixel metrics
  remain unproven/unimplemented. Do not claim universal complex text parity.

Evidence:
- Existing native TextLayer findings establish QPainter text/path drawing.
  Qt primary text-shaping explanation: https://www.qt.io/blog/text-improvements-in-qt-6.7
  Local harfrust0.12 API and usvg0.48.1 shaping callsites informed implementation.
  No new REA session was opened; previous sessions remain closed.
- Installed baseline5775b88... failed unit canonical-equivalence test and all3
  real-host image pairs: Café/Cafe+combining acute, Åse/A+ring, office/o+ffi ligature.
  target/title-shaping/before/comparison.json + baseline-process.log.
- tests/title_shaping_interop.py final proof has3 equal RGB pairs, native size24→18
  and Sans→Serif edits, full restart, original text code points/unknown fields and
  source PNG export after source profile deletion. Reuses the shared native font
  edit SCRIPT from title_outline_interop. Native edit.png visually inspected.
- Existing outline native fixture passes target/title-shaping/outline, preserving
  zero/thin/thick/default/negative semantics through edits/restart/export.
- tests/layout_text_interop.py now additionally sends equivalent accented strings
  through unchanged SDK2.0.4 and compares real WebKit dial frames in all3 overflow
  modes. target/title-shaping/feedback/native-result.json records3 equivalent pairs.
  Long feedback1/16-line cases measured0.0408/0.0219s in isolation; neighbors intact.
  Earlier same-build unextended run measured0.0413/0.0221s. No broad latency claim.
- Focused Rust render23, host appearance17, host display9 pass. Clippy all-targets
  -Dwarnings, release build and git diff --check pass. No frontend source changed.
  Original profile/export semantics checks from previous turn remain applicable;
  this turn's native export checks cover unchanged Unicode/source bytes directly.
- Every final process/native proof matches installed12d5911.... Private HOME/XDG,
  network namespace and Xvfb; absent DBus/NO_AT_BRIDGE. No real USB/clipboard/app
  actions, live account writes or production restart.

Next goal work should choose another concrete remaining UI/plugin/OS gap from the
ledger. Do not repeat finished title/outline investigations or completed tests.

---

# Latest checkpoint: key title outlines installed, 16 October 2026

Goal ACTIVE. This turn closes the ignored imported OutlineThickness rendering
gap. GitHub Utilities and UDP remain user-reported working. Full parity remains
incomplete; exclusions, Arabic exclusion and deferred catalog polish unchanged.

Installed/tested SHA 5775b88cab9840a6cce976e86522e475e2e6be5defce158417f67f40ee1cf8ee.
Rollback: /home/jack/.local/bin/deckforge.before-title-outline-20261016T111634304106Z
Rollback SHA 6b429f6c4dfcadb37e8bffe73e8b20c71f7084223d1b291f3e8a7f897864e53d.
Pre-update backup: /home/jack/.local/share/deckforge/profile-backups/automatic-1792149394-f1ea0008-4543-43af-ab1f-37447d59779b.streamDeckProfilesBackup
SHA 9bff8286d12923a7796fb9888c5e9da425c35c560887d3009fc9d5355d8960e4 (504107 bytes).
Session/plugin-data hashes+modes, backup preferences and running process unchanged;
all six ownership receipt hashes verified. --without-bundled-plugins. No restart,
commit or push. Receipt target/title-outline/install.json; quit/reopen activates it.

Implementation:
- TitleStyle retains signed outline_thickness (default2) and maps the original
  OutlineThickness state field. Zero disables, negative values render as2 without
  rewriting the stored value. Materialization/global defaults/reset use the same
  eight-field style model. SDK event_style explicitly emits only its seven fields;
  local snapshots retain outlineThickness for editor draft preservation.
- Renderer retains validated source font bytes/index alongside Fontdue and uses
  ttf-parser glyph paths from the same face. Retained source bytes count in font
  cache accounting. Direct ttf-parser0.25 reuses the existing locked version.
- Shared title layout builds the path and text fill together; tiny-skia strokes
  the complete path before compositing the fill. RGBA30,30,30,180; height/72 width;
  square caps/bevel joins. Underline rectangles join the path. Key outlines do not
  leak into dial feedback title rendering. Offscreen culling includes stroke
  extent. Extreme positive widths cap at four canvas dimensions for bounded
  rendering only; original integers remain portable. Existing Linux layout/font
  metrics remain; no claim of pixel equivalence with Windows.

Native evidence: target/title-outline/native-reference/findings.md,
rea-bundle.json and analysis-snapshot.json. Static inspection of supplied7.6
AppExecutable, SHA2963df27b13f97e5736e3f931348d89d2f693109f3cb9dc3c9899300e35ea9e3.
TextLayer setup5d0640/draw5d0a10 establishes width/default/colour/stroke-before-fill.
Shared native QFont covers underline; Qt6.8.3 source corroborates underline paths,
but exact bundled Qt rasterizer was not independently validated. Dial feedback
3bc450 emits only title enabled/color. REA session CLOSED.

Validation:
- Baseline target/title-outline/before: widths0/1/4 all had identical RGB hash
  4e88a87e... and zero nonwhite pixels on white artwork. Final native fixture has
  counts0/762/2276; width2, negative1 and omitted widths match (1290 pixels).
- tests/title_outline_interop.py uses private HOME/XDG/network/Xvfb, absent DBus,
  NO_AT_BRIDGE, simulated hardware. Native size24→18 and Sans→Serif yield distinct
  completed draft pixels, preserve outline4 on Save, survive full restart, and
  export explicit widths/unknown fields/settings plus byte-exact source PNG after
  source profile deletion. target/title-outline/final/proof.json; edit.png viewed.
- Existing native global_fonts_interop passes unchanged SDK2.0.4: Apply/Revert,
  custom-style isolation, reset, three SDK notifications, restart/export. Artifacts
  target/title-outline/global-fonts. All native proofs match installed SHA.
- Focused tests: render20, appearance20, global_fonts2, font_preferences2,
  display9, history12, export13 plus2 original-installer ignored fixtures, and
  backup_export5. Clippy all-targets -Dwarnings passes; release build passes.
- Wider export filter exposed an old backup-export test expecting original
  package.json bytes although the exporter intentionally enriches RequiredPlugins
  for ordinary resource-free actions. Updated that assertion to require the exact
  enriched JSON plus original unknown field; no backup production code changed.
- Initial native harness selected a stale inspector before React remounted it;
  now waits for selected index before opening Appearance. Text fixture now uses
  valid pastedText/isTypingMode fields rather than assuming legacy normalization
  adds no defaults. These were fixture corrections, not product failures.

Physical acceptance and full Windows typography/shaping remain separate. Do not
repeat completed outline research or repeat broad testing without a new change.

---

# Latest checkpoint: global font defaults installed, 16 October 2026

Goal ACTIVE. Previous turn was progress (feedback cache repair). This turn adds
Preferences > Style, explicit global Apply/Revert and per-state Reset title style.
The full parity goal remains incomplete; exclusions/deferred work unchanged.

Installed/tested SHA 6b429f6c4dfcadb37e8bffe73e8b20c71f7084223d1b291f3e8a7f897864e53d.
Rollback: /home/jack/.local/bin/deckforge.before-global-fonts-20261016T105235596031Z
Rollback SHA 4eed6f79486d9a224ba31f0fe53e6e761252e27f5b3eb24e22be173eeff9d004.
Pre-update backup: /home/jack/.local/share/deckforge/profile-backups/automatic-1792147955-26741cbc-b37c-4130-a2ef-4361734612f7.streamDeckProfilesBackup
SHA 3c543d111bb33bd3f6191c82b3e174e59106c77327c6abd73a4565ca839ebbfa (504101 bytes).
Session/plugin-data hashes+modes, backup preferences and running process unchanged;
all six ownership receipt hashes verified. --without-bundled-plugins. No restart,
commit or push. Receipt target/global-fonts/install.json; quit/reopen activates it.

Implementation:
- src/global_fonts.rs models validated key TitleStyle and dial showTitle/titleColor.
  Saved/Host/persistence/snapshot expose app-wide font_preferences; defaults retain
  Linux Arial12 behavior. src/host/font_preferences.rs warms fonts before locking,
  compares typed expected preferences, rolls back failed persistence, redraws all
  devices and notifies changed visible SDK actions. No action settings rewritten
  by applying global defaults. Prefs are separate from profile export/history.
- appearance::migrate materializes omitted fields of present custom styles using
  the global key defaults at parse/hydration time. Existing explicit JSON values
  and unknown fields are retained. Raw configured States are authoritative;
  existing Linux-created manifest styles stay instance defaults. Style resolution
  selects requested state's custom style, then custom state0, then controller
  defaults. Global dial visibility/color overlays leave layout typography intact
  when no custom style exists. Neo infobar behavior is unchanged.
- reset_style clears one style record, preserving Title/Image/settings/unknowns.
  LinkedTitle=true routes edits/reset to0; dial edits also use0. Getter itself
  does not force0. UI label Reset title style is accurate even when state0 remains
  custom. Appearance drafts/preview/save/history share existing paths.
- GlobalFontSettings supplies Style tab fields, local Apply/Revert, stale-draft
  notice, retained form drafts, validated pending number input and visible color
  swatch/hex controls. Plain color inputs initially appeared blank; visual review
  caught that and final build uses existing colour-control styling.

Native reference (static only; backup_transaction session CLOSED):
`target/global-fonts/native-reference/findings.md`, rea-bundle.json,
analysis-snapshot.json. Any of8 explicit style fields (including OutlineThickness)
creates an optional whole custom style, even if values look like defaults. Parser
fills omitted fields from current global keypad style. No equality heuristic.
LinkedTitle lives at action root and defaults false. Reset clears one presence
flag; effective getter has state0 fallback. Upstream manifest-to-instance creation
was not fully traced. Keep Linux creation policy and native getter evidence
separate. OutlineThickness is preserved and detected, not newly rendered.

Validation in target/global-fonts:
- before.log: installed4eed6f79 lacks Style preferences.
- final/proof.json: final6b429f6c real native WebKit with unchanged SDK2.0.4.
  Apply/Revert, unsaved draft retention across same-host close/show, ordinary key
  update, custom17/18pt isolation, dial title hiding, reset preview/save,3SDK
  style notifications, full restart and export preserving inherited/custom states.
  SDK file hashes retained. Uses private HOME/XDG/network/Xvfb, absent DBus,
  NO_AT_BRIDGE, simulation; no live app, clipboard or USB activity.
- style/proof.json and style/style.png: actual Preferences Style panel at1180x850,
  no horizontal overflow; final visible green/white swatches and hex fields
  inspected. Capture helper is target/global-fonts/capture_style.py.
- model.log2, preferences.log2, appearance.log16 plus reset.log1, display.log16,
  history.log18, export.log14, original-profiles.log2 ignored-by-default artifact
  tests explicitly run and passed, key-images.log2, backups.log9.
- frontend-all.log41 tests initially; frontend-style-final.log4 final global form
  cases replace initial3.42 distinct relevant frontend tests. TS/Vite, Clippy
  -D warnings and release build passed. source-sha256.json identifies dirty input.

Boundaries: global font application and state/reset contracts are implemented;
exact native manifest-default materialization, Windows font metrics/shaping and
physical acceptance remain separate. Empty/custom font-family fallback retains
existing Linux policy. The initial startup metadata audit found no actionable
new startup defect; public Global Font Settings guide revealed this actual gap.

Next: return to remaining concrete parity gaps. Do not repeat completed style,
cache, container, file-control or font-visibility work. Continue preserving user
profiles/credentials and already-tested runtime; installed originals and all prior
rollback binaries/backups remain available.

# Latest checkpoint: feedback image cache repaired, 16 October 2026

Goal ACTIVE. Previous turn was progress (long feedback text stall repaired).
This turn fixes feedback pixmap memory use/cache-name collisions and establishes
native pixmap versus movie playback boundaries. Full parity remains incomplete.

Installed/tested SHA 4eed6f79486d9a224ba31f0fe53e6e761252e27f5b3eb24e22be173eeff9d004.
Rollback: /home/jack/.local/bin/deckforge.before-feedback-cache-20261016T100043234652Z
Rollback SHA ea27d1be3fd6e89dc25fa12849e99c82dcab79ac31efe9cba10b75a30c1cfbc3.
Pre-update backup: /home/jack/.local/share/deckforge/profile-backups/automatic-1792144843-5b4a9762-a5cc-4b67-b191-7c9645e52d17.streamDeckProfilesBackup
SHA 8c1f16ba24cb7b81363c46bad0bacc829ddb3c152d1b1966dec6deb41917d46a (504105 bytes).
Session/plugin-data hashes+modes, backup preferences and running-process identity
unchanged. All six installer receipt hashes checked, --without-bundled-plugins.
No app restart, commit or push. Receipt target/feedback-cache/install.json.

Feedback caches now store the same Triangle resample used for the item's actual
rectangle. Original bytes and rendered pixels remain unchanged. Cache signatures
check both source and dimensions, so rectangle changes cannot reuse an undersized
image. New feedback: key prefix separates arbitrary layout keys from internal
encoder background/icon caches; setFeedback invalidates that namespace.

Evidence in target/feedback-cache:
- before.log: regression reproduced 25,165,824 retained bytes for 12,000 displayed
  pixels. Final test passes with at most 48,000 bytes and exact RGBA comparison.
- collision-before.log: feedback item named deckforge:encoder-background changed
  the second render despite no update. Isolated cache naming fixes this.
- before/proof.json vs after/proof.json: unchanged SDK2.0.4 file pixmaps have exact
  matching RGB hash9522590625401fa3eb34fa07092e27da64545b88a7ad861e3bebe9fc7cb7e3c8.
  Updating one image retains sibling pixels and original source bytes. Host RSS
  growth observed78,216KiB before /6,964KiB after; this is environment-specific.
- after/native-result.json: real WebKit restart retains updated blue item. Native
  screenshot inspected. Private HOME/XDG/network/Xvfb, absent DBus/NO_AT_BRIDGE,
  simulation; no live app, clipboard or USB tests.
- display.log16 tests; encoder.log1; Clippy -D warnings and release build pass.
  comparison.json and source-sha256.json retain bounds/provenance.

Animation audit (backup_transaction worker, bounded static REA skill workflow):
`target/feedback-animation-reference/findings.md`, rea-bundle.json85 records,
analysis-snapshot.json39 workflow entries, reused-provenance.json. Session CLOSED.
Native7.6 pixmap loader0x1405c1a00 reads one QImage then converts/stores QPixmap;
no retained animation scheduler. ev_7541f1fef4f62cef71e22eabeec9e510dbd995b572f3e30201d91c40166df541.
Separate factory0x1405b5580 movie→0x1405b9d10 owns QMovie/cache/frameChanged.
Factory evidence ev_dc2e4669defe65e6fd5aea3990aaeb117944128e9eaeeb553b730b77198d881d;
layout-builder/movie evidence ev_c909eef45060ee0c8185501453f6c290c084dc9d32e4d598dbd676f7bc38e3a7.
Plugin custom-JSON admission and codec availability remain unproven; public schema
lists only text/pixmap/bar/gbar. Do not equate separate native movie support with
automatic pixmap playback. No original binary execution or feedback-animation
implementation. Ledger corrected: automatic pixmap animation is not demonstrated
missing vendor functionality. Existing explicit animated setImage extension stays.

Next: broader parity audit or focused native custom-layout admission work if it
answers a real plugin contract question. Do not add undocumented movie behavior
without tracing its plugin loader/validation path. Platform-specific plugins,
exact native composition/title fallback and physical acceptance remain explicit.
User exclusions, deferred catalog polish and GitHub Utilities/UDP working report
are unchanged.

# Latest checkpoint: feedback text stall fixed and installed, 16 October 2026

Goal ACTIVE. Previous turn was progress (nested dial controls installed).
This turn returns to SDK compatibility and fixes long feedback text rendering.
Full parity remains unproven; exclusions/deferred work unchanged.

Installed/tested SHA ea27d1be3fd6e89dc25fa12849e99c82dcab79ac31efe9cba10b75a30c1cfbc3.
Rollback: /home/jack/.local/bin/deckforge.before-layout-text-20261016T095110943661Z
Rollback SHA 902f06578e594b68700a6897fd9955f423e2c5fefb08acfbc21adbca4dfd6d7f.
Pre-update backup: /home/jack/.local/share/deckforge/profile-backups/automatic-1792144271-5c259d9e-9f6d-4ec7-9dad-a1a3f61aa403.streamDeckProfilesBackup
SHA 9844073ceccdad556aaec1aeb70fd72d42af628d8a436c11987bc4e07a466ec4 (504101 bytes).
Saved session/plugin-data hashes+modes, backup preferences and running process
unchanged; all six ownership receipt hashes verified. --without-bundled-plugins.
No restart, commit or push. Receipt target/layout-text/install.json.

Current official SDK command/layout docs checked; no new missing command was
established. Generic layout_text had quadratic ellipsis fitting and rasterized
all offscreen glyphs. src/render.rs now reuses title_width/elide_title, applies
font kerning in drawing as well as measurement, and bounds bitmap rasterization
to intersecting glyphs. Existing100-line/4096-character-per-line limits retained.
No profile/schema or plugin source change. Arabic/complex shaping remains excluded
or unimplemented as previously recorded; no pixel-identical Windows claim.

Evidence in target/layout-text:
- before/proof.json, installed902f0657: one4097-char line0.2234s;16lines/65552chars
  2.6072s. Real unchanged SDK2.0.4 setFeedback plus getSettings barrier.
- after/proof.json, finalea27d1be: same cases0.0409s/0.0214s, neighbor unchanged;
  native WebKit flag true. Local observed timings include IPC/save/poll overhead.
- after/native-result.json and clip/ellipsis/fade PNGs:3distinct modes, neighboring
  green rectangle intact. Ellipsis/fade images inspected.
- render-final.log18 renderer tests; display.log14 host display/target tests;
  Clippy -D warnings and release build passed. source-sha256.json records dirty
  render source and regression fixture; final source-only test change writes
  preliminary timing.json instead of premature proof.json, no behavior change.
- SDK dial/connection hashes recorded unchanged. Private HOME/XDG/network/Xvfb,
  absent DBus and NO_AT_BRIDGE; simulation, no USB/live app restart.

Next: continue broader SDK/plugin parity gaps using concrete evidence. Public
feedback layout contract is broadly implemented; remaining animation/runtime,
platform-native plugin dependencies, exact vendor raster behavior and physical
acceptance must stay explicit. Do not mark whole goal complete from this fix.

# Latest checkpoint: nested dial background controls installed, 16 October 2026

Goal ACTIVE. Previous goal turn was progress (child font/icon appearance editor).
This turn exposes existing background cropping/removal and feedback-icon visibility
for saved Dial Stack children. No full parity claim; user exclusions and deferred
background/screensaver catalog polish remain unchanged.

Installed/tested SHA 902f06578e594b68700a6897fd9955f423e2c5fefb08acfbc21adbca4dfd6d7f.
Rollback: /home/jack/.local/bin/deckforge.before-nested-encoder-appearance-20261016T094404319917Z
Rollback SHA a65a6ac93c445eb46eedad57866acd182ca2c87f8f978729313b8515af552d71.
Pre-update backup: /home/jack/.local/share/deckforge/profile-backups/automatic-1792143844-b36d3850-bc2e-475d-a7a6-9cdfdb98d2cd.streamDeckProfilesBackup
SHA a96d4faad3929ff74a77351f11d49f13829958a276c2ed7b163723a0285d54fa (504107 bytes).
Session/plugin-data hashes+modes, backup preferences and running process unchanged;
all six installer ownership-receipt hashes verified. --without-bundled-plugins.
No restart/commit/push. Install receipt target/nested-encoder-appearance/install.json.

Frontend-only change: EncoderAppearanceControls is shared by canvas and selected
stack-child editors. It dispatches existing encoder_appearance commands with the
exact context and captured field value. Sequence forwards onCustomizeBackground
through nested editors; App opens the existing ImageCropper on the child's context,
device and previous background reference. Saved/readonly/display/busy guards apply.
No host/schema change or duplicate crop implementation. Parent background
precedence is unchanged and may obscure a child's background when explicitly set.

Evidence in target/nested-encoder-appearance:
- before.log: installed a65a6ac9 reproduced missing child background controls.
- verified/proof.json: final902f0657 actual WebKit child controls, IconVisible=false
  without parent/sibling mutation, blank crop Cancel, exact child target, retained
  crop across same-host close/show, Set Image, Remove/Undo, unknown fields and
  settings intact. Full restart and profile export after source deletion preserve
  one200×100 blue PNG; both prepared strip frames have blue pixel(5,5).
- verified/edit.png inspected; parent shows selected child's blue background and
  its own icon checkbox remains unchanged. edit-strip/restart-strip PNGs retained.
- frontend.log:App25,Sequence10,SequenceDrag7,ImageCropper3 passed; controls.log:
  shared-controls2 plus SequenceDrag8 passed.48 distinct focused tests total.
  TypeScript/Vite/release build passed. Source hashes include embedded HTML.
- Initial native Undo click raced ahead of the removal snapshot in React. Final
  test waits for disabled Remove background before Undo; this binds the gesture
  to the displayed history revision. No product history change was needed.

Native test seeds the file path/rectangle into the already UI-created crop draft,
then recreates its window and uses Set Image. It does not test a real file chooser,
physical pointer or USB. Private HOME/XDG/network/Xvfb, absent DBus, NO_AT_BRIDGE.
No live runtime restart or user-state testing. Hardware acceptance stays with user.

Next: return to the broader feature/plugin ledger and choose a concrete functional
gap. Wheel blur/title fallback/overlap, richer SDK/layout behavior and platform
plugin dependencies remain open; avoid treating these small UI milestones as full
parity. GitHub Utilities/UDP are user-reported working. Dynamic closed/blank popup
file controls, child appearance and nested crop UI are already delivered.

# Latest checkpoint: child appearance editor installed, 16 October 2026

Goal ACTIVE. Previous turn was progress (configured container drops installed).
This turn exposes existing host appearance editing for saved container children.
Exclusions/deferred work unchanged; broader parity remains incomplete.

Installed/tested SHA a65a6ac93c445eb46eedad57866acd182ca2c87f8f978729313b8515af552d71.
Rollback: /home/jack/.local/bin/deckforge.before-child-appearance-20261016T093804440395Z
Rollback SHA f3db02b2a1acda50add970a4bcf2aa6c7844978ad2c50e1dce12e9b49e9377b1.
Pre-update backup: /home/jack/.local/share/deckforge/profile-backups/automatic-1792143484-209192f1-c955-4974-ab8b-6d39437eafe1.streamDeckProfilesBackup
SHA 4350db6bd7858774bf41a31ab7a69451afbc3cbffa9546e76e261c25aa75e824 (504108 bytes).
Session/plugin-data hashes+modes, backup preferences, running-process identity
and six ownership receipt hashes unchanged/verified. --without-bundled-plugins.
No app restart, commit or push. Install receipt target/child-appearance/install.json.

Sequence selected-child UI now offers Edit child appearance. It is disabled for
unsaved/read-only containers and displayless encoders, and is propagated through
nested editors. ChildAppearance.tsx reuses AppearanceEditor/model draft/command
helpers. Its modal supports per-state titles/fonts/icons, preview, Save/Revert/Cancel,
state/device guards, missing-child handling and grouped history. Host appearance
code is unchanged. App retains the dialog draft through ui_state across window
recreation. Do not claim unsaved drafts survive full host termination; the normal
UI persistence subset differs from in-process window recreation.

Operation ID guards late picker callbacks. Cancel/Revert clear appearance-only
transient number text; Revert remounts editor fields. Save rejects incomplete
appearance text retained on a different state. Backup restore clears this dialog
alongside other editors. Root structural drafts must be saved/reverted first.

Evidence in target/child-appearance:
- before/draft-result.json: installed f3db02b2 lacks child appearance button.
- release/proof.json: final a65a6ac9 actual WebKit, three completed font previews
  (DejaVu Sans11, Sans23, Serif23), icon-library choice, unchanged saved action
  before Save, same-host window close/show draft restoration, saved child font/
  icon and wheel redraw, untouched sibling/settings, Cancel, full host restart
  and original-byte profile export after source PNG deletion.
- release/font-0/1/2.png and draft.png; completed typography images and final
  editor screenshot inspected. Prior fonts/ images also inspected.
- frontend.log:43 focused tests initially; child-final.log:4 final component
  tests. Reused7 SequenceDrag,8 Appearance and25 App tests (44 total), with
  frontend-final.log rerunning App25 and component3 before final hidden-field
  guard; final4 covers that added guard. TypeScript/Vite/release build pass.
- source-sha256.json identifies final dirty sources, embedded HTML and test.

Test repairs and evidence boundaries: bridge API is frozen, so a test attempt to
replace pick_file was invalid; use genuine nested IconLibrary controls instead.
Wait after selecting a row for React to expose its editor. Handle null startup
ui_state. For draft preservation, close/show the same private host, not process
restart. Image src can temporarily revert to saved artwork while a preview is
pending; wait for aria-busy=false AND Draft appearance preview before comparing
pixels. Initial intermediate-image checks were not sufficient; final release
fixture uses completed previews. No native file chooser or physical hardware
acceptance claim. Tests isolate HOME/XDG/network/Xvfb and use absent DBus,
NO_AT_BRIDGE, simulated devices; no live app restart or user-state test edits.

Remaining: nested encoder background crop UI, wheel title fallback/blur and
exact overlap behavior, broader SDK/platform dependencies and physical
acceptance. Continue from authoritative parity ledger without declaring full
completion. GitHub Utilities/UDP remain user-reported working.

# Latest checkpoint: configured container drops installed, 16 October 2026

Goal ACTIVE. Previous goal turn was progress (installed Action Wheel touch
animation). This turn closes configured canvas-to-container drag/drop. Broader
parity requirements and existing exclusions/deferred work remain unchanged.

Installed/tested SHA f3db02b2a1acda50add970a4bcf2aa6c7844978ad2c50e1dce12e9b49e9377b1.
Final rollback: /home/jack/.local/bin/deckforge.before-container-drop-20261016T092336680247Z (intermediate ca4ce749 build).
Pre-milestone rollback: /home/jack/.local/bin/deckforge.before-container-drop-20261016T092152514298Z
contains 0e2b4b8a75a117fbcc7d98b70a8c1c6d3124731f8b7bb28a87fd1a139e0701be.
Final pre-update backup: /home/jack/.local/share/deckforge/profile-backups/automatic-1792142616-0be35e53-b274-4952-b1cb-b23dd225f3a1.streamDeckProfilesBackup
SHA ce5fa024f8d7d6476c70d92e0804784db90d891da1165ad629d8703b4afcb031 (504104 bytes).
Installation guards verified session/plugin-data hashes+modes, backup preferences,
running-process identity and all six ownership-receipt hashes. No app restart,
commit or push. Bundled plugins untouched; quit/reopen activates the new host.
Receipts: target/container-drop/install.json and initial-install.json.

Implementation: Sequence accepts configured canvas slot drag MIME. Normal drop
moves, Ctrl/Meta copies; list position/gesture target and saved destination raw
are passed to child_transfer. App guards source/destination drafts, busy/read-only
state and source presence. Host captures source directly and reuses nested paste
validation/materialization/publish; clipboard unchanged. History records move/copy.
Settings, unknown data, artwork, resources and folders use the existing ownership
transaction. Failed persistence leaves graph/source intact. Existing library
and within-sequence reorder drops keep their draft behavior.

Important discovered interaction: App dragstart selected the source and removed
the open destination inspector. The initial native test dispatched drop in the
same JavaScript task, missing the React flush. Screenshot review found this.
Canvas dragstart now leaves selection unchanged. Native test pauses150ms between
start and drop and asserts the target remains attached. Intermediate installed
ca4ce749 reproduced this error and was replaced without restarting the user app.

Evidence, target/container-drop:
- before/drop-result.json on 0e2b4b8a: Configured drop was not accepted.
- selection-before/drop-result.json on ca4ce749: Drag start replaced inspector.
- verified/proof.json on final f3db02b2: native WebKit Ctrl-copy into Wheel,
  move into Multi and Dial Stack, UI Undo/Redo, unchanged clipboard, restart and
  two original-byte artwork copies in export after deleting source PNG.
  Verified/drop.png inspected: destination Dial Stack remains selected/open.
- host.log:30 transfer tests; drop-host.log:2 focused tests after adding actual
  undo/redo assertions. Covers resources, independent copy, clipboard, stale and
  incompatible targets, self-move rejection, failed-save rollback and move.
- frontend-drag.log:6 tests; frontend-app-final.log:25; Sequence.test.tsx10 passed
  in frontend.log. Initial jsdom Ctrl-drop test needed explicit event properties
  like the existing App test; no product modifier change needed.
- frontend-build.log, clippy.log, build.log passed. source-sha256.json includes
  tested dirty source and embedded frontend artifact identities.

Native tests use private HOME/XDG/network/Xvfb, absent DBus and NO_AT_BRIDGE,
no USB or live-user-state writes. DOM drag events exercise actual app handlers;
physical pointer/Wayland drag acceptance remains open. No full parity claim.

Next: choose another concrete outstanding ledger gap. Child appearance UX,
full wheel title fallback, other SDK/layout gaps and native platform dependencies
remain; keep hardware acceptance with user. GitHub Utilities/UDP were user-reported
working and do not need speculative repairs.

# Latest checkpoint: Action Wheel touch animation installed, 16 October 2026

Goal ACTIVE. GitHub Utilities and UDP are working according to the user; do not
invent failures for those plugins. Existing exclusions/deferred work unchanged.
This milestone completes touch press animation, not the overall parity goal.

Installed/tested SHA 0e2b4b8a75a117fbcc7d98b70a8c1c6d3124731f8b7bb28a87fd1a139e0701be.
Rollback: /home/jack/.local/bin/deckforge.before-wheel-press-20261016T091513221834Z
Rollback SHA: 60ff2df4f81f9b92eb6f7fd11b99bf0cbcb78d04e493f4bc35288d08702cc16b.
Pre-update profile backup: /home/jack/.local/share/deckforge/profile-backups/automatic-1792142113-0ebd66c1-b574-4b7b-b80c-d20938be1549.streamDeckProfilesBackup
Backup SHA: 077391ca26f0e68e4a6a4eccf46c0426a106ce8181420dc967270d6ee9108b04 (504107 bytes).
Session/plugin-data hashes and modes, backup preferences, running process identity
unchanged. Installed without bundled plugins, all six ownership receipt hashes
verified. No restart, commit or push. Quit/reopen activates the installed host.

Native static evidence finalized and session closed by backup_transaction worker:
`target/wheel-press/native-reference/{findings.md,contract.json,layout-proof.json,
rea-bundle.json,analysis-snapshot.json}`. Defaults: 200 ms total, two 100 ms
OutQuint halves, 1 -> 0.8 -> 1, 20 ms updates. Targets all three persistent front
layout elements, not carousel overlay. Native scale/animatedScale share offset
0xa8; no multiplication. Retrigger resets and starts from 1. Complete visibility,
carousel and physical-overlap cancellation is not proven.

Implementation: Press timeline in wheel_animation; transient per-wheel scalar
and deadline in host wheel Runtime. Physical edges write 0.8/1; active touch
writes on the next timer tick. Rotation/selection retains touch timeline; carousel
keeps its separate raster layer. Hide/structural edit/disconnect clears visual
state according to Linux ownership policy. The 100 ms adapter key pulse remains
independent. Old aggregate pulse/physical display flag removed. No schema change.

Evidence in `target/wheel-press`:
- before/proof.json: installed baseline had only widths55/70, reproduced failure.
- final/proof.json: unchanged Counter count1, widths55/56/57/60/65/68/69/70,
  settled70. Private HOME/XDG/network, absent DBus, simulation/no USB.
- native/report.json: actual WebKit eight press frames, nine carousel frames,
  saved options/library drop, touch then physical count5, sibling7/0, restart
  retained. Native test now isolates HOME/XDG/network/Xvfb and disables AT-SPI.
  Captured wheel/restart PNGs; wheel screenshot inspected.
- unit.log:4 wheel_animation tests; host-wheel.log:10; host-trigger.log:10;
  model.log:5 model tests; clippy.log/release build passed.
- install.json, source-sha256.json record deployment and dirty-source identity.

Remaining wheel work: backdrop blur, exact native overlapping-gesture cancellation,
full title-fallback matrix, rounded hit edges, broader editor UX and physical
acceptance. Broader parity ledger remains partial; pick a concrete unresolved gap
next and preserve the same isolated validation/install boundaries.

# Latest checkpoint: inline plugin popups installed, 16 October 2026

Goal ACTIVE. Previous turn delivered dynamic closed-root controls. This turn fixes
private DOM-created blank popups and preserves written-popup controls/document
rewrites with an effective-origin gate. User exclusions/deferred work unchanged.
No full-goal completion claim.

Installed/tested SHA60ff2df4f81f9b92eb6f7fd11b99bf0cbcb78d04e493f4bc35288d08702cc16b.
Rollback /home/jack/.local/bin/deckforge.before-inline-popup-20261016T085529845367Z
containse500d5b93014529830943e87c27c12c4d329cec939331c419772247e05de87ef.
Pre-update two-profile backup:
/home/jack/.local/share/deckforge/profile-backups/automatic-1792140930-2d41ab90-a2e9-4127-86d6-1448a099af27.streamDeckProfilesBackup
SHA6809f68b872d923b81cb218ec0c2d28afb6b040c1ee07a36a19d463914075084 (504108 bytes).
Session/plugin-data hashes+modes, backup preferences and running process identity
unchanged. --without-bundled-plugins, all6 installer receipt hashes verified.
Uninstaller retained. No restart/commit/push; quit/reopen activates new host.
Install receipt target/inline-popup/install.json.

Baseline e500: parent document.write popups already passed scripted picker/lifetime
fixture because WebKit adopted the plugin URL. DOM-created popup retained
about:blank with inherited private effective origin, had no adapter and failed.
Baseline probe in dom-before/dom-popup.log; write baseline in before/inline.log.

JS local() checks effective origin and private/blank/srcdoc URL before installing.
Native eligible_uri accepts blank only as a candidate. Ordinary private resource
URLs retain original direct __deckforgeFileChooser calls. Blank requests use a
named isolated WebKit world to compare actual window.origin with the private
origin, then synchronously dispatch a temporary hidden DOM node to the normal
adapter. The node is removed in finally. Event.target is used, not a JS object in
CustomEvent.detail, to avoid exposing isolated-world prototypes. All blank path
completions use the same atomic origin-check/dispatch; URI/request lifetime guards
remain. Drop hit-testing now accepts inherited private frames through local().

Document.open/write/writeln/close clear listeners. Initial in-progress bridge
caused a written-popup regression; a real-pointer test also timed out before
listener restoration. JS now reuses handlers for deduplicated re-registration,
restores document and root native-request listeners after own-document replacement,
and reattaches the root bridge when tracking an input. Return values/errors of
original DOM methods preserved. attachShadow tracking remains intact.

Negative probe originally navigated a plugin-created popup back to blank: WebKit
restored its private creator origin, so it was NOT a valid foreign-origin test.
Corrected fixture opens a blank child from an HTTP popup, confirms original HTTP
origin, forges normal window.origin + adapter + request listener, then invokes
isolated completion with a marker. Isolated result null and listener untouched.
No real user path was used in the probe. Do not report the invalid earlier probe
as a discovered production vulnerability.

Final9 native fixtures pass in separate processes: ordinary/unchanged-SDPI files,
named popups,written popups(real pointer),DOM popups+private blank/srcdoc frames+
self rewrite+foreign blank spoof,blank-popup drops,open drops,remote frames,closed
nested chooser,closed drops.33 actual GTK/X11 drop cases at125%zoom. All temporary
HOME/XDG/network/Xvfb, absent D-Bus, simulated USB. Native DOM self rewrite is
scheduled in that popup and explicitly retains about:blank. Files/folders/cancel,
siblings/nested closure and close-during-picker pass. Final compiled host generated
HTML backend/PI/popup messaging passes; CDN Counter UI/tutorial still skipped.
9 webview unit tests,strict all-target Clippy,release,fmt/diff,JS/Python syntax pass.
No active native/test/agent work. See final/proof.json,validation.json and final/
case logs under target/inline-popup. Test binary path remains
target/debug/deps/deckforge-e6b55b2b9d1d1967; exact hash in validation.json.

PL-04 and PLUGIN_FILE_CONTROLS.md updated. Remaining file-control boundaries are
pre-existing/declarative closed roots, custom propagation/drop zones and native
Wayland/manual acceptance. Private inline blank popups are no longer an untested
absence. No extra dependency or plugin-file patch introduced.

Next: broaden remaining parity work beyond file controls. Action Wheel interaction/
composition and actual companion integration gaps remain candidates; inspect
current ledger/code and native evidence before selecting. OS action-MIME is not
an established native requirement. Physical/long-running acceptance remains with
user; virtual/mobile/LED/Arabic excluded, background/screensaver polish deferred.

# Latest checkpoint: closed-shadow file controls installed, 16 October 2026

Goal ACTIVE. Previous turn delivered uninstall support plus native clipboard
boundary evidence. This turn fixes dynamically created closed shadow-root file/
folder controls. All exclusions and deferred work persist. No complete parity claim.

Installed/tested SHAe500d5b93014529830943e87c27c12c4d329cec939331c419772247e05de87ef.
Rollback /home/jack/.local/bin/deckforge.before-closed-shadow-20261016T081421006160Z
containsdd90b6211a517284efb38762dfe36fc202d1e6c3a0854c23740b87bcbd509f59.
Pre-update two-profile backup:
/home/jack/.local/share/deckforge/profile-backups/automatic-1792138461-3235c8d5-efd8-47d9-841d-e17c27532662.streamDeckProfilesBackup
SHA0acc923a8afd01794b7612f6973d9a41aa322874902d4fb1ce8a884db9d1bedc (504104 bytes).
Receipt target/closed-shadow/install.json. Session/plugin-data hashes+modes and
backup preferences unchanged. Running app NOT restarted. --without-bundled-plugins;
all six installer-ownership receipt hashes verified after update. Existing
uninstaller remains installed. No commit/push; quit/reopen activates host change.

Real trusted-pointer reproduction through two nested closed roots opened a file
chooser but returned an unadapted filename; decodeURI failed on percent. before/
shadow.log preserves this exact baseline failure. src/webview_files.js now wraps
private-page Element.attachShadow to register root-local click/dragover/reset
listeners and store weak host→root bindings for native drop hit-testing. Mode and
host.shadowRoot behavior preserved; tests see null for both nested hosts. Traversal
is bounded to16 combined roots/frames. Cross-origin guards unchanged.

Initial native matrix passed files,popups,11open drops,remote frames; closed chooser
then exposed a stale empty-folder path on form.reset. Event.target can retarget
after closed-root dispatch. Capture the inner form synchronously, then check
cancellation/clear its inputs in the existing microtask. Retested ordinary files,
closed nested file/cancel/empty-folder/cancelled-reset/reset and11closed drops.
Closed-root drop matrix includes input/window vetoes, synthetic FileList invalidation,
Unicode/%/duplicate filenames, local frame, foreign HTTP isolation, directories and
empty directories at125%zoom. Native FileList/File.text remain browser-owned.

9 webview unit tests pass (6 native tests ignored by default, run explicitly).
Six distinct native fixtures have passing evidence. Popups,open-drop,frames logs
from first matrix reused because final edit only captured reset target; no changes
to those paths. Final ordinary/SDPI file+folder fixture exercises reset again.
Compiled release generated HTML backend/PI/popup registration/settings/messages
pass; unchanged Counter CDN UI and tutorial still skipped. Strict all-target
Clippy, release,fmt/diff and Python syntax pass. All native tests isolated private
HOME/XDG/network/Xvfb with absent D-Bus and simulated USB. Actual pointer source
requires private-display marker. No user desktop input or credentials touched.

Evidence target/closed-shadow/{before,final,shadow,closed-drops,files}/ logs/proofs;
validation.json records reused/final checks and source hashes. Test artifact
currently target/debug/deps/deckforge-e6b55b2b9d1d1967 SHA
f62f177943d83a9dabdb0e8b44be0a6c9f676a9402ade6fbba4ff10259e5fb8c.
Runner --case shadow and --case closed-drops added; all now runs6 native fixtures.
Drop proof metadata subsequently expanded to report closed-drop zoom/folder
coverage; test behavior unchanged. No active test/native/agent work.

PL-04 and PLUGIN_FILE_CONTROLS.md updated. Boundaries remain declarative or already
existing closed roots bypassing attachShadow, inline about:blank documents, custom
propagation/drop zones, native Wayland/manual acceptance. Do not claim all possible
closed-root controls solved. No new package or web component framework was added.

Next: continue actual plugin/UI/Linux gaps, checking remaining boundaries against
real source/reference behavior. Ordinary dynamically created closed roots, remote
frame normal choosers and open-root drops are already fixed. Inline about:blank
private popup documents remain a distinct candidate. OS action MIME interchange
is not an established native requirement; previous audit below remains authoritative.

# Latest checkpoint: clean uninstall + clipboard audit, 16 October 2026

Goal ACTIVE. Previous turn installed styled-title overflow (concrete progress).
This turn adds/tests/installs clean uninstall support and corrects an unsupported
OS action-clipboard parity assumption. All user exclusions/deferred work remain.
No full-goal completion claim.

Host binary unchanged:
dd90b6211a517284efb38762dfe36fc202d1e6c3a0854c23740b87bcbd509f59.
New installed helper /home/jack/.local/bin/deckforge-uninstall
SHA26d4ebf1206af72ece3bde36af5edd53e8dcbe2430dcb0761e1bdc338b83681f.
Installer writes private ~/.local/share/deckforge/install-receipt.json, hashes for
six exact application paths (host,helper,desktop entry,PNG/SVG icons,MIME XML).
Live install used --without-bundled-plugins and verified helper/receipt plus a
read-only preview. NO actual user uninstall, restart, plugin changes, commit or
push. Session/plugin-data hashes+modes, backup prefs, running PID/starttime and
host hash unchanged. Same binary means no redundant profile backup. Previous
host rollback/pre-update backup remain the styled-title checkpoint below.
Helper's prior test-installed version is retained as deckforge-uninstall.previous.
Receipt target/desktop-uninstall/install.json.

scripts/uninstall-desktop.py defaults to JSON preview; --apply performs removal
only after running-app guard and revalidation. Receipt path set must exactly match
current HOME/XDG-derived allowlist; hashes must match. Changed files, symlinks and
custom startup entries are preserved/reported. Partial removal keeps helper and
receipt for retry. State/profiles/plugins/credentials/Marketplace/browser data and
all rollback copies remain. Exact deckforge.desktop tokens removed from per-user
MIME defaults/associations while preserving other apps/comments/sections. Modified
configuration gets unique exact backups. Managed startup becomes Hidden=true mask
to avoid re-enabling a system-wide entry. Desktop/MIME/icon/KDE caches refreshed;
refresh failures are reported without discarding retained data. stdlib-only helper
avoids Python3.11-only hashing and3.9-only suffix APIs. No purge feature added.

Installer ships helper + private receipt; distribution includes helper script and
usage.8 installer tests and6 ownership/association/process tests pass. Actual
fresh-temp-HOME/XDG install → version → simulated host/profile creation → refusal
while running → real startup enable → read-only preview → removal → retained state
and MIME peer check → reinstall passes. Same sequence passes from extracted
built distribution. All SHA256SUMS entries verified. Native libraries are from this
host; not a claim of clean OS dependency coverage. All test desktop commands use
private HOME/XDG and absent D-Bus. First fixture used invalid saved JSON and correctly
failed reinstall backup; replaced with a genuine simulated host-created session.
No production parser change. No Rust/frontend changes/builds this turn; existing
verified host reused. Python compile + diff checks pass. Evidence target/desktop-
uninstall/{validation,proof,distribution-validation}.json, distribution-test/proof.json,
install-tests.log,uninstall-tests.log,distribution-test.log. Distribution archive
local only, not published. Source hashes in validation.json.

Native clipboard audit by backup_transaction used REA under its parallel-work
instruction. Target7.6 SHA2963df27b13f97e5736e3f931348d89d2f693109f3cb9dc3c9899300e35ea9e3.
Recovered ESDActionClipboard holds shared_ptr<esd::profiles::Stash>, copied Address
and Action, optional openchild folder Profile and owned temporary image copies.
Traced copy/paste functions do not serialize action data to OS MIME/JSON/binary.
Five resolved QClipboard::setMimeData callers handle text paste restoration or
image/URL copying. ESDMimeData retrieveData only emits a lazy-data signal before
Qt base handling. Therefore no portable OS action format is established as a
native-parity requirement. Existing internal clipboard architecture is consistent;
.streamDeckAction sharing remains separate. This is bounded static evidence;
indirect/other-version mechanisms, exact cut sequencing and arbitrary-resource
lifetime remain untraced. User clipboard never accessed. No speculative OS action
clipboard implementation was added.

Findings,bundle75records2.25MB,snapshot2.77MB in
target/action-clipboard/native-reference/. Owned native session exported/closed;
agent complete. ACTION_SHARING.md,NESTED_CLIPBOARD.md,UI-04 ledger corrected; old
nested-doc general-undo/file-open stale statements replaced with current links.
OS-01 ledger and README record uninstall, leaving fresh-distribution dependencies
and actual next-login acceptance open. No active child/native work.

Next: continue actual plugin/UI/Linux integration gaps. Do not treat OS action-MIME
interchange as a missing native feature or revive excluded virtual/mobile/LED/
Arabic work. Remaining Action Wheel interactions/composition, plugin file-control
inline-blank/closed-shadow paths, companion integration and other ledger items
still need evidence-led selection. Physical/long-running acceptance remains with
user; distinguish those labels from missing software before implementing work.

# Latest checkpoint: styled title overflow installed, 16 October 2026

Goal ACTIVE. Previous turn fixed raw SVG SDK image input, concrete progress.
This turn reproduces/fixes dial title overflow ignored after user font settings.
All user exclusions/deferred priorities remain. No complete parity claim.

Installed/tested SHAdd90b6211a517284efb38762dfe36fc202d1e6c3a0854c23740b87bcbd509f59.
Rollback /home/jack/.local/bin/deckforge.before-title-overflow-20261016T074546275793Z
containsfb84c7b8793c6c79b6c65bba370c4c89b3bf18efbf3ca39961c5b66133651c1c.
Pre-update two-profile backup:
/home/jack/.local/share/deckforge/profile-backups/automatic-1792136746-0f816a01-05d2-450c-82c8-3ca8a4cf5e4c.streamDeckProfilesBackup
SHA1ccadd3f93b1a313402e527a8a5eaaaa4f5b4b955dc8308137d8198634f16fa3 (504111 bytes).
Session/plugin-data hashes+modes, backup preferences and running app identity
unchanged. --without-bundled-plugins. No app restart, commit or push. Full quit/
reopen activates. Receipt target/title-overflow/install.json.

Official layout text reference independently specifies clip/ellipsis/fade and
font/color/alignment overrides for title. Current paint_title call dropped the
overflow property when explicit user style was present. New regression failed
with Styled title discarded ellipsis mode; before.log and render-before.rs retain
baseline. No vendor binary analysis needed for this documented contract.

src/render.rs passes optional overflow only to styled layout titles; ordinary
key titles keep None. Width helper preserves prior kerning calculation. Ellipsis
selects fitting prefix in one pass including kerning into suffix; fade attenuates
glyphs and underline only, not the item background. Gradient width follows existing
ordinary-layout text policy (one font size), not a Windows metric claim. Short/
hidden titles, custom-title priority, family/size/style/color and adjacent items
retain behavior. No UI/dependency changes.

17 renderer tests,16 appearance,14 display/target tests pass. Existing key-title
checks included. tests/title_overflow_interop.py uses unchanged SDK2.0.4 plus real
native WebKit in private HOME/XDG/network/Xvfb, absent D-Bus, USB simulation.
Manifest and custom DejaVu Serif21 bold-italic-underlined title get distinct modes;
Hi stays identical across modes; saved title/font plus feedback replay survives
restart. Native window shows3 dials with clip,ellipsis,fade, checked against actual
DOM PNGs. Neighbor pixels unchanged. Native mode images and screenshot inspected.
Strict all-target Clippy, release, fmt/diff and Python syntax pass. No active
workers/native processes. No real user actions or plugin files changed.

Evidence target/title-overflow/{before,render-tests,appearance-tests,display-tests,
clippy,release}.log; interop/proof.json, native-result.json, native*.png and
manifest/custom mode images. Source hashes/check counts in validation.json.
APPEARANCE.md and UI-06 ledger updated. Reference
https://docs.elgato.com/streamdeck/sdk/references/layouts/#text .

Next: continue broader real gaps rather than treating every physical acceptance
label as missing code. OS clipboard action-graph interoperability in UI-04 remains
open and is a candidate for a larger parity milestone; inspect current clipboard/
action-sharing implementation and exact native clipboard formats before choosing
an interchange design. Do not confuse this with completed text/MIME clipboard
restore. File-control inline-blank/closed-shadow paths and Action Wheel interaction
fidelity remain separate candidates. Feedback pixmap animation has no explicit
promise in current public docs; do not implement speculative animation as parity.
Virtual/mobile/LED/Arabic remain excluded; background/screensaver polish deferred.

# Latest checkpoint: raw SVG SDK images installed, 16 October 2026

Goal ACTIVE. Previous turn made concrete progress on missing-plugin recovery.
This turn reproduced and fixed a documented shared image-loader gap. User
exclusions/deferred work unchanged. No complete parity claim.

Installed/tested SHAfb84c7b8793c6c79b6c65bba370c4c89b3bf18efbf3ca39961c5b66133651c1c.
Rollback /home/jack/.local/bin/deckforge.before-raw-svg-20261016T073909414831Z
contains49aef7fcd946cbc9778250210209d79c545b2e12014d3601331a917d411eedde.
Pre-update two-profile backup:
/home/jack/.local/share/deckforge/profile-backups/automatic-1792136349-b9fe806d-7479-4157-b888-6bb835778ad2.streamDeckProfilesBackup
SHA5b273f97ba1ae33e1d582a9a128aee451caf3f67a24f493d74d76da423ea0f90 (504108 bytes).
Session/plugin-data hashes+modes, backup preferences, running app identity
unchanged. --without-bundled-plugins. No restart, commit or push. Full quit/reopen
activates. Receipt target/raw-svg/install.json.

Investigated feedback-pixmap animation first. Current official layout reference
contains no explicit animation promise; no speculative animation support added.
It does explicitly allow raw SVG strings, as do unchanged SDK2.0.4 image methods.
SDK source passes strings directly. Existing image_bytes interpreted everything
except data:image URLs as a filename. Before fixture reproduces old RGB16,32,48
instead of90,170,30 and SDK command rejected No such file or directory.

src/host.rs now detects XML-looking inline input after leading BOM/whitespace,
checks original input length<=8MiB before copying, and parses it as SVG through
existing decode_image. Detection also forces SVG parsing after long comments;
no dependence on finding <svg within first512bytes. Invalid XML fails normally.
Existing bounded SVG rasterizer/external-file resolver unchanged. Keys, dial app
icons, default pixmaps, setFeedback scalar/object and Neo use same path.
src/host/display.rs keeps blank-item policy on malformed feedback but labels
inline SVG/data URLs without logging their full content; filename labels capped160.
No frontend changes or dependency additions.

Evidence: target/raw-svg/before.log and before/host.log reproduce baseline.
14 display/target unit tests and16 appearance tests pass. Unit cases cover BOM/
XML headers, long comment, invalid/oversize input, external-file isolation, Neo
feedback pixels. tests/raw_svg_interop.py uses unchanged SDK2.0.4, private HOME/
XDG/network/Xvfb, absent D-Bus, no USB. Key/dial raw SVG, layout defaults, scalar/
object updates, malformed preservation/blank diagnostics, file path, restart and
native WebKit key/dial pixels pass. Native capture inspected. Initial native
fixture used crypto.randomUUID unavailable on this private WebKit origin; fixture
nonce changed to timestamp/random, no app code workaround. Existing image-format
interop passes isolated PNG/JPEG/lossy/lossless WebP/data URLs, original-byte export,
user override and restart/import. Strict all-target Clippy, release,fmt/diff pass.
Neo assertion added after release only inside cfg(test); production sources did
not change after tested binary build. Proof after/proof.json,formats.json,
validation.json,after/native.png. No active test/native sessions or agents.

Docs PL-08 and PLUGIN_DISPLAY_TARGETS.md record raw SVG. Official reference:
https://docs.elgato.com/streamdeck/sdk/references/layouts/#pixmap . Static image
contract only; feedback animation, physical acceptance and exact vendor pixels
still unproven. Do not spend future work re-fixing ordinary raw SVG.

Next: continue plugin/UI/Linux integration gaps using actual documentation or
shipped behavior. SDK display title-overflow handling with an explicit user style
may differ from ordinary text rendering (render.rs routes styled title through
paint_title, ignoring layout text-overflow); this is a concrete candidate to
reproduce against the documented clip/ellipsis/fade contract. No diagnosis/fix
has yet been established for that candidate. File-control closed-shadow/inline
blank paths and remaining Action Wheel interactions remain separate boundaries.

# Latest checkpoint: missing-plugin recovery installed, 16 October 2026

Goal ACTIVE. Previous goal turn was concrete progress: installed manual catalog
update discovery. This turn adds unavailable-action lookup and retains missing
plugin identity in new assignments/exports. All exclusions persist; user reports
GitHub Utilities and UDP fine. Physical/long-running acceptance stays with user.

Installed/tested SHA49aef7fcd946cbc9778250210209d79c545b2e12014d3601331a917d411eedde.
Rollback /home/jack/.local/bin/deckforge.before-missing-plugin-recovery-20261016T073113721093Z
contains prior bb8607cf95751415784aa38025d3622eb360c21f39215ef0c4d89df35a23e5a3.
Pre-update two-profile backup:
/home/jack/.local/share/deckforge/profile-backups/automatic-1792135873-587db595-22ba-4d04-917e-939187154e52.streamDeckProfilesBackup
SHA50f3262f9553fc2181344d2fef8784363ee2a42be910d3214645ba9d51a9baa6 (503870 bytes).
Receipt target/missing-plugin-recovery/install.json. Session/plugin-data hashes
and modes, backup preferences and running app identity unchanged. Installer used
--without-bundled-plugins. Running app NOT restarted. Full quit/reopen activates.
No commit/push.

New MissingPlugin.tsx replaces the unavailable-action warning. Recorded
Plugin.UUID enables Find plugin on Marketplace, then version/platform display
and Open plugin page. Open Plugins remains for local repair. No ID guessing from
action UUID. Missing identity/listing, catalog errors, already-installed actions
and installed plugins lacking the action get distinct outcomes. Catalog lookup
is read-only; no automatic/bulk missing-plugin installation or compatibility claim.
Existing product-page handoff/download/review provides the installation route.

Controller::missing_plugin_lookup captures context/action/owner under lock, runs
the existing bounded anonymous catalog client outside lock, then revalidates
ownership. desktop_web worker gives lookup an independent thread and atomic
single-request guard, so editor snapshots keep responding. The component is keyed
to context/action/recorded owner and drops late replies after unmount. Existing
window reply generations still apply.

New canvas assignments retain actual installed plugin metadata in raw.Plugin.
Export fills absent Plugin metadata only from a supplied installed manifest that
explicitly declares the action; existing imported metadata is preserved verbatim.
Resource-wrapped package RequiredPlugins now includes ordinary actions, not only
slots with Resources. This is a concrete omission fix; it does not claim vendor
import acceptance. Protected/non-JSON manifests cannot supply missing metadata via
this export fallback. Already-recorded metadata and new canvas assignments work;
older actions without identity still need manual package selection.

Validation:14 export tests pass (2 optional external fixtures ignored),7 host
Marketplace tests,7 removal,5 child,28 transfer,16 appearance tests pass.28 frontend
tests pass including4 new recovery tests and24 App tests. TypeScript/Vite, strict
all-target Clippy, release, fmt/diff and Python syntax pass. Initial compile fixes
were a local roots variable name and a typed test fixture; final checks pass.
Native tests/native_missing_plugin_interop.py uses private HOME/XDG/Xvfb, absent
D-Bus and simulation; only lookup uses public anonymous network. A generated local
Node24 backend is installed after lookup. Original context/settings/title remain;
willAppear receives count11, physical-input simulation updates count12, restart
replays count12 without replacing the placement. Source profile hash unchanged.
Three native launches pass; lookup screenshot inspected. No real OBS plugin or
account download tested. Source/test hashes in validation.json; native proof and
screenshots in native/. No active native processes or agents for this turn.

Ledger PR-10 reflects exact-ID recovery and export ownership. HW-05 was stale:
per-action Encoder.background and page Controller.Background import/render plus
native crop/whole-strip selection already exist. Row now records code-supported
subset and leaves broader composition/physical acceptance open. Background and
screensaver polish remains deferred; no work was added there.

Next: continue real plugin/UI and Linux-integration gaps. Missing-plugin bulk/
automatic installation remains open, but do not add unreviewed replacements or
infer Linux compatibility from catalog availability. File-control inline-blank/
closed-shadow paths, SDK feedback pixmap animation and remaining Action Wheel
interaction/composition details still have explicit boundaries; verify official
behavior before implementing speculative extensions. OS-04 virtual/MCP ledger
wording still mixes user-excluded virtual surfaces; honor exclusions.

# Latest checkpoint: Marketplace update discovery installed, 16 October 2026

Goal ACTIVE. This turn adds a manual public-catalog check for installed plugins.
All user exclusions persist: Virtual Stream Deck, Mobile pairing, LED/ring device
control, Arabic work; background/screensaver polish deferred. User reports GitHub
Utilities and UDP fine. Physical and long-running acceptance remains with user.

Installed/tested SHA bb8607cf95751415784aa38025d3622eb360c21f39215ef0c4d89df35a23e5a3.
Rollback /home/jack/.local/bin/deckforge.before-marketplace-updates-20261016T072002263329Z
contains prior SHA 932494525f053fec00cb27fad8d4d631987fc7363eb6582a2d27b256452552f9.
Pre-update two-profile backup:
/home/jack/.local/share/deckforge/profile-backups/automatic-1792135202-bc6aef70-67ff-4032-8716-0a9bd9087eb2.streamDeckProfilesBackup
SHA 3a0157259efd37d844e284cfdaae14f1bdaaabcd5c23181a55203248f1452329 (503865 bytes).
Receipt target/marketplace-updates/install.json. Session/plugin-data hashes+modes,
backup preferences and running app identity unchanged. --without-bundled-plugins.
App NOT restarted; full quit/reopen activates. No commit/push.

Preferences → Marketplace → Check plugin updates sends installed UUIDs to the
anonymous catalog, resolves exact product/variant identities and requires a
published latest release. It displays installed/catalog versions, comparison,
missing/error cases, platforms/minimum Stream Deck version and product-page link.
Results carry a timestamp and remain memory-only. No automatic polling, package
download, staging or replacement occurs. Existing handoff/review/rollback remains.
Discord's independent local adaptation can use a different version scheme; a
newer catalog version is not a Linux compatibility claim.

src/marketplace_updates.rs owns bounded network/response parsing (256 installed,
2MiB responses,12s requests,90s total). Worker runs outside host lock, preserves
session/pending install state and coalesces concurrent checks by rejecting repeats.
src/plugin_version.rs shares the prior four-part numeric comparison with update
review. UI/model changes are in Marketplace.tsx/model.ts/style.css. One existing
backup test clone was changed to std::slice::from_ref to pass all-target strict
Clippy; no backup production behavior changed.

Native REA worker backup_transaction recovered exact POST body:
{"streamdeckids":[{"extension":"Plugins","streamdeckid":"com.elgato.obsstudio"}]}.
Capitalized Plugins required; response collection maps product_id/variant_id.
Native reference SHA2963df27b13f97e5736e3f931348d89d2f693109f3cb9dc3c9899300e35ea9e3.
Authentication ownership/full vendor update eligibility deliberately unproven.
Separate live anonymous probes mapped six installed IDs; public product detail
GET supplies versions. Findings/bundle/snapshot in native-reference/, session
closed. Public client AST analysis of two current bundles also confirms published
release filtering; no bootstrap execution. Network probes with earlier wrong
body shapes returned500 or empty results; exact native shape works. Do not repeat
those guesses. No account credentials were read or used.

Validation:4 catalog unit tests,1 shared version test,6 host Marketplace tests,
7 update/rollback review tests,1 adjusted backup assertion test pass. Explicit
live Rust catalog check passes.9 frontend account/update/session tests pass;
TypeScript/Vite, strict cargo clippy --all-targets -- -D warnings, release,
fmt and diff checks pass. Native private HOME/XDG/Xvfb fixture with absent D-Bus
passes actual button → public catalog → rendered versions/not-listed/platforms;
fixture plugin hashes unchanged, no download/review created. Screenshot inspected.
Native tests/native_marketplace_updates_interop.py uses public network deliberately;
it does not claim a private network. Native result/proof/image in native/.
Source hashes and check counts in validation.json. No active workers/native REA
session. Remaining completed tool session handles may simply be closed.

Ledger corrected stale local-playback, multiple-device, mixer and account rows
against existing code/docs; no new broad hardware/companion acceptance inferred.
PL-13/IN-02/IN-03 now record manual discovery, leaving scheduled/bulk behavior open.
Next: continue the broader parity ledger, verifying stale labels before selecting
work. HW-05 still needs reconciliation against encoder/page-controller background
code; distinguish actual missing layers from implemented import/render support.
Known file-control boundaries from previous checkpoint remain, but ordinary
remote-frame pickers and native drops have already been addressed. Do not
reintroduce excluded virtual/mobile/LED/Arabic or deferred screensaver work.

# Latest checkpoint: embedded web-frame choosers installed, 16 October 2026

Goal ACTIVE. Previous turn installed native plugin file-drop adaptation. This
turn fixes a reproduced embedded-frame picker cancellation and private controls
that clear on click. Broader ledger gaps remain; all user exclusions persist.
Physical and long-running acceptance belongs to the user. No goal completion claim.

Installed/tested host SHA 932494525f053fec00cb27fad8d4d631987fc7363eb6582a2d27b256452552f9.
Rollback: /home/jack/.local/bin/deckforge.before-embedded-frame-chooser-20261016T065519004285Z
contains prior SHA bcfa814a71677b53dec290b3c5db0af1b88804b9a7fb192663af4a724c03a5c1.
Private pre-update two-profile backup:
/home/jack/.local/share/deckforge/profile-backups/automatic-1792133719-84ce6d7e-2b92-47c6-931a-0241780f3aa3.streamDeckProfilesBackup
SHA 249e75aeffebe4f8b472847efa4429c4b063dd9ff3558d4522c805dc5f1ef0ca (503864 bytes).
Receipt target/plugin-frame-chooser/install.json. Session/plugin-data hashes+modes
and backup preferences unchanged. --without-bundled-plugins used; no plugin install
changes. Existing app NOT restarted; full quit/reopen loads this update. No commit/push.

Native reproduction used a real click on an HTTP iframe's file control inside a
private plugin page. It immediately received cancel without any chooser appearing.
The top-level adapter had no tracked input, and install_picker canceled every
missing descriptor. before/frames.log preserves the failure.

src/webview_files.rs now distinguishes untracked (null/undefined) from invalid or
stale descriptors. Untracked requests re-emit WebKit's run-file-chooser signal
under a recursion guard, using its normal chooser and FileList handling. This
requires the original URI and realized view; errors/known stale controls still
cancel. No paths are injected for that fallback. Remote top-level pages continue
using their existing normal browser handling.

src/webview_files.js returns an explicit canceled descriptor for a tracked input
that disappeared/changed type. Canceled click candidates are cleared after event
dispatch; a click generation prevents an older timer clearing a newer candidate.
Clearing an input value during the opening click no longer erases that candidate,
so clear-on-click controls can open their new chooser with full-path adaptation.
Already active request completions and recorded file metadata are still invalidated
by clear/reset/type/FileList changes. The existing drop nonce path is unchanged.

New native frame fixture checks canceled private click -> real remote click ->
actual GTK chooser selection -> remote FileList bytes -> native cancel preserving
selection -> private clear-on-click picker. Foreign adapter remains undefined;
parent path-completion spy stays0 for remote select/cancel and becomes1 only for
the private control. Three actual dialogs are checked. Test pointer code was
factored into tests/fixtures/private_pointer.py, shared with the real-drag source;
it requires the private Xvfb marker and releases only its owned pressed button.

Validation:9 webview unit tests pass;4 native ignored tests run explicitly in
separate processes on private HOME/XDG/net/Xvfb, absent D-Bus. The full11-drop
matrix, ordinary/unchanged-SDPI file/folder controls and popup lifecycle checks
still pass. Compiled-host generated HTML backend/PI/popup messaging also passes;
CDN Counter UI and official tutorial tests remain skipped. Strict Clippy, release,
fmt/diff checks pass. Final host/test hashes in final/proof.json match installation.
Evidence target/plugin-frame-chooser/{validation,install}.json,
final/{files,popups,drops,frames,host-interop}.log, unit-tests.log, clippy.log,
release.log. Current native test artifact:
target/debug/deps/deckforge-e6b55b2b9d1d1967. No active tests/agents/tool handles.

Next: reconcile broader plugin/UI ledger gaps with current code and select another
concrete feature. Known file-control boundaries still include full-path adaptation
for inline about:blank and closed-shadow controls, custom propagation/drop zones,
and native Wayland/manual file-manager acceptance. Do not keep implementing old
Missing labels without verifying they are still missing. Remote ordinary file
choosers are now verified, not a remaining cancellation diagnosis.

# Latest checkpoint: native plugin file drops installed, 16 October 2026

Goal ACTIVE. Previous turn installed popup controls/lifetimes. This turn fixes a
reproduced stale-path bug and adds native file/folder drop adaptation for plugin
file inputs. Broader parity remains unproven. Custom script-managed drop zones,
closed shadow roots, unusual propagation handlers, inline blank popup controls and
native Wayland/manual file-manager acceptance remain open. All user exclusions
persist, including Arabic-specific work. Hardware/long-running acceptance is user-owned.

Installed/tested host SHA bcfa814a71677b53dec290b3c5db0af1b88804b9a7fb192663af4a724c03a5c1.
Rollback: /home/jack/.local/bin/deckforge.before-plugin-file-drops-20261016T062643489775Z
contains prior SHA 529551e59e0471fe8fbf6f16e7753a2cbc7445e0fe6f48f929a3fb42901ea1a8.
Private pre-update two-profile backup:
/home/jack/.local/share/deckforge/profile-backups/automatic-1792132003-f921cc55-840d-489b-b28f-11755d6305d8.streamDeckProfilesBackup
SHA 28fd5d362cc00bebe33ea2c66cf65d1c090e0f9785b386231574ee5d2e19fcea (503872 bytes).
Receipt target/plugin-file-drops/install.json. Session/plugin-data hashes+modes and
backup preferences unchanged; --without-bundled-plugins used. Existing app NOT
restarted; full quit/reopen activates update. No commit/push.

Actual GTK/X11 source-process drag reproduced: WebKit FileList read dropped.txt
but input.value remained old.txt from a prior chooser. DOM drop exposed no file
URI, so a JS-only URI parser would not fix it. Source traces confirmed WebKitGTK
2.54.1 preloads text/uri-list before drag-drop and connects native handlers after
application handlers; its drag-leave uses a zero-delay timer before drop.
Evidence before/drops.log and order-probe/drops.log under target/plugin-file-drops.

src/webview_files/drops.rs caches bounded LOCAL URI paths in Rust (no file reads),
authorizes the input under release coordinates through the private document,
then resumes WebKit's original GTK drop signal. It defers the corresponding leave
so WebKit's idle exit cannot erase its drop state during async authorization.
Two-second fallback, document/navigation checks, same-widget internal-drag exclusion,
256 URI/2MiB payload/8KiB UTF-8 path limits. Ordinary file events/FileList remain
browser-owned and trusted. No synthetic File contents or filesystem walker.

JS path records now bind browser FileList/first-File identities and count. Native
input/change events commit chooser/drop records, so subsequent drops cannot reuse
an old path. Browser-native duplicates preserve URI/FileList order. Programmatic
FileList changes invalidate native metadata. Hit testing handles open shadows,
local frames and zoom, refusing foreign frame descent before paths are exposed.

Native tests additionally exposed WebKit's shadow-tree retargeting and directory
upload gaps: both received drags without assigning files. Those inputs now admit
the native drag and use a one-use, five-second chooser handoff bound to that drop's
nonce, URI and native paths. The receiver never accepts paths from a JS request.
The final window-bubble listener honors existing input/window preventDefault
handlers, suppresses WebKit's file-navigation fallback, and calls showPicker.
WebKit then creates trusted FileList/change events through the existing chooser
adapter without a second dialog. A microtask was too early: it ran during event
dispatch and allowed native navigation to cancel the chooser; the late bubble
handler fixed that. Custom propagation patterns/older showPicker support are not
claimed universal. Token wrong-document/expiry/replay has a focused unit test.

Validation:9 webview unit tests pass;3 native ignored tests run explicitly in
separate processes with private HOME/XDG/network/Xvfb, absent D-Bus and simulated
hardware only. Eleven REAL X11 drags from a separate owned GTK process verify
old chooser replacement, percent/Unicode names, duplicate basenames, open-shadow
and local-frame inputs, input/window cancellation, subsequent drops, a foreign
HTTP iframe, directory contents and empty folders at125% page zoom. Browser
isTrusted and file bytes are checked. Foreign frame gets ordinary fakepath and
no private adapter; file read is its normal user-drop grant. Synthetic FileList
replacement clears native metadata. Source helper uses PyGObject GTK3 and Xtst,
and requires DECKFORGE_TEST_XVFB_DISPLAY==DISPLAY set only by the private runner.
It releases pointer ownership and its source window; no real desktop input occurs.

Existing ordinary/unchanged-SDPI chooser tests, actual GTK folder dialog and popup
lifecycle tests pass. Compiled-host generated HTML backend/PI/popup messaging also
passes in isolation; CDN Counter UI and official tutorial are skipped as before.
Clippy -D warnings, release, fmt/diff checks pass. Final host/test hashes in
final/proof.json match installed hash. Other receipts: validation.json, install.json,
reference.json, final/{files,popups,drops,host-interop}.log, unit-tests.log,
clippy.log and release.log. Current test artifact remains
 target/debug/deps/deckforge-e6b55b2b9d1d1967. No active tests/agents/tool handles.

Next possible plugin gap: a remote iframe's ordinary file chooser may still be
canceled because the top-level private page has no tracked input. Source suggests
that missing begin() falls straight to request.cancel(). Reproduce first; an
origin-safe fallback to WebKit's own chooser could retain remote FileList behavior
without granting full-path adaptation. Also keep auditing ledger gaps against
current code rather than trusting old Missing labels. No goal completion claim.

# Latest checkpoint: plugin popup controls/lifetimes installed, 16 October 2026

Goal ACTIVE. Previous turn installed main-inspector folder selection; this turn
adds local plugin popup file/folder controls and independent popup ownership.
Native drag/drop paths and inline about:blank popup adaptation remain open, along
with the broader ledger, real vendor backup corpus and physical/long-running
acceptance. All user exclusions persist. No permission questions needed.

Installed/tested host SHA 529551e59e0471fe8fbf6f16e7753a2cbc7445e0fe6f48f929a3fb42901ea1a8.
Rollback: /home/jack/.local/bin/deckforge.before-plugin-popup-controls-20261016T052313567680Z
contains previous SHA 9138d7392b93544cc44154c83a1288a3a4a7faf3b8ef3ef762518c8994c24b5d.
Automatic pre-update two-profile copy:
/home/jack/.local/share/deckforge/profile-backups/automatic-1792128193-340e677f-4744-44dc-86fd-fb79de0edfb6.streamDeckProfilesBackup
SHA 34c3d676e59f82d4ff44498eba83c297b77b43222ae857bd34f8489e7bd91a20 (503869 bytes).
Receipt target/plugin-popups/install.json. Session/plugin-data hashes+modes and
backup preferences unchanged; no plugin install changes (--without-bundled-plugins).
Existing app NOT restarted; full quit/reopen activates the new build. No commits/push.

Native reproduction corrected the initial source-only inference: the default Wry
popup DID inherit the JavaScript file adapter, but no native chooser handler was
connected to that view. A selected percent-containing fixture filename caused a
URIError. Failure receipt/log under target/plugin-popups/before/. Wry0.57.0's
Allow implementation also keys related views by the opener window ID, risking
sibling lifetime collisions. Replaced that default in src/webview.rs with explicit
related-view creation via src/webview_files/popups.rs.

Each popup now owns a GTK top-level with transient/destroy-with-parent ownership,
weak signal references, document title and requested dimensions. Its related
WebKit view preserves opener, scoped protocol/context, settings, website/autoplay
policy and Wry's preedit setting. The same factory handles nested popups and
visible popup pages opened by hidden HTML backends. No SDK registration identity
is injected into popups. Native chooser handler and origin-checked file script
are attached per view. Script injection now has a per-realm Symbol guard against
repeated inherited initialization. Unrelated HTTP popup lacks the private adapter.
Full-path adaptation still requires the plugin URL scheme/host; inline blank
popup documents remain outside validated scope.

Lifecycle test found that GTKWindow.close's synthetic delete event is blocked by
an open modal chooser. After WebKit accepts a scripted close, the helper now
destroys only its owned GTK popup directly on the GTK main thread. Parent-destroy
handling in pick cancels its pending selection, destroys its NativeDialog and
releases callback storage; the parent signal disconnects after ordinary response.
Tests verify no orphan popup/dialog remains. Sibling windows retain their inputs;
nested children close with their parent. Main/helper closure retains descendants'
normal ownership, without sharing one Wry map slot between all sibling windows.

Validation:8 webview unit tests pass;2 ignored native tests pass explicitly in
separate processes, private HOME/XDG/net/Xvfb and absent D-Bus. Existing unchanged
SDPI file controls and actual GTK folder chooser still pass. New popup test checks
file paths/readable bytes, directory relative paths, sibling/nested lifetimes,
window.opener, cancellation, modal chooser during close, inherited autoplay and
unrelated HTTP origin isolation. Data-URL popup transport was blocked by WebKit;
fixture now serves its own cross-origin HTTP page inside the network namespace.
The loopback server and display are stopped by the fixture.

Final wrapper also runs tests/webview_interop.py through the compiled host with
--skip-counter-control --skip-tutorial: generated HTML backend/PI registration,
settings/global propagation, messages, inspector lifecycle and popup-to-opener
messages pass. Counter backend and retained SDPI JS fixtures execute, but vendor
desktop executable/account services do not. CDN-dependent Counter UI/tour tests
are intentionally not claimed. No USB or real user files/clipboard are touched.
Strict Clippy, release build, fmt/diff checks pass. Source/test and installed host
hashes are captured in target/plugin-popups/{validation,install}.json and
final/proof.json; final/{files,popups,host-interop}.log retains actual results.
No active test/tool/agent work remains. Next useful plugin gap is native file-drop
path propagation, with actual native behavior to be established before changes.

# Latest checkpoint: inspector folder selection installed, 16 October 2026

Goal ACTIVE. Previous turn made concrete progress by installing Version1 backup
migration. This turn closes the directory-selection portion of PL-04. Full parity
is still unproven; popup file controls, native drag/drop paths, other ledger gaps,
real vendor backup corpus and physical/long-running acceptance remain. Preserve
all user exclusions and the existing plugin/profile/credential state.

Installed/tested host SHA 9138d7392b93544cc44154c83a1288a3a4a7faf3b8ef3ef762518c8994c24b5d.
Rollback: /home/jack/.local/bin/deckforge.before-inspector-folder-picker-20261016T050432239437Z
contains prior SHA 61e291f6f99050ebc9903ba88c72a13e16ffe8765874ade2c514348c5049ab60.
Install-time two-profile recovery copy:
/home/jack/.local/share/deckforge/profile-backups/automatic-1792127072-efc5d0da-90b9-48ff-8b37-296c9dde34b8.streamDeckProfilesBackup
SHA b519bec2e67417f42799faef818dcfea7300e1c8cd04298e7ad7e450b4da9737 (503872 bytes).
Receipt target/file-controls/install.json. Saved session/plugin-data bytes+modes
and backup preferences unchanged. --without-bundled-plugins used. Existing running
app not restarted; quit/reopen loads the update. No commit/push.

src/webview_files.js now returns an id/directory selection descriptor from its
tracked input. webkitdirectory is read there because the installed WebKitGTK
FileChooserRequest binding exposes no directory flag. Rust parses that descriptor
and opens GTK SelectFolder, retaining native multiple selection and omitting MIME
file filters. Native FileChooserRequest.select_files still supplies all actual
file access and WebKit owns enumeration/FileList/relative paths. No custom file
walker or arbitrary read bridge. Empty directory value uses the accepted folder
path despite an empty native FileList. Normal file values remain unchanged.

Request records bind input and directory mode; changed mode/removed input rejects
completion. Clear, FileList replacement, reset and type/directory property changes
remove recorded paths and pending requests for that input. Ordinary plugin
settings/global transport and plugin source files are unchanged. This is support
for plugins' own HTML directory inputs, not a new sdpi-file directory option.
Remote/opaque frames retain standard behavior; unrelated frames do not receive
the scoped adapter. Separate popup windows and real file drops remain unverified.

Extended native ignored test exercises unchanged SDPI component, ordinary files,
multiple files, filter propagation, readable contents, Unicode names, cancellation,
reset, synthetic FileList replacement, local/foreign frames, folder enumeration,
relative nested paths, empty folders, input-type clearing and changed-mode refusal.
For one folder it opens the actual production GTK native chooser, introspects its
owned fallback dialog, asserts SelectFolder/multiple/no MIME filter and accepts
only the test folder. This is automated GTK acceptance, not a human dialog test.
First empty-folder/reset run passed before adding the extra type-change assertion;
final run checks type clearing plus reset and preserves the ordinary reset test.

8 webview/unit tests pass; the one ignored native test passes explicitly in a
private HOME/XDG/network/Xvfb environment, absent D-Bus, GSETTINGS_BACKEND=memory.
Wrapper tests/native_file_controls_interop.py requires the exact compiled test
artifact and rejects a zero-test success. Current artifact:
target/debug/deps/deckforge-e6b55b2b9d1d1967. Strict Clippy, fmt/diff and release
build pass. Proofs: target/file-controls/{proof,validation,install}.json and
native.log,unit-tests.log,clippy.log,release.log. No user desktop, files, USB,
account APIs or clipboard touched by tests. No active test processes/agents.

Checked current official layout docs before choosing this feature: pixmap animation
support was not established, so no speculative feedback-animation change was made.
Relevant file component/chooser sources are linked in docs/PLUGIN_FILE_CONTROLS.md.
Next plugin work can investigate popup file controls or file-drop path propagation;
confirm the actual native behavior before extending those paths.

# Latest checkpoint: Version 1 backup migration installed, 16 October 2026

Goal ACTIVE. GitHub Utilities and UDP remain user-reported working; no new
network/API changes. Added a bounded Version 1 profile-backup migration subset.
The broader parity ledger remains open, including real vendor backup corpus,
complete historical variants and official-app import acceptance. Exclude Virtual
Stream Deck, Mobile pairing, LED/ring control and Arabic-specific work as before.
Physical and long-running acceptance belongs to the user.

Installed/tested host SHA 61e291f6f99050ebc9903ba88c72a13e16ffe8765874ade2c514348c5049ab60.
Rollback: /home/jack/.local/bin/deckforge.before-v1-backup-migration-20261016T045311384480Z
contains previous SHA 6498b80a3daf127fbecf02617b47ff53d02487ebb69cbf9a2f4afaa05be722cd.
Installer made a private two-profile backup before replacement:
/home/jack/.local/share/deckforge/profile-backups/automatic-1792126391-e9d972be-1125-4ab5-abb7-4a4447b3d3a8.streamDeckProfilesBackup
SHA ac385925bb37a5a3cf3ecee6e2a060036686a3e9328ec751736c0b630d914dbb (503875 bytes).
Receipt target/profile-backups/v1-install.json. Session/plugin-data bytes and modes
unchanged; automatic backup preferences still Off/All. This installation used the
previous scheduler-capable binary to create its first managed policy file. No
plugin installation changes; --without-bundled-plugins used. Running app NOT
restarted. Full quit/reopen loads the new build and triggers startup protection.

src/profile_backup/v1.rs adapts flat DeviceModel/DeviceUUID, root Actions and
nested UUID.sdProfile pages before sharing archive storage. Page order follows
Next-page ProfileUUID links; conflicting multiple targets fail. Generated initial
and empty-pins pages use stable local UUIDv8 values so inspection/restore agree.
The reference app uses CoCreateGuid and Default=zero instead. Original nested
paths/assets and valid orphan pages remain. Original changed manifests live under
root/Deckforge/LegacyV1 with case/path collision and size/count checks. Source
archive stays untouched. Unknown fields and plugin settings stay opaque.

Legacy FFamily/FStyle/FSize/FUnderline/TitleShow fields map to current fields;
positive integer sizes1..72 become round(size*4/3). Modern style validation rejects
unsupported values before restore. Omitted properties use Deckforge defaults;
exact native defaults/font metrics remain unproven. v1_aliases.rs contains all48
traced UUID aliases and removes stale Action.Plugin when aliasing. Known
Routine/RoutineAlt arrays become two host action groups; generated nested examples
work, but universal historical sequence/image-path migration is not claimed.
Missing folders/mixed schemas/malformed coordinates fail rather than silently
removing actions. Native orphan pruning is deliberately not copied. Existing
64-level folder navigation bound remains. General page parser accepts UUID
.sdProfile page directories without changing opaque non-UUID directory IDs.

The first full roundtrip exposed backup_export::rewrite_page_resources inserting
Controllers:null via mutable indexing into legacy Actions pages. It now uses
get_mut, preserving absent fields; restored old pages can be exported repeatedly.
Archive growth stabilizes after initial modern wrapper/resource metadata retention.

Validation:33 backup tests and10 profile parser tests pass (2 optional fixture
tests ignored); strict Clippy, release build and diff/fmt checks pass. Native
private HOME/net/Xvfb fixture restores through real checkbox/button consent,
executes only Next/Previous/Open folder/Back, checks rendered DejaVu Serif Bold24
from legacy FSize18, exports, deletes source and restarts with stable identities.
Original manifests/unknown bytes survive; recovery archive created. No plugins,
USB, account APIs or typing actions executed. Both screenshots inspected. The
first test attempt omitted desktop review_id (fixture error); changed fixture to
use actual native consent UI. All final receipts match installed hash.

Evidence: target/profile-backups/v1-validation.json, v1-native/proof.json,
v1-native/{restore,restart}.png, v1-cli.json, v1-{all-tests,profile-tests,clippy,build}.log.
Native reference worker exported and closed its sole owned REA session. Static
findings,48 aliases,43-record bundle and snapshot under v1-reference/. Target
Windows7.6 SHA2963df27b13f97e5736e3f931348d89d2f693109f3cb9dc3c9899300e35ea9e3;
no vendor execution. Native omitted defaults, absolute-path relocation and full
historical sequence variants remain evidence boundaries. No commits or pushes.

# Latest checkpoint: scheduled/startup backups and retention installed, 16 October 2026

Goal ACTIVE. Automatic-backup software workflow now includes install-time copies,
new-build startup protection, opt-in scheduling, managed retention and native
listing/review. Remaining backup parity: Version1 archive migration, real vendor
backup corpus and official-app import acceptance. Broader ledger remains open;
physical/long-running acceptance belongs to user. All earlier exclusions persist.

Installed/tested host SHA6498b80a3daf127fbecf02617b47ff53d02487ebb69cbf9a2f4afaa05be722cd.
Rollback /home/jack/.local/bin/deckforge.before-scheduled-backups-20261016T042442717821Z
contains prior13efceebcea26a5372ec4702b8dfea720304616231c53329ea2b09d954bf8369.
Installer created another private2-profile backup before replacement:
/home/jack/.local/share/deckforge/profile-backups/automatic-1792124682-d8f3ae55-4e65-4002-a579-1afba17506e4.streamDeckProfilesBackup
SHA5b168a0caff23ba6ba1bd37e8eb9ef36c1861eb5b04c4c38e926e603a8eb5f44.
Receipt target/profile-backups/scheduler-install.json. Session/plugin-data/existing
policy bytes+modes unchanged; plugin code/manifests unchanged. Running app NOT
restarted. Full quit/reopen loads new UI and new-build snapshot. Scheduling defaults
OFF; retention defaults ALL. User may enable in Profile backups; no live pruning
or scheduled preference enablement was performed by installation.

src/host/automatic_backups.rs owns policy.json and automatic.lock in the private
profile-backups directory. Snapshots run off-thread without holding Host mutex
over archive I/O. Worker polls15seconds, skips missed ticks, backs off5minutes on
failure both persistently and in memory (including inability to write diagnostics).
Hourly/6hour/daily/weekly choices; enabled/duration/retention validation. Manual
managed copies bypass waiting. Successful snapshots update last-success and only
then prune; cleanup warnings are distinct from export errors.

Retention recognizes bounded same-stem receipts, validates actual archive path/
size/hash/inode/mtime and never follows symlink receipts or archives. Current new
copy always retained even on clock rollback/ties. Unreceipted/manual external and
recovery copies remain untouched. Modified archive stops cleanup with warning.
Preferences stay outside session/profile backup data. Default ALL does not prune.

Host startup holds existing session lock, hashes /proc/self/exe, and snapshots an
existing session before migration writes when build hash differs from policy.
Marker advances only after success. Same build restart skips duplicate. Fresh
state records build without empty archive. Old flat saved sessions now project
through Library::for_model for snapshot while source stays untouched; absent saved
device identity produces explicit offline legacy identity. This is NOT Version1
umbrella-archive migration. CLI public create now takes the managed lock/policy;
internal backups::create_automatic_backup remains the snapshot builder.

Controller.profile_backups handles automatic_status/configure/run before requiring
path. Native ProfileBackups subcomponent polls status, keeps unsaved preference
choices during polls/manual copies, shows valid custom retention values, and uses
existing review/consent manager for listed copies. Schedule and Keep copies are
explicit selects/Save, with Back up saved profiles now. Latest20 list shown; all
files remain accessible in the displayed directory. Screenshots reviewed.

Validation:29 backup Rust tests pass, including4 new policy tests (due/retry/clock,
build-change late edits/failure marker, retention ownership/modified files, lock/
bad prefs/legacy flat session).4 ProfileBackups frontend tests pass; strict clippy,
TypeScript/Vite, fmt/diff and release build pass. Later in-memory retry gate only
changed worker failure handling; the final native successful-worker and compiled
startup/offline tests match installed hash. Evidence scheduler-validation.json,
scheduler-{all-tests,clippy,frontend-tests,frontend-build,build}.log.

tests/native_automatic_backups_interop.py passes actual worker+native UI schedule,
retain5/manual copies/list/review consent/restart, with private HOME/net/Xvfb and
absent DBus (no accessibility activation). Test seed sets owned policy last_success0
to exercise immediate real due work. Initial script set panel before React loaded;
fixed by waiting rendered profile and clicking actual sidebar launcher. Fixture
wait8sec was shorter than20sec screenshot budget; corrected to30sec. Both native
screenshots and proof now pass under scheduler-native/. No product rendering fix
was needed. tests/automatic_backup_interop.py additionally changes owned build
marker after late edits and verifies real host startup saves those edits. It
clears fake plugin paths before starting that fixture host. Receipt scheduler-offline/.

No test/tool processes or agents active; no commit/push. Next useful task is the
Version1 archive migration gap from the parity ledger, using exact reference
format evidence before adapting the parser. Existing recovery on invalid session
remains fail-preserve, not silent restoration of a guessed older copy.

# Previous checkpoint: automatic install-time profile backup installed, 16 October 2026

Goal ACTIVE. Implemented the update-time portion of automatic backups; scheduling,
retention controls, startup protection and in-app listing remain next. Do not call
the whole automatic-backup feature complete. All previous exclusions persist.
No commit/push. No running agents/tests or unresolved tool handles.

Authoritative Elgato guide confirms automatic backups occur on app updates:
https://help.elgato.com/hc/en-us/articles/360048424432-Elgato-Stream-Deck-How-to-Back-Up-and-Restore-Profiles
Initial plan mentioned scheduling first; update protection was added after checking
the actual requirement. Daily snapshots must supplement, not replace, it.

New CLI `deckforge backup-saved --state <directory> --reason manual|before-update|scheduled`.
Public host::create_automatic_backup in src/host/backups.rs reads one saved
session.json, loads plugin metadata ONLY, constructs the existing full-library
archive and validates profile/device/navigation metadata before publication.
No host/renderer/plugin/device startup. Separate globals/account map omitted;
action settings are included. Supports current Library representation and derives
missing old device records; pre-library saved states explicitly require migration.
Malformed/oversized/nonregular sessions fail without rewriting state.

Output state/profile-backups/automatic-<epoch>-<uuid>.streamDeckProfilesBackup plus
small same-stem JSON receipt (reason/time/profiles/size/hash). Private directory700
and files600. Symlink backup directory rejected. ZIP built in private tempdir,
roundtrip checked and metadata validated, then hard-linked to unique final path
without clobbering any existing file. Receipt/file/directory fsync. Copies are
currently retained; no pruning, scheduler or UI listing exists yet.
Common metadata checks extracted to validate_metadata(metadata,backup,existing_devices),
used by both live restore and offline exporter. Keep existing-device compatibility
checks (multiline self.device_records initially missed during extraction; fixed).

scripts/install-desktop.py now backs up saved profiles BEFORE replacing executable,
launcher or bundled assets. Prefers installed binary's backup-saved command; falls
back to source binary for the first upgrade from an older version. No command or
backup failure stops install. Identical executable contents skip redundant copies.
Installer still keeps .previous. It does not restart the running app. Edits after
snapshot/unsaved editor drafts are not covered; startup build-change protection
remains necessary for late edits before later relaunch. No policy weakened here.

Verification:8 host::backups tests pass including new offline two-device restore,
global omission, private modes, invalid-metadata and symlink refusal. Initial new
fixtures used state.json instead of production session.json; corrected fixture.
8 installer tests pass: failure prevents binary/launcher changes, installed-command
preference, new-source fallback, same-binary skip and previous MIME invariants.
Strict clippy --all-targets -D warnings, fmt/diff, release build pass.
tests/automatic_backup_interop.py passes compiled CLI against running/offline
private host:3profiles2devices, source state unchanged, settings preserved,
synthetic private-global absent, fixture plugin executable never launched,
malformed state refused. No USB, network namespace. Receipts/logs under
target/profile-backups/automatic-* (check/tests/clippy/build/installer/interop).

Installed/tested SHA13efceebcea26a5372ec4702b8dfea720304616231c53329ea2b09d954bf8369.
Rollback /home/jack/.local/bin/deckforge.before-automatic-update-backups-20261016T033806531375Z
contains previous589a1fba2f65c2d54907cc0bcf9f73ce2a9991f88ea65acd2c7ed2de99017694.
Actual installer created a verified backup of user's2saved profiles (503870bytes):
/home/jack/.local/share/deckforge/profile-backups/automatic-1792121886-e4f70c44-9450-4f5a-b303-9dc6371f84fd.streamDeckProfilesBackup
SHA9bc3d676f08f933c978a7be3cb8a78fe44696ac4e427225f7938b9fb4008706a.
Receipt target/profile-backups/automatic-install.json and install.log. Session and
plugin-data bytes/modes unchanged; plugin code/manifests unchanged; running app
NOT restarted. Full quit/reopen loads new host. Existing plugin repairs intact.

Next implementation seams: existing automatic snapshot can be called off-thread
for scheduled work; use persisted preferences/status and bounded retry without
holding Host mutex over archive I/O. Retention should touch only owned receipts
and hash-matching archives, preserve recovery/manual exports, and expose policy
in native ProfileBackups UI. Add startup protection for new build before migration
writes; installer snapshot alone cannot protect late edits in still-running old
host. Existing Controller::profile_backups requires path before matching operation,
so handle future status/config/list operations before that path requirement.

# Previous checkpoint: Codex Linux adaptation installed, 16 October 2026

Goal ACTIVE. All three new-plugin fixes are now installed: Password Generator,
Display Brightness, ChatGPT & Codex. GitHub/UDP left as user-reported working.
Next broad parity work: automatic backups/v1 migration or another concrete ledger
gap, while retaining live-provider/physical acceptance boundaries. No Arabic,
Virtual Stream Deck, Mobile pairing or LED/ring work. No commit/push.

Codex installer scripts/install-codex-linux.py rebuilds from authenticated original,
matches tested candidate backend/helpers/inspector, then atomically replaces it
with full original rollback. Installed Name ChatGPT & Codex for Linux. Receipt
target/codex-linux/install.json; backup:
/home/jack/.local/share/deckforge/plugin-backups/codex-20261016T030954902515Z.
Session/plugin-data bytes+modes unchanged. All original assets unchanged except
backend, manifest and PI explanatory notes. Entire non-log original set verified
in backup. Running Deckforge/ChatGPT NOT restarted. Full quit/reopen Deckforge
loads repair. Host remains589a1fba2f65c2d54907cc0bcf9f73ce2a9991f88ea65acd2c7ed2de99017694.

Installed backend SHA df43f5ffb69271ece2fa0742345ed4da7241590d70c36cce9e92a7c097dbd334;
Python helper eb160a696e362d3420dbd93fbfe60abd8a8737d4dbe8403264b119a82f0b28b3;
Node bridge71db408fffb2fbf346465ec862039e94c124d320a987d6d8c597be75f213716c.
Current tested package target/codex-linux/verified-candidate. Full joined evidence
target/codex-linux/validation.json. Non-accessibility11-action suite
target/codex-linux/final-interop/proof.json uses same backend/Node/routes/discovery;
its older Python hash is intentionally superseded by the corrected native suite
target/codex-linux/a11y/verified-interop/proof.json. Python bus preflight was the
only later changed dependency and that suite exercises it. Do not repeat unrelated
tests just to align an unused hash. Exact vendor watcher fake-clock test
tests/codex_dictation_watch.cjs passes, log a11y/watch-test.log.

New files plugins/codex-linux/accessibility.py and accessibility.mjs; original
Dictate/Toggle Panel action gates/dispatch/reader/requirements are patched narrowly.
Helper checks same-user executable/PID/start-time, one active frame and app document;
does not read chat/composer text. Native Chromium confirms PRESSED for aria-pressed,
open/select/press action names, controller-for menu/tab relations and stable HTML
IDs. English control labels only. Dictate uses Dictate/Stop dictation (insert),
never Transcribe and send. Busy/disabled/hidden/duplicate/wrong process/window
refuse. Mutations serialize, status polls coalesce, unknown/expired watch state
does not invent idle success. Cache validity drives unavailable rendering.

Panel bottom/review read pressed transitions. Terminal/files/browser use Open
bottom/side panel tab controlled menus; labels may include known keyboard suffixes.
Terminal/Browser create new sessions and verify selected tab/panel transitions.
Files singleton with unchanged selection reports menu-dispatched only. No-popup
single-action launchers are refused before invoking because destination unknown.
Missing menus/unsupported labels/capabilities refuse honestly; sideChat remains
upstream unsupported. Helpers bounded; no blind keyboard injection or retries.
Optional absolute CODEX_STREAM_DECK_APP_EXECUTABLE/PYTHON and XDG tool paths allow
alternate installs and owned fixtures. Real registered base executable expected
/usr/lib/chatgpt/ChatGPT. Actual CLI --version reports0.162.0-alpha.17.2.

Native test tests/codex_accessibility_interop.py --plugin <candidate> passes actual
original plugin->Node->Python->AT-SPI->Chromium controls, all five destinations,
failure paths, focus change and no-send behavior. Uses private DBus/Xvfb/HOME/net;
ACCESSIBILITY_ENABLED=1 and --force-renderer-accessibility required in fixture.
This does NOT prove live ChatGPT exposes accessibility by default or that its
dictation capability/microphone works. Live read-only status probe returned no
unique active expected accessibility window; no control invoked. Real IPC/chat
mutations/account APIs/microphone/physical buttons remain untested.

IMPORTANT TEST-ISOLATION INCIDENT: first exploratory a11y probe launched a private
DBus before setting private env, so activation inherited host XDG_RUNTIME_DIR and
replaced /run/user/1000/at-spi/bus_0 at04:32:41. Original unit remained active with
an unreachable replaced socket. Found during read-only prerequisites, repaired by
restarting ONLY user at-spi-dbus-bus.service; restored socket connection verified.
No Deckforge/ChatGPT restart or real UI action. Receipt a11y/bus-repair.json.
Permanent fixture now dbus-update-activation-environment's private HOME/XDG/AT_SPI
variables BEFORE clients, then private DISPLAY; --systemd is NOT used. Outer test
asserts host socket inode+mtime unchanged, and corrected suite passes. It also
tests stale bus returns JSON failure. Python helper Gio-preflights bus before
libatspi init (which aborts on refused socket) and disables core dumps.
Legacy target/codex-linux/a11y/probe.py is retired; use the permanent test.
Do not claim early exploratory tests had no host-infrastructure effect.

REA child /root/codex_plugin finished all scopes; exact findings under ui-routes/
accessibility-findings.md, panel-destinations.md, integration-hooks.md plus receipts.
No agents or test/tool processes remain active. Last exec38921 corrected suite
ended0; prior5900 non-accessibility suite ended0. Remaining known limitations are
documented in plugins/codex-linux/README.md and docs/NEW_PLUGIN_COMPATIBILITY.md.

# Previous checkpoint: Codex Activity/New Chat routes and Power verified, 16 October 2026

Goal ACTIVE; candidate still NOT installed. Current candidate is
target/codex-linux/routes-v2/com.elgato.openai-codex.sdPlugin, superseding the old
target/codex-linux/candidate. Full source/host hashes and successes are recorded in
target/codex-linux/routes-interop/proof.json. All checks passed this turn. No real
app IPC, chats, desktop opening, microphone or physical device operation used.

Implemented Linux Activity and New Chat by patching only the visible Activity
openSelected call, async New Chat hC/uC gate and async app-foreground Xx. This
avoids changing return contracts throughout the vendor's synchronous retired
navigation API. Original macOS/Windows branches remain untouched. Import/copy of
linux-desktop-routes.mjs is now part of scripts/stage-codex-linux.py. Old internal
launchChatGpt/openProtocol routes are not generally Linux-enabled; inspect actual
visible callsites before extending them, rather than global platform spoofing.

Activity helper dispatches exact UUID and encodedhostId, then asks the captured
owner via thread-stream-following-status-requested v1. It accepts only a fresh
thread-stream-following-changed v1 reply for that owner/chat/host, same connection
generation and still-current shared selection. Only then clearLocalUnread runs.
Timeout/missing/wrong reply or selection change fails without clearing unread.
This is owner-following evidence, not direct OS-window focus observation.
New Chat codex://threads/new returns confirmation:dispatched and never sends text;
the generic vendor success feedback still reflects successful dispatch. Xx uses
codex://launch. No arbitrary URI routes or shared-thread access parameters added.

Tool execution supports optional absolute CODEX_STREAM_DECK_XDG_MIME and
CODEX_STREAM_DECK_XDG_OPEN paths, defaulting to /usr/bin equivalents; each process
is bounded5seconds. No shell strings or desktop-registration changes. Test-only
executables tests/fixtures/codex-desktop-tool.mjs record URI dispatch in private
HOME. Real helper source is unchanged in integration; only environment differs.

Validation: node tests/codex_linux_routes_test.mjs covers failed dispatch, remote
host encoding, exact confirmation, reconnect, wrong owner/host/chat, superseded
selection, timeout and listener cleanup. Full test command:
python tests/codex_linux_transport_interop.py --plugin
target/codex-linux/routes-v2/com.elgato.openai-codex.sdPlugin --actions --inspectors
--output target/codex-linux/routes-interop. Native Model/Run Skill UI selectors
still pass; eight mutation controls include Power foreground dial effort and
combined model/effort rotation, press Standard and touch Fast. Usage key refresh
also verified. Actual plugin logs prove unconfirmed Activity keeps unread=true,
then confirmed retry changes it tofalse. New Chat dispatch+opener error checked.
Fixture now uses UUID11111111-2222-4333-8444-555555555555 instead of fixture-thread.
Power touch initially lacked required host input.index; corrected fixture only.

Current candidate backend SHA340bbe72fc40e8808592bc31e8976742731f3a0b85a1b9ee4541f8eb4dcf5bd6;
routes SHA7208531976250eca9691cc9b0eca832a016be98d19425c8fae41de44d6b409c3;
discovery SHAc63b3ad0241d16a0b3fe31880f5d8200bb368e71094be9b511b20c3d434303d4.
No new host build; host still589a1fba. Latest exec71121 ended0, all runtime test
handles terminal. No commit/push. Password/Brightness installs remain as below.

Remaining visible Codex controls: Dictate and Toggle Panel. Atspi GI2.0 import
works locally; no real accessibility tree read. REA skill independent worker
/root/codex_plugin completed exact current renderer contracts read-only;
report target/codex-linux/ui-routes/accessibility-findings.md. No agents running.
REA9 bounded excerpts31843bytes, summary
ev_4abec1243d07bc995cdfbd59662c04055b59c36c85e3929fec0cb399e96652ac; parent
ev_ab54d474b213fa325c3d0632764c0b18c97de2c7d2eca04e6ae6a8aa72fa7ff9.
Semantic coverageunknown2033; runtime mapping/capability remains untested. Findings:
panel buttons aria-label Toggle bottom panel / Toggle side panel, aria-pressed
visibility; Dictate -> Starting dictation; click to cancel -> Stop dictation
(stopDictation insert), separate dangerous Transcribe and send (send), finishing
state Finishing dictation disabled/aria-busy. Need owned-app/window identity,
unique accessible control, correct enabled/focus state and transition readback.
Do not use blind global shortcuts or invoke Transcribe and send for Dictate.
Global Linux dictation paste limitation does not prove composer recording absent.
Use real isolated Chromium/native button fixtures to establish AT-SPI role,
action and PRESSED/CHECKED mapping, then implement target/invoke/re-resolve/readback.
Button absence/disabled must refuse accurately. Never reset launcher visibility,
read chat/editable bodies, substitute voice-call microphone, or repeat an uncertain
start/stop blindly. Exact ownership/window identity precedes accessibility actions.

# Previous checkpoint: seven Codex actions and native catalogs verified, 16 October 2026

Progress this turn: seven original controls pass full host/private IPC/CLI tests:
Send Prompt, Steer, Stop, Run Skill, Model, Effort, Speed. Original native WebKit
Model and Run Skill inspectors load catalogs and save selections. Ack without a
newer state fails as intended. Codex candidate remains UNINSTALLED. Goal ACTIVE.
No real chat, API account, app socket, microphone or desktop action accessed.

Current test: tests/codex_linux_transport_interop.py --plugin
target/codex-linux/candidate/com.elgato.openai-codex.sdPlugin --actions --inspectors
--output target/codex-linux/actions. Receipt actions/proof.json. Last run passes;
all processes/handles ended. Synthetic fixture enforces conversationId and
targetClientId fixture-owner, mutates runtime/settings state and emits higher
revision. Invalid unconfirmed send yields original plugin failure after2seconds.
The original Activity key selects the synthetic chat, though its URI open still
fails on Linux. That expected failure does not prevent selection-based actions.
Fixture correction: wait Send/Steer onWillAppear contract migration before saving
prompts; Speed does NOT perform that migration and must not wait for it.
Fake CLI now has two models, Fast service tier, skill and permission profiles.
No Power interaction tested yet. tests/codex_linux_discovery_test.mjs also passes.

Discovery correction: registered codex scheme handler is chatgpt.desktop, whose
user Exec is ~/.local/bin/chatgpt-sidebar. Static recomputation of its exact base
predicate fails against current official app, so dispatch uses /usr/bin/chatgpt
-> /usr/lib/chatgpt/codex-launcher -> /usr/lib/chatgpt/ChatGPT. Current official app
26.1007.71326. Sidebar26.930.61225 is inactive for new launches. Their CLI hashes
DIFFER, recorded in target/codex-linux/desktop-cli-identity.json; do not claim they
match. Default discovery now /usr/lib/chatgpt/resources/codex, then
/opt/ChatGPT/resources/codex and /opt/chatgpt/resources/codex. Removed unrelated
/opt/codex-desktop defaults. The known explicit override still works for fixtures.
Candidate shim/receipt synced, full actions+native inspector suite rerun/pass.
Use actions/proof.json for current shim hash, not older transport/proof.json.

REA skill requested independent questions; /root/codex_plugin completed read-only
official artifact route investigation. Findings/provenance under
target/codex-linux/ui-routes/.15 AST-extracted functions14820bytes, summary
ev_47a67b4fced2c0a6f5ef69fb0a6cf5496b02e97e8e16f737b476243841a1757f, parent
ev_009305794ce509a55123b76c35fa919337d74f2d6a60cc6d763dc1f741be3065.
Semantic coverageunknown778; dependencies omitted. Earlier /opt community app
evidence is historical comparison ONLY. All agent tasks complete.

Official routes: codex://launch foregrounds; codex://threads/new opens empty
composer; codex://threads/<UUID>?hostId=<encoded> routes exact host. Bare codex://
unrecognized. New Chat does not send a prompt. Dispatch is not navigation proof.
Added plugins/codex-linux/desktop-routes.mjs + tests/codex_linux_routes_test.mjs:
explicit route/UUID/host validation, recognized handler check, async bounded
xdg-mime/xdg-open argv execution, truthful {dispatched} result. Test injects executor;
no OS open ran. HELPER NOT YET COPIED/WIRED into candidate. Next integrate it with
proper async call propagation + selected-chat foreground readback before clearing
unread, and test New Chat/Activity using fake opener. Existing vendor openProtocol
is synchronous and many callers access .ok immediately: grep all foregroundTask,
foregroundAutomaticTask, openForegroundProtocol, launchChatGpt uses first. Preserve
Windows/macOS behavior. Native UI routes must use current official evidence.

Panel: Ctrl+J bottom and Ctrl+Alt+B changes panel are current registered defaults,
but user bindings/focus/multiple windows require exact target and state readback;
no external plugin IPC route established. Dictation: global paste helper throws
for Linux, but composer recording unproven. Old Ctrl+Shift+D is stale. Do not
claim all dictation impossible or blindly inject global keys. Remaining Power,
URI integration/readback, panel/dictation routes and real-app protocol acceptance.
No production install, no commit/push. Earlier exclusions unchanged.

# Previous checkpoint: Codex Linux transport candidate, 16 October 2026

Progress: implemented and tested Linux IPC/discovery/capability foundations.
Broad goal remains ACTIVE. Candidate is NOT installed; real Codex chats/socket/
account APIs were not accessed. Installed Password/Brightness repairs remain as
below. Next: synthetic action mutation/confirmation tests and original inspector
flows, then Linux URI/UI routes. Do not mistake transport proof for full support.

Files: plugins/codex-linux/discovery.mjs + README.md;
scripts/stage-codex-linux.py; tests/codex_linux_discovery_test.mjs;
tests/codex_linux_transport_interop.py; tests/fixtures/codex-app-server.mjs.
Candidate: target/codex-linux/candidate/com.elgato.openai-codex.sdPlugin.
Stage requires a new separate directory; it authenticates all required originals,
pins backend version/source and preserves bootstrap entrypoint/action UUIDs/UI.
It adds Linux IPC endpoint with original POSIX guard and correct diagnostic kind;
admits Linux to CLI/capability/usage routes. New Chat/Dictate/Toggle Panel still
honestly unavailable. Activity URI opener remains unsupported. No OS spoofing.

Discovery looks at desktop resource paths or CODEX_STREAM_DECK_LINUX_CLI, never
PATH. Rejects relative paths, symlinks, untrusted ownership/writable parents,
non-executables, wrong version output and stalled --version processes. Uses
two-second timeout with SIGKILL. Known real desktop resource path observed
/opt/codex-desktop/resources/codex, but that binary was NOT run. Within user
namespaces root appears as UID65534; exact / and /tmp anchors recognize filesystem
root ownership while arbitrary dirs still need UID0/current-user ownership.
This fixed the first isolated full-test discovery failure. Unit tests rerun/pass.

Full real-host test passes with private HOME/XDG/network namespace, private Unix
socket and synthetic CLI. Unsafe0640 socket gets zero connects,0600 enables
initialize v0/clientType codex-stream-deck, fragmented frames accepted, v11 idle
synthetic task received and reconnect succeeds. Observed CLI methods initialize,
initialized,thread/list,model/list,account/read,account/rateLimits/read,
permissionProfile/list. Last method is an explicit unsupported fake response;
skills not yet requested. No user action or IPC mutation sent. The test currently
asserts method requests rather than completed native catalog/control behavior.
Evidence target/codex-linux/transport/proof.json and cli.jsonl/ipc.jsonl/plugin logs;
unit log target/new-plugin-compat/codex/discovery-test.log. No live tool handles.

IMPORTANT hash correction: earlier investigation entry_sha256918ebc97... is
bin/bootstrap.js, the manifest CodePath. bin/plugin.js original SHA is
799a9a85c0a68e90149549fa0ff9d78aeb504f7e78e7ff99f1a5036186f0544b.
Both authenticate against unchanged manifest. Initial staging rejected the wrong
pin/CodePath, then corrected those assumptions; no original file changed.
Candidate backend SHA6dc0fcbf93c890edb04fc0eb9cd29b2369c923871089e7d5bd0cb797fa0b4579.
Current shim hash in candidate receipt and transport proof; compare before reuse.
Stage initially built the candidate; after namespace-discovery fix, only its shim
and receipt were updated, then full integration rerun/pass. No commit/push.

Useful source: target/new-plugin-compat/com.elgato.openai-codex.pretty.js.
ov=IPC transport, jy=CLI discovery, Cw=stdio lifecycle, Gw=capabilities, Uk=usage,
qk=catalog, P$=task service. IPC frames are4-byteLE length+JSON; request/responses
carry method/requestId/resultType. Snapshot methodthread-stream-state-changed v11
has conversationId,hostId,change{type:snapshot,revision,conversationState}; minimal
state threadRuntimeStatus{type:idle},title,cwd,latestModel,latestReasoningEffort,
serviceTier:null,requests:[]. Mutations require owner/revision confirmation, not
just a success reply. SendPrompt uses selected target and settings.prompt.
Action contract metadata migrations QT/HT and task selector state still need work.

# Previous checkpoint: Display Brightness installed, 16 October 2026

Progress: second new-plugin repair implemented, isolated-tested and installed.
Broad goal remains ACTIVE. Next is ChatGPT & Codex; GitHub/UDP remain working per
user, automatic backups/v1 migration still queued. All exclusions persist.

`plugins/brightness-linux/ddcutil.mjs` replaces the used ddc-node API with async
ddcutil processes. `scripts/patch-brightness-linux.py` authenticates/pins original
1.1.0.0, removes Windows FFI/enrichment, redirects stable IDs, stages the local
derivative and backs up the complete original. No host rebuild or system changes.

The adapter maps detect --brief I2C buses to connected DRM connectors using ddc
symlinks and DP AUX i2c children. Valid base EDID + stable GPU path + connector
form the ID; no serial fabrication. Without EDID, detection label + connector are
used and detection repeats before operations. Reads/writes revalidate identity.
Invalid/ambiguous/unmapped monitors are excluded; moving physical ports needs
reselection. Identical indistinguishable replacements remain an inherent limit.
Only brightness/contrast hex10/12 accepted; raw maxima checked; verified writes.
Five-second subprocess limits, fifteen-second discovery; serialized per-bus
queues coalesce pending same-feature writes. No secrets or shell interpolation.

Validation passed:
- `node tests/brightness_ddcutil_test.mjs`: actual fake subprocess parser/error/
  timeout/permissions/range/identity/reorder/no-EDID/burst/serialization cases.
- `python tests/brightness_linux_interop.py ...`: private HOME/XDG, network
  namespace, simulated monitors and private Xvfb; actual original plugin through
  real Deckforge, all three native PI monitor selectors and button settings,
  brightness/contrast buttons, grouped dial, press mode switch, touch/hold,
  saved selections after restart. No startup/assignment/restart writes.
- Node syntax, Python compilation and diff checks. No physical DDC operation or
  USB interaction. The PI test appends DOM drivers to test copies only; production
  PI/artwork files remain byte-identical to authenticated originals.

Receipts `target/brightness-linux/interop/proof.json` and `install.json` in parent.
Backend test log `target/new-plugin-compat/brightness/backend-test.log`.
Installed backend SHA0df2c8232be7637d2c2580c3a51906aa5dd9325e1b7a8841ea8cfc99cd3a9046.
Adapter SHAf4328ce66e5d5e98dd2ee194b12a80b1d7f2f366af4dee78caeb7460197ac8d6.
Original SHA5ab00081758438b1755cbbaf706f4d3383b7d7312924362826245fea54c3fa90.
Original full backup:
`/home/jack/.local/share/deckforge/plugin-backups/brightness-20261016T015240292763Z`.
Session/plugin-data bytes and modes unchanged; complete non-log backup verified,
all other original files unchanged. Running app NOT restarted. Full quit/relaunch
activates both new-plugin repairs and prior desktop updates. Host remains589a1fba.
Current read-only prerequisites: ddcutil3.0.2, i2c_dev loaded,15/15 i2c nodes have
user read/write access. No need to change groups/modules. Physical acceptance is
still with user. No active processes/test handles, no commit/push.

To rerun full integration, --plugin must point at the pristine backup above;
the fixture patches its own temporary copy. Fixture executable is
tests/fixtures/brightness-ddcutil.mjs; --setup on brightness_ddcutil_test.mjs
creates fake sysfs/config for the Python runner. It never opens physical devices.

# Previous checkpoint: Password Generator installed, 16 October 2026

Progress this goal turn: implemented, isolated-tested and installed the first of
the three new-plugin repairs. Broad goal remains ACTIVE. Brightness and Codex are
next; GitHub/UDP remain deprioritized per the user's working-state report.

`scripts/patch-random-linux.py` authenticates the original Password Generator
1.3.0.0 and stages a local derivative with unchanged UUIDs/PI/generation logic.
Clipboard selection uses plugin-private wl-copy on Wayland and xclip on X11.
Both binaries are pinned to signed Arch packages, copied with license/provenance
notes. Ignored stdout/stderr fix the inherited-pipe close hang; five-second setup
timeout reports stalled utilities. No shell interpolation or secrets in argv.
No host rebuild or system package/PATH change.

`tests/random_linux_interop.py` passed complete original actions through the real
host in network-isolated private Xvfb and KWin Wayland. Both password/UUID actions,
character settings, v4/v7 versions, repeated copies, UTF-8 bytes, missing/stalled
tool errors, recovery and saved settings after host restart passed. Copies finish
in 41–81 ms. Generated values are not logged. UI files remain byte-identical;
settings were changed through the host API. No real clipboard/USB used.
Fixture corrections: preserve RUSTUP_HOME/CARGO_HOME when changing HOME for the
manifest verifier; wait for original onWillAppear defaults before changing test
settings to avoid a fixture race. Last run passed, no active process handles.

Evidence `target/random-linux/interop/proof.json`, `target/random-linux/install.json`.
Installed backend SHA e842fa66ddc494bfa346c56bf15936b8a8d449942e463309bc087594103b38f5.
Original SHA ab6500691118155ff04de7eb718617e2622657a3803f568b43e1793df8687707.
Original full backup:
`/home/jack/.local/share/deckforge/plugin-backups/random-20261016T014233260682Z`.
The full original non-log file set was verified in backup; all unchanged original
files in the derivative match. Session/plugin-data bytes and modes unchanged.
Running user app NOT restarted; full quit/relaunch activates this plugin and the
previous desktop updates. Host remains SHA589a1fba...017694. No commit/push.

The test accepts a pristine original bundle. After deployment, pass the original
backup path above as --plugin to rerun it. The test authenticates and patches its
own temporary copy. Tools remain staged at target/new-plugin-compat/random/tools/usr/bin.
Wayland signature/import logs are wl-signature.log and wl-gpg-import.log there.
The read-only investigation.json remains a historical pre-repair receipt.

Next: implement Brightness's ddcutil backend and stable monitor identities using
the existing bounded vendor service evidence. No physical monitor changes have
been authorized as part of isolated acceptance. Codex transport/security/CLI/GUI
gates remain as documented. Automatic backups/v1 migration remain queued. All
earlier exclusions including Arabic persist.

# Previous checkpoint: font controls and new-plugin investigation, 16 October 2026

User says GitHub Utilities and UDP seem fine. Further investigation of those two
was stopped. Both agents finished; no active probes. Do not fix their networking
speculatively. UDP executable/UI files match authenticated BLAKE3 manifest hashes;
an agent initially compared SHA256 incorrectly and retracted its mismatch claim.
Prior UDP low-port EACCES log entries are not a current reported defect.

User then reported font family/size had no visible effect (screenshotDefault,
23pt Bold Top). Exact matching saved appearance is active-profile UDP key7 with
EMPTY Title. Original UDP receivedImage embeds Arial/sans-serif15px inside SVG;
that text is independent of host Title font controls. Do NOT rewrite generic icon
pixels to force Title styles onto them. Native actual UI font test confirms host
Title controls work:12→30 gives67→617 white glyph pixels, familySans→Serif changes
pixels, saved metadata matches; fixed lower image text remains identical.

Added a small Appearance hint for empty/hidden Title. No renderer/Arabic changes.
Native test tests/native_title_font_interop.py uses a private imported empty-title
profile and fixed-text SVG, then actual font controls/Save. First fixture attempt
used built-in Text whose empty override resets to default Text; corrected fixture.
Second compared saved vs draft preview paths prematurely; corrected to compare
settled draft previews. Final test passes with pixel checks and source boundaries.
8 Appearance component tests, TypeScript/Vite and release build pass. Prior strict
Clippy still applies (only frontend hint/Python tests changed since last pass).
Receipts target/title-font-visibility/{native/proof.json,frontend-tests.log,...}.
Installed/tested host SHA589a1fba2f65c2d54907cc0bcf9f73ce2a9991f88ea65acd2c7ed2de99017694.
Rollback /home/jack/.local/bin/deckforge.before-title-font-guidance-20261016T013224344363Z
contains previous91180365...f6769af. Session/plugin-data bytes and modes unchanged;
no plugin files changed; running user app NOT restarted. Full quit/relaunch shows
new title guidance. Icon backdrop/file-opening fixes remain installed. No live
process/tool handles remain. No commit/push. Receipt target/title-font-visibility/
install.json; pixel proof native/proof.json. Whitelist Font* metadata when reading
saved state: appearance records may contain large encoded image data.

First three new plugins remain UNMODIFIED. Their diagnosis and isolated candidate
proofs are in docs/NEW_PLUGIN_COMPATIBILITY.md and target/new-plugin-compat/.
Password Generator: missingxclip AND inherited-pipe close wait; candidate stdio fix
passes private Xvfb proof. Brightness: Windows-only ddc-node/Koffi, needs Linux
backend/stable IDs. Codex: Linux IPC rejection plus CLI/GUI gates,14security probes
pass; no real task/application mutations. Next under broad active compatibility
goal: implement/test these actual adapters in isolation before production update.
Automatic backups/old-format migration remain queued. Exclusions unchanged.

# Active investigation: three newly installed plugins, 16 October 2026

USER STEERING: added more plugins; all have quirks, investigate feasibility/fixes.
New installed plugins from actual session: io.viaduct.generate-random,
co.raphii.streamdeck-display-brightness, com.elgato.openai-codex. Existing five
adaptations remain intact. Broad parity goal stays ACTIVE; prioritize these new
plugins over automatic backups. All earlier exclusions including Arabic persist.
No new-plugin production changes have been made. Existing goal authorizes
compatibility implementation, but current diagnosis is being isolated first.

Confirmed live-log failures:
- Generate Random: Error Unable to access clipboard via xclip: spawn xclip ENOENT.
  Source clipboardCommand uses xclip -selection clipboard on Linux. Neither xclip
  nor wl-copy/wl-paste is currently on PATH. Native Deckforge clipboard has its own
  protocol backend and does not supply those CLI tools. /usr/bin/ddcutil exists.
- Display Brightness: startup MODULE_NOT_FOUND @raphiiko/ddc-node-linux-x64-gnu.
  Vendor ddc-node package version1.1.0. npm registry lookup for that Linux package
  returns404. Plugin also imports Koffi and WinAPI monitor enrichment; more than
  dependency installation may be needed. No monitor brightness was changed.
- OpenAI Codex: endpoint resolver rejects Linux before connecting. Existing owned
 0600 ~/.codex/ipc/ipc.sock observed. macOS resolver uses CODEX_HOME/ipc/ipc.sock;
  Windows uses namedpipe. Many GUI/dictation functions are OS-specific, so changing
  endpoint resolution alone is not full compatibility. No real Codex IPC requests
  or task mutations sent. Its webview logs only show accessibility-bus warnings;
  those are not established as the plugin's functional cause.

Prepared inert formatted bundles under target/new-plugin-compat/*.pretty.js.
Original plugin files/manifests unchanged. Protected manifests can be authenticated
with scripts/patch-spotify-linux.py::authenticated_manifest (read helper first),
using actual session reference path under ~/.local/share/deckforge/references.
Function compiles a small verifier from existing release dependencies; never runs
vendor backend. No manifest metadata decode performed yet in this investigation.

REA analyzed bin-only trees (no private logs/settings). GenerateRandom parent
 ev_a0e8db47643a3036536747a1b011cf81fbc472e4b6f625a9567d29fa8b2fee0d
summary ev_0db267cd9ed2469351dee3eee9e9cdbe8e91c34e408f9b95a8b6f3329b0cd67b.
Brightness parent ev_3a7801878b1625b78b54e2ec78a559cf0814413e5025e6bd14cb4f9ef4eed8c0,
Codex parent ev_98fa3febce966959cb70701a4d2110ffc6a8f8222a04e9b63cf29ab49f6120c4.
Brightness/Codex semantic workers exhausted1GiB heap, partial evidence. Do not
repeat unchanged full analysis. Bounded exact-source subsets are the next route.
No native binary session opened. REA results are in current functions stores
new-plugin-rea-<plugin-id>; export concise receipts before losing those handles.

SUBAGENTS FINISHED: backup_transaction (Brightness) and codex_plugin (Codex).
No agent work or test processes remain. Findings/probes/receipts are under
 target/new-plugin-compat/{brightness,codex}/. REA summaries exported to
 target/new-plugin-compat/rea-summaries.json. Authenticated metadata is now decoded
under manifests/*.json; versions Password Generator1.3.0.0(two actions), Display
Brightness Control1.1.0.0(three actions), ChatGPT & Codex1.0.0.8(39 identifiers).
Current host already honors VisibleInActionsList=false; hidden legacy no-op Codex
actions are not a new host bug.

Additional confirmed Random bug: original clipboard helper's Node close event
waits for xclip's detached clipboard owner to release inherited stdout/stderr.
Installing xclip alone copies bytes but does not finish the operation. Exact-source
probe in private Xvfb reproduced ENOENT and then successful UTF8 copy with promise
still pending until replacement. Candidate uses spawn stdio pipe/ignore/ignore;
same probe completes promptly with identical clipboard text. Proofs random/
proof.json and candidate-proof.json. Candidate source only in target, NOT installed.
Signed Arch xclip0.13-6 staged under random/tools/usr/bin/xclip, SHA
1a757a1ae88441c9fc6101c0750d86a1afb5cb7b2073a0ed98967c41dc292d20.
Detached signature verified with imported installed Arch public keyring:
54C1FD273361EA514A237793F296BDE50368C6CE(T.J.Townsend). Initial gpgv attempt could
not consume the armored keyring directly; private import fixed verification.
No system/user-bin xclip installed. Actual plugin process PATH includes ~/.local/bin
and DISPLAY exists. No real clipboard content read/written.

Brightness: both ddc-node and Koffi packages are Windows-only. Bypass Windows
Koffi declarations/enrichment; implement small async DisplayManager.collect plus
getVcpFeature/setVcpFeature for codes16/18 (CLI hex10/12), raw max scaling. Use stable
backend IDs with connector disambiguation, because original code merges identical
EDIDs with no serial and uses enumeration index without EDID. Exact vendor class
VM probe passes and reproduces both identity flaws. Local ddcutil3.0.2 available.
No physical monitor reads/writes tested.

Codex:14 exact-source resolver/security probes pass. Add Linux endpoint AND apply
existing owned-socket/parent validation to Linux; changing only endpoint branch
would bypass macOS-only guard. Also Linux CLI discovery/capability/usage gates and
URI opening. New Chat/Dictate/Toggle Panel need separate Linux GUI work. No real
IPC handshake, task reads, messages or actions tested. See codex/findings.md for
specific source offsets/protocol version11 boundary and limitations.

Combined receipt: target/new-plugin-compat/investigation.json. Next implement and
verify actual plugin startup/actions in isolated copies before production changes.
Prefer fixing Random first, Brightness second, larger Codex integration last.
Original plugin installs, settings and credentials are untouched by investigation.

# Installed milestone: icon visibility and backup file opening, 16 October 2026

User supplied screenshots showing harsh checkerboard obstructing black/orange
icons. Added Preview background Neutral(default), Light, Dark, Checkerboard; the
checker uses lower contrast and larger cells. Session preference shared across
manager/picker and window recreation. No icon bytes/alpha changed. Native tests
use read-only copies of real installed black/white/Gaming pack assets, verify
alpha/source data,500px layout, hide/show and exact original SVG selection/export.
Four screenshots inspected/tested: light, dark, white-on-dark, checkerboard.

Backup MIME/desktop opening/drop now enters globally pending native review via
src/desktop_backup_file.rs. Single identity shared with picker; same source open
coalesces, different source refused, explicit Refresh replaces reviewed identity.
Cancel/restore validate identity; source/library checks stay in host. View survives
hide/show but consent resets. Cancellation preserves dirty action drafts. Native
warm GIO to same PID, cold open, synthetic drop and actual restore pass. MIME
recognition passes. Actual file-manager physical gesture remains unverified.

Installed/tested host SHA91180365df93045a178e82e68db798cc9e9d79e73fb767ab905696984f6769af.
Binary rollback ~/.local/bin/deckforge.before-backdrop-file-open-20261016T005045977596Z
contains prior94d5b19f...ccbc94. Desktop/MIME/mimeapps backups same timestamp.
Actual backup MIME default is deckforge.desktop. Private session/plugin-data bytes
and modes unchanged by install. Running user app NOT restarted. No commit/push.
Full quit/relaunch activates these updates. All test processes were stopped.

Receipts target/profile-backups/file-open/{native/proof.json,install.json};
 icon-backdrops/native/proof.json+PNG (under target/profile-backups).
Tests:5 focused Rust checks (manager, drops, local file parser/host),4 installer
checks,11 IconLibrary tests and3 ProfileBackups tests pass; strict Clippy, TS/Vite,
fmt/diff pass. Latest added frontend test separately typechecked successfully.
No new dependencies. Only docs/receipt wrap-up was pending when user steered to
new plugins; docs ICON_PACKS/FILE_OPEN/PROFILE_BACKUPS/FEATURE_PARITY now updated.

# Active parity goal: full-library backup and restore, 16 October 2026

Previous goal turn was PROGRESS (bounded archive inspection installed). This turn
implements native Create backup and reviewed Restore profiles for all devices.
Broad goal ACTIVE; Arabic, Virtual Stream Deck, Mobile pairing and LED/ring
control still excluded. Screensaver completion historically deferred.

Sidebar Profile backups… exports all saved profiles, reviews incoming names,
counts and unavailable actions, requires a fresh checkbox confirmation, then
replaces the library. Review survives native hide/show; confirmation does not.
Backend checks source SHA and reviewed destination profile identity/name/device
list. Settings/feedback updates may continue during review; a fresh recovery
backup captures the current state before restore. Existing destination exports
receive private predecessor copies. Recovery archives are in profile-recovery.

New modules: host/backup_export.rs, host/backups.rs; frontend/ProfileBackups.tsx.
Existing profile exporter supplies each tree. Merger namespaces conflicting
resources while rewriting only action Resources refs, preserves original package
and unknown bytes, and avoids repeated nesting across cycles. Original-format
ZIP plus Deckforge/Library.json metadata for Linux device ownership/navigation,
smart configs and bundled read-only ownership. Metadata4MiB, normal backup limits
remain256 profiles/32 devices/512MiB aggregate/128MiB per profile/32MiB file.

Restore validates every device projection, stages independent source ZIPs, saves
once with canonical_graph_update, rolls back memory/owned sources on save failure,
and only then refreshes each device. Old held controls/lifecycle are untouched on
failure. Profile IDs survive; runtime contexts and page asset-source cache IDs
are fresh, preventing current media from being overwritten. prepare_bundle now
publishes source ZIP only after graph parsing succeeds. Post-save refresh errors
are returned as saved restore plus refresh warnings, never as rolled-back data.

Library.backup_source (optional serde-default field) retains the original archive
privately. Later exports keep unused/unknown global bytes under content-derived
Deckforge/OriginalLibrary paths. All prior assets/recovery copies remain. No cache
GC. Accounts/globals/plugin binaries/hardware preferences are not imported. Action
settings remain profile content. Existing devices absent from a backup receive
empty defaults; unknown device IDs become offline entries. Native blank device
IDs use selected compatible device or a model-specific offline ID. Foreign device
remapping uses existing Copy to device after restore, not an automatic guess.

UI clears profile/action drafts and edit history after successful restore while
retaining unrelated draft types, including standalone icon composition. Shared
native ui_state receives the same clearing before reply, so view recreation after
completion does not intentionally revive the old review. File-picker dispatch is
covered in UI; the native OS chooser gesture is not automated.

Validation: 22 tests selected by `cargo test --bin deckforge backup` passed,
including8 parser/5 exporter/5 restore tests and4 existing related cases. The
all-device restore test was then expanded with smart bindings/read-only bundled
ownership and passed separately. Two ProfileBackups component tests, TS/Vite,
strict all-target Clippy and fmt/diff pass. No new dependencies.

Native tests/native_profile_backups_interop.py passed actual WebKit export/review,
hide/show, fresh consent, all3 profiles across2 simulated devices, recovery content,
original official-profile PNG bytes, account-global exclusion/preservation,
unrelated composer draft retention, and restart after deleting source/input.
Dialog controls checked500px and normal width. Private network/HOME/XDG/DBus/Xvfb,
no real USB/accounts/keyboard input. Receipts/screenshots/logs under
target/profile-backups/workflow/. Final install identity is recorded below.

Installed/tested host SHA-256:
94d5b19f684e672f6f68afa638fc0b3a2cc104132f60d0f91986368aa6ccbc94
Rollback /home/jack/.local/bin/deckforge.before-profile-backups-20261016T003055465961Z
contains previous d16fef7e...e534779. Installation verified private session/plugin-data
bytes and modes unchanged. Running user app NOT restarted. Full quit/relaunch
activates accumulated desktop updates. No live test/build handles remain; no
commit/push. Existing rollback copies preserved. Native final receipt has exactly
the installed binary hash, including the final formatting-only rebuild.

Review found/fixed two archive issues: selected-bundle resource registries must
exclude foreign entries, and page/controller UUID metadata must not be interpreted
as actions. Readers and resource rewriting now enter schema-owned Actions fields;
opaque plugin Settings and unrelated page/controller metadata remain unchanged.

Next remaining parity: backup double-click/drop handoff, automatic backups,
version1 umbrella migration and vendor-produced full-backup corpus/Windows import
acceptance. Version1 still explicitly rejected; native2/3 and modern/older ZIP
layouts work. Native format evidence/snapshot from previous turn remains reusable
at ../evidence/profile-backups/. No new REA native session was opened. Export
subagent completed; no agent work remains. Preserve all unrelated changes/backups.

# Active parity goal: profile backup inspection, 16 October 2026

Previous goal turn was PROGRESS (icon designer installed). Current work starts
full-library backup/restore, PR-07. Broad goal remains ACTIVE; no blocker. Arabic,
Virtual Stream Deck, Mobile pairing and LED/ring control remain excluded.

Implemented src/profile_backup.rs plus `deckforge profile-backup PATH` CLI.
Read-only archive inspection does not start the host, run plugins, extract files
or change profiles. Full-library EXPORT/RESTORE IS NOT IMPLEMENTED YET. This is
the archive-reading step, not a redefinition of the goal or a completion claim.

Reader accepts modern Profiles/<uuid>.sdProfile and older top-level .sdProfile
ZIP layouts, umbrella versions2.0/3.0. Version1.0 has a different migration and
is explicitly rejected. Limits256 profiles/10k entries/32MiB file/512MiB input
and expanded total/128MiB per profile. Rejects bad paths, special files, duplicate
and case-colliding names, invalid/duplicate IDs, incomplete roots, mixed layouts,
missing pages/folder targets/resources. Retains original bytes/global data in one
Arc map. Selected bundles expose their own tree/referenced assets; filtered
resource registry preserves unknown metadata, synthetic package.json allows the
existing single-profile loader to reopen modern selected bundles. Original full
archive remains unchanged. Ordinary profile::load_bundle still enforces one root.
Safe summary excludes settings/raw manifests/resource names, includes warning
count and source SHA. No runtime inventory means plugin availability not_checked.

Native contract established with supplied Windows7.6 executable SHA
2963df27b13f97e5736e3f931348d89d2f693109f3cb9dc3c9899300e35ea9e3:
create_backup0x14039dd10 copies Profiles/Resources then ZIPs0x1403cb540.
restore_backup0x1403c0650 extracts, accepts modern Profiles directory or relocates
top-level .sdProfile directories, creates absent Resources, reloads stores.
Umbrella reader0x14043e490 dispatches1.0/2.0/3.0. Version1 reader0x14044b9f0 uses
DeviceModel/DeviceUUID and different initial-page/folder migration0x14044acf0.
The BackupV3 raw-string candidate is NOT evidence of a file header. Transport
traced as ZIP. REA initial Ghidra analysis took several minutes but remained live;
no restart. Session CLOSED after export. Reuse ../evidence/profile-backups/
findings.md, rea-bundle.json and analysis-snapshot.json before repeating work.
Static analysis only, no vendor execution or vendor-produced complete backup.

Validation:7 new Rust backup tests pass,10 existing profile parser tests pass
with2 pre-existing artifact-dependent ignores. Strict all-target Clippy passes.
Tests cover official-profile assets in generated archives, both layouts, shared
resource splitting/reopen with no dangling foreign registry references, settings
exclusion, missing data and malformed archives/limits. Process-level CLI test is
tests/profile_backup_interop.py. Final release and isolated CLI process checks
passed: five unchanged official SDK profiles in generated legacy/modern backup
ZIPs, constructed version3 shared-resource profile, safe summary, invalid-input
rejection, unchanged inputs and empty private HOME. Network namespace isolated.
Receipt target/profile-backups/interop.json explicitly says vendor_generated_backup
false and restore_tested false. Clippy/build logs and install.json are adjacent.

Installed/tested host SHA-256:
d16fef7eefbd4ef6f9950ebfc3857e5eb6e617ba6914b8702c07da167e534779
Rollback ~/.local/bin/deckforge.before-backup-inspection-20261016T000607839205Z
contains previous d8822ada...6f6c92e. Private session/plugin-data bytes and modes
unchanged; running user app not restarted. CLI uses the installed binary on its
next invocation. Full quit/relaunch is still needed for accumulated desktop
updates. No running test/build handles, native REA session or subagent work.
No commit/push. All old backups retained. No new dependencies or frontend changes.

Next: full-library export and reviewed restore. Reuse history_command's all-device
commit pattern, NOT commit_profile_change (selected device only). Capture all
devices via sync_all_devices; validate all projections, persist once with
canonical_graph_update, rollback memory without lifecycle on failure, refresh all
devices only after commit. Preserve cross-profile IDs/links, smart configs,
device ownership and read-only bundled profiles. Current devices absent from a
backup need defaults; archived absent devices need disconnected runtimes.
Do NOT hydrate staged resources under reused profile IDs into current caches:
resources::materialize may overwrite currently running actions' files before
commit. Use separate staging or defer hydration. Keep synced recovery/archive
and old assets; never import account globals/credentials or plugin binaries.
prepare_bundle writes source ZIP early, so track cleanup for failed staging.
export::write_archive enforces one root and cannot validate an aggregate backup.
Shared resource ID/file collisions need deliberate merge/remap; do not just
concatenate profile ZIP maps. Source hash must bind reviewed restore input.

Useful tests: host::tests::fixture, add_simulated_device("B", Model::Plus),
with_device; fake plugin mpsc::unbounded_channel; persist failure via state_path
pointing at an existing directory. history/tests.rs::
conflict_and_failed_save_keep_history_graph_and_held_controls shows no-event
rollback checks. Read-only subagent backup_transaction completed; no agent work
remains. Preserve all unrelated uncommitted work and previous backups.

# Active parity goal: icon designer, 16 October 2026

Completed and installed a native icon-authoring workflow. The broad parity goal
remains ACTIVE. Arabic-specific rendering work stays excluded by user request,
alongside Virtual Stream Deck, Mobile pairing and LED/ring control. Screensaver
completion remains historically deferred. No live test handles remain.

Open Icon designer from the sidebar, or Create icon from action Appearance.
The 288px transparent canvas supports text, imported images, shapes and gradients;
layer move/resize/rotate, ordering, alignment, flips, opacity and local Undo/Redo.
Save editable designs, duplicate them, export PNG or Use icon in the captured
action/state draft. Main action Save applies the PNG. Drafts survive native window
recreation within the host session; saved designs survive full app restart.

Implementation: src/icon_composer.rs, host/icon_packs.rs adapter, desktop_web.rs
bridge/export chooser, frontend composition.ts and IconComposer.tsx. Reuses the
store lock, bounded image reader, immutable appearance assets and four-request
image queue. No new dependencies or renderer changes. Saved recipes retain source
PNGs, so original files/packs may be removed. Editing/removing recipes preserves
existing action PNGs. Revision checks and creation identity protect save retries.

Validation: 2 Rust storage/validation tests and 19 distinct relevant frontend
tests passed; strict all-target Clippy, TypeScript/Vite and release build passed.
Final native WebKit fixture passed on the installed binary in private network,
HOME/XDG/DBus/Xvfb with simulated USB. It checks decoded shape/text/gradient/image
pixels, transforms/local Undo, draft boundaries, exact exported PNG bytes, saved
design reload after source deletion, unchanged old action PNGs after recipe edits,
and unsaved draft restoration with exactly one dialog after window recreation.
Screenshot visually checked. OS file-picker interaction is not automated; image
selection uses the real icon library. Pointer capture is emulated for synthetic
events. Receipts: target/icon-composer/native/proof.json and install.json.

Native checks caught and fixed unsupported crypto.randomUUID usage, a second
Activity log dialog behind the composer, and a fixture that deleted too many
source files. Final run passed after all fixes. Existing newId fallback handles
WebKit's insecure context. No user app, account, hardware or private state used
for testing.

Installed/tested host SHA-256:
d8822ada3c81f5b466f7122bfc3c70f0f582361a9840629cc0a0d8d8e6f6c92e
Rollback: ~/.local/bin/deckforge.before-icon-composer-20261015T234551939598Z
contains previous e845159a...433f1. Private session/plugin bytes and modes are
unchanged. Running user app NOT restarted; full quit/relaunch activates updates.
No commit/push. Preserve all previous changes and rollback copies.

Reference: supplied Key Creator app.js SHA-256
6243dbd1e8cc5215d9e323b836e46b2e2a3ec26ceb9407419a8be8f43a4fecf2.
Wakaru unavailable; existing Prettier parser extracted exact inert method ranges,
then REA analyzed the bounded subset. Partial/unknown semantic coverage. Findings
and summary: ../evidence/icon-composer/. Vendor code was not executed.

Remaining: editable Fabric/Elgato composition import/export, SVG path editing,
grouped multi-selection, web fonts and exact native gesture/pixel equivalence.
Shared crop reader has GIF/WebP frame selection; APNG selection remains narrower.
Cache garbage collection and physical acceptance remain open. Do not claim full
Key Creator or overall parity. See docs/ICON_COMPOSER.md for the delivered scope.
Continue concrete nondeferred parity gaps; inspect current code before assuming
older ledger candidates remain absent.

# Active parity goal: animated icon-library previews, 16 October 2026

USER STEERING: "dont bother with arabic". Stopped proposed Arabic/complex-text
renderer work immediately. Removed newly added pangocairo Cargo dependency and
both lockfile packages. Cargo.lock and src/render.rs have NO diff; existing
Cargo.toml clipboard/Wayland changes preserved. No text renderer changes shipped.
Record this scope exclusion; do not resume Arabic/Pango work on auto-continuation.
The broader goal remains ACTIVE. Previous goal turn was meaningful progress.

Instead completed animated icon-library previews, an ordinary UI parity gap
supported by Elgato's icon-pack guide. GIF, animated WebP and APNG play on hover
or keyboard focus; one visible owner per library. Leaving/blur/busy/reduced motion
restores still thumbnail and cancels timers. Late async replies cannot revive
old preview. Removing a hovered item by filtering no longer blocks a newly
focused item's preview. Finite loops stop on last frame; single-frame clips need
no timer. OS prefers-reduced-motion observed including live changes.

Reuses Clip decoding/timing/limits. New Clip::preview emits <=64px PNG frames,
alpha preserved, <=4MiB encoded image strings and<=1024frames (<=16MiB frame pixels).
No full-size source animations or raw SVG are passed to the preview browser.
icon_pack::animation_preview validates membership/revision/path under StoreLock.
Static assets return null. Sources are unchanged; selection still copies original
asset bytes. Manager uses focusable role=img tiles; picker retains actual selection
buttons. No dependencies, saved schema or text renderer changes introduced.

Validation: prior8 decoder regressions pass;2 preview timing/size/budget tests,
1 pack revision/source test,10 frontend IconLibrary tests pass. Strict all-target
Clippy, TS/Vite/release, fmt/diff and Python syntax pass. Native fixture checks
actual WebKit GIF/WebP/APNG colors, hover/focus, stopped/reduced-motion/finite states,
no action changes, original GIF selection/Save/export. Reduced motion emulated
only inside owned window; actual desktop preferences untouched. WebP retains
known one-level blue rounding254, other colors exact. Screenshot visually checked.
Private network/HOME/XDG/DBus/Xvfb and simulatedUSB; no real hardware/accounts.
All owned test processes stopped. Receipts target/icon-animation-preview/native/
proof.json+native.png and install.json. Test tests/native_icon_animation_interop.py.

Installed/tested host:
e845159a6594f60f4311eac0d82cfb4b991b8dc51419ceadc293ddde4cc433f1.
Rollback ~/.local/bin/deckforge.before-icon-previews-20261015T221801213370Z
contains previous987f5fb6...cac5. Filename is UTC; user-facing date is16October.
Session/plugin private bytes+modes unchanged. Running user app NOT restarted;
full quit/relaunch activates accumulated updates. No commit/push; preserve all
prior changes/backups. Docs ICON_PACKS and FEATURE_PARITY IN-04 updated plus
Arabic-rendering exclusion. Goal remains open for other concrete nondeferred gaps.

Next: continue practical UI/plugin/asset/profile parity. Do not restart Arabic
investigation. Screensaver completion remains historically deferred. Broader
Marketplace discovery, Key Creator composition/background catalog, UI keyboard
workflows and additional plugin compatibility remain candidates; verify current
code and later checkpoints before treating old ledger rows as absent.

# Active parity goal: Marketplace icon handoff, 15 October 2026

Previous turn was PROGRESS: icon-pack update-on-open installed. This turn adds
Marketplace icon-product handoff. Goal remains ACTIVE; no blockers/live test
handles. Exclusions and physical/long-running acceptance boundary unchanged.
Historical screensaver work remains deferred; prioritize UI/plugin/confirmed gaps.

Current public Marketplace icons page and38 numeric JS chunks were read without
account cookies or user session.4,044,351 bytes searched,4 relevant chunks retained
under target/marketplace-icons-source/chunk. Site uses purchase-link and returned
deep_link/direct_link; it does not hard-code icon routes. REA target-free analysis
parsed4files/67modules; semantic coverage unknown/partial. Native supplied7.6
AppExecutable hash2963df27...ea9e3 proves separate streamdeck://icons/install route:
string0x1416453d8 -> constructor0x14011c570 -> global141a12308 -> route table
initializer0x140183e60 registers assetType1 with helper140183400 (plugins type0).
Evidence/finding ledger ../evidence/marketplace-icons/{rea.json,findings.md}.
REA bundle11records/~102MB due retained JS semantic graph; avoid reading it whole.
Native session CLOSED. Initial Ghidra string scan took several minutes; confirmed
its actual live JVM while working independently. No native vendor code executed.

DeepLink carries install_kind, strictly accepts icons/install/<canonicalUUID>,
rejects icon callbacks/query/extra segments. Existing plugins/message suffixes
unchanged. Marketplace State.pending_kind survives retry/login; only matching
variant+kind coalesces. Download now uses generic package.zip. Icon route invokes
inert icon-pack validation/install or existing global replacement review, never
plugin lifecycle. Plugin route retains its existing installer/update policy.

PendingReview can retain an optional Arc<TempDir>, excluded from snapshots. This
keeps downloaded bytes alive after worker completion; Apply/Cancel/host drop
releases them, failed Apply retains them. New install/retry is blocked while icon
review awaits decision; checking/logout and non-download login remain allowed.
Session probe uses same authenticated GET endpoint, no account scope/order change.
Retry UI says icon pack when appropriate; errors/progress use product/package.

Tests:11 Marketplace Rust checks;7 deep-link/instance checks;5 host Marketplace
checks repeated after pending-review gate.15 frontend Marketplace/session/icon
checks pass, TS/Vite, strict all-target Clippy, release, fmt/diff checks. One Clippy
boolean simplification fixed with equivalent expression. Generated owned download
checks cover install, review lifetime, changed-source failure/retention, cancel,
apply/archive, shutdown cleanup, wrong-type plugin archive rejection, preserved
library/plugin state and product-kind coalescing. Existing browser/CDN/transfer
limits and plugin install/update tests pass. Native icon-review regression on
final binary passed warm/cold/recreation/drafts/artwork/export at500/810px.

No live Marketplace icon account/download acceptance. Do not label this full
Marketplace parity. No account cookies/orders/entitlements changed. Earlier live
plugin-account acceptance remains separate. Native regression isolated via
network/HOME/XDG/private absentDBus/Xvfb and simulatedUSB. All test processes closed.
Receipts target/marketplace-icons/{validation.json,install.json,native/proof.json}.

Installed/tested host987f5fb6bbf74525f81b4d2ff04a7ca38021db0884bbe008f426c328d2c1cac5.
Rollback ~/.local/bin/deckforge.before-marketplace-icons-20261015T215628774324Z
contains previous26bd871c...b940. Session/plugin private bytes+modes unchanged.
Running user app NOT restarted; full quit/relaunch activates pending updates.
No commit/push. Docs MARKETPLACE, ICON_PACKS, FEATURE_PARITY updated. Preserve all
uncommitted work and backups. Use npm --prefix frontend ... from repo root;
a bare npm run at repo root has no package.json.

Next: continue nondeferred remaining parity with evidence. Automatic Marketplace
update discovery, background catalog, full Key Creator composition, complex title
shaping, additional plugin compatibility remain candidates. Recheck old ledger
rows against later checkpoints before treating them as missing. Full goal is not
complete and must not be reduced to this milestone.

# Active parity goal: icon-pack update on open, 15 October 2026

Previous goal turn was PROGRESS: plugin crash recovery installed. This turn closes
IN-04 update-on-open review. Goal remains ACTIVE, no blockers or live test handles.
Physical/long-running acceptance stays with user. Virtual Stream Deck, Mobile and
LED/ring control excluded. Historical screensaver work is explicitly deferred in
FEATURE_PARITY; prefer UI/plugin/other confirmed gaps unless user changes priority.

Opening/dropping an existing .streamDeckIconPack now offers the same replacement
review as Update pack. Import pack/folder also offers a review for existing ID.
New packs install normally. Existing lower-level install remains no-overwrite.
icon_pack::open_or_review stages once under StoreLock; shared staged_review builds
the same source digest/current revision summary. Apply uses original guarded
restaging/atomic exchange/archive recovery. Cancel leaves installed files intact.

Desktop reviews are runtime-only Host.pending_icon_pack_review, global across
devices; identity-bound resolve_open rejects stale IDs. Applying is reserved under
host mutex before IO and cancellation blocked during commit; errors retain review
and clear busy. A second replacement cannot displace current pending review.
Frontend reuses IconLibrary review UI; generic Modal close now type=button to
avoid parent-form submission. Native pending review survives window recreation,
full app shutdown discards unconfirmed review. Inline Import review remains local
as prior Update review did. No saved settings schema or package parser relaxation.

Validation:13 icon-pack/management/watcher/controller Rust tests pass,1 explicit
original-artifact test ignored (prior2361-image evidence retained). Controller test
covers install/review/cancel/apply, duplicate pending, stale ID, changed source,
archive retention and unchanged history/profile bytes.11 frontend icon/lifecycle
tests pass, TypeScript/Vite, strict all-target Clippy, release, fmt/diff checks.
New tests/native_icon_pack_open_interop.py verifies actual native warm open,
Cancel/Apply, pending identity+unsaved draft across hide/show, saved artwork,
original-byte export, cold-start URI opening, archive persistence and review widths
500/810px. Final cold screenshot visually inspected. Initial fixture corrections:
use catalog icon path (not icons/ prefix), textarea Title, avoid command-variable
shadowing. No production failure found in those fixture errors. Shortened review
copy and added wrapping after screenshot showed text protruding beyond border.

Private network/HOME/XDG, absent private D-Bus, Xvfb, simulated USB. No live user
packs/actions/accounts touched. All owned native/Xvfb processes stopped. Receipts
 target/icon-pack-open/native/proof.json, screenshots/logs, install.json; isolated
runner at target/icon-pack-open/run.py. Running user app NOT restarted.

Current installed/tested host SHA:
26bd871c4ce9acb20f02ca804bb29a336f99e8475516ea496002c6a5e160b940.
Rollback ~/.local/bin/deckforge.before-icon-pack-open-20261015T213915723369Z
contains previous7e31f259...c6a8. Session/plugin private bytes+modes unchanged.
Full quit/relaunch activates pending updates. No commit/push; preserve all prior
uncommitted work/backups. Updated docs ICON_PACKS, FILE_OPEN and FEATURE_PARITY IN-04.

Next: continue concrete nondeferred parity gaps; do not rerun unaffected suites.
Ledger old rows can be stale (profiles/mixer/clipboard/animation already have later
checkpoints). Marketplace pack handoff, background catalog, full Key Creator
composition and additional official plugin compatibility remain candidates;
confirm actual contract/implementation before building speculative behavior.

# Active parity goal: plugin crash recovery, 15 October 2026

User explicitly requested continued parity work and a NEW goal. Created unbounded
active goal: continue beyond five-plugin/animated-artwork milestones, implement
concrete gaps, isolated tests/install with rollback, preserve profiles/credentials,
record limits. Exclude Virtual Stream Deck, Mobile pairing, LED/ring control;
physical/long-running acceptance remains with user. DO NOT mark this broad goal
complete just because the crash-recovery milestone is delivered.

Implemented automatic plugin process-exit recovery in src/host/plugins.rs:
three delayed retries1/2/4sec;60sec continuously connected resets budget. Snapshot
shows retry_attempts/retry_in_seconds, Plugins panel countdown and existing
Disable/manual Restart remain available. Host registration marks connected_at;
socket disconnect clears it. Alive-but-unregistered process retains15sec warning,
no timeout kill/duplicate launch. Missing/invalid package/runtime load failures
are not automatically retried. Auto-attempt load failure stops immediately.

Reuses validated restart path, retains automatic retry count across Runtime
replacement; manual Restart/Enable starts fresh. Disable clears queued retry.
Unexpected exit revokes launch/socket ownership and immediately retires held
inputs, affected sequences and inspectors on every device. Existing settings/
globals/profile identities preserved. External effects are neither undone nor
replayed. Exact Elgato recovery timing is not claimed: this is Deckforge policy.

Validation:7 targeted lifecycle Rust tests,4 frontend lifecycle tests, frontend
TypeScript/build, strict all-target Clippy, release/fmt/diff checks. New
 tests/plugin_recovery_interop.py uses generated owned Node processes and private
network/HOME/XDG/DBus with two simulated decks. It proves actual crash/reconnect,
settings/globals preserved, stale registration/late release rejected, healthypeer
PID unchanged, Disable cancellation, four total crash-loop launches with3 retries,
manual recovery and shutdown cancellation. Measured gaps1.26/2.501/4.498sec include
monitor/startup. Existing plugin_runtime_interop also passed privately. No USB,
live accounts or original plugins crashed. No test process remains active.
Receipts target/plugin-recovery/{proof.json,runtime.json,install.json}; logs there.

Installed host7e31f259b3734ec9149e31f0db5b26696099db9f78abd11bd96533f0847bc6a8.
Rollback ~/.local/bin/deckforge.before-plugin-recovery-20261015T212518205980Z
contains previousead3621c...e772. Private session/plugin-data bytes+modes unchanged.
Running user app NOT restarted; full quit/relaunch activates pending updates.
All previous work/backups preserved, no commit/push. Docs PLUGIN_LIFECYCLE and
FEATURE_PARITY PL-13 updated. Goal remains ACTIVE for further parity work.

Next: choose next concrete gap from ledger plus later checkpoints; many old rows
are stale. Feedback-layout animation was inspected but not implemented: official
layout docs describe pixmap values, and Marketplace guidelines exclude animated
programmatic images. Need original artifact evidence before asserting automatic
layout animation is a parity requirement. User previously authorized animated
setImage as an extension; that does not prove Elgato pixmap playback. Consider
remaining native screensaver crop/zoom/standby UX, application/profile controls or
other confirmed gaps. Do not rerun prior suites without a changed dependency.

# Parity continuation: animated WebP/APNG keys, 15 October 2026

User asked to continue other remaining parity items after five-plugin milestone.
Implemented animated WebP and APNG for key/user/imported/manifest/SDK artwork and
encoder app icons through existing Clip/playback/cache ownership. Exclusions
unchanged. No new goal created and no broader full-parity completion claimed.

src/key_animation.rs now selects GIF/WebP/APNG decoders and shares frame budgets,
delay minimum, playback loops and thumbnails. Direct image-webp decoder retains
64MiB memory limit and transparent canvas; existing image APNG decoder handles
composition/poster exclusion, including one-frame animation with separate poster.
GIF behavior retained. SDK cached animation suffix matches content. Native picker,
icon packs, asset MIME and manifest suffix lookup accept .apng. No dependencies or
saved settings schema changed. Screensavers/layout pixmaps are unchanged.

Prior installed host reproduced WebP staying still. New unit8 tests pass, plus
2 host key-image ownership tests. Strict all-target Clippy, release build, fmt
and diff checks pass. tests/key_animation_interop.py now accepts --format; GIF,
WebP, animated .png and .apng all pass file/data URL/target/state/encoder/source
removal/restart/original-byte export/import checks. Native WebP/APNG tests pass
changing pixels, Counter input and restart. Tests use private HOME/XDG, network,
Xvfb, absent private D-Bus, simulated USB; no real accounts/device access.

Existing image-webp blending yields blue254 vs libwebp255 in generated fixture.
Confirmed input is lossless and Pillow decodes255; retain explicit <=1 channel
comparison for WebP only. GIF/PNG checks remain exact. This is a decoder rounding
boundary, not exact vendor-pixel proof. APNG disposal fixture was corrected to
transparent third frame; the first fixture incorrectly redrew its blue pixel.

Receipts target/animated-formats/: four host reports, native-webp/native-apng
reports/screenshots, install.json and isolated run.py. Native APNG screenshot
visually inspected. Current tested/installed host SHA:
ead3621cc9f36156578a0a4954c17f5a1e95994041d8db21bf271c7c073be772.
Rollback ~/.local/bin/deckforge.before-animated-formats-20261015T211638358520Z
contains previous2fa7ff03...e21. Session/plugin private bytes+modes unchanged.
Running app NOT restarted; full quit/relaunch needed to activate. Previous backups
and all existing work preserved. No commit/push. No test process remains running.

Updated docs/ANIMATED_IMAGES.md and FEATURE_PARITY PL-08. Remaining image-specific
work: feedback-layout pixmap animation, physical acceptance, exact vendor pixels.
Other broader parity gaps stay in the ledger; avoid treating stale historical
rows as new implementation gaps without checking their later checkpoints.

# Completed local compatibility milestone: five installed plugins, 15 October 2026

Final audit: 5 installed manifests retain 66 action IDs (Discord17, OBS19,
Steam11, Bluetooth4, Spotify15 including hidden legacy actions). New consolidated
scope/evidence/limits: docs/FIVE_PLUGIN_ACCEPTANCE.md. Broader Marketplace and
full Elgato desktop parity are NOT declared complete. User exclusions unchanged.

Final Spotify gap in direct host coverage closed without production changes:
tests/spotify_repeat_interop.py now exercises Shuffle toggle, external state,
key feedback, import and restart alongside all three Repeat identities. Pass on
current host2fa7ff03...e21, bundlee389b0c0...a795, helper7812ea9a...dfd.
Receipt target/plugin-compatibility/spotify-repeat-shuffle/proof.json.

Audit target/plugin-compatibility/five-plugin-audit/inventory.json records current
installed manifests/action IDs/entrypoint and helper hashes. Installed host equals
release; Steam/Spotify helpers and Bluetooth source tree equal installed copies.
Prior proofs reused where unaffected; no broad redundant rebuild or rerun.

No reproducible unaddressed defect found in the checked basic action paths.
Remaining limits are explicit: live Discord/Spotify actions and account eligibility,
physical Bluetooth/deck acceptance, Steam inaccessible/missing-ID metadata and
lingering children, other runtime/cache/configuration variants. These are not
silently counted as proven. The user handles physical/long-running acceptance.

Latest installed updates still need a FULL Deckforge quit/relaunch, including
background host. No user process restarted; profiles/credentials untouched. The
user-loaded Virtual Camera module remains loaded, test output stopped/idle.
No new plugin expansion, commits or pushes. Local implementation goal can close;
future work should start from a concrete live failure or a separately chosen
broader compatibility target, not rerun passed suites without a changed surface.

# Active goal checkpoint: real OBS Virtual Camera, 15 October 2026

Goal ACTIVE; five installed plugins first. Previous turn installed Bluetooth
motion. This turn verifies the final OBS action type with real video output;
no production host/plugin/bridge change needed.

Initial state: matching v4l2loopback0.15.4 installed for kernel7.3.0-rc6-2-cachyos-rc,
not loaded;4 physical video devices,0 virtual. sudo -n true required a password.
Prepared isolated fixture, then asked user to load:
sudo modprobe v4l2loopback devices=1 video_nr=77 card_label='Deckforge test camera' exclusive_caps=1
USER replied ready; revalidated loaded module, correct label, accessible character
device and idle fuser result. That authorizes this dedicated test device, not
arbitrary existing cameras. Output is now stopped/idle, driver remains user-loaded.

New --virtualcam-device option in tests/obs_bridge_interop.py runs with private
user+mount+network namespaces. Private /dev contains only the dedicated video node
plus null/zero/random/urandom/shm/fd plumbing; physical video nodes are hidden.
Preflight requires exact test label, virtual sysfs location, char type, access,
no detected consumer and reference-app real plugin phase. pkexec is privately
blocked to prevent a driver load/auth popup if state changes. Native action starts
output, key state updates, FFmpeg captures one real frame, action stops, key resets.
640x360 generated red-rectangle/black-background frame passes. All existing OBS
checks also pass in this run. Scope is native OBS32.2.1, current bridge/module.

Receipt: target/plugin-compatibility/obs-virtualcam/proof.json, virtual-camera.png,
postflight.json and isolation-proof.json. Frame SHA:
2e31d8a624786aaad63e1ec10aa6faccd1c27c6e2c79829f1f83bf3117dbd293.
Postflight: camera77 idle, original video0..3 physical nodes unchanged. All fixture
processes/mounts cleaned up. No live OBS/account/USB/camera input used. Sampled RGB
values differed from RTMP decode by13 levels; exact colorimetry is not claimed.
Added spatial-pattern assertions on retained frames after run, with provenance
annotation; geometry/red dominance/black-background checks pass.

Mount-helper corrections: /proc/1/ns unreadable under user namespace, so compare
against parent namespace IDs captured before unshare. Direct parent invocation is
rejected. Use --rbind for private /dev so character-device submounts are included;
plain --bind exposed placeholder regular files. ExitStack unmounts aliases, top
/dev mount and originals in order. tests/obs_virtualcam_isolation.py proves this
using a /dev/null alias without cameras/modules; real output test separately proves
camera behavior. No need to re-run either absent relevant changes.

Next: honest five-plugin completion audit, identify any remaining concrete code
or basic action gaps. Steam11, OBS19, Bluetooth4 and Spotify/Discord native paths
now have broad local acceptance. Live-provider/physical/Flatpak and configuration
variants remain evidence boundaries; do not present them as proven. Preserve all
exclusions, uncommitted work and rollback copies. A full app restart remains user
activation for prior installed host/plugin fixes; this turn did not restart it.

# Active goal checkpoint: Bluetooth status motion, 15 October 2026

Goal ACTIVE; five installed plugins first. Previous turn completed basic Steam
library/achievement acceptance. This turn implements and installs Bluetooth1.0.2
status motion, closing the explicit original-animation gap for Device/Radio keys.

Focused original bundle evidence: device pending pulse increments every55ms over
24 frames; connection fade9*45ms, disconnection7*45ms; radio fade8*45ms. Independent
Linux motion.mjs uses corresponding bounded durations, triangle pulse and cubic
fade with continuous reversal. One shared45ms timer runs only for moving Device/
Radio actions, stops at idle/removal/disabled/shutdown, and does not spam inspector
updates. Other controls stay static as before. Checkbox Animate connection status
is shared global animateStatus (defaulttrue) and retains theme/unknown fields.
Disabling motion shows final state immediately. No LED/backlight control added.

Runtime settings changes replace the action owner. Late failure of a command
started by an old owner cannot alert a replacement action. The physical operation
is NOT cancelled. Timers are forbidden from restarting during shutdown. Existing
helper command logic is unchanged; no new BlueZ writes are introduced.

Validation: motion pure tests, actual backend with delayed helper (multiple pulse/
fade frames, idle-stop, disabled intermediate frames, removed-context stop,
replacement-owner late-error rejection and shutdown), theme tests,13 helper/
installer tests, full real-host action/theme tests and all4 native inspector forms
pass. Native forms check motion preference and300px content layout. Direct backend
probe must use /usr/bin/node (24.21.0); PATH first node is20.20.1 under
~/.local/share/nvm, which lacks required WebSocket. First wrong-runtime probe
failed before startup; test now asserts Node24 explicitly. No real Bluetooth/USB.
All owned fixture processes stopped.

Installed1.0.2 source tree identical;4 action IDs/settings preserved. Backup:
plugin-backups/com.flowkits.bluetooth.sdPlugin.20261015T203828.082660Z.
Plugin SHA14bdb0e4312d2405e111c1226d8310b3ebfdcdee2ee57cd1aac4e02d0fb735fd.
Motion SHA fec717bae5758810d0b68c59737340cff9d75b5747a475fe7136ad0fa99f4074.
Session/private-data bytes+modes unchanged; installer idempotence passes. Running
plugin NOT restarted. Full Deckforge restart activates this and earlier host
updates. Receipts: target/plugin-compatibility/bluetooth-motion/ and bluetooth-theme/.
Do not edit source README after installation and retain source-tree identity claim
without another comparison/update (README participates in installer hashes).

Remaining priorities: OBS virtual-camera dependency/acceptance, remaining sequence
variants and honest five-plugin completion audit; live/physical acceptance and
configuration edge cases remain bounded evidence gaps. Steam11 action types and
Spotify key/cloud/dial/timer/Neo paths have basic private evidence; avoid rerunning
unaffected suites. Preserve exclusions, uncommitted work and rollback copies.

# Active goal checkpoint: Steam library and achievements, 15 October 2026

Goal ACTIVE; five plugins first. Previous turn installed inline layouts/fonts and
Spotify volume ordering. This turn completes basic acceptance across Steam Hub's
remaining9 action types without a production patch. New tests/steam_library_interop.py
passes on current installed derivative d6417f6b6f66c41bef79c13d19e5112ab68df899c8d43d57dd4c00f4d6d9fd94.

Private fixture has3 app manifests, loginusers.vdf synthetic account, generated
binaryVDF stats/schema with2 achievements, and local cached PNGicons. An owned
sleep process carries first game's SteamAppId. Actual host checks Launch, Random
no immediate repeat, fixed slot, page navigation, shortcutLibrary, explicitAway,
gameCommunityHub, dial rotate/launch/storetap and latestAchievement display/tap.
Actual achievement PNG shows Fixture achievement2 with its later-unlock cyan icon.
Original funcs S_/I_/Wy establish exact cache format/path behavior; no original
Steam/user files read or mutated by the fixture. No online account contacted.

Both executable and xdg-open paths hit test-owned URI capture scripts; real Steam
never starts and no actual game/presence/browser command is sent. Restart after
removing the fixture steam.sh proves protocol-handler fallback. Single-argument
URI values are checked. No physicalUSB. All processes cleaned up. Current host
is2fa7ff03...e21 (from previous installed update), helper5aad0ebc...d7b9.
Receipts: target/plugin-compatibility/steam-library/proof.json, launches.json,
achievement.png. Host/helper hashes added after run with artifacts unchanged;
future runs emit them directly. No rebuild/reinstall necessary this turn.

All11 Steam action types now have BASIC Linux evidence across this and previous
activity/timer/updating passes. Do not interpret as all variants: filters/sorts,
held actions, ratios/account-cache changes, sandbox metadata and live Steam/client
acceptance remain separate. Remaining five-plugin work includes Bluetooth original
animations, OBS virtual-camera dependencies/remaining sequence variants, live/
physical boundaries and an honest final coverage audit. Preserve current goal,
Virtual/Mobile/LED exclusions, prior changes and rollback copies. Do not repeat
passing suites without a relevant change.

# Active goal checkpoint: inline layouts, SVG fonts and Spotify volume, 15 October 2026

Goal ACTIVE; five plugins first. Previous turn fixed Spotify Search races. This
turn finds and ships three concrete compatibility/rendering fixes with native
acceptance. Preserve all earlier work/backups. No Git commit/push requested.

1. Spotify multimedia and Neo actions send inline objects to setFeedbackLayout;
old host rejected Missing layout. Host accepts objects through existing validator
and renderer,1MiB cap, runtime-only layout_cache, saved named fallback unchanged.
Neo controller is inferred when omitted (232x50). Invalid/mismatched updates are
atomic; string layouts and screenless Studio behavior remain. Runtime cache is
not serialized/exported; Spotify resends on appearance. Docs INLINE_LAYOUTS.md.
2. Rapid multimedia dial events lost volume increments because overlapping
get/set busctl calls read the same value. SpotifyLinuxController queues relative
and absolute volume writes. Failed operations reject without poisoning the queue;
ordinary state reads remain independent. Deterministic old/new helper test and
real five-event dial burst prove failure/repair. tests/spotify_volume_queue.mjs.
3. Actual Neo screenshot showed Latin text rendered as Greek-like symbol glyphs.
usvg default exact Times New Roman was absent here, falling back to a symbol font.
SVG defaults now use fontdb.family_name(Family::SansSerif), resolving to an actual
configured family. Setting options.font_family to literal sans-serif was NOT
equivalent (treated as a name), and regression correctly failed; fixed resolution
passes and final screenshot is readable. Explicit SVG families/title fonts retain
existing behavior. Before/after PNGs in local-actions receipts.

Validation:6 host::display tests pass (pixels, feedback, atomic invalid/oversize/
controller rejection, named switching, runtime-only serialization, Neo and font
fallback). Screenless Studio test passes. Strict all-target Clippy and formatting
pass. Release rebuilt. Expanded tests/spotify_local_actions_interop.py final FULL
run passes on final host: multimedia metadata, volume up/down,5 rapid ticks,
dial play/pause, held touch Next/Previous, timer cancel/no pause, actual one-minute
expiry60.327928s, and Neo232x50 metadata/pixel update. No live Spotify/account/USB.
The existing MPRIS/controller and real Playback/repeated Volume tests pass too.
Fixture corrections: Now Playing is Neo-only, Infobar index1, and generic preview
helper allowed only key/dial dimensions; Neo decodes PNG directly. A Neo-only
continuation exists with hash-gated reuse, but FINAL proof local_phase_reused=false.
All owned test processes stopped; no live handles remain.

INSTALLED host SHA:
2fa7ff03ec3c2eb45cd0142c15a8258e42afc19a89859f15ab22220361a88e21
Installed helper SHA:
7812ea9af6dba386c5545f530cc9d170e3841e82390f3479941b69e64b9dddfd
Vendor adapted bundle unchanged e389b0c0238b4b6f785744a1a492148dffd0be9dd67a9b697df16354ae2ca795.
Host backup: ~/.local/bin/deckforge.before-inline-layouts-20261015T201926402235Z.
Plugin backup: plugin-backups/spotify-20261015T201926402235Z.
Older deckforge.previous retained.15 action IDs/manifest/inspectors unchanged.
Session/private-data bytes+modes unchanged. Installer no-op check passes. Running
user app NOT restarted. A full Deckforge restart (not just reopen window) activates
host+helper fixes. Receipts: target/plugin-compatibility/spotify-local-actions/;
staged tested plugin: target/plugin-compatibility/spotify-volume-queue/plugins/.

Remaining five-plugin scope: Steam remaining actions/achievements and sandbox
metadata, Bluetooth original animations, OBS virtual-camera dependencies/remaining
Multi variants, broader Spotify error/lifecycle variants and live/physical
acceptance. Do not repeat already-passed suites without relevant changes. Keep
Virtual/Mobile/LED exclusions and priority on the five configured plugins.

# Active goal checkpoint: Spotify Search race, Queue and Connect, 15 October 2026

Goal ACTIVE; five installed plugins first. Previous turn fixed list initialization
selection. This turn extends cloud acceptance and fixes another concrete race.
Populated tests/spotify_cloud_interop.py now drives Queue Encoder0 to second item
and verifies playback context/offset URI, Connect Encoder1 to inactive speaker,
Connect key to explicit player, and Search key with delayed slow/fast responses.
Current owner/configured device is checked at request level. All earlier
Like/AddTo/playlist/error/refresh checks pass in this expanded run.

Actual host regression: slow search response arrived after latest query/results
were saved, and overwrote current query/result. New guarded patch captures
runSearch's instance and settings identity; checks before applying each response
and before retrying an empty result. Removed/replaced owners and outdated queries
cannot write; obsolete retries stop before another request. Original two-second
retry policy remains for current searches. tests/spotify_search_race.cjs replays
the original method and proves reversed-completion, retired-owner and retry bugs
before checking the repair. Cross-VM promises require setImmediate to flush a
turn in this fixture; a single Promise.resolve was insufficient, not a prod bug.

Installed adapted bundle SHA:
e389b0c0238b4b6f785744a1a492148dffd0be9dd67a9b697df16354ae2ca795.
Full prior adaptation: plugin-backups/spotify-20261015T195745232214Z.
Original authentication repeated and prior recipe verified before replacement.
Only tested plugin.js changed;15 action IDs/helper/manifest/inspectors/locales
unchanged. Session/private-data bytes/modes unchanged. Idempotence passes.
Running plugin not restarted; restart/reopen activates. No host rebuild. No live
Spotify/account/playback/USB accessed. Owned fixtures stopped.
Receipts: target/plugin-compatibility/spotify-cloud/, spotify-search-race/.
Before synthetic request trace retained in spotify-search-race/before-requests.json.

Remaining five-plugin work: Spotify local dial/Sleep Timer and unexercised cloud
variants/live service acceptance; Steam remaining actions/achievements/sandbox
metadata; Bluetooth original animations; OBS virtual-camera requirements/other
Multi variants and physical boundaries. Prioritize concrete gaps, preserve all
user exclusions and existing uncommitted work/rollback copies. Do not repeat
completed suites absent relevant changes.

# Active goal checkpoint: Spotify cloud selection race, 15 October 2026

Goal ACTIVE, five installed plugins first. Previous turn installed Bluetooth
shared colors. This turn adds populated cloud acceptance, discovers and fixes an
actual Spotify list-action initialization race, and installs the tested repair.

New tests/spotify_cloud_interop.py runs original backend/host keys with private
MPRIS and fetch responses, isolated HOME/state and network namespace. Two owned
playlists/current track exercise Like/Unlike, playlist Add/Remove and selected
playlist/device playback. It verifies request targets/bodies, key state, a single
refresh/retry on401, rollback+alert on403 and successful retry afterward. No live
Spotify/contact/account/library changes. The original bundle uses old
/me/tracks/contains plus newer /me/library; fixture handles both observed routes.
No claim of live endpoint eligibility/permissions. Requests log contains only
synthetic IDs/bodies, no Authorization headers or token contents.

The initial one-playlist success hid a bug. With two playlists, pressing a key
configured for B played first-listed F instead. Original WI.onWillAppear waits
lb.ready then reapplies e.payload.settings, overwriting newer onDidReceiveSettings.
Guarded installer now checks instances.get(id)===i and applies i.settings after
readiness. This also skips a retired instance if its context has a new owner.
tests/spotify_source_race.cjs replays actual original/repaired class with a deferred
ready promise, deterministically proving both failures and fixes. Real two-playlist
cloud fixture passes with selectedB and explicit fixture-device. Before request
trace is retained in target/plugin-compatibility/spotify-source-race/.

Installed adapted bundle SHA:
810976e5c51c68db9ca1c226a441b7a5d06e3393c7524b83ca161dfd831f2e57.
Prior whole adaptation: plugin-backups/spotify-20261015T195101535162Z.
Authenticated original remains spotify-20261013T231852519396Z. Reauthenticated
original and reconstructed previous recipe before replacing only tested bundle.
15 action IDs, helper/manifest/inspectors/localizations unchanged; session/private
bytes+modes unchanged. Installer no-op check passes. Running plugin not restarted;
restart/reopen activates. No host rebuild needed. All fixture processes stopped.
Receipts: target/plugin-compatibility/spotify-cloud/ and spotify-source-race/.

Five-plugin remaining areas: Spotify Queue/Search/Connect/dial variants and live
account acceptance; Steam achievements/remaining actions/sandbox metadata;
Bluetooth animations; OBS virtual camera requirements/other Multi variants;
physical acceptance. Do not repeat completed suites without relevant changes.
Preserve user exclusions, uncommitted work and all rollback copies.

# Active goal checkpoint: Bluetooth shared colors, 15 October 2026

Goal ACTIVE; user priority remains the five installed plugins first. Previous
turn progressed OBS media acceptance. This turn implements and installs Bluetooth
for Linux1.0.1 with shared colors, an explicit remaining appearance gap.

Original backed-up colors.html and focused bundle inspection establish global
settings.theme={icon,background,text}, get-theme/set-theme/theme messages and
six-digit hex validation. New theme.mjs supports those fields/protocol while
retaining Linux defaults when overrides are absent. Backend loads global settings,
preserves unrelated global/theme fields, applies colors to all four actions,
rejects invalid new edits atomically, and blends custom inactive icons toward the
background. Reset clears only known overrides. No new D-Bus behavior. Native
inspector provides labeled hex inputs/color pickers/reset with error text and
loading/disconnection disabling. Artwork remains independent. Rendering exposed
an unrelated first-device battery on Radio/DisconnectAll; those no longer show
battery percentages (only Device/Battery Dial do).

Validation: theme unit checks,13 helper/installer tests, full existing action
integration and all4 native inspector forms pass. New theme host test imports
original global fields, verifies all4 actual rendered background pixels plus
icon/text coloring, exercises original theme protocol through a native PI,
rejects bad color, preserves opaque settings and restores after restart. Native
forms check valid/invalid changes/reset and300px content layout. Screenshot/key/
dial receipts: target/plugin-compatibility/bluetooth-theme/. Small text uses
antialiasing/downscaling, so text pixel check uses expected blended channel values,
not impossible exact source RGB. Fixture initial missing slots was corrected.
The final onclose-disabled addition is syntax-checked; no extra suite needed for
that one local UI state change. No live Bluetooth/USB/account write occurred.

Installed source matches tree exactly;4 action UUIDs unchanged; version1.0.1.
Full backup: plugin-backups/com.flowkits.bluetooth.sdPlugin.20261015T194207.863784Z.
Plugin SHA d75eb5f42667431ce67cc72444ead7e39851e7777b7a6aad2b683e4a7226f8d4.
Theme SHA c2ffd7e0e4bc2b019b27133198c4e405dc5b615100dae6565fac65d81ef98f7b.
Session/private-data bytes and modes unchanged. Installer idempotence passes.
Running user plugin not restarted; restart/reopen activates. Owned test processes
stopped. Source README is in installed marker: do not edit it and claim installed
source-tree identity without another comparison/update.

Remaining five-plugin work includes Bluetooth vendor animation parity, Spotify
nonempty cloud actions, Steam other action combinations/achievements, OBS virtual
camera requirements/other Multi Action variants and live/physical boundaries.
Defer additional Marketplace/SDK expansion until these five are finished. Keep
full goal/exclusions, existing uncommitted work and rollback copies.

# Active goal checkpoint: five-plugin priority and OBS media, 15 October 2026

Goal remains ACTIVE. USER REPLIED to the optional scope question: finish the five
installed plugins first (Discord, OBS, Steam Hub, Bluetooth, Spotify). Additional
Marketplace/SDK expansion is deferred behind those five. This supersedes earlier
checkpoint notes saying the question is unanswered. Exclusions unchanged.
Previous turn progressed OBS chapter/profile/collection evidence; current turn
progresses media/Multi Action acceptance with no production change/install.

Expanded tests/obs_bridge_interop.py now uses a generated60-second silent WAV and
fourth private profile. Verifies Play/Stop stops and restarts, Play/Restart resets
advancing position and starts from stopped, Stop-only is idempotent, count-up and
countdown title format, and count-up advancing. Existing Play/Pause already passes.
Multi Action media children with OverrideState0/1/2/3 exercise Play/Pause/Stop/
Restart through real host key input, including repeated Play/Pause not toggling
and repeated Restart resetting the position. All earlier OBS checks and output
validation remain in the passing run. Receipt target/plugin-compatibility/obs-media/.

Important fixture correction: wait for snapshot.multi_runs.length===0 between
repeated sequences. Early draft used nonexistent top-level multi_running, making
the wait vacuous. Corrected full fixture was rerun successfully; only the corrected
receipt is retained. No static getter-only assignment defect was found in the
remaining top-level OBS JS files. No compatibility patch was invented from that
scan. Source media countdown had a declared hours local (not a new exception).

No live OBS/network/account/USB/media/audio was used. All test processes stopped;
installed host/bridge/plugin untouched this turn. Do not rerun completed suites
without relevant changes. Five-plugin remaining work includes Spotify nonempty
cloud actions, Bluetooth custom-color/animation parity, OBS virtual-camera
requirements/other action Multi variants and live/physical acceptance boundaries.
Steam achievements/action combinations and sandbox metadata also remain open.
Prioritize concrete gaps in these five; avoid extending unrelated Marketplace
coverage. Preserve all prior uncommitted work, profiles and rollback copies.

# Active goal checkpoint: OBS profiles, collections and chapters, 15 October 2026

Goal remains ACTIVE. Previous turn progressed Spotify legacy Repeat. This turn
adds substantive OBS acceptance evidence. No production edit/install required.
Current configured session still contains the five plugins: Discord, Steam Hub,
Bluetooth, Spotify and OBS. A bounded recent-plugin-log scan found no new JS
TypeError/ReferenceError/SyntaxError patterns; this is not broad health proof.

Expanded tests/obs_bridge_interop.py passes on installed callback-repaired OBS
bundle and installed native bridge. Third imported Deckforge profile drives
original OBS Profile (Test→Chapters→Test) and Scene Collection (Untitled→Alternate
→Untitled) keys, including state feedback. The private Chapters OBS profile is
copied from Test, with RecFormat2=hybrid_mp4 and replay disabled. Original Record
and named/autonumbered Chapter Marker keys create a real file; key enable/disable
feedback follows recording. ffprobe validates names/timestamps/video, not just RPC.

Receipt: target/plugin-compatibility/obs-chapters/proof.json.
Retained file: media/Fixture-2026-10-15-21-28-31.mp4; 9424bytes, 640x360 H264,
AAC, duration1.813seconds. Fixture chapter1 at0.500, chapter2 at1.100. SHA256:
9a5311ea8b8fb4308c9c12224ec0bd6af0f2cc723407a82af3b774e961e979c9.
Prior scene/source/audio/media/filter/record/replay/stream/studio/screenshot/held
checks also pass in the expanded run. Host/bridge/plugin binaries unchanged.
Native setup/inspector retained. All configs/scenes/network/Xvfb/outputs private;
no live OBS/account/USB changes. Owned test processes are stopped.

Official OBS hybrid-mp4 KB confirms format support. Bridge source already probes
libobs-frontend-api.so through the existing Linux CMake adjustment, so the chapter
API needed no patch. Source action settings are name/autonumber, profile/collection.
Docs updated; test success message broadened afterward (metadata-only, no rerun).

Remaining OBS acceptance: additional media/Multi Action variants, virtual camera
and its kernel device dependency, Flatpak, physical controls; rename/removal and
active-output switching rejection, split-recording/replay chapters and other OBS
versions are outside this evidence. Other goal scope still includes Spotify cloud
controls, SDK3 Neo/legacy modes and platform backends. Keep full goal active,
exclusions, uncommitted work and all rollback copies. Optional Marketplace scope
question remains unanswered; current installed set is confirmed as five.

# Active goal checkpoint: Spotify imported Repeat aliases, 15 October 2026

Goal remains ACTIVE. Previous turn progressed SDK3 evidence. This turn fixes a
concrete imported-profile compatibility gap and installs it. The original bundle
contains macOS jx and Windows Bx Repeat classes but registers them only on their
own platforms. Guarded patch now includes Linux in both registration conditions.
Class logic/settings/15 action identities/manifest OS metadata/visibility unchanged.
This preserves the macOS2-state and Windows3-state behavior without a new handler.

New tests/spotify_repeat_interop.py reproduced an imported repeat-macos key doing
nothing on the prior adaptation. Against a freshly authenticated/patched private
copy, it passes exported/imported original identities, opaque settings, macOS
None/Playlist/None and Windows/current None/Playlist/Track/None, actual MPRIS writes
and key state feedback. Externally selected Track appears as macOS On and toggles
off. Imported state and legacy execution survive host restart. Real host/private
D-Bus/private HOME/network namespace/USB simulation; no live player or account.
Profiles are generated fixtures, not exports from a live vendor application.

Installed adapted bundle SHA:
7e4d45ef50c555edf32622f8ac0249fa98e08b8cb54ef95d37c3106d1c6bbcd8
Prior adaptation backup: plugin-backups/spotify-20261015T192506332197Z.
Original remains plugin-backups/spotify-20261013T231852519396Z.
Original authenticated again; current installed source matched the previous patch
recipe before replacement. Staged copy retains current manifest/localizations,
replaces only tested bundle, preserves helper bytes. Session/private-data hashes
and modes unchanged. Idempotence check passes. Running plugin not restarted;
restart/reopen activates. Receipts: target/plugin-compatibility/spotify-repeat/.
Tested authenticated clone: target/plugin-compatibility/spotify-repeat-adapted/.
No host rebuild or unrelated retest needed; all owned fixture processes stopped.

Next areas remain nonempty Spotify cloud actions, OBS chapter/media/Multi Action
variants, SDK3 Neo/legacy mode and native platform backends. Broad compatibility,
real accounts and physical acceptance are not proved. Keep exclusions, prior
uncommitted changes and rollback copies. Optional Marketplace scope question
still has no recorded response; do not narrow the goal on that basis.

# Active goal checkpoint: unchanged SDK3 settings, 15 October 2026

Goal remains ACTIVE. Previous turn progressed Spotify auth evidence. This turn
checks a cross-plugin SDK3 change rather than another adapter. Original published
@elgato/streamdeck3.0.0 was installed under target/sdk3 with lifecycle scripts
ignored. Exact package/dependency lock is saved under tests/fixtures/sdk3.
No host production changes or install were needed.

New tests/sdk3_settings_interop.py passes against current release host. Two
independent generated plugins import the unchanged SDK. Twelve simultaneous action
reads and twelve global reads, distinct response IDs, cached nested-object clone
independence, zero change callbacks from gets/plugin writes, exactly one action
and global callback from real native HTML PI writes, separate PI registration
identities, plugin-global isolation and restart persistence all pass. SDK cache
is explicitly cleared once to force its real getSettings wire path. Official SDK3
keeps manifest SDKVersion2; it requires Software.MinimumVersion7.1 for default
settings lifecycle. Receipt: target/plugin-compatibility/sdk3-settings/.
SDK SHA512: Y7vfZH8YB442+iYleey/lNF4WRY8y5OKlY3e0FxKlDDl9Ztc9NLSwiwIy6PZRK87NrJVeq7IXoFxH6PkcZQLkA==
Lock SHA256: fe461e5e8f206f1e4778474527ebec7157f39f195a96b8ab6f645842fdf182e1
Host SHA unchanged: adbf5fbea6d604f38c6ad73c4cea26f0c88d0cff882ab844b178b1b07288991d

Each SDK source file is hashed before/after and receipt saved; test validates
fixture lock plus SDK integrity/version. The initial private D-Bus fixture
unnecessarily activated desktop portals. Final run uses an explicitly absent
private bus address, private Xvfb/runtime/HOME and isolated network namespace;
no portal services or user bus. The actual native inspector transport passes.
All owned test processes stopped. No user state or default installations changed.

Official SDK3 documentation and actual package agree on PI-only settings events.
All documented plugin command names already have host handlers; this inventory
alone is not full semantic compatibility proof. SDK3 Neo action/rendering and
legacy-settings mode need their own checks. Other remaining scope includes
nonempty Spotify cloud controls, OBS action variants, native backend ports and
live/physical acceptance boundaries. Keep goal active and preserve exclusions,
all prior changes and rollback copies. Do not repeat this completed settings
suite absent relevant changes; docs/SDK3_SETTINGS.md records its exact boundary.

# Active goal checkpoint: Spotify native auth callback, 15 October 2026

Goal remains ACTIVE. Previous turn progressed numeric Spotify feedback. This turn
adds real native acceptance evidence for original auth callback/persistence; no
production edit or install was required. tests/spotify_auth_interop.py passes.

The fixture replays original beginAuthorization in an inert VM with only its
browser opener/settings sink replaced. Checks PKCE S256, state and redirect URI,
then seeds generated private global settings. Actual native host/unchanged backend
receive cold wrong-state and subsequent denied/missing-code/valid callbacks via
native --uri IPC. Invalid callbacks never reach token exchange. Valid synthetic
exchange resolves profile/empty playlist bootstrap and stores token. Stop host,
expire private stored token, restart: original initFromSettings refreshes once and
persists rotated token. Native logs contain no callback/PKCE/token values.

Only HTTP is mocked via private NODE_OPTIONS preload with an explicit endpoint
allowlist. It returns synthetic tokens/profile and empty background library,
queue, device/recent/top/following responses; unexpected paths fail. No original
bootstrap/account code is patched. Network namespace, private D-Bus, Xvfb,
HOME/XDG/state/plugin copy prevent live account/browser/USB access. Logs/requests/
proof: target/plugin-compatibility/spotify-auth/. Current adapted bundle hash
2164e3c0ae4bcbe6d15a0a8e3d62cd24d41991ed8d47b071b0d330b5471ee012.
All owned native/Xvfb processes were stopped, no live test handle remains.

Fixture corrections: native window status command must use the same private
XDG_RUNTIME_DIR/env as launched host (otherwise endpoint lookup times out).
Private dbus-run-session makes absent Spotify return ServiceUnknown cleanly.
Original restart prefetches additional library sources; explicit empty replies
cover observed endpoints instead of letting unexpected network requests succeed.

Boundaries: begin is source replay, not original inspector click. No live Spotify
consent/client eligibility/permissions tested; nonempty library/queue/Connect
controls still require acceptance. Future work should address those paths or
remaining OBS action variants and platform backends; do not repeat this proof
without changed auth/host code. Keep goal full scope, exclusions and prior local
changes/rollback copies. Optional Marketplace scope question remains unanswered.

# Active goal checkpoint: Spotify numeric feedback, 15 October 2026

Goal remains ACTIVE. Previous turn progressed Steam Updating. This turn found,
fixed, verified and installed a Spotify controller contract bug: setVolume and
skipBySeconds returned true. Vendor changeVolume/skipBySeconds state methods
assign these results to numeric volume/position. setVolume now returns its clamped
percentage; changeVolume propagates it. Seeking reads actual MPRIS Position after
Seek and returns seconds. Nonfinite volume and unsafe/nonfinite offsets reject
before dispatch. No cloud/account changes made.

The regression assert reproduced true !== 100 before the fix. Expanded
 tests/spotify_linux_interop.py passes private real D-Bus checks, original exact
state-consumer methods (in inert VM, no bootstrap) and real host Playback plus
repeated Volume key input. The fixture now isolates networking with unshare and
copies the plugin/helper into private HOME/state before backend launch; no user
credentials or playback are accessed. Node discovery is preserved via explicit
DECKFORGE_NODE paths. Temporary host logs and a proof receipt are saved under
`target/plugin-compatibility/spotify-return-values/`. No sessions remain running.

Installed helper SHA:
bca07100aef8a81e5e38c027fe2a82a97c577922a3733579d02f2523d006f973
Vendor adapted bundle unchanged SHA:
2164e3c0ae4bcbe6d15a0a8e3d62cd24d41991ed8d47b071b0d330b5471ee012
Full previous adaptation: plugin-backups/spotify-20261015T191114307917Z.
Authenticated original: plugin-backups/spotify-20261013T231852519396Z.
Reauthenticated original, reconstructed patched bundle and compared bytes before
installation; all 15 action IDs preserved. Session/private-data bytes/modes same.
Installer no-op check passes. Running user plugin not restarted; reopening or
restarting plugin activates the fix. No full host rebuild required.

Next unverified Spotify area: account sign-in uses original PKCE callback
`streamdeck://plugins/message/com.elgato.spotify/auth`; inspect existing host deep
link routing and original auth contract with private synthetic tokens first.
Never send real consent or playback casually. Live Spotify playback/seek timing,
cloud library/queue/Connect acceptance, other OBS variants and platform-dependent
backends remain open. Keep exclusions and all prior uncommitted work intact.

# Active goal checkpoint: Steam Updating status, 15 October 2026

Goal remains ACTIVE. Previous turn was progress (installed OBS callback repair).
This turn adds and installs Steam Hub Linux Updating state. Reuses original Ry()
library discovery/VDF parser and My(StateFlags), passing normalized appId/flags to
the observer. No new parser or discovery layer. Update Running bit256 with no
Paused bit512, plus an observed same-user native steam process, enables updating.
Required/Started alone do not count. Running-game metadata remains independent;
merging does not mutate cached process state. Manifest reads occur on state calls.
Lutris's primary appmanifest source corroborates the low bit names; local Steam
logs confirm distinct queued/running/started labels. No exact Windows timing claim.

Validation: tests/steam_linux_state.mjs covers active, queued, paused, completed,
offline, invalid flags, process/cache isolation, owned real /proc and original
function/timer gap replay. tests/steam_linux_interop.py passes against a freshly
authenticated original copy: native Node plugin registration, Now Playing and
Play Timer lifecycle, amber Updating artwork from a local image, pause/queue/
started-only/completion clearing, and stale suppression after owned steam-named
sleep process exits. Separate network namespace/private HOME/simulated USB.
First image assertion used artStyle none (which hides original status art); fixed
the fixture to seed a local header image. Amber pixel check and manual view pass.
Receipts/images: target/plugin-compatibility/steam-updating/.

Installed updated source SHA:
d6417f6b6f66c41bef79c13d19e5112ab68df899c8d43d57dd4c00f4d6d9fd94
Shim SHA:
5aad0ebc118700fb9a972f923539e0c1bfdeeecfc5c6fc631fae8eded8c7d7b9
Previous adaptation backup: plugin-backups/steam-hub-20261015T190713230872Z.
Original authenticated backup: plugin-backups/steam-hub-20261015T162944062560Z.
All 11 action IDs and session/private-data bytes/modes preserved. Installer
idempotence passes. No running plugin restart; restart/reopen activates update.
Upgrade staged from original, verified current old recipe/shim before replacement.
Installer still refuses differing adaptations in place; README explains staging
from the authenticated original and retaining the prior adaptation separately.

No real Steam client/game/download was started. Manifest state may lag UI; real
update timing, sandbox process metadata and other action combinations remain open.
Do not repeat completed validation without a changed path. Next areas include
OBS chapters/media/Multi Action variants, Spotify cloud/account compatibility,
and platform-dependent backends. Optional broader Marketplace scope question is
still unanswered; installed-plugin work remains authorized under either answer.
Virtual Stream Deck/Mobile/LED remain excluded. Preserve all uncommitted work.

# Active goal checkpoint: OBS callback repair and streaming, 15 October 2026

Goal remains ACTIVE. OBS callback repair is now installed as OBS Studio for Linux,
with 19 unchanged action UUIDs. Full backup:
`~/.local/share/deckforge/plugin-backups/obs-20261015T190204395089Z`.
Session/private-data bytes and modes unchanged; running apps were not restarted.
Plugin restart/reopening Deckforge activates the repair. Bridge unchanged.

Original recording pause/resume callbacks wrote to read-only `paused` and threw,
leaving promises pending. `scripts/patch-obs-linux.py` authenticates the original,
checks exact source layout, stages/backs up and writes `_paused` in both callbacks.
Marker hashes, explicit derivative labels and idempotence are verified. Original
and installed callback replay proves both failure and repair. See
plugins/obs-linux/README.md and target/plugin-compatibility/obs-callbacks/ receipts.

The full private OBS fixture passed against the identical patched clone. Added
local RTMP start/stop with decoded nonblank video, studio toggle, preview/program
selection, transition selection/execution, nonblank screenshot, held recording
short cancellation and long start/stop. Earlier output/media/filter/source/audio
checks also pass; no callback exceptions remain. Output artifacts retained under
`target/plugin-compatibility/obs-stream-studio/`. The receiver exits 0; disconnect
logs a demux warning but captured FLV decodes. No live OBS/account/USB touched.
Test labels/provenance were corrected after the successful run without changing
acceptance results; no rerun needed for those metadata-only edits.

REA JavaScript analysis completed; compact summary saved in obs-callbacks. Graph
is partial (obs_source.js budget limit), not evidence of absence. No native REA
session is open. Do not repeat analysis or broad tests already established.

Optional scope question sent asynchronously: finish the five installed plugins
first (recommended), or include additional Marketplace plugins. No answer known
at this checkpoint. Continue installed-plugin work under either choice; do not
interpret silence as approval or mark broad parity complete. Remaining concrete
areas: OBS chapters/other media/Multi Action variants; Steam Updating; Spotify
cloud/account features and platform-dependent backends. Virtual/Mobile/LED remain
excluded. Preserve all prior uncommitted changes and rollback copies.

# Active goal checkpoint: OBS output actions, 15 October 2026

The plugin compatibility goal remains ACTIVE. This turn made progress by extending
real compatibility acceptance; no production bridge/plugin patch was required.
Preserve all prior local/uncommitted work, installed Discord 0.1.3, user profiles,
credentials, rollback copies and the Virtual/Mobile/LED exclusions below.

The unchanged protected OBS plugin now passes actual simulated key input for:
record start/pause/resume/stop, replay-buffer start/save/stop, media play/pause and
filter enable/disable, including key feedback. Existing source visibility,
audio key/dial and scene checks also pass in the expanded fixture. Recording and
replay produced nonempty software-x264 640x360 MKV videos with positive durations;
ffprobe validated them. Files and hashes are retained under
`target/plugin-compatibility/obs-output-actions/media/` and `proof.json`.

All OBS configuration, sources, audio, output paths, Xvfb and networking are
private. Sources are a generated silent WAV, a color source and an audio gain
filter; physical audio/mixes are disabled. User OBS settings/scenes/outputs were
not touched. No executable rebuild or reinstall was necessary for this checkpoint.

Fixture corrections, separate from production compatibility:
- Read the complete newline-terminated Xvfb display-number announcement before
  closing its pipe. The old single-read assumption could race the writer.
- Close the native setup-check editor before the action phase; it otherwise
  obscures OBS diagnostics and keeps an unnecessary second backend running.
- OBS32.2.1 General/FirstRun=true in user.ini means its initial wizard has already
  completed. False opens the wizard and prevents output start. The private window
  capture exposed this; direct bridge start also failed while the wizard was open.
  Verified against versioned upstream OBSBasic.cpp, retained locally under
  target/obs-reference/32.2.1/. Temporary direct-record diagnostic was removed.
- Advanced recording uses a separate obs_x264 encoder, mkv, private RecFilePath,
  RecRB=true/time2/size16. Media actions have four declared states; other tested
  keys use two. Profiles are imported with complete settings because the original
  OBS plugin ignores generic didReceiveSettings.

Next: remaining OBS streaming, studio/transition, screenshot/chapter controls and
other media/held/Multi Action variants. A local RTMP receiver inside the existing
network namespace can verify streaming without any live account or public output.
Use generated sources only. Keep completion claims aligned with actual evidence;
OBS virtual camera may require a separate Linux loopback-device dependency.
Spotify cloud/account features, Steam Updating state and additional native
Windows/macOS-dependent backends remain open. Do not mark broad parity complete.

# Active goal checkpoint: Disconnect export and statistics artwork, 15 October 2026

The plugin compatibility goal remains ACTIVE. This turn made concrete progress:
Discord for Deckforge 0.1.3 is implemented, verified and installed. Preserve prior
uncommitted changes, profiles/credentials and Virtual/Mobile/LED exclusions.

New explicit Disconnect choices now save original `[leave]`; unrelated edits
retain legacy empty strings. The actual WebKit inspector saved value was exported,
imported into fresh host state, restarted and re-exported with both new/legacy
values and unknown fields intact. Official Windows/macOS import remains untested.

Server Statistics now uses the bounded server-image loader with independently
selected Messages and Active/Online badges. Unknown online counts display `?`,
not zero. No-count mode shows the server name; missing images use initials.
Offline/permission/error states restore bundled artwork and explicit status titles.
Counts are embedded in the artwork; healthy runtime titles are cleared to avoid
duplicate labels. Custom user titles keep normal host precedence. Artwork is
independent, not a claim of pixel-identical vendor composition. The original
semantic reference is ../evidence/discord-notifications-stats.json.

Validation: 69 Rust tests pass, one explicit render-export fixture is ignored in
ordinary runs. Strict Clippy, package schema and all 17 JSDOM form checks pass.
Native inspector Disconnect save and full profile round trip pass. Real native
plugin/private IPC checks verify count-image changes; native package/PI/restart/
credential-free export checks pass. Production-engine frame replay through the
host verifies all 19 voice/statistics cases, including server images, counter
modes, unknown versus zero, placeholders/reset and portable-export isolation.
Reports/contact sheet: target/plugin-compatibility/discord-stats/.

Installed native binary SHA-256:
`3ab76ba8d3bff3c67be21bcf4ac336a885ea1f50ca9190ededadfdddad9dc188`.
The included ZIP was updated; full rollback is at
plugin-backups/discord-20261015T180338801845Z. Session/private-data bytes and modes
were unchanged. The running user plugin was NOT restarted; a plugin restart or
reopening Deckforge activates the installed build. No live Discord or USB used.

Important fixture provenance: select the test binary from CURRENT Cargo output.
The current test run produced deckforge_discord-6ee7e42e80bf961b. The older
78fb7f4011ec0a6b binary remains on disk and contains only the older voice fixture;
using it made the expanded renderer correctly fail for missing server cases.
Do not repeat builds/checks merely because a turn changed; use relevant receipts.

Next: OBS recording, replay buffer and media/filter actions in the existing
private OBS/network/Xvfb fixture. Scene/source visibility and audio controls are
already verified. Import configured profiles rather than assuming the original
OBS plugin consumes generic didReceiveSettings. Never touch live OBS output.
Other open goal work includes Spotify cloud/account features, Steam Updating
state and native Windows/macOS-dependent backends. Keep the goal active; broad
plugin parity and live-account/physical acceptance are not established.

# Active goal checkpoint: Discord voice artwork, 15 October 2026

The plugin compatibility goal remains ACTIVE. This continuation implemented and
installed Discord for Deckforge 0.1.2. Preserve all existing uncommitted work,
profiles/credentials and the Virtual/Mobile/LED exclusions below.

Implemented server icons and dynamic voice portraits, up to three participants
ranked by speaking/recency, count and speaking/mute/deafen feedback. Geometry is
traced from the original macOS 2.4 renderer; glyphs/colors are independent. Public
CDN images load only after authentication, with strict identity/origin validation,
4 concurrent requests, 2 MiB/5-second bounds, 1024px dimensions, 96px PNG
normalization, 64-entry memory cache and bounded failed-image retry. Late task and
auth generations cannot repaint new owners; both image states reset correctly.
No external URL reaches the host renderer. See docs/DISCORD_AVATARS.md.

Also fixed demonstrated compatibility/lifecycle defects:
- Imported `[leave]` now disconnects with channel_id:null and displays current
  voice activity. Its original setting survives unrelated inspector edits.
- Same-channel snapshots preserve newer speaking metadata; channel changes and
  departed users clear it. Speaking-before-user metadata is retained boundedly.
- Successful SELECT_VOICE_CHANNEL replies update subscriptions, failed selections
  do not, and old GET_SELECTED_VOICE_CHANNEL/GET_CHANNEL responses cannot undo a
  newer channel selection. Each regression failed before its fix.

Verification: 67 Rust tests pass, one explicit render-export fixture is ignored
in ordinary runs; strict all-target Clippy and package-schema checks pass. Private
HTTP/runtime tests cover loading/coalescing/races. Production-engine frame replay
through the real host checks decoded PNG/avatar geometry/flags and portable export.
Actual native plugin + private Discord IPC tests cover participant placeholders,
speaking/mute/static reset, imported Disconnect and held release. Native WebKit
voice and statistics forms pass; JSDOM covers all 17 forms. Boundaries are explicit
in target/plugin-compatibility/discord-avatars/ receipts and docs; no live account,
CDN or USB test was performed. Current installed binary SHA-256:
`6982356705aeece418d11517c089aa4c91cd22f96b0f37ed87cfb72e2c6ab9cd`.
Installation preserved session/private-data bytes and modes, updated the included
ZIP, and retained plugin-backups/discord-20261015T174258839654Z. The running plugin
was not restarted; reopening Deckforge or restarting Discord activates it.

REA session is closed. Exported private evidence: ../evidence/discord-avatars/rea.json.
The older recorded hash 35c9...5235 identifies the universal macOS container,
not its x86_64 slice. The slice hash is 19d5...0216; full identities are in the doc.
Do not repeat native analysis to recover these same functions.

Next concrete gap: new Linux Disconnect selections still SAVE empty string.
Runtime supports both empty string and native `[leave]`, but original-format
creation/export should use `[leave]` for newly selected Disconnect while preserving
legacy saved values until edited. Update the inspector's explicit choice handling,
then test UI and profile round trips. Server Statistics server-avatar background
also remains to be implemented; share the bounded image loader, inspect its
existing reference contract and avoid claiming that voice artwork covers it.
Other open goal work: remaining OBS recording/replay/media/filter actions, Spotify
cloud account features, Steam Updating state and platform-specific native backends.
Do not mark broad plugin parity complete.

# Active goal checkpoint: OBS action compatibility, 15 October 2026

The plugin compatibility goal remains ACTIVE. The preceding Discord checkpoint
made progress; this continuation extends authoritative OBS acceptance evidence.
Do not mark broad plugin parity complete. Preserve all prior local/uncommitted
changes, user state/credentials, and the Virtual/Mobile/LED exclusions below.

Extended tests/obs_bridge_interop.py now uses a private color source and generated
silent WAV, with no physical audio devices/mixes, isolated network namespace and
Xvfb. Passed official-client protocol checks: scene switching/restoration,
visibility, mute, absolute volume, dB adjustment, restoration and missing-source
errors. The unchanged protected OBS plugin also passes real host key/dial input
checks from an imported configured profile, including feedback and external OBS
mute changes. Native Plugins > Configure and the original inspector still pass.
Report: target/plugin-compatibility/obs-actions/proof.json. No production source,
installed bridge or plugin patch was required for these controls.

Resolved fixture assumptions, not app bugs:
- Startup complete precedes mapped-window/UI readiness. GDB on the owned test OBS
  showed its UI waiting in rtmp-services ingest initialization. Wait for its mapped
  window; the final fixture does not require GDB or change network isolation.
- Vendor RPC timeouts call back with both arguments undefined. Reject those.
- Wait for transition.stopped before another scene request.
- Main editor CSP rejects arbitrary sockets. Keep it unchanged; observe OBS from
  an external Node process and drive the shared diagnostics controller in a second
  simulated host. Native UI setup remains a separate check.
- Original OBS IAction ignores didReceiveSettings. Use its own inspector for live
  edits, or activate a configured profile. This is documented; do not claim generic
  settings writes are consumed. Imported two-state records and wrapped titles are
  represented correctly in the final test.

Next: Discord voice-channel avatar layouts are a confirmed implementation gap.
Inspect original icon-mode/schema and the existing selected-channel/user cache,
then implement bounded image loading/rendering and scoped lifecycle checks. OBS
recording/replay/media/filter actions remain unverified; Spotify cloud account
features, Steam Updating mapping and other platform-native backends remain open.
No user-facing action or consent has been sent to live Discord/OBS/Spotify.

# Active plugin compatibility goal, 15 October 2026

The user explicitly requested continued plugin compatibility work as a goal.
The goal is ACTIVE. Virtual Stream Deck, Mobile pairing and LED/ring device
control remain excluded. Preserve prior uncommitted clipboard/Steam work and
all user profiles/private credentials. No goal token budget was requested.

Checkpoint: Discord for Deckforge 0.1.1 is built, verified and installed.
- Empty notification Open/Cycle operations now show a transient alert rather
  than silently doing nothing or inventing a channel.
- Server Statistics Open waits up to 30 seconds for the first channel of a known
  guild, navigates once, and cancels on expiry, removal, settings changes,
  disconnect or scope revocation. Unknown guilds alert immediately.
- Changing notification/statistics settings while pressed cancels the old release.
- Corrected the old checklist: static Windows AND macOS Discord 2.4 evidence
  establishes empty long-press handlers. Retain/disable the settings; do not invent
  a threshold or call this a demonstrated missing parity feature. Reference:
  ../evidence/discord-notifications-stats.json, including windows_comparison.

Validation: both new behavior regressions failed before the implementation;
54 Discord crate tests pass, including private host WebSocket/RPC integration.
Inspector tests cover all 17 forms; package schema checks and strict all-target
Clippy pass. Native package install/registration, PI, restart, compatible settings
and credential-free export pass. Receipts: target/plugin-compatibility/.
Installed native plugin SHA-256:
`8e7ad12b1b1420bbbe64afb492aeeee5790744989e68c2d18c40bffdd971b91d`.
The old directory is retained under plugin-backups/discord-20261015T163935948800Z.
The included plugin ZIP is updated too. Session/private-data bytes and modes match
before/after installation. The running plugin was NOT restarted; a plugin restart
or reopening Deckforge activates it. No real Discord action or consent was sent.

Next checkpoint: extend the isolated OBS bridge test beyond scene switching to
source visibility and audio mute/volume, then fix demonstrated compatibility
failures. Existing native bridge/source and test are in target/obs-bridge-source,
target/release/obs-bridge and tests/obs_bridge_interop.py. Keep its private network
namespace and OBS config. Avoid live OBS output/scene changes. Existing Steam and
clipboard results still apply; do not rebuild/retest those for unrelated changes.
Further open work includes Discord voice-channel avatars, Spotify account/cloud
features, Steam update-status mapping and platform-specific native backends.
The overall plugin goal is not complete.

# Latest continuation, 15 October 2026: clipboard and plugin compatibility

The user excluded Virtual Stream Deck, Mobile pairing and LED/ring device control.
They asked to finish clipboard restoration, then focus on plugin compatibility.
No automatic goal was created. Source changes remain local and uncommitted.

Clipboard restoration is implemented and installed. Preferences > Startup & about
> Text paste has the opt-in toggle and 0–10000 ms delay, default off/250 ms. It uses
bounded memory-only Wayland/X11 capture and producers, queue-level restoration,
external-copy protection and a separate worker so stalled capture does not delay
held key releases. See CLIPBOARD_RESTORE.md for contracts and exact limits.
Private KWin full-MIME tests, actual GTK/Konsole worker tests, private Xvfb raw
8/16/32-bit/INCR and focused-action checks, preference persistence/rollback,
native toggle/delay/restart, frontend build and strict all-target Clippy passed.
Evidence: target/clipboard-restore/. Installed binary SHA-256:
`adbf5fbea6d604f38c6ad73c4cea26f0c88d0cff882ab844b178b1b07288991d`.
The installer preserved session/private-data bytes and modes, retained
`~/.local/bin/deckforge.previous`, and did not restart the running application.

Plugin work fixed Steam Hub 1.3.0.0's Windows-only game-state and refresh paths.
The explicitly named Steam Hub for Linux derivative retains all 11 action IDs,
uses same-user Linux process metadata, and preserves its authenticated original
under plugin-backups. Original-function replay and a real simulated host in a
private Steam library/network namespace verify Now Playing, Play Timer and game
exit. See plugins/steam-linux/README.md and target/steam-linux/ for source identity,
installation checks, limits and rollback. The running plugin was not restarted;
reopen Deckforge or restart the plugin to activate the installed code.

Remaining plugin work: Windows Updating-flag mapping for Steam Hub, inaccessible
sandbox processes/other action combinations; Spotify cloud account features;
broader Discord and OBS action acceptance; native Windows/macOS backends as needed.
Do not claim universal plugin parity. Preserve the user's current profiles/auth.

# Deckforge continuation handoff

## Latest checkpoint: native drag repair, plugin setup and Linux OBS, 15 October 2026

The user requested these focused fixes after pausing the broader parity work and
explicitly approved Linux OBS support. No active goal exists; do not resume the
broader parity/clipboard restoration project without a new request. GitHub push
is authorized to JackSkellet/deckforge, codex/streamdeck-linux; CI remains manual.

- Fixed native GTK file-drop interception of internal WebKit control drags. Wry
  treats target-info 2 as files even for serialized DOM drags and finishes the
  drag before its callback. The replacement claims only external text/uri-list
  drags and leaves internal DOM drags to WebKit. Actual pointer tests cover move,
  occupied-slot swap, Ctrl-copy and external file import on an owned Xvfb.
- Plugins now offers Configure and a choice of the plugin's own property
  inspectors. Temporary setup actions have balanced lifecycle events, isolated
  settings/message routing, no hardware rendering or profile assignment, and
  reconnect replay. Global settings persist; per-action selections in setup are
  temporary. Existing assigned-action inspectors and device scoping remain intact.
- Built the GPL upstream OBS bridge at fcddcde567bdeafd235829d4fe8519894b158e29
  against native OBS 32.2.1 / Qt 6.12. A small Linux CMake wrapper supplies missing
  upstream build files and corrects the optional frontend-library .so probe.
  Bridge packages include complete source, submodules, licenses and checksums.
  Native install/check is available in Plugins > OBS Studio > Configure and via
  `deckforge obs-bridge [--install]`. Flatpak OBS is not covered by this installer.
- Added explicit native `obs` defaults for the official plugin's obs64.exe and
  com.obsproject.obs-studio subscriptions. The real HTML backend otherwise never
  receives applicationDidLaunch and remains at Waiting for OBS even with a
  reachable bridge. User mapping overrides, including blank values, take priority.

Installed executable SHA256:
`1dd221f1b9955023f6312a7fc9840587067b47ee0e01fbd19e080c11b15c0929`.
Previous executable retained at ~/.local/bin/deckforge.previous with SHA256
`6ffb701c82dcbd3ca3625b43b2d0af44bc15f09e34865924028cbf74a7431c29`.
Native OBS module installed at
`~/.config/obs-studio/plugins/StreamDeckPlugin/bin/64bit/StreamDeckPlugin.so`,
SHA256 `48e1c262d3523379f6ea2232fa75a6cd88f0e8c81dcdf6ff7f27fd7c77f9e73a`.
2388 saved profile/plugin/icon files and modes verified unchanged. No running
user application was restarted, no OBS scene/output changed. User must fully
quit/reopen Deckforge and OBS to activate the installed changes.

Verification: targeted setup, bridge installation, OBS mapping and 12 existing
inspector/lifecycle tests; six frontend setup/lifecycle tests; frontend build;
Clippy all-targets with warnings denied; release build. Native evidence is under
`target/control-drag/final-setup`, `target/plugin-setup-interop`, and
`target/obs-interop`. The latter uses private OBS config, Xvfb and an isolated
network namespace: unchanged official protocol classes connected, enumerated
scenes, switched/restored two private empty scenes; Deckforge's read-only bridge
check returned OBS 32.2.1. The full installed protected plugin also connected in
native WebKit, and Plugins > Configure opened its original Scene inspector.
The inspected screenshot showed scene controls with no Waiting for OBS overlay.
This does not validate every OBS action, unrelated plugin login, Flatpak, or USB.
Optional bridge distribution archive and every included checksum were verified.
See docs/OBS_BRIDGE.md for setup/build details.

Investigation boundary: headless library-card OS drag did not finish in Xvfb even
with all native file-drop hooks disabled. This was not caused by the control-drag
fix, was not changed, and is not claimed as verified by the new pointer fixture.
Existing synthetic native file routing tests also passed during the drag repair.

## Latest checkpoint: MIME capture groundwork; user requested pause, 15 October 2026

User said "lets stop after that for the time being" while this checkpoint was
being prepared for publication. Finish this checkpoint's normal GitHub push and
remote verification, then mark the existing goal paused. Do not continue feature
work until the user resumes. Full parity is not complete. The prior turn and this
turn both made progress; there is no blocking streak. No subagents or other-chat
messages. GitHub push remains authorized on verified JackSkellet/deckforge origin,
branch codex/streamdeck-linux, without force. CI stays manual and was not dispatched.

This increment adds only test-compiled clipboard capture groundwork, a private
reference fixture and documentation. Production restoration remains DISABLED.
Installed binary verified unchanged at
`6ffb701c82dcbd3ca3625b43b2d0af44bc15f09e34865924028cbf74a7431c29`.
No install, runtime restart, user clipboard access or saved-profile changes occurred.
Last published prior checkpoint was6e54e09. Current publication tip can be verified
from the branch/ref. Evidence/build artifacts remain ignored, not published.

Native audit now identifies actual global configuration keys:
- text_action_restore_clipboard_enabled: initializer0x14011db40 maps global
  0x141a128d0; constructor0x1403956b0 supplies false fallback.
- text_action_delay_ms_before_restore_clipboard: initializer0x14011dbb0 maps
  0x141a128f0; constructor supplies250ms fallback.
- Clone0x140373e00 copies HTML/color/image/text/URLs and remaining arbitrary formats.
  This requires full MIME preservation, not just text. Manager0x140252390 restores
  after its queue drains. No vendor runtime configuration was observed.
- Other defined keys: text_action_paste_shortcut_enabled,
  text_action_delay_ms_before_send_enter, text_action_delay_ms_between_pastes.
  Their complete UI/runtime contracts were not newly traced.
Evidence ../evidence/text-typing/clipboard-restore-analysis.json; original executable
SHA2963df27b13f97e5736e3f931348d89d2f693109f3cb9dc3c9899300e35ea9e3 remains OPEN/HOT in
REA. Never close/reimport it. No vendor executable ran.

New src/system_clipboard/mime_wayland.rs is behind cfg(test). It connects to a local
Wayland socket with500ms bound, performs2s setup and captures within3s. One
unambiguous seat; inherited WAYLAND_SOCKET rejected to avoid sharing another
client's protocol stream. ext-data-control preferred; wlr fallback binding included.
Snapshot is tied to one offer and selection generation. Transfers use nonblocking
read pipes and memory buffers,32formats/256-byte names/16MiB total. Selection
changes reject the whole capture; timeout/cancellation discard partial data and
normal subsequent capture recovers. Manager/seat failures stay latched. PRIMARY
metadata is discarded; its contents are never requested. Per-offer invalid metadata
prevents an oversized PRIMARY offer from breaking regular clipboard capture.

New mime_reference.rs and tests/clipboard_mime_reference.py use owned virtual KWin,
private bus/runtime/config/data/TMPDIR. Socket peer PID/UID checked before access.
They prove exact text/HTML/file-URI/PNG/custom binary round-trip through temporary
product set_text and a reference restore. Independent wl-clipboard-rs read calls
mix old text and new HTML with identical format lists; new capture rejects that
race. Count limits, PRIMARY isolation, empty selection, a stalled provider,
cancellation and recovery pass. Stalling pauses only an owned child (SIGSTOP),
with RAII kill/reap and runner SIGCONT/TERM cleanup of the owned process group.

The real compositor advertises ext_data_control_manager_v1 only: ext runtime
acceptance PASSED; wlr_capture=false and wlr_protocol=null in proof, not a fake
success. X11 is not implemented. Prototype capture does not prove arbitrary provider
internals immutable; a silent empty response cannot be distinguished from legitimate
empty bytes. The16MiB guard exists but oversized-payload stress acceptance remains.

wl-clipboard-rs0.9.3 is a direct dev dependency only, along with Wayland protocol
bindings already present transitively. Its convenience writer is used only as a
reference: it writes temporary files, and per-call readers use different offers.
Do not use that combination as the production full-MIME lifecycle. PreparedCopy
queues ownership until serving; fixture readiness now checks actual types/payload,
not merely thread creation. Test artifacts: target/clipboard-mime-reference/.
Proof records source/test-binary hashes, actual backend and production_restore_enabled=false.
Latest test binary target/debug/deps/deckforge-e5842b18a61f7ea3. Real fixture passed,
existing clipboard planner test passed, all tests compiled, strict locked all-target
Clippy and formatting/diff checks passed. No frontend or release behavior changed.
No live build/test handles remain at this checkpoint.

When user resumes, finish the full restoration feature rather than declaring the
capture prototype sufficient: add memory-only owned MIME serving with ownership-loss
signals; integrate asynchronously with Text so capture never blocks held-key releases;
retain original clipboard across consecutive pastes and restore only while still
owning temporary text; preserve newer external copies; define bounded shutdown and
failed-provider behavior; implement/validate X11 and wlr; add opt-in global setting
and delay (off by default), native save/restart tests and oversized-payload checks.
Keep clipboard contents out of profile/session/log files. Current capture code can
be extended with retained manager/device proxies and data-source send/cancel events.
Never enable restoration before its write/ownership lifecycle is verified.


## Latest increment: responsive paste and GitHub publication, 15 October 2026

User explicitly said "dont forget to push changes to github". GitHub publication
is authorized for completed work in this goal. Verified origin remains
 git@github.com:JackSkellet/deckforge.git; publish on codex/streamdeck-linux with
normal non-force pushes. Preserve future remote changes. Current source commits
include38bedd1 (all accumulated parity work,243files) and6dac970 (merge origin/main
f3bc459 pinned-page exclusions plus Undo integration). The final documentation
commit follows these. Remote tip verification is part of the publishing turn;
check git refs/ls-remote when continuing. No PR created. CI remains manual-only
workflow_dispatch and was not dispatched. Private evidence, builds and state are
ignored; only project source/tests/docs/assets were staged. Credential-pattern and
large-file checks found no hits. No other workspace changes were published.

Installed SHA `6ffb701c82dcbd3ca3625b43b2d0af44bc15f09e34865924028cbf74a7431c29`;
.previous `4d9390c31dc694714114340e92a77f1f3765545b60574aeab3109fe67f1be075`.
All2,388 state/plugin/icon-pack file hashes/modes unchanged. Runtime not restarted;
save edits, fully Quit and reopen to load. Distribution archives still older.
Install proof target/paste-scheduling/install.json. Final native SequenceDrag proof
hash matches release/installed. Merged native PinOptions passed and screenshot was
reviewed. No live build/test handles remain. Goal remains active with concrete
progress this turn and no repeated blocker. No agents or other-chat messages.

Text paste now uses an interruptible150ms deadline instead of sleeping the System
worker. Clipboard writes/new presses stay FIFO, but already-owned key-ups, dial
releases/cancellation and captured-command Stop remain responsive. Pending Enter
runs only after settling; shutdown/keyboard failure suppress it. New deferred
presses retain their releases. Queue overflow reports errors and removes a matching
unstarted press when its release cannot be queued. At most32 deferred jobs, in
addition to the existing32-job channel. Captured-output completion polling waits
until paste settles because it may write clipboard; cancellation still works.

Empty Text with Enter now writes/pastes empty text before Enter (rather than keeping
old clipboard). Empty-without-Enter validation unchanged. Native KA_Text validity
0x140395cc0 and dispatch0x1403956b0 prove that case; task0x140252860 and manager
0x140252390 show timer phases/FIFO. Manager has optional clipboard restoration with
false configuration fallback, but no preference key/runtime config was established.
Linux retains clipboard replacement and prior150ms settling duration; exact original
phase timing and optional MIME restoration are not claimed complete. Native static
evidence: ../evidence/text-typing/paste-scheduling-analysis.json. REA stays OPEN/HOT.

Validation:
-Private GTK/Konsole actual System worker with test packet writer/EIS: held Ctrl
  release before paste completion, queued press/release ordering, clipboard FIFO
  across copy/twoText, Unicode, empty Enter and shutdown suppressing Enter pass.
  target/paste-scheduling/acceptance/proof.json records source/binary hashes; its
  production sources were checked unchanged after merge. No real uinput/USB or
  user clipboard touched. Existing terminal custom-shortcut acceptance passed.
-4 dial tests include active release while waiting strokes stay paused without
  a busy-spin deadline. Full merged Rust suite:778pass,23opt-in ignored; subsequent
  focused pin-exclusion Undo/Redo integration test also passes.
-Full merged frontend:263pass. TypeScript/Vite, release, strict locked all-target
  Clippy and diff whitespace checks pass.
-Native pin exclusions and Multi Action library drag/insertion/reorder/Save/restart
  pass on final binary. Synthetic WebKit events, no physical drag/USB claim.

Publication gates found4 stale frontend assertions:3 exact saved payload checks
needed the existing undo history_group UUID (now checked with UUID regex), and the
removal-error query needed its named confirmation region after an unrelated
icon-catalog error added another alert to the minimal fixture. No product behavior
or existing save assertions were weakened. Full test suite is now green.

Remote f3bc459 introduced per-page exclusions while this branch contained earlier
local changes. Resolved App.tsx by preserving current editor/drag/crop/appearance
flows and adding PinOptions in both existing pin locations and the upstream stage
label. Preserved history/icon/crop modules in host.rs; other upstream changes merged
normally. Added slot_pin_exclusions to history labels and tested Undo/Redo restoring
visibility. Incoming native pin exclusion test passes. Existing profiles untouched.

Next work remains the full OS-first parity goal. Broader Wayland/window identity,
remaining native action/reference gaps and audited non-OS gaps are still open;
physical devices are user-validated and effects/screensaver/foreign-plugin backend
work is deferred. Do not mark full parity complete or revive the disproven mandatory
vendor OS action-graph MIME contract. Keep completed changes pushed as requested.

## Latest OS increment: application artwork and quoted launchers, 15 October 2026

Installed SHA `4d9390c31dc694714114340e92a77f1f3765545b60574aeab3109fe67f1be075`;
.previous `51c606cdd37ea4ed42d1e82c4203b7b27de3299992a16f63241c97b1e21b46e5`.
Final release/installed/actual host/native/KDE regression proof hashes match.
All2,388 state/plugin/icon-pack file hashes and modes preserved. No user runtime
restart. Save edits, fully Quit and reopen to load. Distribution archives older.
Proofs target/application-artwork/{proof.json,install.json,native/,kde-regression/}.
Native restored screenshot reviewed. No live build/test handles remain. No agents,
commits, pushes, PRs, other-chat messages or memory edits. Previous goal turn
(X11) and this turn both made concrete progress. Goal remains active, no repeated
blocker. User handles physical devices; effects/screensaver and foreign plugin
backends deferred. REA remains OPEN/HOT, never close/reimport the original target.

Original KA_OpenApp image callback0x1402d0f50 selects idle/running cached images
based on process matches.0x1402cf280 derives application icon plus running-overlay
variant;0x1402d1130 loads images and subscribes to process changes. Retained static
REA evidence in ../evidence/open-application/running-artwork-native.json, from
Windows7.6 executable SHA2963df27b13f97e5736e3f931348d89d2f693109f3cb9dc3c9899300e35ea9e3.
No vendor executable ran or overlay asset was redistributed. Initial procedure
name search returned none; explicit known vtable addresses resolved normally.

New application_artwork.rs supplies transient auto icon/running state. Reuses the
existing application_monitor thread (500ms scans) for both plugin subscriptions
and at most512 visible Open Application controls across devices. No new poller or
filesystem work on render path. Worker receives context/settings requests and
returns Arc visuals. Host rejects stale settings/contexts, redraws only changed
visuals. Config/icon cache follows visible context/settings and is pruned; desktop
entry/icon replacements need app restart. freedesktop-icons0.4.0 dependency gives
headless hicolor/pixmaps lookup; absolute icons use same bounded thumbnail decoder.
Manual exec icons require one unambiguous visible launcher; absent/ambiguous icons
keep normal background. Current desktop theme/live icon changes remain open.

Running feedback uses exact executable plus literal process-argument prefix,
including manual interpreter commands. Candidate args read from opened proc dirs
with same-user, start-time and executable checks before/after, bounded64KiB. The
shared plugin inventory otherwise keeps its original no-cmdline behavior. An
unrelated unreadable process must not suppress every indicator; matching unreadable
identity yields unknown. Unknown/no match differs from confirmed running, but this
is periodic observation, not an audit log. Multiple instances keep dot on until
last matching exit. Runtime snapshot field application_running is not persisted.

Display's auto background and Deckforge green dot respect custom/imported images.
Hardware and software use the same renderer. Native Appearance reset/custom image
previews also follow that rule. Other settings/unknown fields and key titles remain
untouched. User images never acquire the running overlay. Native screenshot has a
purple owned terminal-like SVG and green dot, not user app/device artwork.

End-to-end test exposed GIO get_executable returning a truncated quoted path:
'"/tmp/.../owned' for Exec='"/tmp/.../owned sleep" 30'. system_app::desktop_command
now parses complete commandline via existing GLib quoted-word parser. %% is literal;
first field code ends fixed match prefix. Config parsing, catalog and unambiguous
manual icon lookup use this helper. Existing real launcher unit now copies Python
to a path with spaces and executes it, verifying literal arguments and cwd. No shell
introduced. This fix applies beyond the icon feature.

Checks passed:
-10 application_monitor checks, including new candidate argument/PID generation
  check;4 plugin subscription regression checks;2 host OpenApp tests, including
  auto image/dot pixels, hardware frame, user override and stale target rejection.
-2 system_app tests, including actual quoted executable launch with literal argv.
-application_artwork_interop.py actual host, private state/data and copiedSleep:
  absolute/hicolor icons, external start/exit, several instances, argument isolation,
  changed target, restart, manual exec and byte-identical session while observing.
-native_application_artwork_interop.py actual WebKit running pixels, reset/custom
  Appearance previews and restart. Owned process survives observation; no action
  executed and no USB/user state. Final screenshot inspected.
-close_application_interop.py private KWin regression including actual Open
  activation, hold/page cancellation, Close veto/accept, helpers and explicit signals.
-Strict all-target Clippy, cargo check --tests, final release, git diff --check.
Frontend code/build unchanged; current embedded UI includes prior Multi Action DnD.

Fixture fixes: state argument is a directory, so saved file is state/session.json;
DOM selector is .deck-key img, not .key. Neither changes product assertions.
A global partial-scan warning initially made every idle app unknown; restricted
unknown to candidate identities, consistent with plugin retained-inventory rules.

Docs OPEN_APPLICATION.md and AC-01 parity row updated; OS_ACTIONS.md removes stale
wording that treated a vendor OS action-graph MIME contract as established. Original
action clipboard is in-process; broader OS MIME is optionalLinuxextension, not a
mandatory missing vendor feature. Broader Wayland window integration, launcher
wrappers/Flatpak identity, live desktop icon-theme updates and other audited parity
gaps remain. Continue against current evidence; historical handoff rows can be stale.


## Latest OS increment: local X11 application windows, 15 October 2026

Installed SHA `51c606cdd37ea4ed42d1e82c4203b7b27de3299992a16f63241c97b1e21b46e5`;
.previous `297ca9f306aab4e79a3e067b2256d9cc5f8bcbdecaeab67e8c1819d8ba74e993`.
Installed/release/X11 acceptance/native form proof hashes match. All 2,388
state/plugin/icon-pack files and modes are unchanged. Running app was not restarted.
Save edits, fully Quit and reopen to load. Proof: target/x11-windows/install.json.
Distribution archives were not repackaged. No live tests/builds remain. No agents,
commits, pushes or other-chat messages. Full parity goal remains active; this turn
made progress, with no repeated blocking condition. Device acceptance stays with
user; background/screensaver polish and foreign-plugin backends stay deferred.

New src/system_x11_window.rs uses x11rb0.13.2 with res feature and x11rb-protocol.
Local Unix DISPLAY only; Wayland remains authoritative when WAYLAND_DISPLAY is set.
A bounded Stream gives protocol I/O a two-second deadline and connect a 500ms bound;
no detached request can send later. Authority-file reading follows x11rb's standard
no-auth-info fallback; the server still enforces authentication. Local file reading
is not covered by the protocol I/O deadline. EWMH WM self-check, advertised typed
client inventory capped at4096 and XRes>=1.2 are required. Missing/malformed
inventory is an error, never a successful empty inventory that permits SIGTERM.

XRes LOCAL_CLIENT_PID verifies actual window owner instead of trusting _NET_WM_PID.
Process pidfd/executable/argument identity and window ownership are rechecked before
dispatch. Normal/dialog windows only, respecting the first WM-supported type in
the ordered type list (Qt utility windows advertise NORMAL as fallback). Matching
unsupported windows still count as found, so Auto never mistakes them for headless
processes. Close sends only advertised WM_DELETE_WINDOW, never XKillClient or a WM
close request that could kill an unsupported client. Applications can veto/show
save prompts. Status reports requested count of found windows, not guaranteed exit.

Activation uses _NET_ACTIVE_WINDOW with source2 (direct user action). When supported
and valid it first requests _NET_CURRENT_DESKTOP for the target's workspace; sticky
windows don't change workspaces. Openbox required this explicit switch; activation
alone restored minimized windows but stayed on the previous workspace. Final actual
acceptance passes both. Pinned activation supports self; signals explicitly reject
self. KDE inventory now captures all matching windows but dispatches only eligible
normal/dialog stable UUIDs after process recheck, preserving helpers/utility windows.

Verification:
- tests/x11_window_interop.py: owned Xvfb/Openbox, real Qt main/dialog/helper/utility
  processes. Minimized/workspace activation without duplicate, close veto/accept,
  held Open close, spoofed PID isolation, missing protocols/inventory/WM no-signal
  behavior, explicit force/SIGTERM, and absent authority-file support pass.
- tests/close_application_interop.py: private KWin regression including Open
  Application activation/hold/page cancellation passes. This proof precedes only
  X11 type/auth fixes; unchanged KDE code. target/x11-windows/kde-regression/.
- Native Close form/restart proof on final binary, screenshot reviewed; no actions
  executed, USB or user-window acceptance claimed. target/x11-windows/native/.
- 4 process,2 application,1 Close focused Rust checks pass; 23Fields checks and
  TypeScript/Vite pass. Strict all-target Clippy passes after final production edit.
- Tools extracted locally without system install; target/x11-windows/tools/provenance.json
  records Openbox/startup-notification package hashes/source. Xvfb provenance remains
  under target/x11-layouts/tools/. No user display used for X11 acceptance.

Docs CLOSE_APPLICATION.md, OPEN_APPLICATION.md and parity AC-01 updated. Other
Wayland window backends, launcher executable indirection and running-state artwork
remain open. Multi Action drag/drop below remains included. REA target remains
OPEN/HOT: ../evidence/elgato-7.6/raw/AppExecutable, SHA2963df27b13f97e5736e3f931348d89d2f693109f3cb9dc3c9899300e35ea9e3.
Do not close/reimport it, or revive the disproven mandatory vendor OS action-graph
clipboard MIME requirement. Use current native evidence and latest parity rows
when selecting the next OS increment; older handoff sections are historical.


## Latest user request completed: Multi Action drag/drop, 15 October 2026

User steered the active goal with screenshot
/tmp/codex-clipboard-9345c6b9-e2e3-41f4-851e-0ee6062eac65.png: Multi Actions should
accept library drag/drop like the main canvas. Prioritized and implemented that.
The X11 window activation/close investigation continued after this request;
see the newer OS increment above. Full parity goal stays active.
No subagents, commits, pushes, other-chat messages or user runtime restart.

Installed SHA `297ca9f306aab4e79a3e067b2256d9cc5f8bcbdecaeab67e8c1819d8ba74e993`;
.previous SHA `349192ebcf82fc17a497f67a48e862b93eb2d104d8cd0b5a6568d239c9483b4c`.
Exact installed/release/native proof hashes match.2,388 state/plugin/pack files
preserved. User should save edits, fully Quit and reopen to load the new UI.
Proof target/sequence-drag/install.json. Empty/populated native screenshots reviewed.
No live build/test processes remain. No backend behavior changed in this increment.

Sequence.tsx previously accepted library drops only for Action Wheel and fixed
Trigger/Logic slots. Shared list containers now accept library UUID payloads for
append or insertion (upper/lower half of a row). Multi/Switch/Random, Wheel and
Stack use existing childAllowed/controller/plugin checks. New children use newChild,
so defaults and identity behavior match the existing dropdown. Empty editor has a
visible Drag actions here area; populated lists have an end drop target. Insertion
marker and edge scrolling in inspector-fields give destination feedback.

Dotted button handles reorder existing steps by splice, preserving complete raw
records/IDs/settings/resources. Step payload is separate from library-copy payload,
contains owner/useId + branch/index, and requires a local drag reference with an
unchanged entry signature. Cross-container/branch or stale step moves are rejected;
existing Copy/Cut/Paste remains the route for cross-container transfer. Native GTK
standard text/plain drag feedback is included, like the existing library source.
Dropdown/Add and Move up/down keyboard controls remain. No changes persist until
Save. Read-only and disabled ancestor fieldsets block drops/dragstart, including
saving/editBusy. Known nested drags stop propagation. Trigger/Logic keep slot
replacement; their blank editor areas reject drops instead of bubbling into an
outer sequence. Parent/child selection, runtime Stop guards and clipboard flows
retain existing rules.

Tests: existing10 Sequence +6 SequenceCommands tests pass; new4 SequenceDrag tests
cover insertion/reorder preserving IDs/data, incompatible actions, stale/disabled
edits, switch branches, nested isolation and gesture-gap rejection. TypeScript
check and UI build pass; release built. Native_sequence_drag_interop.py tests actual
library dragstart custom/text payloads, DataTransfer/DragEvent insertion and handle
reordering, explicit Save, exact child-record preservation and restart. Three phases
empty/edit/restart; no actions executed, USB or user state. These are synthetic
native WebKit events, not recorded physical pointer drags. Reports/screenshots in
 target/sequence-drag/native/. New docs/SEQUENCE_DRAG_DROP.md and parity row AC-05.

Native fixture fixes: zone() initially dereferenced list before render; changed to
optional lookup. Save wait initially stopped at backend mutation while UI was still
Saving; handle was correctly disabled and dragstart cancelled. Wait now requires
clean disabled Save changes button and enabled editor fieldset. Unit fixture used
wrong literal Trigger UUID; replaced with exported TRIGGER constant. No product
checks/assertions weakened. New fixtures now have fully typed Action data. Avoid
rerunning all unrelated backend tests for this UI-only change.

The X11 research described here was implemented in the subsequent OS increment.
See the current entry above and docs/CLOSE_APPLICATION.md for verified scope.
REA target remains OPEN/HOT. All user priority/deferred scope boundaries remain.


## Latest OS increment: legacy modifiers and Text paste editor, 15 October 2026

Installed SHA `349192ebcf82fc17a497f67a48e862b93eb2d104d8cd0b5a6568d239c9483b4c`;
.previous SHA `71b6a78b39ca9ff83e68c142660264e3ecd9b92fa9e90ab0cab135ea2f6a32ad`.
Final native/settings proofs match release and installed SHA. Four-layout actual
key-delivery source hashes match current runtime files. Installation preserved
2,388 state/plugin/pack files. Native screenshot inspected; no user runtime restart,
keyboard input or USB. Proof target/shortcut-legacy/install.json. Full goal active;
this turn made progress. No blockers, subagents, commits, pushes or active processes.
Save/full Quit/reopen loads the new build.

Default audit found a concrete native compatibility bug. Original Hotkey loader
0x1402bb4e0 uses missing KeyModifiers or exact 0x2000 (8192) as legacy-format marker,
then reads KeyCmd/KeyOption/KeyCtrl/KeyShift booleans. With any other mask it skips
those boolean reads. Previous Linux decoder rejected explicit8192 and contradictions.
Now system_keyboard::effective_modifiers centralizes the observed rule. Runtime
chords, UI checkbox states and dial30/50ms timing all use effective modifiers.
Modern masks win even over stale/invalid dormant boolean fields. Active legacy
non-booleans remain errors. Existing portableQt/NativeCode policy is unchanged;
this does not magically translate arbitrary old platform scan codes.

Frontend renders legacy8192 as normal portable key + booleans. Editing a modifier
or key deliberately writes a modern mask, preserving unknown settings. Editing only
mapping or unrelated fields preserves original dormant booleans and legacy format.
Removed misleading unconditional Linux-key-positions hint. Legacy modifier-only
sentinel and right-sided modern masks with stale booleans pass actual Qt delivery.

Broader default-policy decision: do NOT blanket-convert native/general Hotkeys to
logical characters. Windows resolver0x14059e1c0 prefers VKeyCode, and label function
0x14059dda0 consults current Windows layout. StoredQt codes do not establish one
uniform Unicode interpretation for OEM/virtual keys. Physical/logical remains an
explicit general-shortcut choice; absent saved/imported modes stay physical.
Evidence ../evidence/shortcut-legacy/native-analysis.json. REA target remains
OPEN/HOT; no vendor app was executed. Do not repeatedly reopen this default question
without new evidence; the conditional interpretation is now documented.

Safe new defaults apply only to fresh Clipboard and standard Text-paste actions:
root linuxKeyMode logical. Existing sessions/imports remain unchanged. Text standard
CtrlV fallback now reads the root mapping unless an empty customHotkey explicitly
supplies its own mapping. A valid older custom chord retains its own physical/default
mapping even when the root is logical. Typing mode ignores dormant paste settings.
No action_defaults.rs import/export migration was introduced in this increment.

Text now exposes expandable Paste shortcut editor using existing Hotkeys control.
It renders implicit CtrlV without writing a Hotkey until edited. It supports key,
modifiers, side choices and mapping, including CtrlShiftV for terminal paste. Reset
paste shortcut deletes the custom record and restores implicit CtrlV/root mapping.
Switching to typing retains the custom record but hides the editor. Non-object
custom data is retained with a truthful fallback explanation until reset/replaced.
Text hides the generic Clear button (actual clearable=false variant) to avoid a
redundant control beside Reset. General Hotkey Clear remains unchanged. No new
checkbox/parallel enabled state or schema flag was added.

Verified13 keyboard Rust tests,17 System tests (including legacy/modern dial timing
and new/legacy/custom paste-default branches),23 Fields tests, typecheck/build,
strict all-target Clippy. Four-layout logical acceptance now includes legacy8192
Ctrl, modern mask with stale false/true booleans, rightCtrl precedence and legacy
modifier-only dispatch, plus existing shared ownership/layout/dial/failure checks.
Dvorak GTK/Konsole acceptance passes with standard Text root mapping and legacy
custom CtrlShiftV. Test-only focused fixture changed to exercise root mapping;
no runtime changes occurred after those tests. Latest debug test artifact remains
 target/debug/deps/deckforge-1e2c6c9aea2eeeec.

New native_shortcut_legacy_interop.py verifies legacy rendering/edit-to-modern,
modern mask display without rewriting dormant fields, fresh Text logical defaults,
CtrlShiftV editing, typing/paste transitions, Reset and restart. No actions executed.
Actual host logical_settings_interop.py now covers eight controls, including legacy
Hotkey/Text records, asserts fresh Clipboard/Text defaults, and verifies unchanged
saved data through export/import/restart. Original mode/unknown values are retained.
Native and settings reports target/shortcut-legacy/; backend proof remains
 target/logical-hotkeys/proof.json. Screenshot shows one Reset button, no generic
Clear inside Text. All final proof hashes were checked before install.

Next concrete OS gaps include X11 bring-to-front/normal Close (currently KDE scripts
only), other Wayland desktop/per-device integration, and broader original action
behavior. Avoid endless tiny mapping-default changes now that the evidence-based
policy is defined. Existing action clipboard is in-process; vendor OS MIME contract
is not established, so that remains optional Linux extension rather than mandatory
native parity. User handles physical devices; backgrounds/screensaver polish and
foreign-platform plugins remain deferred. Full parity is not complete. Distribution
archives remain older; no packaging/PR/publishing in this increment.


## Latest OS implementation: X11 logical layouts and cancellable lookup, 15 October 2026

Installed SHA `71b6a78b39ca9ff83e68c142660264e3ecd9b92fa9e90ab0cab135ea2f6a32ad`;
.previous SHA `9e57e0a80ce660183d79e8ab0bb2515aa18c070d10742d15b09ced3f448c673e`.
Exact native editor/settings proofs match release/installed SHA. X11 backend proof
source hashes match runtimefiles.2,388 state/plugin/pack files preserved; no user
runtime restart/input/USB. Native screenshot inspected. target/x11-layouts/install.json.
Fullgoalactive; thisturnprogress, no blockers/subagents/commits/pushes. No live
build/test handles remain. FullQuit/reopen loadsupdate.

keyboard_layout.rs now supports X11 with authenticatedXCBconnection, XKBextension,
corekeyboarddevice map/effectivelayout snapshot. xkbcommon-dl0.4+x11 isdirectdependency
(existing0.4.2 inlock); xkbcommon-x11 loads optionally atX11runtime, missinglibreturns
expliciterror. libxcb linked (already standardGUIdependency). WhenWAYLAND_DISPLAY
present, Wayland remainsauthoritative; no silentfallback topossiblydifferentXwayland
map onKDEfailure. NoKDErequired onX11. Existing keymapresolver/physicalownership reused.
UIhints now state X11 orKDEWayland; mode defaults unchanged (physicalunlessexplicit).
Systemkeyboardmoduleheader clarified portabledecode versuslogicalChordmapping.

Newsingleprocess-global metadata-only lookupworker uses boundedqueue1, owns all
blocking/native mapqueries and sendsONLYresolvedcodes. Inputworker deadline500ms,
cancellationpoll5ms andcheckbeforeusing result. Atmostone active andonequeuedquery;
expiredrequests skipped andlate resultsdiscarded. A stucknativecall canoccupythisone
thread untilitreturns butcannotblockinputworker indefinitely orspawnmorethreads.
Noexternalhelperprocess installed. Staticworker endswithprocess; XCBresources owned
insidejob andfreednormally. Tests prove readerrecovery afterstalleddisplay resumes.
Wayland retains150msindividualI/O limits, nowinsideboundedreader.

Keyboard nowbinds Systemworker's sharedstopAtomicBool. press_chord checksstop before
mapping, resolver checkswhilewaiting/afterreply. This fixes possiblelatekeypress
afterStop duringprevious synchronouslookup. Releases ignorecancel soownedkeys still
clean up. prepare_keyboard bindsflag afterconstruction; injectedtestkeyboard bound
atworkerstart. Existinginitialuinputregistrationgrace remainsseparate (notchanged).

No Xvfb installed, so fetched configuredCachyOSpackage URL frompacman -Sp andextracted
ONLY usr/bin/Xvfb under target/x11-layouts/tools/. No pacmaninstall,rootconfigor user
services changed. Archivehash/packageidentity in tools/provenance.json. Version
21.1.25-1.1 x86_64_v4; libdependencies resolvedonhost. Xvfb -displayfd choosesfree
server; no lockfile generated inthismode, sofixture validates UnixSO_PEERCRED
PID/UID instead beforeany setxkbmap/input. Stronger kernelidentity guard, not weakened.

New tests/x11_keyboard_bridge.cpp forwards actualinput_eventframes viaXTest onlyto
exactownedXvfbPID. Productionusesuinput, neverXTest. tests/x11_layout_interop.py checks
US/de/no/fr activegroups,logicalY/punctuation/digit,RightCtrl, physicalopt-out GermanY
->Z, heldreleaseacrossgroupchange, livekeymapreplacement toDvorakCtrlV. Itthenruns
actualSystemworker GTKcopy/cut/paste,UnicodeText/Enter andKonsole/customTextpasteunder
Dvorak. Focus confinedtoownedX11windows; terminalwindow selectedby_NET_WM_PIDmatching
ownedKonsolePID. PrivateD-Bus/config/data/runtime andemptyXauthority. DBusactivation
DISPLAY/XAUTHORITY updatedONLYonprivatebus; XDG_CURRENT_DESKTOP GNOME avoids invoking
userKDE-onlybackend. No userdesktop inputor realuinputused.

The samefixture has anownedlocalTCPproxy that acceptsX11handshake andpausesbefore
forwardingtoownedXvfb. Newignored layout_lookup_failure_on_private_x11 in
system_actions/focused_clipboard_test.rs proves bothStop anddeadline: cancellation
returns promptly(measured0msrounded, bound250ms), timeoutcompletesabout550msincluding
workercleanup (lookupdeadline500ms). No keypacketssent. Proxythenresumes, lateoldquery
returnswithoutinput, andfreshlookupreusesreader successfully. Neverclientinput
throughproxy; itonlyinterceptsmetadataqueries fromcontrolledtestprocess.

Existingprivate_root testgate now permitsX11 onlywithlocalnumericDISPLAY, noWayland,
exactruntime/ownedroot andserverPID/UID verifiedbyUnixpeercredentials. Waylandgate
remains exactprivate socket. Focusedclipboardtest outputfile changedcreate_new to
append/create becauseX11suite alreadyhascapturedframes; existing-byte baselines still
proveCopyText emitsnone. Backendreport nowcorrectlynames XvfbXTestorKWinEIS. Initial
X11cliptest failed Fileexists, fixedfixtureonly. A priorprivateportalactivation lacked
DISPLAY andcrashed; updatedprivateactivationenvironment andgenericdesktopfixture.
No production clipboardfallback orassertions weakened.

Verified12keyboard,15Systemworker,2keymap Rusttests;20FieldsUI;typecheck/build;
strictalltargetClippy. FinalX11acceptance includesallabove andsourcehashes. KDE
4-layoutlogical/sharedmodifier/dial/failure regression andDvorakGTK/Konsoleclipboard
pass afterreaderchange. NativeWebKitSave/restart andactualhostexport/import/restart
pass onfinalrelease. NativeUIruns onuser'sdesktop withprivate simulatedstate, no
shortcuts executed. Finaltestbinary target/debug/deps/deckforge-1e2c6c9aea2eeeec;
olderacefa68d... isstale. Reports target/x11-layouts/,target/logical-hotkeys/.
SomeWaylandproofs preceded later test-only fixturegate/append additions; runtime
codeunchangedafterthosechecks. No redundantretestingneeded fordocs alone.

RemainingOS priorities: native/newaction logicalmappingdefault policy (stillexplicit
opt-in), otherWaylandcompositors/per-device maps andphysicaluseracceptance. X11core
map assumption verifiedonXvfb, notall unusualXInputdeviceconfigs. Existingnative
clipboard is inprocess; no vendorOSactiongraphMIMEcontract established (see prior
scopecorrection), so do notinvent that asmandatoryparitygap. Fullgoalnotcomplete.
Background/screensaverpolish andforeignplatformplugins stilldeferredbyuser.
REAoriginaltarget remainsOPEN/HOT; no nativeanalysisneededthisincrement.


## Latest OS acceptance: locks, external device modifiers and repeat, 15 October 2026

This turn made progress by closing controlled software-acceptance gaps. No production
code/build/install changes were needed. Installed SHA rechecked:
9e57e0a80ce660183d79e8ab0bb2515aa18c070d10742d15b09ced3f448c673e. Goal remainsactive,
no blockers/subagents/commits/pushes/runtime restart/user input. No live testprocesses
remain. REAoriginaltarget still OPEN/HOT. Do not reimport/close.

New tests/keyboard_state_interop.py reuses actualRust imported_chord/resolver/writer
through test-only EISrelay, plus a SECOND separate ownedvirtualkeyboard with its own
packetfile. Bothverify exactprivateKWinPID. PrivateQt records scan/key/modifiers/text
and isAutoRepeat. US/de/no/fr allpass CapsLocktoggle,preservation,Shiftinversion,
digit1; NumLockchanges physicalKP7 digit/navigation andrestores it. Left/rightCtrl
andShift held byseconddevice affect Deckforge keys; Deckforge also pressing/releasing
same modifier doesNOTclear externaldevice state. Releasingexternal restores plainY.
German/Norwegian externalAltGr/share/release also pass. FinalheldY test observes19
repeatpresses during1.3s; heldCtrl doesnotrepeat; exactlyone finalnonrepeatrelease
and noevents afterrelease. NoextraLinuxrepeattimer needed. Physicalhardware isNOT
tested; userowns thatacceptance. Reports target/keyboard-state/proof.json pluslogs,
27cases us/fr and31cases de/no. Sourcehashesmatchcurrentruntimecode; currenttestbinary
acefa68d9e821d49. Do not rebuild/reinstall merely for these test/docs changes.

OriginalKA_HotKey staticpaths 0x1402bc670 pressmods thenkey and0x1402bc710 releasekey
thenmods. Noexternalmodifierreset inthese tracedpaths. OShelpers0x14059d990/59d9f0
read Windowsrepeatdelay/speed. Evidence exported ../evidence/keyboard-state/
native-dispatch.json andnative-os-helpers.json. OShelper0x59d920 wasmousewheel,
notamodifierreset. ThisisstaticWindows evidence, notphysicalWindowsruntimeacceptance.
New docs/KEYBOARD_STATE.md plusupdatedlogical/modifier/paritynotes distinguish
virtual-device evidence fromphysicalhardware. Do not generalize toallcompositors.

Scope correction from authoritative docs/NESTED_CLIPBOARD.md: originalactionclipboard
is INPROCESS (ESDActionClipboard). Noportable vendorQClipboardMIMEcontract hasbeen
established. Olderhandoff entriescalling originalOSactiongraphMIME an obligatory
missingvendorfeature overstateevidence. Itis an optionalLinuxinteroperability
extension unless newnativeevidence provesotherwise; do notinventit tofillparity.
The userrequestedOSclipboardwork alreadyhas realtextclipboard acceptance. Fullgoal
stillhasotherconcretegaps, so keepactive ratherthanredefinecompletion.

Next usefulOS work: decide native/newHotkey logicalmappingdefaults from original
contract whilepreserving legacyphysicalsavedprofiles; currentlyallnew/importedmissing
modes stillphysical anduserexplicitopt-in logical. Existing action_defaults.rs has
Native/Linux boundarypolicy forText/Close thatcanbeextended onlyaftervalidating
hotkeysourceOS/portableQt semantics. Newdefaultmustnot silentlybreakunverifiedother
desktops; explicitunsupportedbackenderror isbetterthanwrongkeys butcrossdesktop
policyneedsconsideration. Otherdesktop/per-devicekeymaps remainsoftwaregaps.
KeepuserpriorityOS, deferbackground/screensaverpolish andforeignpluginplatformwork.
Physicaldevicevalidation belongs touser, notablockerfor softwareprogress.


## Latest OS implementation: logical shortcuts installed, 15 October 2026

Installed SHA `9e57e0a80ce660183d79e8ab0bb2515aa18c070d10742d15b09ced3f448c673e`;
.previous SHA `6dc3ad54a59563adc30daf55bee14a93cccd7ae657fc8d2721f5f42a12360711`.
Native editor and actual-host settings proofs match exact release/installed SHA.
Private logical acceptance source hashes match current runtime files. Installation
preserved2,388 state/plugin/pack files, no real runtime restart or user input/USB.
Native screenshot inspected. Proof target/logical-hotkeys/install.json. Full goal
active, this turn progress, no blockers/subagents/commits/pushes. No live build/test
processes remain. Save/full Quit/reopen loads update.

Actual implementation now exists in new src/keyboard_layout.rs. A bounded snapshot
reader connects to Wayland without a surface, obtains one unambiguous keyboard seat
and <=1MiB map through private read-only mmap, queries active KDE layout group, then
uses small libxkbcommon FFI to resolve supported printable identities. Static
xkbcommon linkage is added; it was already a GUI runtime dependency. Cargo now has
direct wayland-client0.31 (existing lock version0.31.15). No extra portal permission,
EIS backend, persistent thread/cache or keyboard owner. Snapshot choice is supported
by measured3.25–3.96ms press resolution across tests. Connection/map/query I/O each
bounded150ms; nativeXKBparsing is synchronous, not a hard overall deadline.

system_keyboard::Chord {keys:Vec<u16>,logical:bool} carries metadata through System
Plan Chord/Press/Repeat/Paste and Dials Stroke/Event. imported_chord wraps existing
portableQtdecoder and strict linuxKeyMode parsing. imported_hotkey still returns
physicalVec for its existingdecoder tests. Keyboard::press_chord resolves at actual
press, then existing Ownership captures concretephysicalkeys. send_chord reuses it.
Release never queries layout. Dials resolves every queuedstroke at emission, not
queuecreation. No sentinel keycodes or duplicated ownership. Existing keyboard error
cleanup still closes/releases all ownedkeys; failed layout emits no physicalfallback.

Printable mapping covers existing supported letters/digits/punctuation. Nonprinting
and numericpad identities remainphysical. XKBlevels up to8 and modifier masks up to16
are searched for supportedevdevcodes. Adds only Shift/Mod5(AltGr) when the map proves
LeftShift/RightAlt have those roles; existingRightShift prevents addingLeftShift.
Missing symbols/maps/group/service and multi-seat are expliciterrors. Currentcode
still doesn't support arbitraryUnicodehotkey identities or arbitrarymodifierroles.
Per-device custommaps, externalphysicalmodifiers, Caps/NumLock and nonKDE/X11 need
acceptance. Tightpoll interruptions currently produce expliciterrors (no unbounded
retry); not observed in tests. Physicaluinput discovery remains user acceptance.

UI Hotkeys component adds Key mapping selector and KDEWaylandhint, shared by hotkey,
switch,dial,customTextpaste. Clipboardadds Shortcut key mapping atrootsettings.
Perhotkey linuxKeyMode lives inside eachHotkeysentry/customHotkey; Clipboards atroot.
Modes physical/logical; absent preservesphysical. Newassignments/imports also retain
legacyphysicaldefault for now; explicitopt-in is installed. Decide native/default
boundarybehavior separately with originalevidence and portability, never silently
migrate saved sessions. Key changes preserve mode and modifiers/unknownfields.
Unknownfuturemode remains stored/displayed and runtimeerror. EmptycustomTextHotkey
uses defaultCtrlV with its selectedmode. Texttypingportal unchanged.

Verified:12keyboard,2keymap,3dial,15Systemworker,1Clipboard Rust tests;20Fields UI
checks; typecheck/build and strictalltargetClippy. Changed nativeSystemnext selector
to locate Key labels instead of selectindex after newmappingselector. Other tests'
Vecconstructors updated to .into() typedphysicalChord; assertions not weakened.
Keymapunits cover GermanY, FrenchShift+1, DvorakCtrlV, sidedkeypad, groups, malformedmap,
Russian-only unavailableLatinsymbol. Malformedmap test intentionally logs XKBerror.

Actualprivate tests/logical_hotkeys_interop.py usesproductionRust decoder/resolver/
writer andSystemworker through test-only EIS relay intoownedQt. US/de/no/fr: logicalY,
Ctrlleft/right/both,Shift,AltGr,slash/backslash/digit1, heldrelease acrosslayouts,
sharedCtrl ownership, nextqueuedDialstroke mappingafterlivegroupchange, nofallback
whenWaylandsocketmissing. Qtphysicalscans/modifiers/text checked. Newignored
logical_worker_on_private_wayland sits in system_actions/focused_clipboard_test.rs;
controlled250msdialinterval allows precisegroupchange; nativeinterval behavior still
covered by existingDials suite. Gatedsided_hotkeys test nowuses imported_chord and
writes resolutiontiming/physicalkeys; optionalfilebarrier testsheldrelease. Fixture
initialwait mistakenlyincluded an alreadyfinished ownedchild; removed it fromlive
waitset without weakening outputchecks. Allfinaltests pass.

ActualSystemworker focusedclipboard acceptance also passes underUS Dvorak using
--logical --layout us --variant dvorak on focused_clipboard_interop.py. Copy/Cut/Paste,
UnicodeText/Enter, realKonsolepaste andcustomTextshortcutwork; no realuinput/userinput.
This validates clipboardpositions beyondQWERTY. Newnative_logical_hotkeys_interop.py
saveslogicalmode withrightAlt/bothCtrl, editsmainkey, restartpreserves all. Actualhost
logical_settings_interop.py export/import/restart preserveslegacyabsent,logical,
physical,unknownfuturemodes, opaquechord/rootfields, Clipboard/Textcustommodes; no
sessionrewrite onexport and no keyboardpermission/actions. Reports target/logical-hotkeys/.
Dvorakproof predates subsequent test-only ownership/timing fixture additions; no
runtimealgorithm changes occurred afterward. Nativeproof matchesfinalrelease.
Current debugtestbinary target/debug/deps/deckforge-acefa68d9e821d49 (dependencychange
replaced f8f354d2c0ef1b7c as newest artifact). Do not pick stale testbinary byname.

Next OS work should close remaining evidenced requirements: native import/newaction
mode defaults vs originallayout semantics, lock/externalmodifier acceptance and
otherdesktopbackends, or original actiongraph systemclipboard MIME interchange.
User still owns physicaldevicevalidation; backgrounds/screensaverpolish and
foreignplatformplugins deferred. Fullparity not complete. Distributionarchives not
rebuilt. REAoriginaltarget remains OPEN/HOT; no nativeanalysis needed thisincrement.
Historical prototypes and corrected EISinitialstate limitation are retained below;
read latestimplementation first. docs/LOGICAL_SHORTCUTS.md is current userguide.


## Latest OS progress: public Wayland keymap verified, 15 October 2026

Correction from final proof inspection: EIS DOES send state after modifier/group
changes; only initial state was absent. Earlier section below overstated this.
Final Wayland-reader probe now forces every group lookup through KDE D-Bus, so it
really proves independence from EIS state. EIS-only probe records initial/final
state sources explicitly. Final independent Wayland and EIS-only reruns passed after forcing the independent
state source and recording initial/final sources.

This turn made concrete progress with a passing unfocused Wayland keymap reader.
No production behavior or installed binary changed. Previous installed SHA remains
6dc3ad54a59563adc30daf55bee14a93cccd7ae657fc8d2721f5f42a12360711. Goal active,
no blocker. No subagents, commits, pushes, user input, USB or permission changes.

New tests/wayland_keymap_probe.c connects only to private wl_display/registry/seat/
keyboard, creates no surface, copies bounded8MiB XKB keymap, closes all objects/fd,
and fails if it receives enter/key events. It checks owned /tmp/deckforge-focused-*
and exact private XDG_RUNTIME_DIR. It uses bounded read-only MAP_PRIVATE mmap
without changing the shared fd offset. The common C++ EIS relay now also uses
MAP_PRIVATE for keymap capture. Built using pkg-config wayland-client1.26.0.
The extended tests/eis_keymap_probe.py accepts --wayland-reader; it uses that map
instead of the EISmap and records keymap_source and source hashes. Public EIS is
still used only as the owned test transport. Keymapreading itself requires no extra
portal session/permission or focusedwindow. Current tests all pass forUS/de/no,
CtrlY,RightCtrlShiftY, capturedrelease acrosslayouts andswitchback. Report
 target/wayland-layouts/proof.json; helper target/wayland-layouts/keymap-reader.
Command: python tests/eis_keymap_probe.py --wayland-reader
 target/wayland-layouts/keymap-reader --output target/wayland-layouts.
No live test/build process remains from that run.

This removes the main reason to add a second EIS permission/backend. Next actual
production implementation should reuse existing system_keyboard::Keyboard physical
writer/Ownership, resolve logical keys before press using read-only Waylandkeymap
and verified activegroup, then store concretephysicalcodes in existing holdtokens.
KDE getLayout works/read-only; no EISgroup-events assumed. Release must notresolve
again. Existing Systemworker and Dials remain timing/ownership authorities. Need
explicit typed logical/physical chord metadata through Plan and Dials rather than
magic sentinel keycodes. Existing imported_hotkey returnsVec<u16>, Plan::Chord/
Press/Repeat and system_dial::Stroke/Event useVec<u16>. A Chord struct containing
keys+mappingmode is a plausible small interface; preserve old physical records and
provide deliberate UI mode. Native/new logical defaults require explicit import
rules later, not silently rewriting sessions. Avoid generic trait frameworks.

Publicmap decoding/resolution currently exists only as a base-levelY ctypes test;
production needs full supported key table, shifted symbols/numberrows, keypad/OEM,
AltGr/modifiers, invalid/missingmap/group errors and bounded time/resource behavior.
Do not claim the whole feature delivered becauseYworks. Consider a bounded snapshot
reader vs persistentcachedreader based on measuredlatency; do not block key-release
jobs behind long compositorqueries. Resolve at actualpress, including queued dial
strokes, not when enqueuing. Capture physicalidentity for allreleases. Existing
uinput permission/discovery boundaries remain unchanged. Wayland-client0.31.15
and xkbcommon-dl are alreadytransitive lockfile deps, not direct Cargo dependencies.
Local wayland-client examples and libxkbcommon headers available if implementing.

Previous portalkeysymheldrelease defect and publicEISproof remain authoritative
below. Updated docs/LOGICAL_SHORTCUTS.md with newly verified alternative. No install
needed for test-only progress; do not ask user to restart for this increment.


## Latest OS investigation: logical shortcut backend, 15 October 2026

This turn is progress: working private-desktop prototypes and a reproduced backend
release defect change the implementation decision. No production behavior installed
or rebuilt. Installed binary remains6dc3ad54a59563adc30daf55bee14a93cccd7ae657fc8d2721f5f42a12360711,
with previous c576f86c4fc969b263afa6d2c31820fa2d43066a464378dba24004d5dbf15bdd.
Goal remains active, no blocker. No user input/USB/runtime restart, commits/pushes,
subagents or other-chat messages. codebase-design skill was read/applied to keep
ownership and layout management centralized, not spread among action handlers.

Current installed modifiers work remains as described below. New cfg(test)-only
portal_shortcut_probe_on_private_wayland in system_typing.rs uses existing Portal
setup/key methods plus test-only physical-keycode and private-layout-change requests.
It validates /tmp/deckforge-focused-* and private runtime, bounded100events, closes
its session after taking an events snapshot. tests/portal_shortcut_probe.py runs
US/German/Norwegian private KWin+Qt, private verified PermissionStore; real public
RemoteDesktop API. PureY,CtrlY,ShiftY,CtrlShiftZ,RightCtrlY and AltGr work. BUT when
layout changes between keysym press/release, original key has no release until
Session.Close. The before/after-close client snapshots prove this; ordinary full
post-cleanup event balance alone was misleading. target/portal-shortcuts/probe.json
now calculates assessment, and assessment.json retains the earlier explicit audit.
Do NOT use NotifyKeyboardKeysym for persistent held shortcuts. Original stable
Text typing behavior was not changed.

Primary source https://raw.githubusercontent.com/KDE/kwin/Plasma/6.7/src/backends/fakeinput/fakeinputbackend.cpp
corroborates per-event keysym re-resolution. Invent commit URL returned403; GitHub
raw official mirror worked. Installed kwin6.7.5-3.1, portal-kde6.7.5-1.1,
xdg-desktop-portal1.22.1-2.1, libei1.6.0, xkbcommon1.13.2. Never infer current
behavior only from primary source; owned-client probe is authoritative here.

Alternative tests/eis_keymap_probe.py PASSES actual public ConnectToEIS. PythonGio
requests keyboard-only session and passes returned fd to existing C++ test relay.
The relay now accepts optional DECKFORGE_PRIVATE_EIS_FD, still requires exact private
KWin PID and owned temp root, captures provided XKB map and any EIS keyboard-state
messages. Without envfd it retains the previous direct private KWin EIS test path.
C++ files are test-only. EIS keymap capture is bounded8MiB and fd borrowed with QFile.
Actual key resolution uses libxkbcommon ctypes in the prototype, base level0 and
currentgroup only; it is NOT a complete key resolver. ResolvesY once perpress,
physically sendsCtrl/RightCtrl/Shift, releases capturedcode across layoutchange;
all3layouts andswitchback pass. Ctrl/Shift mods explicitly asserted inQt traces.
Evidence target/eis-layouts/proof.json (prototype_only true, source hashes).

KWin did NOT send EIS keyboard modifier/group events in these runs (initial wait
failed). The prototype explicitly falls back to read-only KDE D-Bus getLayout on
org.kde.keyboard /Layouts org.kde.KeyboardLayouts; no default-group guessing. Source
recorded in each proof. Queries on user's session were introspection only; all
setLayout calls target privatebus. This fallback works for actual input through
EISkeymap on live groupchanges. Other desktops not proved.

The public portal contract forbids mixing Notify methods after ConnectToEIS on
one session. Existing Unicode Text relies on NotifyKeyboardKeysym; tested KWin EIS
has no Text capability. Do NOT switch that session and break Unicode, or naively
add parallel keyboard ownership. Before productionintegration, next concrete option:
probe a separate public Wayland wl_keyboard keymap reader (no surface/input capture)
plus read-only KDEactivegroup, then use captured physical keycodes through the existing
portal. If verified this avoids an extra EIS permission/session and dependency while
retaining UnicodeNotify in same session. Wayland keymap availability without focus
is not yet proven. Existingtransitive wayland-client/xkbcommon-dl inCargo.lock, not
directdependencies. Alternatively integrate publicEIS deliberately with separate
sessionpermissionlifecycle. See docs/LOGICAL_SHORTCUTS.md for constraints/gates.

Keep same Systemworker ownership, dial deadlines, FIFO, cancellation, page-disconnect
release. Logical-vs-physical saved semantics must be explicit; never rewrite old
physical profiles silently. Capture device/keycode onpress and release sameidentity.
Keymap/device replacement cancels affectedholds. Need fullsymbol resolver beyondY:
numberrows/shiftedpunctuation/keypad/OEM, Caps/Numlock, externalheldmodifiers, missing
symbols. PublicEIS source docs primary /usr/include/libei-1.0/libei.h describes
EI_EVENT_KEYBOARD_MODIFIERS forsender, but observedKWin lacksstateevents; don't assume.

Focused GTKcopy/cut/paste/Text and realKonsolepaste regression passed after testrelay
changes; strictalltargetClippy passed. Newprobes pass after strengthenedmodifier
assertions. Probe privateDocumentPortal FUSEcleanup once raced afterserverexit;
newrunner teardown usesfusermount3 only onits exact owned root/runtime/doc when
available. Oneoldtemp root /tmp/deckforge-focused-tl8ur8jy mayremain; findmnt showed
no active matchingmounts afterfailure. No broadcleanup needed. Final probe pipeline completed successfully: current portalprobe assessment confirms
the held-release limitation; publicEIS prototype passes all3layouts. No active
build/probe processes remain.


## Latest OS increment: left/right shortcut modifiers, 14 October 2026

Installed SHA `6dc3ad54a59563adc30daf55bee14a93cccd7ae657fc8d2721f5f42a12360711`;
.previous SHA `c576f86c4fc969b263afa6d2c31820fa2d43066a464378dba24004d5dbf15bdd`.
Final native editor proof matches release/installed SHA. Actual packet acceptance
records test-binary and keyboard source hashes; current keyboard source matches.
Installation preserved2,388 state/plugin/pack files; no user runtime restart/input.
Native screenshot reviewed. Proof target/sided-hotkeys/install.json. Goal remains
active and this turn was progress, with no blockers/subagents/commits/pushes.

Auditing layouts found a concrete unsupported original feature: side-specific
modifiers. REA0x14059d3b0 branches on KeyModifiers0x10000 to select either generic
4-entry or sided8-entry table. Extracted tables0x1415a1f38/0x1415a1f60 and
GetKeyState0x14059da90 prove low summary bits1/2/4/8, left summary<<4, right<<8.
Generic mode ignores captured side bits. Evidence ../evidence/sided-hotkeys/;
REA original target remains OPEN/HOT. Do not close/reimport. Some exploratory
interior addresses resolved;0x14059d150 invalid, no need to retry it. Tool results
are large: print normalized_result only, and never rg a minified evidence JSON line.

system_keyboard now supports right/both modifiers and modifier-only chords,
separates modifier flags0x10fff from keypad/OEM identity, and avoids adding Left
Shift to Backtab when Right Shift already selected. Explicit legacy booleans must
agree with effective modifiers. Generic order preserved; sided flags use existing
ownership/reverse release rather than resetting external keyboard state.
Hotkeys editor exposes Choose modifier sides and Off/Left/Right/Both for each
family. Changing main key preserves sides; switching to generic collapses sides,
reenabling initializes enabled modifiers left; Clear clears all. Applies to shared
Hotkeys form (Hotkey/Switch/dial/custom Text paste). No profile schema migration.

12 keyboard Rust tests pass plus one intentionally gated private-desktop fixture;
15 System worker tests pass;20 Fields tests pass; frontend typecheck/build and
strict all-target Clippy pass. Native WebKit fixture imports Right Alt, selects both
Ctrl sides and Q, preserves unknown chord/root settings, saves/restarts correctly.
It executes no shortcuts. Existing focused GTK clipboard and real Konsole terminal
paste suite passes after parser changes. Test-only backend uses actual imported
chord decoder and Keyboard event writer into an owned file; EIS relay verifies exact
private KWin bus PID before forwarding. Never real /dev/uinput or user windows.

New tests/sided_hotkeys_interop.py runs private KWin for US/German/Norwegian with
kxkbrc config and XKB_DEFAULT_LAYOUT; owned Qt records actual scans, symbols, text
and modifiers. Left/right/both Ctrl+C, Right Shift+A, release cleanup pass. German
RightAlt+Q and NorwegianRightAlt+2 produce @. USRightAlt+Q produces q with Alt.
This is positive AltGr acceptance, not full layout parity. Source/report hashes
are in target/sided-hotkeys/proof.json; native proof/screenshots in native/.

The same tests demonstrate the next concrete OS gap: physical Y key emits Z under
German layout. Current imported_hotkey returns fixed evdev positions and has no
active-layout translation. The original Windows key backend0x14059d210 uses mapped
virtual keys/scan fallback, with layout-aware MapVirtualKey functions. Need plan
and implement logical active-layout behavior without silently breaking deliberate
physical shortcuts, modifier ownership, FIFO/cancellation or saved records. Reuse
existing public keyboard portal (system_typing.rs) where suitable, or prove another
backend; do not assume GDK focus-local state is current global compositor state.
Physically held external modifiers and Caps/Num Lock acceptance also remain open.
Other compositor backends and original OS action-graph MIME clipboard remain gaps.
Keep user priority OS actions; device acceptance user-owned and backgrounds/plugin
platform work deferred. Full goal is not complete. Distribution archives older.


## Latest OS increment: normal Close requests, 14 October 2026

Installed SHA `c576f86c4fc969b263afa6d2c31820fa2d43066a464378dba24004d5dbf15bdd`;
.previous SHA `4c58bd705d2ef8ade985bb148c010c7c91a6ad69f812c9e48736b66738b23303`.
Exact final release matches private-desktop and native-editor proof hashes.
Installation preserved2,388 state/plugin/pack files. Running app was not restarted;
save, full Quit and reopen loads this update. Native screenshot inspected with the
Close behavior and matching controls visible. Reports: target/system-close/.

Full parity goal remains active, OS priority unchanged; physical-device acceptance
belongs to user, backgrounds/screensavers and foreign-platform plugins deferred.
This turn made progress; no blocker. No commits/pushes/subagents/messages to other
chats or user-app close tests. REA target remains OPEN/HOT; do not reimport/close it.

Original KA_Close is a normal WM_CLOSE request unless forceQuit is true. Loader
0x14038dfa0, execute0x14038dc20, inverse flag assembly0x14038dd96, manager0x1407b0020,
backend0x1407bdb00. Normal one-option path uses type0/1000ms; force type3/100ms.
The backend's default fallback vector is not used by KA_Close. No matching process
is successful no-op. Native evidence exported to ../evidence/system-close/.

New system_close.rs routes Close through the application worker. New assignments
and native imports default linuxCloseMethod windows. Existing saved absent-method
records retain automatic: close GUI windows, SIGTERM only after successful empty
window inventory. Linux-tagged imports/export clones explicitly preserve automatic.
Explicit terminate bypasses compositor; forceQuit uses SIGKILL. Desktop failures
never escalate. Matching uses same-user exact exe plus optional literal
linuxMatchArgs prefix, pinned identities, post-inventory executable/argv recheck,
and captured window UUID/PID pairs. Normal/dialog windows are included. GUI veto
or stale window IDs never trigger SIGTERM. Found matching GUI also protects helpers.

Open Application held Close shares this path. Fixed a real test finding: manual
exec+args previously matched every process of the same interpreter. Manual args
now identify processes for activation and held close; desktop launchers retain only
fixed Exec argument prefix, while extra user arguments remain launch-only. UI hint
explains this distinction and tolerates malformed imported source values.

Renamed own text_mode.rs to action_defaults.rs and added Close import/export rules.
Updated library/export references and docs. Existing sessions are not transformed.
Unknown payloads/settings remain intact. Old unmarked Linux archives remain
indistinguishable from native archives, so native import defaults apply.

Passed3 process,2 application,1 close,3 default,4 text-import,15 export (including
original installer corpus),15 System action Rust tests. Strict all-target Clippy
and frontend typecheck/build pass;22 focused UI tests pass. Final binary private
KWin acceptance covers real Qt normal/dialog close events and veto, accepted normal
exit, helper protection, argument isolation, held Close, explicit SIGTERM/SIGKILL,
desktop error without signal fallback, no-match success, legacy automatic headless
behavior. Existing Open Application --kwin suite runs inside the same private
desktop and passes activation/no duplicate launch, hold timing/none, page cancellation
and restart. Existing System next host suite also passes. No user windows, USB or
real clipboard/keyboard input used.

Native editor checks all three Close modes, force preserving dormant method,
argument scope, unknown Future payload and restart, without action execution.
Fixture initially edited before external settings reached React and between partial
save responses; fixed by waiting for rendered settings and completed clean Save
state. Do not weaken settings-preservation assertions. ETXTBSY in concurrent copied
executable unit fixture is narrowly retried only during fixture spawn; production
launch behavior unchanged.

Remaining OS work: alternate keyboard layouts/modifier states, other compositor
backends, launcher wrappers/runtime executable changes and richer desktop matching,
and original action-graph system clipboard MIME interchange. Application-specific
save dialogs and physical-device behavior remain user acceptance. Do not invent
speculative command conveniences instead of auditing remaining original behaviors.
The self-executable canonicalize guard can fail in an old running process after
its installed binary is atomically replaced; full restart resolves that existing
limitation. Distribution archives remain older; no repackaging in this increment.


## Latest OS compatibility increment: legacy Text defaults, 14 October 2026

Installed SHA `4c58bd705d2ef8ade985bb148c010c7c91a6ad69f812c9e48736b66738b23303`;
.previous SHA `0805f9af3212da21c469449bdd30a7439389651b5c374d5ff7bc8600ee31d72e`.
Exact binary matches both final actual-host and native editor reports. Installation
preserved2,388 state/plugin/pack files; no real app restart or live keyboard permission
request. Native screenshot inspected. Proof: target/text-defaults/install.json.
Final native proof includes invalidModePreservedAndIdentified=true, distinguishing
it from the earlier pre-UI-build proof. The final UI suite has46 passing tests and
its separate tsc --noEmit check passed. No release rebuild is needed for subsequent
test-only changes. Existing App global typing Stop was also verified outside the
Text inspector. Next practical OS audit: compare original Close graceful-window
semantics with the current Linux SIGTERM path before changing behavior.

Previous turn was progress. This turn fixes missing Text-mode interpretation at
new import/export boundaries, preserving all existing saved-session data. Full
parity goal remains active, with OS priority and user-owned physical acceptance.

New text_mode.rs applies native nonempty-text => typing, empty/missing => paste on
new profile/shared-action imports. A package OSType Linux marker keeps missing
modes in Paste for older Linux archives. Explicit flags, including invalid values,
are untouched. Walk only recognized container action trees, max8 nesting and the
existing3/512 child limits; never traverse arbitrary plugin metadata. prepare_bundle
normalizes cloned action records/settings after retaining original source files.
This path is not used to restore saved sessions. No migration flag or persistent
schema change is introduced.

Export materializes effective Linux Paste defaults on cloned raw action trees,
including unhydrated nested actions on inactive pages. Explicit imported typing
stays true. The stored library/settings are not changed. Source member bytes and
unknown/out-of-layout data remain intact. Ambiguous old unmarked Linux exports
cannot reliably be distinguished from native files; native defaults apply there,
with mode review documented. Future exports are explicit. Missing pastedText now
means empty string for Enter-only actions; explicit null/non-string remains invalid.

Native fields show non-boolean modes as Unsupported saved mode, aria-invalid with
linked explanation, preserving their values until a user explicitly chooses a mode.
Fixed an old TypingAccess test's partial-Slot type assertion that was preventing
new UI builds. The release now includes the current nullable-settings guard/global
Stop UI. Added global Stop binding test. Existing chooser remount test now waits for
its commit button to become visible/enabled before clicking; no product behavior
was weakened. All final typecheck/build results were inspected, not inferred from
stale logs.

Passed6 Text-mode tests,15 export tests including both optional original installer
artifact tests,28 transfer,15 System actions,46 relevant UI tests, full typecheck/build
and strict all-target Clippy. The original roundtrip test now verifies only explicit
Paste additions for the old in-memory runtime fixture, then compares all other raw
fields/assets exactly; unsupported raw controls are not exempted. Fresh native
import semantics are independently covered by fixtures and actual-host tests.
Initial integration fixture incorrectly used XL ID20GAT9901; corrected to Plus ID
20GBD9901 rather than weakening the app's model guard. An opaque test fixture now
supplies its ActionID so unrelated normal export ID creation doesn't obscure the
mode-preservation assertion.

Actual release host test covers plain/Windows/macOS/Linux profiles, known nested
and hidden actions, opaque payloads, invalid explicit modes, source/asset bytes,
shared actions, old stored settings unchanged across export/restart and explicit
portable output. Native editor test checks imported typing vs existing paste,
unsupported-mode UI without coercion, and no permission request. Neither fixture
executes an action or opens USB/uinput. Reports target/text-defaults/. Screenshot
review and installation details follow in the install report.

Next OS work: audit the remaining concrete OS rows, particularly hotkey behavior
under alternate layouts/modifier states and other portal backends. The legacy mode
rules are now defined; don't invent origin for unmarked old archives. Original
action-graph OS clipboard exchange remains separate from verified text clipboard.
REA target remains OPEN/HOT; native defaults evidence is in ../evidence/text-typing/.
No commits/pushes/subagents or real-app restart this turn.


## Latest OS increment: clipboard-free Unicode typing, 14 October 2026

Previous turn was progress through focused-app acceptance. This turn implements and
installs explicit Text isTypingMode=true through the public RemoteDesktop portal.
Full goal stays active. User keeps physical validation; other priorities unchanged.

Installed SHA `0805f9af3212da21c469449bdd30a7439389651b5c374d5ff7bc8600ee31d72e`;
.previous SHA `2c74586848da13c9baa6b2b04d901bb8cb669db195e866b5c81bdb88c79eb5c2`.
Exact binary matches three acceptance reports under target/text-typing/: proof.json,
native/native.json, os-regression/interop.json. install.json records2,388 unchanged
state/plugin/pack files. No real app restart or live desktop permission request.
No commits/pushes/subagents. TEXT_TYPING.md has the complete contract and boundaries.

Key discovery: absence of an EIS text device did not rule out Unicode typing. The
public portal NotifyKeyboardKeysym route worked in private KWin6.7.5/GTK/Konsole.
Production uses only public CreateSession/SelectDevices(keyboard only)/Start, keysym
notifications and Close. No internal KWin API, permission-store writes, clipboard
access, screen/pointer capture, persistent token or new Cargo dependency in product.
Explicit Enable is once per app session; imported/loading/saving text never requests
permission. Setup sends no text. Restart returns to disabled even with mode=true saved.

system_typing.rs owns a cancellable zbus connection on its own Tokio thread. Bounded
job channel, generation-checked state, explicit requester/session cleanup, Closed
signal revocation, max120sec permission wait and bounded notification/close calls.
Response match rules are restricted to this connection's request namespace. Public
session_handle arrived as a string here; both Str and ObjectPath variants are handled.
Cancelling permission closes the real dialog, and a subsequent setup works. Phase
stopping persists until in-flight key release/session cleanup completes. Shutdown
checks the flag before the select loop to avoid a consumed-notification join hang.

Type plan validates all text before submission, normalizes CRLF/CR to Return, maps
Unicode/Tab/Enter, rejects other control chars/NUL, retains1MiB bound. Custom Hotkey
is ignored in typing mode and preserved in settings. Main System worker waits for
typing completion so queued keyboard actions stay FIFO; global Stop bypasses that
queue. Held owned shortcuts block typing. Overflowing only Type/PrepareTyping jobs
rejects them without permanently cancelling the keyboard; lost releases retain the
existing cancel/release-all behavior. Stop and host cancel invalidate the portal
session early. Initial unpaced test exposed a large downstream text backlog after
shutdown;5ms per-character pacing fixed the GTK/Konsole acceptance. Already-delivered
input cannot be recalled; do not claim instantaneous rollback in arbitrary clients.

UI Text mode selector + TypingAccess controls in root/nested editors, outside readonly
configuration fieldsets. Header Stop remains accessible after selection changes.
Test press is disabled for typing actions/containers to avoid sending Enter back
into the editor button. Existing fields/unknown/custom-shortcut data preserved.
Legacy egui editor now directs typing setup to the main editor. No app state schema
migration. Settings lacking isTypingMode intentionally retain previous Linux Paste
behavior for now, so existing profiles weren't silently switched to permission mode.

Final tests:1 keysyms test,14 System worker tests including typing-queue overflow,
52 focused UI tests, typecheck/build, strict all-target Clippy. Release private-portal
suite proves Unicode Latin/Greek/CJK/emoji/combining, Tab/CRLF/CR/Enter, clipboard
sentinel preservation, no typing before permission/setup, FIFO, control-char preflight,
external backend Session.Close revocation, mid-text Stop, actual permission-dialog
cancel and recovery, real Konsole direct typing, shutdown and restart. The private
PermissionStore process's XDG_DATA_HOME is verified BEFORE test-only authorization.
No real uinput/USB or user desktop input/permissions touched. Native UI two-phase
save/restart proof and screenshot inspected; no OS actions executed there. Existing
command/clipboard/environment OS suite passes on the exact same final binary.

REA remains OPEN/HOT on supplied executable SHA2963df27b13f97e5736e3f931348d89d2f693109f3cb9dc3c9899300e35ea9e3.
Private evidence ../evidence/text-typing/{native-analysis.json,bool-default-analysis.json,
ka-text-vtables.json}. KA_Text loader394bf0/serializer395100; execute3956b0 dispatches
false to clipboard and true to Windows text manager, normalizing CRLF/CR. Manager
59d700 builds Unicode INPUT records and calls SendInput. Helper1b9ed0 via1b8380 returns
param3 when JSON key missing, confirming loader's !text.isEmpty() missing-mode default.
No original app executed. Avoid broad ESD.*Text regex: case-insensitive Text also
matches Context and can return huge RTTI data. Always filter/limit stored tool results
before printing. Session annotations/database have not been closed or reimported.

Next OS compatibility work: reconcile native missing-isTypingMode import defaults
with existing Deckforge sessions without changing existing behavior or raw unrelated
data. Native nonempty legacy text defaults to typing, while old Linux saved records
without the flag currently paste. Consider new-import inference plus explicit old
session preservation, backed by fixtures/portable export provenance, before editing.
Other open boundaries: arbitrary modifiers/layouts/portal backends, original action-
graph OS MIME exchange, remaining full feature matrix. Do not replace these with
speculative command conveniences or declare full parity complete.


## Latest OS acceptance: focused clipboard, 14 October 2026

Previous goal turn was progress. This turn adds real focused-application acceptance,
not a production behavior change. Installed binary stays SHA
`2c74586848da13c9baa6b2b04d901bb8cb669db195e866b5c81bdb88c79eb5c2`, verified live.
No install/restart/state edits this turn. Goal remains active with OS priority;
physical device/uinput acceptance is user-owned. No commits/pushes/subagents.

Added ignored/gated Rust tests in src/system_actions/focused_clipboard_test.rs,
compiled via test-only module in system_actions.rs. Real Worker/plan/keyboard ownership
and input_event writer execute using Keyboard::with_test_writer, never /dev/uinput.
tests/focused_clipboard_interop.py starts private virtual KWin/bus/runtime/config/data,
GTK TextView and then actual Konsole with an owned Python stdin receiver. C++ bridge
checks the KWin service PID equals the compositor it started and forwards only valid
EV_KEY/EV_SYN frames to the private EIS keyboard. GTK commands/state use private
atomic files; terminal input is read as data, never shell commands. Both Rust tests
refuse missing/private-environment gates; normal tests skip them. No user desktop input.

Passed actual focused Copy/Cut/Paste, multiline Unicode Text+Enter, copy-only no keys,
Konsole CtrlShiftV paste and imported custom Text CtrlShiftV+Enter.34 key events observed.
GTK checks focus/active state and exact document/clipboard text. Konsole verifies
real TTY and two exact Unicode input lines. Report target/focused-clipboard/acceptance/
proof.json records test-binary/source hashes, not a false release/uinput claim. Strict
all-target Clippy passes; no runtime changes justify rebuild/install. OS_ACTIONS.md,
SYSTEM_ACTIONS_NEXT.md and FEATURE_PARITY.md updated. Source test binary built with:
`cargo test clipboard_on_private_wayland --no-run --message-format=json`, artifact
path selected from the compiler-artifact entry with profile.test=true. Then run
`python tests/focused_clipboard_interop.py --test-binary <that executable>`.

Evidence changed next action: installed KWin6.7.5/libei1.6.0/GTK3.24.52/Qt6.12.0.
Old KDE fake-input interface absent. Direct private KWin EIS connects; keyboard present,
no usable text device was offered. libei1.6 header has text_utf8/keysym APIs; upstream
KWin master conditionally offers TEXT, but this does not prove runtime support here.
Direct clipboard-free Unicode typing remains unimplemented. Probes under target/
focused-clipboard/probe* are throwaway, not product code. Initial private PID guard
using /proc/environ could not read KWin data; replaced by authoritative private-bus
service PID equality against the exact Popen child. C++ needs -fPIC for local Qt.

Next OS parity work: investigate original Text typing contract and a supported Linux
provider, including whether portal/keymap-based typing is available for the current
compositor; do not infer support from headers or a synthetic server alone. Original
action-graph OS MIME exchange also remains open, distinct from proven OS text clipboard.
Avoid further speculative command conveniences. REA native target remains OPEN/HOT.
User's real application/settings and full feature-parity objective are preserved.


## Latest OS increment: command environment, 14 October 2026

Previous goal turn was progress. This turn installs per-command environment rows,
literal values, empty/unset entries and custom PATH, for background and terminal
commands. Goal remains active; keep OS focus, user-owned physical validation and
deferred backgrounds/screensavers/platform-specific plugins. No real app restart.

Installed SHA `2c74586848da13c9baa6b2b04d901bb8cb669db195e866b5c81bdb88c79eb5c2`;
.previous SHA `877d0f14470fe439fb321c5c6666cc834641cac6f5994050c4481b88fdfe44e3`.
Exact OS-tested binary installed with2,388 unchanged state/plugin/pack files. Proof
is target/command-environment/install.json. No commits/pushes/new chats/subagents.

system_command::Config parses settings.environment rows {name,value,unset}. Missing
list inherits unchanged. Names ASCII identifier, unique, <=128 chars; <=64 rows and
64KiB total; values preserve Unicode/whitespace/newlines/dollars with no expansion.
Unknown row metadata stays in raw settings; inactive values remain when Unset is on.
Background Command applies env/env_remove only to the child. Shared find_program_in_path
keeps original behavior for other System actions. Target PATH override resolves
absolute search entries; unset uses /usr/bin:/bin for resolution then removes PATH;
empty disables lookup. Home working-directory default still belongs to the host.

Terminal GUI gets no overrides. Encoded target payload applies /usr/bin/env changes
before target exec. A discovered env ambiguity for executable paths containing '='
is handled by /usr/bin/nice -n0 -- as a zero-adjustment exec wrapper in that case only.
This avoids another shell rewriting override values. Both literal values and a real
Konsole launch using an '=' custom-PATH program are proven. Target QT_QPA_PLATFORM
was deliberately invalid while Konsole retained its inherited working backend; a
following command proved the host environment unchanged. No global env mutation.

CommandEnvironment.tsx adds expandable rows in existing Fields, supports Add/Remove,
multiline values and Unset with retained disabled value. Unsupported imported formats
remain unchanged until explicit replacement with an empty list. UI notes ordinary
profile/export storage. Native save/restart/export preserves rows. Screenshot reviewed.

Passed13 command tests including capture regressions and4 env checks,13 System action
tests,2 env UI +16 Fields tests, typecheck/build and strict all-target Clippy. Final
exact binary passed expanded tests/os_actions_interop.py in private virtual KWin/bus.
Native tests/native_command_environment_interop.py passed forms/restart/profile export
before the backend-only '=' fix; frontend is unchanged. Initial native fixture used
wrong command name profile_export, corrected to existing export_profile. Proofs in
target/command-environment/. Existing no-USB/no-user-clipboard evidence boundaries hold.
OS_ACTIONS.md and FEATURE_PARITY.md updated. No remaining env work is required for this
subset; interactive stdin and other terminal/compositor acceptance remain open.

Next: return to core OS clipboard/keyboard behavior, especially focused-application
copy/cut/paste and Text paste acceptance using isolated clients. Direct Unicode typing
and original action-graph OS MIME interoperability remain open; inspect existing evidence
before choosing an implementation. Avoid adding further speculative command conveniences
instead of closing original OS behavior gaps. REA native target stays open/hot.


## Latest OS increment: nested command results, 14 October 2026

Previous goal turn was progress. This turn installs nested Run command result/Stop/
Copy controls in Sequence, reused through Multi Action, Switch, Trigger and Key Logic.
The broad goal stays active, with OS priority and user-owned hardware acceptance.

Installed SHA `877d0f14470fe439fb321c5c6666cc834641cac6f5994050c4481b88fdfe44e3`;
.previous SHA `7c962792925039bf38e30768e418e00b1bb0ca2d3e448d1ece2f747320e68c79`.
Proof target/nested-commands/install.json: exact native-tested binary,2,388 unchanged
state/plugin/pack files, no real-app restart. Save/full Quit/reopen loads the update.

Sequence.tsx reuses CommandOutput outside its readonly edit fieldset. Saved entries
match runtime positions with UUID/ActionID checks. Dirty containers require a unique
stable ID in both draft and runtime; otherwise controls hide with save/revert guidance.
This avoids stopping a different same-UUID sibling after a legacy unsaved reorder.
Saved duplicate-ID rows get unique React keys; stable unique IDs keep normal keys.
Controller cancel/copy validates the current nested slot through existing slot_any.
Native command_output already validates device/context/run ID. No new persistence.

19 UI tests passed:6 new SequenceCommands,10 existing Sequence,3 CommandOutput.
Typecheck/build and all-target strict Clippy pass. Exact release native fixture
`tests/native_nested_commands_interop.py` passed execution/Stop/result preview in
Multi Action, Switch, Trigger, and Key Logic -> Multi Action, plus wrong-device guards.
Screenshot reviewed. Test uses harmless owned sleep commands, simulation, no USB or
clipboard writes. Prior capture/clipboard/process tests reused unchanged. Initial
fixture failure was incorrect flat Multi Action Actions data; corrected to the real
Actions[].Actions[] contract. A nullable child TS guard was corrected before release.
OS_ACTIONS.md and FEATURE_PARITY.md reflect the resolved nested UI gap.

Next OS work: configurable command environment, then focused clipboard shortcuts
or original action-graph clipboard interoperability. Existing capture limits and
terminal semantics are below. REA target remains open/hot. No commits or pushes.


## Latest OS increment: captured command output, 14 October 2026

Prior goal turn was progress: OS clipboard and command actions were installed.
This turn extends Run command with captured stdout/stderr, output-to-clipboard,
per-run status, Stop and timeout. Full parity remains active with the user's OS
priority; physical validation is theirs and backgrounds/screensavers/plugins stay
lower priority. No commits/pushes/other-chat messages. No real app restart.

Installed SHA-256: `7c962792925039bf38e30768e418e00b1bb0ca2d3e448d1ece2f747320e68c79`.
Previous `.previous` is `6dc56d049ce089e97b24020175b13ad9be431a1d0e01214ee51fc1997b9697c3`.
Install proof target/command-capture/install.json confirms exact tested binary and
2,388 unchanged session/plugin-data/pack files. Save/full Quit/reopen loads it.

system_command/capture.rs uses nonblocking owned stdout/stderr pipes drained by
the existing System worker. No new capture threads. Cap8 active,16 result records,
1MiB stdout/64KiB stderr,64KiB drain per stream per tick. Discard excess while
continuing to drain so the process cannot deadlock on a full pipe. Running records
cannot be evicted. Distinct contexts/run UUIDs guard cancellation, preview/copy and
late responses. One captured run per action; all command starts reject overlap
with its active capture. Successful discarded-output launches forget old results.

Captured commands get a private process group,1–3600sec timeout/default30, and Stop.
Kill only before reaping the direct child, so the group identifier cannot be reused.
A wait error stops trusting ownership. Completion waits for EOF or500ms after direct
child exit; a descendant retaining a pipe fails without changing clipboard. Manager
Drop stops live captures before waiting for HTTP workers, with detached reaping.
Discard-output and terminal launches retain previous outlive-host behavior. Shell
processes that create a separate session are outside the owned process group.

New action defaults output=show; saved settings without output still mean discard.
Terminal mode keeps saved capture options dormant. Clipboard mode copies only exact,
complete successful UTF-8 stdout without NUL; empty output empties clipboard. Failure,
Stop, timeout, binary/NUL or oversized stdout leaves clipboard alone. Stderr truncation
can coexist with complete copyable stdout. Result status records process completion;
a subsequent clipboard error is reported in its message. Manual Copy uses the same
validated retained stdout. Output is runtime-only, not in session/profile or logs.

Snapshots add slot.command_run metadata only. Native command_output fetches <=16KiB
per stream with device/context/run validation. command_cancel/command_copy_output
reuse Controller commands and worker FIFO, no history. CommandOutput.tsx shows state,
Stop/Show/Copy; modal uses escaped text and a portal outside the editor form. Context/
run changes invalidate pending fetches; viewing/closing retains unsaved drafts.
Top-level slots have result UI. Nested commands execute/capture but their result
controls in Sequence remain to implement. OS_ACTIONS.md and feature ledger updated.

Verification:9 command tests pass for literal argv/terminal transport, streams,
overflow, invalid output, cancellation, timeout, inherited pipes, retention and
shutdown;3 output-viewer tests pass;16 Fields tests pass including dormant capture
settings across terminal toggles. Typecheck/build and strict all-target Clippy pass.
Native tests/native_command_capture_interop.py passed Stop, output controls, escaped
preview, separate stderr, stale IDs and unsaved draft. Screenshot reviewed. This
native UI proof predates only the shutdown ordering change; frontend unchanged.
Final exact installed binary passed tests/os_actions_interop.py in private virtual
KWin/session bus/runtime: independent GTK clipboard, command/terminal execution,
success/empty output copying, failed/invalid/timeout/Stop clipboard preservation,
output not in session/activity log, actual captured child stopped on host shutdown,
and restart clears results while retaining settings. Proof target/command-capture/.
No USB, real clipboard or focused-user keyboard shortcuts touched.

Next: finish command-result controls inside sequences/Action Trigger/Key Logic,
then continue OS workflows such as configurable command environment and focused
clipboard shortcuts. Original action-graph OS MIME exchange remains separate/open.
Do not re-run unchanged broad suites or restart the real app unnecessarily. Preserve
source/install state. REA native target remains open/hot and was not used this turn.


## Latest increment: Linux OS actions and action-file chooser, 14 October 2026

User steering: prioritize OS integration, especially clipboard and terminal commands.
The user handles device validation. Defer background/screensaver polish and deal
with Windows/macOS-only plugin issues when needed. Full parity remains active;
no measured percentage exists. OS_ACTIONS.md records behavior and remaining scope.

Installed/tested SHA-256:
`6dc56d049ce089e97b24020175b13ad9be431a1d0e01214ee51fc1997b9697c3`.
Previous installed build is `5e1478654ebafae3d3eba0e69b0548fa73289d5f4422984a44fec9f73c4434ba`.
The installer preserved 2,388 tracked state/plugin-data/icon-pack files. No restart
of the user's running app; Save, full Quit and reopen loads the installed build.
Installation proof: target/os-actions/install.json. No commits or pushes this turn.

New `system_clipboard.rs`: own UUID com.deckforge.system.clipboard, operations
copy_text/copy/cut/paste and terminal Ctrl+Shift copy/paste. Copy text preserves
Unicode/whitespace and supports empty content without uinput. Shared arboard owner
with existing Text paste; failures discard the handle for retry. Other operations
reuse Chord/keyboard ownership. OS clipboard differs from internal action graphs.

New `system_command.rs`: own UUID com.deckforge.system.command. Program mode uses
literal split argv; explicit shell mode uses /bin/sh. Absolute working folder or
home default. Async execution reuses the existing worker/child limit and failure
reports. Terminal executable/prefix configurable, default Konsole --separate
--hold -e. Actual Konsole expands $ENV in supplied argv, found by the first fixture
failure and corroborated in upstream source. Fixed with a bounded base64 transport
of a shell-quoted cd/exec payload through /bin/sh and /usr/bin/base64. Hostile quotes,
newlines, dollars and substitution strings now pass unchanged. No temp scripts.
Commands outlive host shutdown. Output viewer, output-to-clipboard, cancellation/
timeouts and environment editor remain open; other terminal launchers unverified.

Forms use existing SettingsFields controls; inactive mode and unknown fields survive.
41 focused frontend tests passed, typecheck/build passed, 3 command + 1 clipboard
planning tests passed, 13 existing System worker tests passed, strict all-target
Clippy passed. Native OS form edit/restart proof is target/os-actions/native/; this
UI test preceded the terminal-only backend fix, so its binary hash differs. The
UI inputs are unchanged and the final exact binary passed actual OS acceptance.
`tests/os_actions_interop.py` runs a private virtual KWin/session bus/runtime, no
DISPLAY fallback. Independent GTK reads exact Unicode and empty clipboard text;
actual program/shell/Konsole execution checks release ownership, working folder,
TTY, literal args, pipeline/redirection, responsiveness, exit7 and settings restart.
Proof target/os-actions/interop.json matches installed binary. No real clipboard,
USB or focused-user shortcuts touched. Shortcut/application acceptance is user's.

Also completed the pending multi-root action-file chooser. shared_action.rs inspects
bounded roots and hashes original contents; desktop_action_file.rs owns one pending
choice. Explicit root selection keeps its referenced folder tree and existing
transaction/target guards. Shared bridge routes both cold/warm files through the
same manager; main no longer handles cold native files through legacy dispatch.
Choice/query retained across native view recreation; cancellation is inert; stale
source and destination fail. Single-root remains direct. Final exact release passed
five native phases including folder/media, Undo/Redo, clipboard, source mutation,
and restart after deleting source files. Proof target/action-choice/native/. Existing
warm GIO/cold profile file-open regression passed before the independent OS additions.
Previous transfer28/history17 and chooser tests were reused, with the current 41 UI
checks covering the final forms and file chooser. One pending-test nullability error
was fixed so frontend typecheck passes. Both native screenshots visually inspected.

REA evidence saved as ../evidence/action-choice/native-analysis.json; target remains
OPEN/HOT. Import lambda0x140329b50 picks the first stash from vector3bfc50/3c2ef0;
lambda329f30 routes one stash to canvas3a79d0 or clipboard. Original first-root order
is unproven. Linux chooser is a deliberate extension, not vendor batch placement.
ACTION_SHARING.md and FEATURE_PARITY.md corrected accordingly. General action-graph
OS MIME sharing remains distinct and open. No Ghidra reimport/close needed.

Next OS work: command output capture/copy and process feedback/cancellation, or
focused desktop clipboard shortcuts. Preserve the user's existing runtime/settings;
continue isolated OS acceptance, leaving physical-device validation to the user.


## Latest full-parity increment: live icon library refresh, 14 October 2026

Installed/tested SHA-256:
`5e1478654ebafae3d3eba0e69b0548fa73289d5f4422984a44fec9f73c4434ba`.
Previous turn delivered pack management; this turn removed manual Reload for
ordinary local changes. Full parity remains active. ICON_PACKS.md is current.

New icon_pack_watch.rs owns a nonblocking inotify fd, drained by the existing
native desktop bridge worker; no extra thread or icon-byte polling. Watches cover
state parent for late icon-packs creation, library root, active pack subdirectories,
visibility directories and archive transaction metadata. Ignore reads, lock-file
traffic and unrelated state/profile/appearance-cache writes. Watch directories
before enumerating children; compare dev/inode to retarget atomic replacements.
Observe MODIFY and CLOSE_WRITE, so an open writer can invalidate too. Bursts have
100ms quiet/1s max coalescing,4096 directory cap,16×32KiB drain cap per tick. Overflow
or exhausted read budget recreates the inotify instance, not merely its map:
otherwise a lost IN_IGNORED could retain a dead kernel watch. Observer errors retry
with fresh watches after5s. Ordinary deleted/replaced-directory races are skipped;
observed symlink targets aren't watched. Native snapshots add icon_library epoch/
error. Closing bridge releases the fd/watches. Legacy HTTP/editor doesn't own this
observer and remains outside this native acceptance.

New useIconCatalog.ts serializes automatic reads, defers while management is busy,
coalesces revision changes, drops older replies and retries transient read failures
without discarding the last catalog. Manual reads can supersede older reads.
Cleanup unsubscribes/cancels timers; observer/read failures surface with Reload
fallback. IconLibrary preserves searches and valid selected IDs, repairs a removed
selection to All packs, and retains pending review payloads. A changed target
marks review stale and disables Apply instead of updating approval silently.

Passed4 watcher tests: actual late creation, nested writes/open writer, visibility,
ignored reads/profile writes, atomic replacement retargeting, removal/recovery
records, symlink exclusion, notification bounds and overflow that models a lost
kernel watch-removal event.29 frontend tests (library5,hook2,multi-device22) cover
coalescing, busy retry, old replies and stale review/search. Strict all-target
Clippy, frontend/release builds, Python syntax and whitespace checks pass.

New native_icon_pack_watch_interop.py keeps real WebKit's global library open while
Python invokes the actual CLI in a separate process, exchanges directories with
renameat2, edits metadata/SVG, removes/installs packs and atomically changes
visibility. It verifies7 observed revisions with no Reload, preserved search,
held stale remove review/disabled Apply, repaired selection, refreshed colors and
unchanged profile graph. Test-owned export files are orchestration markers, not
user work. No USB. Screenshot checked. Exact proof:
 target/pack-watch/native/native.json. Existing native management/pending-draft/
restore/restart regression passes on the exact binary in
 target/pack-watch/management-regression/. No original Stream Deck runtime used.

Linux behavior checked against https://man7.org/linux/man-pages/man7/inotify.7.html.
Network-remote writes, mmap writes and mount-over-watch changes can lack events;
Reload is fallback, not a claim of universal notification support. Directory
limits, resource errors and adversarial filesystem races remain explicit.
No new REA investigation was needed; the native Ghidra session remains OPEN/HOT.

Installed exact tested release;2 real state/plugin JSON files and2386 original
pack files unchanged. Real catalog6 packs/2361 icons, no errors. .previous is9f27ba65.
Install proof: target/pack-watch/install.json. Real app is now PID1446881, started
18:49:24; /proc executable hash9f27ba65 confirms the previous management build is
running. This restart was not performed by the agent. Full Quit/reopen activates
the latest watcher build; the agent left the running instance untouched. No distribution archive, commits,
pushes, agents, other-chat messages or memory edits.

Next: Marketplace pack handoff, background/screensaver libraries, pack ordering/
full Key Creator composition, update-on-open review, OS clipboard and multi-root
sharing, remaining plugin/device/Smart/history acceptance. Full IN-04 and overall
parity remain incomplete; do not shrink the active goal to the delivered subset.

## Latest full-parity increment: icon-pack management, 14 October 2026

Installed/tested SHA-256:
`9f27ba6582e8452679efd1cbfacd39586ef504e50dc7ba55e2347c2c1532cca3`.
Previous turn delivered desktop package opening; this turn added global management,
visibility, replacement and recovery. Full parity remains active.

Sidebar Manage icon packs opens the library without needing an assigned action;
its image cards are browse-only. Appearance opens the same component with a
captured selection callback. Hide/Show persists per ID; hidden packs remain
searchable and Show hidden exposes management. Pinned packs cannot be removed;
pinned without canhide cannot hide. Update stages a file for version/count review,
then Apply restages and checks both source content digest and installed filesystem
revision. Remove has a named review and archives the pack. Archived versions show
operation/time, restore review, and newest-first order using nanosecond record
ordering. Replacing/restoring over a current pack retains its predecessor too.

Selected assets now copy immediately into existing appearance-assets/icons/hash/
basename storage. Save remains the graph commit. Thus a pending draft stays usable
after pack remove/update, and saved SVG/export bytes remain independent of packs.
Cancelled selection files are deduplicated but not garbage-collected. No new asset
store. Native thumbnail/asset requests carry pack revision; component keys include
revision so replacement refreshes imagery. Icon library search Enter and all
buttons are prevented from submitting an outer action form.

New icon_pack/management.rs owns visibility/review/apply/remove/recovery. Managed
operations use an owner-private, nonblocking flock on .deckforge.lock. No host
mutex during pack IO. Existing atomic plugin_update::exchange helper is reused
(public to crate; error wording generalized), with no plugin runtime changes.
Private staging/recovery is explicitly700; records/files600. Existing TempDir
permission defaults initially failed the archive privacy gate, caught by tests.
transaction.json is flushed before move/exchange and records old identity/content
plus staged identity. Inode checks recognize committed predecessors vs uncommitted
candidates; restore rechecks full digest. Filesystem revision uses root identity
and ordered file metadata, not a claimed adversarial atomic content snapshot.
No fallible operation between exchange and TempDir retention. No power-loss claim.
Visibility file: icon-packs/preferences/visibility/hidden.json. Corrupt visibility
or recovery metadata yields catalog errors while retaining active pack browsing;
mutations still refuse unreadable preferences. Backups are retained under hidden
.deckforge-icons-* directories, never auto-deleted.

Original Key Creator JS/CSS confirms no-uninstall display:none for pinned packs,
locked visibility for pinned&&!canhide, confirmation for uninstall and hidden
packs included during search. Static snippets/hashes are in
 ../evidence/icon-pack-management/observations.json. One-module REA JavaScript
analysis parsed syntax but exhausted its semantic worker heap; coverage is partial,
not a complete reconstruction. Its extracted source is a subset. No vendor code
executed. Mixed evidence bundle162 records at
 ../evidence/icon-pack-management/rea-bundle.json. Native Ghidra session remains
OPEN/HOT; no cold re-import was performed. A memory search for TempDir/icon packs
found no relevant entries and none were used.

Passed8 generated icon-pack/management tests plus explicit six-original-pack
byte-preservation test;8 plugin update transaction regressions;37 frontend tests
(library4,appearance8,app picker3,multi-device22); strict all-target Clippy,
frontend/release builds, syntax/whitespace checks. Management tests cover stale
source/target, pinned/hide rules, pending bytes, remove/restore, locks and
interrupted exchange layouts with fresh reads (not actual killed-process/power-loss
acceptance). New tests/native_icon_pack_management_interop.py passes3 phases:
pending icon selected then pack removed before Save; reviewed replacement API
with blue thumbnail, old-version restore UI/red thumbnail and preserved visibility;
restart global management from an empty selected key, archives and independent
visibility, exact original SVG export. Removal/restore controls are real native
UI; update file-picker dispatch is covered by frontend tests and actual staging/
apply API is native-tested. Synthetic fixture races were fixed by awaiting enabled
controls after hide; no product conflict bypass. Screenshots visually checked.
Proof: target/pack-management/native/native.json. Original pack selection/Save/
Undo/restart/export test also passes in target/pack-management/library-regression/.

Installed exact tested release;2 real state/plugin JSON files and2386 pack files
unchanged. Real catalog6 packs/2361 icons; original pinned/canhide flags verified.
No real visibility/removal/replacement changes were applied. Only operational
library lock may be created by readback. .previous isf9189d94. Install proof:
 target/pack-management/install.json. Running real app remains untouched; full
Quit/reopen loads cumulative changes. No distribution archive, commits, pushes,
agents, other-chat messages or memory edits.

Next gaps: Marketplace pack handoff, background/screensaver libraries, pack
ordering/full Key Creator composition, update-on-open review and external-change
catalog auto-refresh (Reload is available). Continue core OS clipboard/multi-root
sharing and remaining plugin/device/Smart/history acceptance. Full IN-04 and
full parity are not complete; physical and original-app acceptance remain open.

## Latest full-parity increment: plugin/icon-pack desktop opening, 14 October 2026

Installed/tested SHA-256:
`f9189d94677b05d936ed3b746eccc82e18a676f3c9ea0961fdb0f8a4f14705e5`.
Previous turn installed the icon library; this turn extended desktop file opening
and drops to packages. Full parity remains active.

file_open::Kind now includes Plugin and IconPack with case-insensitive extensions.
Local regular-file/URI restrictions apply to all4 types; decoded/canonical paths
also reject control characters, including encoded newlines. Controller dispatch
moved from transfer/sharing.rs to host/file_open.rs. Action/profile work remains
scoped to the captured device; plugin files call existing Controller::command
install_plugin, and packs call Controller::icon_packs install outside host mutex.
Package targets are global and never replace a canvas control. Existing plugin
runtime/platform validation and icon pack no-overwrite behavior remain. Success
text directs unsupported runtimes to Plugins, and packs to Appearance library.
Duplicates fail; update-on-open review is still missing. The action clipboard
helper visibility widened only to crate::host for the dispatcher move.

Native drop payload and frontend union accept plugin/icon_pack; hover highlights
only action targets. Packages dropped on dirty/readonly controls route through
open_file and preserve drafts. A rejected plugin install now preserves history
when plugin count did not change; valid/partially-published installs still clear
incompatible history. Other existing barrier rules unchanged.

MIME XML/desktop installer advertise application/x-streamdeck-plugin and
application/x-streamdeck-iconpack alongside action/profile types. Existing default
handlers preserved; only missing handlers become Deckforge. URI scheme handler
remains deckforge-2.desktop. Actual installed desktop entry advertises all4 types.

Passed3 path/host-dispatch tests (including bad plugin preserving history and pack
not changing assignments/session),1 native-drop normalizer test,14 instance tests,
21 frontend multi-device/drop tests,4 isolated GIO MIME detections including mixed
case and default-preservation mock, strict all-target Clippy, frontend/release
builds, Python syntax and whitespace checks. Initial compile/test-only issues were
private helper visibility after module move and misnamed frontend fixture helper;
fixed before acceptance. No new reference reverse engineering needed.

New tests/native_package_open_interop.py passes6 cases: original Counter plugin
and original Color Logo pack each opened warm through gio launch, cold through
--open, and through synthetic native drops. Warm cases prove same owner PID and
hidden-window reopening with retained unsaved draft. Drops over a dirty control
retain the action. Duplicate/bad packages are rejected without graph/history
changes; duplicate opening preserves owned Counter PID. Original plugin bytes
match installed copy. Source filenames contain spaces/%/#. Native screenshot
visually checked. No USB; only fixture app/plugin processes run.
Proof: target/package-open/native/native.json, logs/captures. The original native
action/profile file-open+draft regression also passes in
 target/package-open/file-open-regression/. MIME proof: target/package-open/mime.json.

Exact tested binary installed;2 real session/plugin JSON files and2386 existing
icon-pack files unchanged. .previous isb2a04de0. New plugin/iconpack defaults now
deckforge.desktop; previous action/profile defaults and URI handler retained.
Install/default before-after proof: target/package-open/install.json. Running
real app was not restarted; full Quit/reopen loads cumulative changes. No real
plugin installation this turn, only private tests. No distribution archive,
commits, pushes, agents, other-chat messages or memory edits; REA remains OPEN/HOT.

Next gaps: update-on-open review, pack update/removal/hide controls, Marketplace
pack handoff, background/screensaver libraries, OS clipboard and multi-root action
sharing, remaining plugin/device/Smart/history acceptance. Physical OS drag remains
unverified; synthetic native notifications are not that claim. Keep full goal active.

## Latest full-parity increment: native icon-pack library, 14 October 2026

Installed/tested SHA-256:
`b2a04de060dc6a3d53b52899c0b34210a0ff0f8cf546f758a7c68af7c9e8dbfb`.
Previous turn delivered Undo/Redo; this turn delivered the icon-pack workflow.
Full parity remains active. docs/ICON_PACKS.md and IN-04 describe current scope.

Appearance -> Icon library now imports .streamDeckIconPack ZIPs or .sdIconPack
folders, lists packs, searches name/tag/path, pages60 matches and lazy-loads PNG
thumbnails. Checkerboard supports black/white artwork. Selection captures original
state/base/onEdit callback and produces an appearance draft; Save owns the exact
original image bytes and existing Undo/Redo applies. Buttons explicitly type=button
so import/cancel never submit an outer pending action form. Native picker itself
not automated; frontend tests cover import dispatch/cancellation/refresh.

New src/icon_pack.rs implements load/install/catalog/asset/thumbnail and CLI
 icon-pack inspect|install|list. Native Controller::icon_packs captures state and
reference under mutex then performs pack IO outside it. Bridge icon_packs thumbnail
shares four-in-flight queue with action/application icons. New IconLibrary.tsx
reuses Modal/Field, keeping native profile/device ownership in Appearance callback.
No executable code is loaded from packs. read_archive_entries was extracted from
package.rs; plugin-specific UUID/protected-file validation remains in its existing
wrapper. Common ZIP duplicate/path/type/size/file-directory checks stay intact.
Regular-file checks now reject FIFO sources without blocking. Safe folder reads
reuse anchored no-follow package file opens. Private staging and no-replace rename;
root700/files600 with executable bits cleared. Unknown source bytes retained.
Pack ID is the folder stem; a manifest UUID extra field is opaque, not a new rule.

Actual installer Key Creator member is
 ../evidence/elgato-7.6/raw/flsy_lZh6qrewVZPcqeNQmr2lhuQjI,
SHA b576095daf14fa35cf13f266938ea066c73ababa5093ba44980ffa3403e09251.
It contains6 packs /2361 image files: default black845, default white845,
legacy219 (214 metadata entries +5 unlisted images), logo black159,color134,
white159. Unlisted files use filename labels. Actual black/white logo icons.json
have UTF-8 BOMs; first real-corpus test exposed this. Metadata/plain manifest
readers accept BOMs without changing original files. Original manifests require
Author/Name/Icon/Version; description/other fields remain preserved.

REA source contracts: folder ID1401abfd0; duplicate-refusing install1401ad120;
manifest parser140346780/140345ee0; optional icons.json140396e60; array metadata
1403469e0, fields140346220. Named catch thunksd03780/d038f0 were only exception
handlers, not primary parsers. Evidence exported160 records at
 ../evidence/icon-packs/rea-bundle.json (REA still OPEN/HOT). observations.json has
source/manifest/metadata hashes, exact counts/BOMs and unlisted names. No vendor
execution. Standalone Marketplace envelope variants not proven by folder corpus.

Passed:3 generated icon-pack tests; explicit original-six-pack install and every
file byte comparison;8 common package tests plus original Layouts archive test;
13 frontend tests (library2,appearance8,app picker3); TypeScript/build/release,
strict all-target Clippy, Python syntax and whitespace checks. Native
 tests/native_icon_pack_interop.py has3 phases: import original Color pack through
native bridge and tag-search/render SVG in library; choose/Save/Undo/Redo/export;
restart after deleting both source and managed pack, then export exact original
SVG from owned artwork. All phases pass, screenshots visually checked. No USB.
Proof: target/icon-packs/native/native.json and log/captures.

Installed exact tested binary;2 real state/plugin JSON files unchanged;
.previous is5c8b69bf. Then imported all6 original packs into the real user's
 ~/.local/share/deckforge/icon-packs using the new inert CLI, comparing every file
byte against original extraction. Final real catalog6 packs/2361 icons,0 errors;
roots700 and no executable files verified. No existing packs were overwritten.
Original license files retained; assets remain local, not embedded in binary or
published. Install/pack proof: target/icon-packs/install.json. Running real app
still PID1182755, untouched; full Quit/reopen loads cumulative updates.
No distribution repackaging, commits, pushes, agents, other-chat messages or memory
edits. Existing broad worktree preserved.

Next pack gaps: update/removal/hide management, Marketplace pack handoff,
.streamDeckIconPack/plugin associations, background/screensaver catalogs and
full Key Creator composition. Physical/protected standalone pack acceptance is
still open. Also continue core matrix: OS clipboard, multi-root action sharing,
remaining plugin/device/Smart/history acceptance. Do not mark overall complete.

## Latest full-parity increment: native Undo/Redo, 14 October 2026

Installed/tested SHA-256:
`5c8b69bf5967ccb310a08985d0028f85ae8004e542331d0f09a7924a2213cb7b`.
Previous turn completed the pure patch engine; this turn integrated host history,
UI and native acceptance. Full parity remains active. docs/UNDO_REDO.md is current.

History module is now compiled through host.rs. The standalone
 tests/history_patch.rs inclusion was removed; its6 engine tests now run under
host::history, alongside11 host tests (17 total). History records action edits,
nested operations, transfers, page/profile operations, Smart configuration,
explicit desktop profile import, appearance/crop and PI settings/resources.
One action Save has a unique history_group across all requests. Clipboard/input/
plugin runtime/global/mixer/device effects are not replayed. Session history has
50 entries and32MiB serialized bound, labels, revision tokens and redo invalidation;
no-op edits preserve redo. Identity/model and device/plugin config changes clear
incompatible history. Full restart clears history, not the resulting saved graph.

Graph contains profiles, per-scope Smart rules and plugin bundle references.
Navigation/cursors are conditionally restored and invalid references repaired;
current canvas selection remains. Patches preserve unrelated newer fields and
keyed members. Structural removal accepts the same context/id/ActionID even after
normal plugin updates and rebases redo to retain current payload. Unkeyed/ambiguous
arrays conflict conservatively. Container children/known raw Actions branches
normalize by branch address privately, then restore before deserialization.
Synthetic history_raw_branches exists only on serialized Slot history objects;
opaque native Actions objects are preserved, never guessed or persisted altered.

Restore validates all device projections and persists graph/navigation/rules
before lifecycle events. Initial failure rolls back graph/rules/nav/slots and
leaves history/held inputs untouched. At durable commit history advances; later
refresh errors explicitly report saved state. Only affected scopes refresh.
Existing contexts receive settings/resources notifications; title/style events
use each edited state, including non-visible states. Smart rule changes invalidate
only affected scope observations. A real host test exposed lazy resources
None->empty-map on refresh breaking redo; opposite patches now rebase onto actual
postrefresh graph under host mutex. Pending/history sources extend
retained_asset_sources; live_asset_sources excludes history to avoid recursively
retaining evicted entries forever.

App buttons sit beside page tabs; Ctrl+Z/Ctrl+Shift+Z/Ctrl+Y operate outside text
fields. Dirty live action/advanced-text drafts, dialogs and busy work guard undo.
Snapshot history.contexts lists live action IDs, so orphan drafts do not block
restoring a deleted action; resurrected dirty drafts remain protected. No new
selection overwrite. Generic Save requests now carry history_group (one expected
frontend fixture updated accordingly).

Passed17 history tests;25 transfer,16 appearance,1 crop,3 backgrounds,3 inspector
and14 Smart regressions;22 frontend tests; frontend build and release build;
strict all-target Clippy; Python syntax and whitespace checks. Native fixture
 tests/native_history_interop.py uses unchanged Counter sample8cc82bad, bundle
ed811db4. It proves assignment undo/redo with current plugin payload, settings undo
preserving count4, grouped title+pastedText Save, controls/shortcut handlers,
dirty/text guards, restart-persisted graph and empty restarted session history.
Native key events are app-owned synthetic handler checks, not physical keyboard
acceptance. No USB/process launch beyond owned sample and app. Screenshot checked.
Final exact proof: target/editor-history/native/native.json. Earlier failed native
attempts were fixture startup-key assumptions, sending redo while still busy,
and using text instead of the original pastedText settings key; all corrected.

Exact tested release installed;2 real state/plugin JSON files unchanged; .previous
is4b2e774f. Running real app untouched (PID1182755 last rechecked before this pass);
full Quit/reopen loads cumulative updates. Install proof:
 target/editor-history/install.json. No new distribution archive, commits, pushes,
agents, other-chat messages or memory edits. REA stays OPEN/HOT; undo evidence
remains the compact scan below, with no claimed native Windows undo contract.

Next: complete broader parity matrix: OS clipboard interoperability, multi-root
action sharing, icon/profile packs and remaining plugin/device gaps. History still
needs physical/long-running acceptance, legacy ambiguous-record behavior review
and fault injection after commit. Do not infer full UI-04 or overall completion
from these tests. Non-KDE focus, sidebar/device artwork and vendor archive
acceptance also remain open.

## In progress: editor undo/redo foundation, 14 October 2026

Previous turn made concrete progress (installed application icons). This turn
started the next missing core workflow, undo/redo. Full goal remains active.
Do not pivot back to optional polish before completing this integration.

New src/host/history/patch.rs implements reversible field changes. Object maps
recurse only changed fields; arrays use unique context/id/ActionID identities and
separate ordering, otherwise remain atomic. Conflicts cannot mutate input or
overwrite unrelated newer plugin data. No whole-session restore. Six independent
tests pass, including60 generated undo/redo edits, nested insertion/deletion,
ActionID reorder with newer plugin state, ambiguous IDs and null vs missing.
Strict cargo clippy --test history_patch -- -D warnings passes. Logs under
target/editor-history/. tests/history_patch.rs includes the engine directly;
there is NO host module declaration or UI connection yet. A temporary empty
history.rs stub was removed, so production code is unchanged this turn.

docs/UNDO_REDO.md records the remaining integration gates and key design hazards.
Read it next. Especially: structural deletion of a newly created action must
handle normal plugin updates sensibly and retain current payload for redo;
generic exact comparison alone would make assignment undo unusable. Group one
editor Save across its settings/appearance calls. Protect pending/history-owned
media through retained_asset_sources; persist before lifecycle updates; keep
history stacks consistent on postcommit refresh failure; notify settings and
resources for surviving contexts. Cross-device edits must undo atomically.

Useful seams: host::apply_control/apply_control_local; Controller::command special
appearance path; Controller::appearance_command in appearance.rs;
Controller::image_crop in image_cropper.rs; import_profile called directly from
desktop file opening/startup; transfer::publish_transfer already stages graph
and persists before refreshing multiple devices. commit_profile_change skips
refresh for unchanged active profile/page and therefore cannot directly publish
arbitrary undo page-content edits without adaptation. Navigation is swapped
with_device/with_scope; device_records() captures it per stable scope. Current
Slot serialization includes settings/raw/states/background/feedback/appearances
but skips render caches/event coordinates. Rehydration restores child metadata.
Existing settings saves emit didReceiveSettings and notify inspectors; refresh
alone only emits lifecycle changes for changed visible contexts.

REA string scan (undo|redo) did not establish a general undo contract. One native
Auto Exit reset tooltip says it cannot be undone; other short matches unrelated.
Large embedded HTML/base64 false matches were omitted from the compact summary.
Evidence: ../evidence/editor-history/string-scan.json, ev_5ef2df06b57ba30c30eaa81ed0c8911e51690dda4710bd0c94e45190c50511e8.
REA remains OPEN/HOT, subject2963df27. No need to repeat that scan.

No new build/install: undo is not user-facing yet. Installed hash stays
4b2e774f369696b0dfde52028d94aed041b59727ab7a94551ea3a49ecf9afc9a.
No real app restart, USB, settings changes, commits, pushes, agents, other-chat
messages or memory edits. Continue implementation; do not mark undo or full
parity complete based on the pure engine tests.

## Latest full-parity increment: installed application icons, 14 October 2026

Installed/tested SHA-256:
`4b2e774f369696b0dfde52028d94aed041b59727ab7a94551ea3a49ecf9afc9a`.
Previous turn made concrete progress; full parity stays active.

Open Application and Smart Profiles now share ApplicationPicker.tsx: searchable
radio rows with icons, desktop IDs,40 results then Show more, bounded scrolling,
keyboard selection, empty state and letter fallback. Search covers name/ID/path/
executable. Icon requests start on intersection; late replies cannot replace a
new application's artwork. Open Application also shows its chosen launcher icon.
Smart selected rows resolve against stored binding identity/name; recent process
identities remain textual because they may not identify one installed launcher.

system_app::icon_path resolves only a visible GIO installed application and uses
GTK's theme lookup (or declared FileIcon). Called in the Wry IPC handler on the
native UI thread; only the PathBuf/result crosses to Job::ApplicationIcon on the
existing bounded worker. system_app::icon_png reuses action_icons' regular-file,
2MiB input/decode bounds and external-SVG restrictions. Theme symlinks resolve
before the existing containment checks. No new dependency/cache/launcher process.
bridge.ts shares the existing four-in-flight icon queue across action_icon and
application_icon; method participates in deduplication key. Only PNG data URIs
render. Missing/unreadable/unsupported icons retain labelled fallbacks.

Passed:24 focused frontend tests (Smart1,multi-device18,bridge2,picker3), frontend
build and final TypeScript check, cargo check, strict all-target Clippy, release
build, Python syntax and whitespace checks. Native Open Application test now has
3 phases: SVG file icon/search/selection/arguments/held setting Save; restart then
hicolor themed app selection in Smart Profiles; second restart proves selected
Smart radio/icon and disabled routing retained. Test-owned .desktop/theme files;
no apps launched, no USB, no real settings changed. Both screenshots visually
checked. Initial native wait was on an offscreen icon (correctly lazy); fixture
now scrolls its row into view. jsdom needed CSS.escape for user-event radio keys.
Final proof: target/application-icons/native/native.json and captures.

Installed exact native-tested binary;2 real state/plugin JSON files unchanged;
.previous isbc06417e. Running real app untouched; full Quit/reopen loads updates.
Install proof: target/application-icons/install.json. No distribution archive,
commits, pushes, agents, other-chat messages or memory edits. REA stays OPEN/HOT.

Remaining: sidebar app icons, device/running-state artwork, legacy XPM decoding,
non-KDE focus, original duplicate ordering, official-app archive acceptance and
physical acceptance. Broader parity matrix still includes undo, multi-root
sharing, packs and remaining plugins/devices. Keep the full goal active.

## Latest full-parity increment: Linux Smart binding archives, 14 October 2026

Installed/tested SHA-256:
`bc06417e1203765bdf32893bc666ab58c03e485203e427d9862c5240f7b93e3f`.
Previous goal turn made concrete progress; full parity remains active.

Profile export now writes an optional Deckforge/SmartProfile.json within the
profile root (plain and wrapped paths supported). Version1 contains binding
kind/value/name only. This is explicitly a Linux extension, not recovered vendor
metadata. Native AppIdentifier and unrelated source bytes remain intact. Export
removes retained source metadata when the user has cleared the binding. Exact
Linux identities travel; executable paths are not translated between machines.

Explicit host import reads/validates the bounded16KiB metadata before staging a
source, then commits profile/navigation/routing before lifecycle events. Malformed,
oversized, unknown-field and unsupported-version metadata fail visibly before
publication. New profile IDs receive the binding. Destination enable/default/
existing bindings stay intact; fresh state remains disabled. Inactive layouts
retain the rule without changing active controls. Failed persistence restores
graph/rules and removes only the uncommitted source. Postcommit refresh failures
retain their source. Plugin-bundled auto-imports do not install associations.

src/host/smart_profiles/archive.rs owns the format. Binding validation is shared
with settings. export_profile adds/removes metadata after normal file assembly;
write_archive still validates the completed archive before replacing output.
host::import_profile now uses commit_profile_change. That helper skips lifecycle
refresh when active profile/page are unchanged (inactive-model import); its
callers add profiles or change navigation, not existing page contents.

Passed:14 Smart tests including4 archive tests;13 export tests plus2 ignored
installer-artifact tests explicitly run;5 library tests; strict all-target Clippy;
release build; Python syntax and whitespace checks. Frontend unchanged, so prior
build/tests reused. Native copy test expanded to4 phases: duplicate/device copy,
restart, delete original session/image then cold desktop-open into fresh state,
restart/re-export. Binding/destination preferences and exact cropped image pass.
Native file-open/draft regression also passes. Reports and visually inspected
captures: target/smart-archive/native/ and target/smart-archive/file-open/.
An initial fixture selected the wrong simulated device because it passed an
explicit model while restoring multi-device state; saved-state phases now omit
that override. Final native.json is acceptance, not the earlier failed attempt.

Exact tested binary installed,2 real state/plugin JSON files unchanged; rollback
.previous is47566065. Running real app remains PID1182755 (last checked previous
increment); not restarted. Save + full Quit/reopen loads updates. Install report:
target/smart-archive/install.json. No USB/personal rule changes, distribution
repackaging, commits, pushes, agents, other-chat messages or memory edits.
REA remains OPEN/HOT; this format work reused already established vendor contracts.

Next Smart gaps: application icons, non-KDE focus backends, exact native duplicate
priority and physical acceptance. Official Windows/macOS acceptance of the Linux
archive extension remains unverified. Broader matrix still includes undo,
multi-root sharing, packs and remaining plugins/devices. Keep full goal active.

## Latest full-parity increment: Smart bindings in profile copies, 14 October 2026

Installed/tested SHA-256:
`47566065549fd95d0528f09325b2327893e347fc6a23c74994e45784c089fb38`.
Full parity remains active. Same-device Duplicate and Copy to device now carry an
independent Linux Smart binding. Destination enable/default/existing bindings
stay intact, including default-off for a new scope. Copy still activates on the
destination while retaining the source editor device and same-focus manual
override. Imported AppIdentifier metadata stays unchanged. Archive portability
of Linux associations remains open.

Host::commit_profile_change in library.rs shares transaction publication with
Smart automatic selection: validate and save graph/navigation/routing before
lifecycle refresh; restore all on persistence failure. A refresh failure reports
that the change was already saved. publish_profile_copy is shared by duplicate
and device_pool copy. No new framework or persistence format. Native copy dialog
explains binding and destination-preference behavior.

Passed:10 Smart tests (including independent rules, cross-device defaults/manual
activation and held-action-safe rollback),5 library tests,5 device_pool tests,
19 frontend Smart/multi-device tests, strict all-target Clippy, frontend/release
builds and whitespace/Python syntax checks. tests/native_smart_copy_interop.py
uses real duplicate/copy dialogs and private simulated devices; verifies restart,
independent rules and cropped artwork exported after deleting its original source.
Acceptance: target/smart-copy/native/native.json; screenshots visually inspected.
Initial native failure was test JSON property-order comparison, corrected to
compare binding fields. No product defect hidden by the correction.

Exact native-tested binary installed;2 real state/plugin JSON files unchanged;
.previous is Smart build2aa5e4e9. Running real app was not restarted. Save + full
Quit/reopen loads the update. Install proof: target/smart-copy/install.json.
No USB, personal rule changes, new distribution archive, commits, pushes, agents,
other-chat messages or memory edits. REA remains OPEN/HOT.

Next: Linux binding archive portability, application icons, non-KDE focus,
original duplicate-priority fidelity and physical acceptance; broader matrix
still includes undo, multi-root sharing, packs and remaining plugins/devices.

## Latest full-parity increment: KDE Smart Profiles, 14 October 2026

Full parity remains active. Smart Profiles are now connected to the native editor
and installed for KDE Plasma6, with real KDE Wayland acceptance on simulated
hardware. Profile options -> Smart Profiles opens per-device rules, optional
fallback, installed/recent application choices and Advanced identity matching.
Rules are off by default; no personal bindings were configured. Existing imported
AppIdentifier values remain intact. A unique native "*" marker is suggested as
the initial fallback. Linux rules remain private local preferences.

New src/host/smart_profiles.rs owns Config/Binding and runtime routing. Saved/Host
smart_profiles maps are keyed by stable device scope (not mutable serial/name).
Only current-device, compatible-layout profiles can activate; inactive-layout
bindings remain stored. Sidebar order wins multiple matches, with a UI warning
for exact duplicates. Native matching-list ordering is still unverified. A manual
selection stays until observed application identity changes; PID alone is ignored.
Layout changes reevaluate. Errors hold the current profile. Automatic selection
saves the replacement graph before lifecycle changes and rolls back on failure;
page/folder cursors are retained. Forget-device removes/restores rules alongside
its transaction. Config saves use an expected baseline and captured device owner.

The editor pause guard is atomic: hidden0, visible1, toolkit-minimized2, quitting3.
KWin reports own-window minimized state to handle Wayland correctly. Visible editor
or any plugin inspector pauses routing. Native Window show/restore holds immediately;
hidden/minimized routing is observed on the250ms host loop. Observer is lazy for
enabled rules or explicit dialog preview. Preview ends on actual hide/close.
Stopped workers retire without blocking input and are joined at shutdown.

Focus worker now uses a deterministic script name derived from canonical state
path under the session lock. A new owner unloads only that name, then replaces a
mode600 .smart-profile-focus.js file; normal exit removes script/file. Actual
SIGKILL/restart recovery of an owned simulated host passes. Current-user UTF-8
executable matching normalizes Linux's deleted-image annotation only if nlink=0;
a real filename ending in that suffix is preserved. Recent metadata stays in
memory, with no titles/content. Non-KDE focus remains unsupported.

A live fallback failure exposed an existing window bug: after Hide, KWin still
reported the supposedly closed test host as foreground. GTK destruction had been
queued after its loop stopped. GDK Display.flush after dropping the native view
now delivers destruction before background sleep. Real fallback then passed.
Historical failure-focus/state JSON under target/smart-profiles/native records
that diagnosis; only summary.json is current acceptance. Smart dialog footer
clipping was fixed; advanced fields are collapsed for a shorter normal workflow.

Installed/tested SHA-256:
`2aa5e4e93156a2c8095e3e505a010ce49d218a8dfe275b4b924ae101e02e6732`.
Exact current native-tested binary installed;2 real session/plugin JSON files
unchanged; .previous contains the file-drop buildab768783. Running real app remains
untouched, so Save + full Quit/reopen is required. Report: target/smart-profiles/install.json.

Passed:7 routing/persistence/ownership/cursor/model tests,2 focus receiver/kernel
identity tests,5 window-state tests,4 forget-device regressions,19 frontend
Smart/Profile ownership tests, strict all-target Clippy, frontend/release builds
and whitespace/syntax checks. tests/smart_profiles_interop.py configures real
WebKit, focuses an owned GTK fixture, proves visible pause, real minimize and hide
routing, manual override, fallback, restart, SIGKILL recovery and script/file
cleanup. Final summary/capture: target/smart-profiles/native/. Settings screenshot
visually checked. No USB; only test-owned windows/processes controlled.

Native file-open/draft regression passed in
 target/smart-profiles/file-open-regression/ before the final inactive-layout
binding-preservation adjustment; file/lifecycle code was unchanged afterward.
No new distribution archive generated. docs/SMART_PROFILES.md and PR-08 updated
with supported scope and remaining gaps. Existing system_app catalog now includes
desktop ID and declared StartupWMClass; installed choices prefer the declaration.
Native UI state retains Smart drafts across hide/show; successful saves clear the
matching retained draft even if the initiating WebView has gone away.

REA remains OPEN/HOT; last smart-profiles bundle142 records. Native parser/writer
0x1403d75b0/0x1403dc3a0, default/duplicate UI0x14029a670; original guide and binary
both suspend switches while editing. These are not Windows runtime acceptance.

Next: application icons and Linux binding export/copy behavior, exact native
priority, non-KDE focus backends and physical acceptance remain Smart gaps. Also
continue broader matrix: multi-root sharing, pack handling, undo and remaining
plugins/devices. Keep the full goal active. All existing work preserved; no
commits, pushes, other chats, agents or memory edits. A repeated-bug memory search
found only unrelated GPU/KWin freeze notes; none were used.

## Earlier foundation: Smart Profiles focus observer, 14 October 2026

Full parity remains active. Previous file-drop turn was progress. This turn starts
PR-08 rather than treating editing refinements as the whole goal. Smart Profiles
are NOT available yet: only the read-only focus observer and diagnostics are
implemented. No installation or automatic profile switching was performed.
Installed binary remains `ab7687835d5e7d3468677970aba63be97cd5a5077fe7a0346215efadb6f97e5c`.
Current source/release diagnostic build is
`1b5ee532c7be6421801b8a7dcd43cee3d178634db09345e0e0dafb24dec7e0e8`.

New src/focus_monitor.rs subscribes to actual KWin windowActivated and metadata
signals, reports the initial active window, and keeps32 recent app records in
memory. Data is PID, desktop ID, window class and current-user /proc/PID/exe;
no titles/content. Private DBus reports require a random nonce and bounded fields.
Bad owned reports set an error, untrusted nonce reports do not alter state.
Session calls/initial report bound2s; owner change causes reconnect. Graceful
Drop unloads the uniquely named temporary script. Snapshot reports unexpected
thread termination. Error snapshots can retain last-known focus: future routing
MUST check error before acting. Abrupt-death recovery is NOT implemented; add a
per-state owned-script lease/recovery before enabling this as a background service.

Main has hidden read-only focus-probe --seconds1..30 [--events]. It explicitly
starts this observer and emits JSON/JSONL; ordinary app startup does not create
it. No host/profiles/USB are involved. FocusProbe currently joins normally on its
bounded duration; forced signal termination is not the verified cleanup path.

Passed: focus receiver/validation/recent-list unit test, strict all-target Clippy,
release build, syntax and whitespace checks. Actual KDE Wayland probe received
foreground metadata and isScriptLoaded returnedfalse after Drop. Current desktop
is KDE/wayland. Desktop ID was empty for the foreground ChatGPT app while class
Chatgpt and executable /usr/lib/chatgpt/ChatGPT were available: bindings cannot
assume every window exposes desktop ID. Initial probe: target/smart-profiles/focus-probe.json.

New tests/focus_monitor_interop.py builds a short-lived owned GTK window, activates
ONLY its still-live PID through a temporary KWin test script, observes real focus
arrival/executable and departure, verifies both scripts unloaded, and tests a
missing private bus address failing closed. Final current-build run passes.
Reports: target/smart-profiles/focus-native/{summary.json,events.jsonl,observer.log}.
No profiles or real user state changed, no USB; the separate fixture changes focus
to its own window. The observer itself never activates windows.

Native evidence: AppExecutable SHA2963df27b13f97e5736e3f931348d89d2f693109f3cb9dc3c9899300e35ea9e3.
0x1403d75b0 reads optional AppIdentifier;0x1403dc3a0 serializes it.
0x14029a670 identifies AppIdentifier="*" as default profile and compares the
current profile with the first matching UUID for duplicate warnings. Underlying
matching-list order still unresolved; do not claim a specific ordering yet.
0x14165f390 says switching applies when the app window is closed. Official Elgato
Smart Profiles guides also require editor minimized/closed to prevent edits being
interrupted. Links/evidence in docs/SMART_PROFILES.md. REA remains OPEN/HOT; bundle
../evidence/smart-profiles/rea-bundle.json142 records. Runtime symbol lookup for
GetForegroundWindow was unresolved; an empty string search was not absence proof.

Next is the actual switching engine + native settings UI, not completion:
- Add per-device config/bindings/default choice to Saved/Host/persist/snapshot;
  Host constructors are near2896 and3505. Keep imported AppIdentifier raw values
  intact and require explicit Linux desktop-ID/class/executable mappings.
- Route via with_device + select_profile, preserving device ownership, page/folder
  cursors, profile geometry and saved drafts. Avoid reasserting manual selection
  while the same application remains focused. Handle errors without fallback.
- Suspend while editor visible; minimized needs native Window::is_minimized()
  (Tao returnsbool) alongside Window hidden state. Worker refresh can report it.
  Consider open owned inspectors as editing. Headless/legacy behavior needs scope.
- Start observer only when configured/previewed; use host monitor interval250ms.
  Worker Drop joins, so take/drop retired workers outside host mutex (existing
  expired-update spawn_blocking pattern near3177) to avoid blocking input.
- Add captured-device/profile settings dialog using existing application_catalog
  and recent observed IDs; catalog currently has name, desktop path, executable,
  but no desktop ID. Test actual focus-driven profile changes before installing.

Other full-parity gaps and non-KDE focus backends remain open. Existing changes
preserved; no commits, pushes, other chats, agents or memory edits. Goal stays active.

## Latest full-parity increment: native file-drop routing, 14 October 2026

Full parity remains active. The main WebKit view now registers Wry's native file
DragDropEvent handler. A single action file dropped over a canvas key/dial/Infobar
imports into that control. Outside the canvas it loads the clipboard; profile
files import through the existing profile path. Hover outlines targets and Leave
clears it. Unsupported/multiple files are explicitly rejected, with no partial
import or default file navigation. Plugin inspector views are unchanged.

New src/desktop_file_drop.rs normalizes absolute bounded UTF-8 paths and GTK
widget-logical coordinates using WebKit page zoom (not display scale factor).
The Wry0.57 GTK implementation was inspected locally: its drag_motion/drop signal
coordinates are forwarded directly. Events carry a window generation and old
ones are ignored. No filesystem reads occur on hover.

New frontend/src/fileDrop.ts handles native notifications and DOM hit-testing via
data-drop-controller/index. Repeated motion within one control avoids redundant
state updates. App captures device/profile/page/target context, blocks readonly
or dirty targets, modal dialogs and concurrent edits, and reuses slot_import's
transaction. Profile/background drops call open_file with the captured device;
Controller::open_desktop_file_on exposes the existing operation for that scope.
Internal HTML action/slot drop handlers remain in place.

Installed/tested SHA-256:
`ab7687835d5e7d3468677970aba63be97cd5a5077fe7a0346215efadb6f97e5c`.
Exact native-UI-tested binary installed;2 real session/plugin JSON files unchanged;
.previous is the desktop-file-open build. Running real app untouched. Full restart
loads this update. Report: target/file-drop/install.json. File associations remain
Deckforge for action/profile types; URI default deckforge-2.desktop preserved.

Passed: Rust native event/path/zoom test;17 frontend multi-device/drop tests;
TypeScript/frontend and release builds, strict all-target Clippy, Python syntax
and whitespace checks. New tests/native_file_drop_interop.py drives the real
WebKit UI and host with SYNTHETIC native notifications and actual archive files:
hit-testing, hover/leave, target import without clipboard changes, unsaved target
rejection, bad/multiple files, modal blocking, background clipboard, profile
import, draft retention and restart after deleting the source files all pass.
Reports/captures: target/file-drop/native/; final screenshot visually inspected.
No USB or physical pointer injection. Actual OS/file-manager drag gesture and
compositor/DPI acceptance are NOT automated or claimed. Manual acceptance remains
open; do not mark UI-04 complete based on this test.

FILE_OPEN.md and FEATURE_PARITY.md updated with that evidence boundary. No new
REA queries this turn; REA remains OPEN/HOT, last file-open bundle134 records.
The distribution tar at target/file-open remains the prior file-opening milestone;
no new distribution archive was generated for this UI increment.

Next: multi-root sharing, plugin/asset-pack file handling, system clipboard,
undo and the broader matrix. Physical drop, original-app and hardware acceptance
remain open. Existing changes preserved; no commits, pushes, other chats or
agents. Keep the full goal active.

## Latest full-parity increment: desktop action/profile file opening, 14 October 2026

Full parity remains active. The desktop launcher now accepts local paths and
file:// URIs for .streamDeckAction and .streamDeckProfile. Actions load into the
clipboard, leaving existing assignments/profile/drafts alone until paste; profiles
use the existing importer. Files reopen the current process/window through private
IPC; cold launch also works. Each queued file result has a unique UI notice/error
so a prior transient message cannot conceal an import failure.

New src/file_open.rs validates local regular files, allowed extensions, encoded
paths and limits; remote schemes/hosts, queries/fragments/control characters are
rejected. Main accepts a bare URI/path or desktop --open, preserves plugin URI
routing, and requires the native editor. instance.rs adds FileMessage and an
optional file callback while keeping existing window/deep-link APIs. The native
callback only queues work; the existing64-job editor worker parses it. IPC's
one-second response means accepted/queued, not completed. Worker starts before
publishing the endpoint. No GUI wait occurs inside the IPC callback.

Shared-action staging now feeds either a destination paste or the clipboard.
Standalone encoder actions can be opened while a Mini is selected; folder cells
still must fit the staging geometry. Clipboard-only source archives carry private
ownership and are cleaned on replacement/clear and after successful shutdown
save; pasted graph references retain their archive. Invalid files retain the
previous clipboard. Source files are never modified. Generic archive errors no
longer incorrectly call an action file a .streamDeckProfile ZIP.

assets/deckforge-mime.xml declares action/profile ZIP subtypes. Installer writes
MIME data before rebuilding desktop caches, advertises both types and preserves
existing defaults. Distribution builder includes the XML. Installed MIME detection
and defaults were verified with GIO/xdg-mime: both new types resolve to
Deckforge; existing streamdeck URI default remains deckforge-2.desktop.

Installed/tested SHA-256:
`1ce902946cc32d7ea4f618d54ff6f120c87ddd58a3e0abfbabf59aeaa4d1b53c`.
Exact native-tested binary and distribution contents verified.2 real session/plugin
JSON files unchanged, rollback .previous retained, running real app untouched.
Full restart is REQUIRED before desktop files can reach an older running host.
Report: target/file-open/install.json. Archive: target/file-open/deckforge-linux.tar.gz
(local build only, not published; uses existing Discord release via --skip-build).

Passed:25 transfer tests (7 sharing),14 instance tests, desktop-file CLI/routing
and local URI/path tests,14 multi-device/file-notice frontend tests, strict
all-target Clippy, frontend/release builds, Python syntax/whitespace checks.
Isolated tests/file_mime_interop.py verifies actual GIO types, case-insensitive
extensions and mocked default preservation. Distribution MIME XML/installer and
binary hashes match current files/build. No full distribution runtime suite rerun.

New tests/native_file_open_interop.py drives gio launch through the actual %u
Exec shape in private state. It verifies same owner PID, reopening a hidden
window, unsaved draft retention, action clipboard/paste, invalid-archive error
visibility without replacing clipboard/draft, cold profile import and retained
pasted source archives after shutdown. Final report/captures: target/file-open/native/.
A setup-signal/hide ordering race was fixed in the fixture: Python now waits for
the result, requests Hide, and waits for window_open=false before reopening.
No production change was made for that harness race. No USB used.

REA remains OPEN/HOT. Native0x140181110 is explicitly
ESDProfileManager::importActionToClipboard, distinct from importActionToCanvas;
it queues the shared importer without a selected destination. Evidence bundle:
../evidence/file-open/rea-bundle.json134 records. Docs: FILE_OPEN.md, IN-04 matrix.

Next: file drops onto controls, multi-root sharing, plugin/asset-pack file
associations, system clipboard interoperability, undo and the broader matrix.
Original-app/hardware acceptance remains incomplete. Preserve existing changes;
no commits, pushes, other chats or agents. Keep the full goal active.

## Latest full-parity increment: read-only nested inspection/Copy, 14 October 2026

Full parity remains active. Read-only container profiles now allow selecting
children, switching Multi Action Switch branches, inspecting nested fields and
Copy. Mutation controls stay disabled: Cut/Paste, Add/Remove/reorder, plugin
settings and editable fields. Keyboard mutations and action drops are guarded.
Host read-only checks are unchanged and remain authoritative.

App's scrollable inspector fieldset now disables only during operations. Inner
inspector-edit-fields protect the readonly root settings; Sequence receives an
explicit readOnly prop and scopes sequence-edit-fields around its mutation
controls. Child selection, branch navigation and Copy stay outside those groups,
including recursively nested Sequence editors. CSS keeps the established layout.
The App clipboard callback also rejects non-Copy requests from readonly views.

Fixed a legacy selection bug found during inspection: runtimeChild previously
matched every absent ActionID to the first same-UUID child. It now resolves
missing IDs by row position plus UUID, while explicit IDs remain identity-based.
Blank positional slots return no runtime child. Source data is not normalized or
changed by selecting/copying it.

Installed/tested SHA-256:
`5f565ffdbe7d89b976c9edba9d2716b74226976394061373873ec75af65c5de9`.
Both native reports match the exact installed binary.2 real session/plugin JSON
files unchanged; `.previous` is the nested-Cut build. Live real app untouched.
Full restart loads the update. Report: `target/readonly-children/install.json`.

Targeted frontend checks pass:10 Sequence,13 multi-device and19 device tests;
TypeScript/frontend and release builds pass, as does whitespace verification.
This increment changes no Rust behavior, so the prior Rust/Clippy evidence is
reused. New `tests/native_readonly_children_interop.py` creates a private source
profile, marks it readonly while its owned process is stopped, then drives the
real WebKit editor: Key Logic -> Multi Action Switch -> branch2 -> second of two
same-UUID children without ActionID. Copy into an editable profile retains the
second child's duration34, source raw data stays identical, UI/drop/keyboard and
host mutations are blocked, and the pasted action survives restart. Report and
capture: `target/readonly-children/native/`; readonly screenshot visually checked.

The writable native Copy/Cut/Paste regression also passes, including3 immediate
Escape cycles, moving cropped artwork, restart and PNG re-export. Report:
`target/readonly-children/writable-regression/`. All fixtures private/no USB.
NESTED_CLIPBOARD.md and FEATURE_PARITY.md updated. No new REA queries this turn;
REA remains OPEN/HOT, last bundle action-clipboard/rea-bundle.json132 records.

Next editing gaps: multi-root sharing, file-manager drop/MIME integration,
system clipboard interoperability and general undo, plus the broader matrix.
Original-app/hardware acceptance remains incomplete. Existing changes preserved;
no commits, pushes, other chats or agents. Keep the full goal active.

## Latest full-parity increment: nested Cut and move integrity, 14 October 2026

Full parity remains active. Nested actions now offer Cut selected and Ctrl/Cmd X;
source data stays in place until paste commits, and Escape cancels. Moves work
within/between containers, onto canvas, and across devices. Occupied canvas
swaps return the old target to the source container only if compatible. Positional
Trigger/Key Logic sources become blank; lists remove the row. Ancestor swaps,
stale sources and incompatible destinations fail before publication.

Anchor now records root context, immediate parent/branch/index and a raw-record
fingerprint for legacy children without ActionID. Stable-ID cuts recapture latest
settings; positional records reject changed occupants. Clipboard snapshot exposes
root_context so unsaved parent drafts block moving their child from another view.
UI shows a dashed cut row, updates operation status and selects the actual moved
row after same-list index adjustment. Read-only nested controls remain a gap.

`transfer/nested.rs` rehydrates the edited child order while retaining each actual
instance's media/resources. This prevents shifted positional IDs from inheriting
a neighbor's private bindings. Selected Stack/Wheel child identity is maintained
through insertion/removal/reorder using the model parsers' normalized CurrentIdx.
`library::refresh_page` now cancels changed Multi Action runs against the old tree
and clears pending changed-stack gestures before disappear events. A held-child
test proves keyUp occurs before willDisappear; rollback retains source/clipboard.

Native testing caught intermittent immediate Escape cancellation: the global
shortcut listener used a passive effect and could retain the old busy state after
the controls became ready. It now uses useLayoutEffect. The final native fixture
waits for rendered readiness, performs3 immediate Cut/Escape cycles without an
added delay, then moves the cropped dial child to a second stack. The final
build passes restart and re-export with3 exact200×100 cropped PNGs after source
removal. Earlier failed reports are not acceptance evidence. The runner now
removes stale summary output before starting and records the exact tested hash.

Installed/tested SHA-256:
`ffd9d35188939e80b4aa5a2a1363a9377bf455263a2a37f767e2455cd69ce8c5`.
Exact native-tested binary installed;2 real session/plugin JSON files unchanged;
`.previous` contains the previous nested-copy build. Real running app untouched.
Full restart loads it. Reports: `target/nested-cut/install.json` and
`target/nested-cut/native/native.json`; final edit screenshot visually checked,
showing Copy selected/Cut selected and correct Pasted action status. No USB.

Passed:24 transfer tests (5 new Cut/move tests),5 library tests,21 frontend tests
(8 Sequence,13 multi-device/draft tests), strict all-target Clippy, frontend/release
builds and whitespace checks. Native test is the expanded
`tests/native_nested_clipboard_interop.py --output target/nested-cut/native`.
Coverage includes cross-device moves, occupied/ancestor/incompatible swaps,
legacy-ID media, positional blanks, current selection, rollback and held release.

Docs: NESTED_CLIPBOARD.md and FEATURE_PARITY.md updated. No new native reverse-
engineering claims for Cut; REA remains OPEN/HOT with132 records last exported to
`../evidence/action-clipboard/rea-bundle.json`. Earlier native action clipboard
is an in-process stash; portable vendor MIME interop remains unestablished.

Next: read-only child copy/inspection, multi-root sharing, file-manager drop/MIME
integration and undo remain editing gaps, plus the broader matrix. Full parity,
original-app acceptance and hardware acceptance are incomplete. Existing work
preserved; no commits, pushes, other chats or agents. Keep the goal active.

## Latest full-parity increment: nested clipboard, 14 October 2026

Full parity remains active. Saved children now support Copy selected and Paste
inside Multi/Switch/Random, Dial Stack, Action Wheel and positional Trigger/Key
Logic editors. A nested copy can also be pasted onto the canvas. Settings,
unknown fields, resource bindings, cropped artwork and referenced folder pages
are preserved with fresh identities. Save/revert pending container drafts first.

New `src/host/transfer/nested.rs` validates compatibility, declared support,
branches/indices, full raw destination baseline, nesting and folder geometry,
then uses the shared `publish_transfer` transaction. `capture` now finds nested
contexts through the owning root/page; nested Cut remains rejected. Root Cut
into a container is supported with rollback/ancestor checks. Canvas placement
clears child-only flags/event coordinates/IDs; Delay cannot escape to canvas.
Custom titles normalize before hydration to prevent losing owned image pixels.

Sequence has a compact clipboard row and handles Ctrl/Cmd C/V while preserving
text input shortcuts. Delete edits its selected child draft. Ctrl X cannot cut
the enclosing control accidentally; nested Cut remains an explicit gap. A native
test exposed paste completion reselecting its old destination after a later user
selection; removing the redundant setSelected fixes that, with a frontend test.
Read-only container controls remain disabled and are still an open UI limitation.

Installed SHA-256: `5d4a4fc3ce4d50355cfbeea8ceff006723db869b2321406da506efb48014672f`.
Exact installed hash verified;2 real session/plugin JSON files unchanged;
`.previous` contains the action-sharing build. Live real app untouched. Report:
`target/action-clipboard/install.json`. Full restart loads this update.

Passed:19 transfer tests (including6 sharing and4 new nested tests),5 child
hydration tests,8 Sequence and12 multi-device/clipboard frontend tests, frontend
and release builds, strict all-target Clippy, diff whitespace check. The Clippy
result preceded only a Rust error-message wording change; no later Rust behavior
changed. Native `tests/native_nested_clipboard_interop.py` drives actual WebKit
buttons and keyboard events for Multi/Stack copying, child-to-canvas paste,
restart and export of3 cropped200×100 PNGs after deleting the source. Final native
run passes after the selection fix. Captures/report:
`target/action-clipboard/native/`; final edit screenshot visually checked showing
Dial Stack and Copy selected/Paste after selected. No USB used.

Evidence changed the initial priority: original ESDActionClipboard vtable
0x140ebcec0 stores an in-process shared stash;0x140463450 chooses nested lookup
0x1403f71a0 for negative coordinates versus0x1403f7780 for canvas addresses.
0x140463180/0x140463580 delegate paste;0x140463610 clears the shared pointer.
No portable action MIME format is established. System clipboard interoperability
remains a Linux extension/gap, not proven absent vendor behavior. See
`docs/NESTED_CLIPBOARD.md`. REA is still OPEN/HOT on the same Windows executable;
`../evidence/action-clipboard/rea-bundle.json` has132 records. No reimport needed.

Next: remaining editing gaps (nested Cut, read-only child copy, multi-root sharing,
file-manager drop/MIME integration and undo), alongside other full-parity matrix
requirements. System clipboard interop remains open but should not be confused
with the traced in-process action clipboard. Original-app/hardware acceptance is
still incomplete. Existing work preserved; no commits, pushes, other chats or
agents. Goal must remain active.

## Latest full-parity increment: action-sharing files, 14 October 2026

The full-parity goal remains active. Edit now offers Import Action and Export
Action. Single-root `.streamDeckAction` archives preserve nested actions, folder
pages, custom artwork and resource bindings. Import uses the existing paste
transaction, renews identities, retains the clipboard and does not add a profile.
Export uses the traced `$storage` / `Fake/Storage` profile/resource ZIP format.

New `src/host/transfer/sharing.rs` is a child module of transfer, reusing its private
capture/paste helpers. `library::prepare_bundle` extracts existing import staging
without publishing a temporary profile. Export forces the wrapper for Fake/Storage.
The descriptor records actual Deckforge/Linux versions and all known nested plugin
dependencies. Native DeviceSettings is now identified (previously unknown field).
Neo infobar storage coordinate0,0 converts to managed1,0. Import checks the selected
device/profile/page/target, controller support and every folder coordinate before
replacement. Unsupported multi-root archives are explicitly rejected. Failed
unpublished imports remove their staged source; successful imports keep private
archive provenance for restart/re-export after deleting original files.

Installed SHA-256: `07dbebc9093d3ff45f0c58a110a95850a399cc35f77fbeae09fafced4a28e0c4`.
Installer verified exact binary hash;2 user session/plugin JSON files unchanged;
`.previous` contains the prior cropper build. Live real app remains untouched.
Full app restart loads this version. Report: `target/action-sharing/install.json`.
Both desktop launcher icons still resolve to a valid PNG.

Passed:6 new sharing tests,9 existing transfer tests,5 library tests,13 export
(2 artifact-gated tests ignored),11 frontend multi-device/cancellation tests,
frontend/release builds, strict all-target Clippy and diff whitespace check.
New `tests/native_action_sharing_interop.py` checks native menu availability/bounds,
real host import/export, clipboard, restart and re-exported200×100 PNG pixels after
removing the chosen files. Report/screenshots: `target/action-sharing/native/`;
share screenshot visually inspected. Native OS file dialogs are not automated;
frontend tests mock the picker to verify dispatch, cancellation and device/page
ownership. Initial native harness attempts to mock the bridge/IPC failed because
they are immutable; the corrected native test uses real host commands and only
claims menu/API checks. No USB or real user-state mutation in fixtures.

REA remains OPEN/HOT on the supplied Windows executable; exported bundle
`../evidence/action-sharing/rea-bundle.json` has127 records. Native functions and
limitations are documented in `docs/ACTION_SHARING.md`. Entry exports0x14085f280,
stashes0x1403c8170, common packer0x1403c8c50, reader0x1403bf260, descriptor fields
0x140436110/0x140436730. No cold import is needed. `Fake/Storage` root count1 is a
verified Linux subset; official Windows/macOS acceptance remains untested.

Next: continue UI-04 with native clipboard format/ownership evidence, multi-root
placement and undo. File-manager drops/MIME integration also remains open. Full
parity is not complete; other checklist gaps persist. Existing changes preserved;
nothing committed, pushed or published. No agents or other chats used.

## Latest full-parity increment: per-action Customize Image, 14 October 2026

The full-parity goal remains active. Selected encoder-display actions now offer
Customize background, Remove background and Show feedback icon. The cropper
implements pan (pointer/arrows/Shift), quadratic zoom, width/height alignment,
cover/reset, snapping and GIF/WebP still-frame selection. Only Set Image writes
the transparent200×100 PNG. The original per-action dialog disables animation
output; no Set Animation behavior is claimed for this scope.

`src/image_crop.rs` decodes/crops outside the engine lock. The native bridge's
`image_crop` load/save API validates action/device ownership, readonly state,
source hash and the prior background reference. Rechecks occur after decoding.
Regular-file reads are nonblocking; input16MiB/16MP/8192-side/1024-frame and256MP
frame-seek work limits are explicit. Scaled crop dimensions are capped4000.
Front-end snapping also stays within this bound for extreme aspect ratios.

Slot.encoder_overrides stores cropped PNG bytes in session state; native export
embeds them under Encoder.background, never exposing private override fields.
Copies retain the crop without its original source file. Child hydration retains
owned pixels only while the raw reference matches. Export's local-action test
now uses missing raw UUID rather than an empty raw map: new appearance metadata
must not prevent embedding default plugin artwork. A test verifies the default
plugin icon and cropped background both survive copy/export.

Crop drafts survive native window hide/show in the same host, not full process
restart. Saved images survive app restart. Completed saves clear retained dialog
state even if the old WebView was hidden. The dialog uses existing Modal focus/
Escape handling and blocks dismissal during Save. A narrow-layout check exposed
an offscreen Save button; tighter spacing, responsive preview sizing and a sticky
footer fixed it. The OS file picker itself is not automated.

Installed SHA-256: `c3d68f631aacbc6dd236ad1482717048a3979c2ba8168944fa16da5afb0aa81d`.
Session/plugin JSON unchanged; rollback `.previous` exists; real running app was
left alone. Full restart loads the update. Report: `target/cropper/install.json`.

Passed:3 crop/source/ownership/persistence Rust tests; encoder asset,13 export
(2 artifact gates not run),5 child-hydration tests; strict all-target Clippy;
11 frontend cropper/multi-device tests; frontend/release builds. Installed-binary
native test passes cancel, real GIF frame pixels, fit/reset, keyboard crop,
window draft restoration, saving, export and restart without source. Captures/
report: `target/cropper/native-installed/`. Chromium layout tests separately
verify reported1180×763 and760×533 viewports in `target/cropper/layout/`; screenshots
visually inspected. These do not prove manual pointer/hardware acceptance or
exact Qt rasterization. No USB used.

Frontend-developer skill was read/applied, preserving the established theme.
New files: frontend/src/ImageCropper.tsx, crop.ts, ImageCropper.test.tsx;
src/image_crop.rs, src/host/image_cropper.rs; tests/native_cropper_interop.py and
cropper_layout.py. Existing Modal gained an optional closeDisabled prop.
Native contracts are documented in ENCODER_APPEARANCE.md. REA remains OPEN/HOT;
`../evidence/galleon-display/rea-bundle.json` has112 records. Reset-cover uses
KeepAspectRatioByExpanding2; zoom side=40+(slider-40)^2/3960. No provider reset is
needed for later queries.

Next: return to the complete FEATURE_PARITY matrix and prioritize remaining
user-visible gaps such as system clipboard/action-sharing/undo (UI-04), broader
asset libraries/global Encoder.Icon editing (UI-06), and tutorial/onboarding
(AC-10). Exact snap/rounding, large-image timing, Windows acceptance and physical
checks remain open; the overall goal is not complete. Existing changes preserved;
nothing committed, pushed or published.

## Latest full-parity increment: original per-action Encoder artwork, 14 October 2026

The full-parity goal remains active. A new trace corrected the background scope:
Create New Background is a per-action200×100 cropper, separate from the page's
Controller.Background. Both ESDPropertyInspectorDialHelper and DialStackHelper
vtable slot53 point to0x140852170, which opens ESDBackgroundCropperDialog and
applies its result via0x1403a98b0/0x1403bb7c0. Constructor0x1405d46d0 names it
Customize Image; zoom slider range40–4000. UI/crop/output details remain to port.

The required rendering foundation is implemented. Imported action fields
`Encoder.background`, `Encoder.Icon` and `Encoder.IconVisible` are now honored.
The per-action image overlays its page background; IconVisible disables only the
feedback `icon` item, and the software dial icon remains separate. Cached assets
use action provenance, including copied/nested actions. Cross-profile export
rebases both Encoder paths when filenames collide, preserving bytes and unknown
metadata. Original references remain unchanged for untouched profile exports.
Per-action backdrops pass through Stack/Trigger/Wheel composition and draft
rendering. No new per-action editing controls are claimed yet.

Installed SHA-256: `02a4b66012ede645386488758ffe0b0211f18358aee695cd9279b7cfec9354e7`.
Session/plugin JSON unchanged; rollback `.previous` exists; running app untouched.
A full restart loads the update. Report: `target/encoder-assets/install.json`.

Passed: imported Encoder asset/visibility/alpha/draft/copy-conflict test,
7 display-target tests,10 Trigger tests,8 Wheel tests,13 export tests (2 artifact
gates not run), strict Clippy and release build. Native WebKit test imports the
untouched original Plus Default Profile, verifies custom software icon and
hidden feedback icon, exports original assets/metadata, then repeats after
restart. Transparent Swipe-left tip composition matches browser compositing
within1 channel value. Initial raw-PNG comparison correctly failed because it
omitted the underlying page artwork; the reference now includes that layer.
Capture visually inspected. Reports: `target/encoder-assets/native/`. No USB.

New module: `src/host/encoder_assets.rs`; contracts and evidence:
`docs/ENCODER_APPEARANCE.md`. Original profile source:
`../evidence/elgato-7.6/raw/flsysF8Fq6CoTq162E1zc6fyeIlKcw`. It contains
Encoder.Icon/Background examples in pageWIKRPB7W1T6CR20HJBRDODGG60Z; the tip
PNG35BC43FCJ120WB9GK09RWQT5LOZ is200×100, custom iconNHBD8ALK8T07P17OCJ7174QJWCZ
is48×48. Preserve the source archive; do not copy its assets into application
source. Similar fixtures exist in flsLUxNAo3HxRBo8yay7EbNtFyJC9c and
fls1.KgkvZ_osjTGmFQpIDeeaNhGPU.

Next: implement per-action Customize Image/cropper and native Encoder appearance
controls, with correct serialization/global-vs-state semantics. Existing generic
per-state appearance controls do not yet cover all these native Encoder fields.
Broader SDK precedence, animated action backgrounds, Windows edited-export
acceptance and physical output remain unverified. Then continue the full parity
matrix; onboarding/tutorial and other broader gaps remain explicit.

REA remains OPEN/HOT. Updated `../evidence/galleon-display/rea-bundle.json` has
109 records. UI/action RTTI tables are in background-menu-tables.json and
action-tables.json. The relevant base class is ESDAction0, not ESDAction. Native
options parser/serializer0x1403d4bd0/0x1403da550; background layer0x14042aa20;
IconVisible-to-icon.enabled mapping0x1403bc610. No close/reimport is needed.
Existing changes preserved; nothing committed or pushed.

## Latest full-parity increment: Galleon animated WebP backgrounds, 14 October 2026

The full-parity goal remains active. Galleon controller backgrounds now stream
WebP frames with encoded delays, alpha/disposal handling and finite/infinite
loop counts. Zero-delay media advances one frame per scheduler turn. Completed
finite movies retain the final frame; decode errors stop at the last good frame
and log once. Source data remains immutable and exports byte-identically.

New `src/background_movie.rs` uses `image-webp0.2.4`, already present transitively
and now an explicit dependency. It retains encoded bytes and a decoder canvas,
not all decoded frames. Input16MiB/source16MP limits remain explicit. Playback
renders full720×384 backgrounds through existing editor/hardware composition.
`controller_backgrounds` moved into the device runtime swap so each device owns
its movie/cache. The active page and source key control restarts; page departure
cancels playback. Scheduler polls the next encoded deadline. Other models retain
the still-image behavior recovered from the native Galleon-specific override.

Installed SHA-256: `90a5a02c37aa25ba2ed0d744267e38c9e47a0bead170fffcd39c324a3640c57d`.
Session/plugin JSON unchanged; rollback `.previous` exists; running app untouched.
A full restart loads the update. Report: `target/galleon/movie-install.json`.
Only test harness/fixture edits followed the release build; production code is
unchanged from the native-tested and installed executable.

Passed:2 decoder tests covering timing, finite/infinite loops, partial-frame
alpha/disposal, zero delay and corrupt later-frame stop;3 background host tests
(including identical editor/hardware frames, full-resolution output, page cancel/
return and independent device caches/clocks);5 device-pool tests; all-target
Clippy. A tiny4×4 fixture originally gave different corner pixels after Lanczos
upscaling; the host pixel test now uses a full720×384 fixture, while decoder/Qt
reference tests retain the small exact source fixture.

`tests/background_movie_reference.py` compares owned synthetic WebP frames with
installed Qt6.12.0: delays40/80/120ms, two cycles, maximum channel delta1. This is
not Windows-app execution or proof of its Qt build. Report:
`target/galleon/webp-reference/comparison.json`. The explicitly gated reference
test was run and passed. `tests/native_background_movie_interop.py` verifies
native red/blue animation, page departure/return, original-byte export and restart
without the original file; report/captures in `target/galleon/native-movie/`.
No USB used. Uncommon disposal inputs, large-source CPU-load timing and physical
Galleon acceptance remain unverified.

Next: trace vendor Create New Background, then return to the broader
FEATURE_PARITY checklist. Callback0x140853140 is not a Ghidra procedure; bounded
assembly shows dispatch to UI object's virtual slot0x1a8 (index53). Do not repeat
that failed decompile. Assembly saved as
`../evidence/galleon-display/create-background-thunk.asm`. The owning UI object's
vtable/implementation must be identified. REA remains OPEN/HOT; updated display
bundle has91 records. Do not close/reimport merely to continue queries. Qt6.8
primary-source reference links and implementation limits are in
GALLEON_REFERENCE.md. Existing changes preserved; nothing committed or pushed.

## Latest full-parity increment: background file selection/removal, 14 October 2026

The full-parity goal remains active. Page options now offers Set display
background and Remove display background for encoder-display models. The file
dialog captures device/profile/page ownership before awaiting selection; switching
devices or pages cannot redirect the edit. The backend command `page_background`
requires captured `profile`, page `id`, and `path` (null removes). It can update
an inactive captured page without navigating the current editor.

Page has a serde-default `background_source: Option<AssetSource>` separate from
action/page provenance. Selected image bytes are validated, copied into a unique
managed background ZIP, and exported byte-identically under the page's Images
folder. Existing key/state assets, action settings and other imported files are
preserved. Page duplication and folder transfer clone the source; retention lists
protect both live-library and clipboard sources. Unreferenced decoded caches are
pruned on edits. Invalid/corrupt images, wrong device, missing page and read-only
profile checks precede mutation; persistence failure restores prior metadata and
removes only the newly created archive. Legacy page-level Actions are converted
to a Keypad controller when adding an Encoder controller.

Installed SHA-256: `f5a347c69640dc2a02c0d275e8d503a51a60488cd53d0e559cb800d919d84173`.
Session/plugin JSON unchanged; rollback `.previous` exists; running app untouched.
A full restart loads the update. Report:
`target/galleon/background-edit-install.json`.

Passed:2 background Rust tests,13 export tests (2 installer-gated tests not run),
8 frontend multi-device tests including delayed file-picker ownership, strict
all-target Clippy, frontend and release builds. Native test in
`target/galleon/native-background-edit/` verifies adding a selected file through
the real host bridge, the real Remove button, changed pixels, export preserving
original and selected bytes, and restart after deleting both original source
files. The platform file dialog itself is not automated; frontend tests cover
its request and ownership, and the native test supplies the chosen path to the
host. Screenshot visually inspected. No USB used.

Next: animated WebP controller backgrounds. Existing `src/key_animation.rs`
only decodes GIF, reduces frames to256×256, clamps delay25ms and has icon-specific
budgets; do not reuse it unchanged for720×384 backgrounds. Galleon native override
0x140421130 installs `.webp` in a movie layer and starts it. The controller cache
currently contains still pixels/PNG/tiles; playback will need device-owned clocks
and page-change cancellation through the existing scheduler. Also investigate
vendor Create New Background handler0x140853140 before claiming that workflow
matches the new file-selection controls.

REA was left open/hot in the prior increment; no REA calls or close happened in
this increment. Display evidence bundle remains
`../evidence/galleon-display/rea-bundle.json` (90 records); last saved snapshot is
older transport evidence. Preserve the active provider when continuing. Other
FEATURE_PARITY gaps and all physical Galleon acceptance remain open. Existing
changes preserved; no commit, push or publication.

## Latest full-parity increment: Galleon row marker and hold preview, 14 October 2026

The full-parity goal remains active. The approximate widget underline is replaced
with the recovered external rounded border: canonical cell expanded6, radius5,
white border2 and outline1 using RGBA30,30,30,180. The shared CElementImp
constructor0x1405ad310 confirms the outline; factory argument0x14042fe53 confirms
that the marker element is a rectangle. SVG/resvg rasterization is independent
of Qt, so exact antialiasing equivalence remains unproven.

A deferred physical press arms250ms checks. After >500ms, the old marker fades
out and the next assigned row fades in over150ms, sampled through the existing
33ms scheduler. Preview never changes the routed action or persisted Routers;
held rotation still targets the selected row. Release commits the next row.
Explicit cancellation, page changes and disconnect remove pending ownership;
disconnect refreshes the cached marker used by the editor. Completed fades stop
scheduling. The runtime is already device-owned through encoder_routing.

Markers are composed outside widget content onto the physical display frame,
and the same cached transparent PNG is overlaid on the editor's dial grid.
The overlay cannot intercept pointer input. Widget previews themselves retain
only their feedback content, avoiding the old clipped-underline behavior.

Installed SHA-256: `2dcf48e99f2662c7da91aac271c9036979390ab1f817739abecc2a77c4d65b7c`.
Session/plugin JSON unchanged; rollback `.previous` exists; running app untouched.
A full restart loads the update. Report: `target/galleon/marker-install.json`.

Passed:3 routing/preview Rust tests (including midpoint opacity, unchanged SDK
routing and cancellation),7 display-target regression tests,19 frontend device
tests, strict all-target Clippy and release build. Process routing/queue/export/
restart tests pass in `target/galleon/routes-marker.json`. Native screenshot and
owned SDK probe tests pass in `target/galleon/native-marker/`: selected border,
held preview without early routing, cancelled preview, balanced clicks and
visible border pixels. Capture visually inspected. No USB used.

Next: background selection/removal UI and animated WebP controller backgrounds,
then continue the complete FEATURE_PARITY checklist. Physical Galleon operation,
Qt pixel equivalence, LED mapping and other model gaps remain unverified.
REA remains OPEN AND HOT on Windows AppExecutable. Do not close/reimport just
to continue queries. Updated evidence bundle is
`../evidence/galleon-display/rea-bundle.json` (90 records). Last on-disk snapshot
is older `../evidence/galleon-transport/rea-snapshot.json`; the current hot session
and display bundle retain newer evidence. Previous changes preserved; no commit,
push or publication.

## Latest full-parity increment: imported controller backgrounds, 14 October 2026

The full-parity goal remains active. Encoder Controller `Background` still images
now render behind feedback, through empty widgets and across Galleon gutters.
The same archive-backed path works for Plus. It respects page asset provenance,
including copied folders/pages, caches decoded images and preview crops, flattens
alpha over black and preserves original files/reference strings on export.
Page changes clear/restore the display. Missing images produce one cached
warning and a regular-canvas fallback. Restart uses the managed archive even if
the original import file is removed.

Ordinary layouts, Dial Stacks, Action Trigger and Action Wheel use the owning
widget's background crop. Trigger rendering now receives the existing Display
context rather than seven parallel arguments. The native editor receives a
full Galleon background and individual empty-widget crops. Existing key rendering
and no-background behavior remain covered by their regression tests.

Installed SHA-256: `a89003ef3c170051d3c802c92126afd647ddb2a0a5267cc121f7c1ef1268a47c`.
Session/plugin JSON unchanged; rollback `.previous` exists; running app untouched.
A full restart loads the increment. Report: `target/galleon/background-install.json`.

Passed: background/import/copied-provenance/export/alpha test for Galleon and Plus,
7 display-target tests, 10 Trigger tests, 8 Wheel tests, 16 renderer tests,
19 frontend device tests, strict all-target Clippy and release build. Installed
binary native test verifies an unchanged PNG from the original profile, assigned
and empty-widget crops, visible screenshot pixels, page changes, byte-identical
export and restart after deleting the original import file. Reports/captures:
`target/galleon/native-background-installed/`. No USB used.

Next: implement the actual Galleon route marker and pending preview. New native
findings show the current underline is only an approximation. Function
0x14042fc70 builds a rounded border around each canonical widget expanded by6,
radius5, border width2, white, outline width1. Function0x14042f3b0 fades the old
marker out and next marker in over150ms. The existing250ms timer calls it after
>500ms; actual row routing only changes on release. Verify outline defaults in
the element constructor before claiming precise artwork.

Also still open: background selection/removal UI, animated WebP controller
backgrounds (native0x140421130 uses the movie layer), exact vendor rasterization,
and physical Galleon acceptance. Still-image background application is recovered
at0x1404213f0; default pixmap stretch rendering at0x1405c1380. Contracts/evidence
IDs are recorded in GALLEON_REFERENCE.md.

REA IS STILL OPEN AND HOT on the Windows AppExecutable to avoid another lengthy
cold analysis during this active goal. Do not reopen with a snapshot or close it
before the next queries. Evidence bundle exported to
`../evidence/galleon-display/rea-bundle.json` (88 records). Last saved snapshot is
older `../evidence/galleon-transport/rea-snapshot.json`; new display evidence is
in the bundle and current session. Pixmap RTTI table in
`../evidence/galleon-display/pixmap-table.json`; local original-background.png is
verification material, not an app asset. Existing changes preserved; no commit,
push or publication.

## Latest full-parity increment: Galleon USB transport, 14 October 2026

The full-parity goal remains active. Native-contract Galleon USB support is now
implemented: Corsair `1b1c:2b18`/`2b4b` with usage-page 12, usage 1, interface 0;
identity-selected startup; initial `03 27` keepalive, 200 ms preheat, firmware
read and 500 ms heartbeat. Firmware minor component >=6 selects output `02 25`
instead of feature `03 27`. This is the recovered minor-field gate, not semver.
Identity probes remain read-only; only the selected handle receives startup.

The driver supports twelve keys, two physical dials, signed turns, nonzero button
states, partial-key preservation, and safe rejection of truncated reports.
Unrecognized controller reports are ignored without waking the software saver.
Key/display/full-LCD JPEG output has native dimensions, identity orientation,
quality90 and chunk framing. Brightness maps percentages to4–100. Background
clear runs on initial output, saver exit and reconnect. The shared worker now
accepts Galleon's non-touch encoder display; a regression test caught its former
touchscreen-only gate. Readback-unproven sleep controls remain unavailable.
No firmware update or reset is issued. Enumeration now prints actual vendor IDs.

Installed SHA-256: `d1ca37ad4a10a34876b86bf0ac448b39e3ef0e7e8be8afdf729138ae6af372f1`.
Session/plugin JSON remained unchanged; rollback `.previous` exists. The running
app was left alone, so a full restart loads the new binary. Install report:
`target/galleon/transport-install.json`.

Passed: 36 hardware tests (2 hardware-gated tests ignored), 31 device-session
tests (1 hardware-gated test ignored), 8 focused Galleon checks, 19 frontend
device tests, strict all-target Clippy, release build, all ten model/process/
profile/restart cases, and native Galleon/Plus canvases. Reports/captures:
`target/galleon/models-transport.json` and `native-transport/`. The final build
only adds actual-vendor CLI display beyond the process-tested build; read-only
`deckforge devices` still finds only the existing Stream Deck+.

No Galleon is attached. Hardware startup, keyboard coexistence, firmware variants,
image orientation/output and wake/reconnect acceptance remain unverified. Do not
claim those from codec or fake-transport tests. Source contracts and evidence
IDs are in `GALLEON_REFERENCE.md`; REA bundle/snapshot were saved to
`../evidence/galleon-transport/` and the session was closed. New code is mainly
`src/hardware/galleon.rs`, with shared HID/session integration.

Next: implement Galleon Controller Background rendering and the native pending
row-preview behavior, then continue the full FEATURE_PARITY checklist. LED-RGB
mapping, physical acceptance and broader USB/model limitations remain explicit.
Existing changes are preserved; nothing was committed, pushed or published.

## Latest full-parity increment: Galleon dial routing, 14 October 2026

The full-parity goal remains active. Physical Galleon dial events now map through
saved Encoder Controller `Routers`. Multiple assigned rows defer presses:
release at <=500 ms replays the measured press duration; release after >500 ms
cycles assigned rows without action activation. Single assigned rows dispatch
immediately. Held turns preserve physical pressed state; cancellation and page
changes clear owned gestures. Rapid clicks use a bounded FIFO to balance events.
Native simulator buttons submit complete operations, avoiding stranded UI holds.

Native composer evidence corrected widgets from 360×192 to 320×160 at origins
(24,24), (376,24), (24,200), (376,200), within the 720×384 display. Active-row
underlines are shown for columns with multiple assignments. A real screenshot
test exposed CSS clipping at the image bottom; the preview now fits its content
box and the captured underline passes pixel verification.

Installed SHA-256: `5fdc2614751440fb0ba46087ce74df5b2206d523329bfe06f9de97366f2f1a43`.
Session and plugin JSON were unchanged. The current app process was left alone;
a full restart loads the increment. Rollback binary is retained as `.previous`.
Installation proof: `target/galleon/routing-install.json`.

Passed: routing process tests (including saved imports, SDK coordinates, timing,
held turns, repeated clicks, cancellation, export and restart), all ten model
process cases, Galleon geometry/frame Rust checks, 19 frontend device tests,
strict all-target Clippy, production build, and native controls with SDK events
and visible screenshot pixels. Reports: `target/galleon/routes.json`,
`models-routed.json`, and `native-routes/native.json` with `routes.png`.

REA routing/geometry bundle and snapshot are saved under
`../evidence/galleon-routing/`; the session is closed. Source is the supplied
Windows executable, SHA-256 recorded in `GALLEON_REFERENCE.md`. Key addresses:
press classifier 0x140422440, clock 0x14017f9c0, route sync 0x140423e60,
preview timer 0x140426390, composer setup 0x140420420/0x140429f30.
The executable threshold differs from Corsair's documented three-second hold.

Next: continue USB initialization/recovery and extra-report contracts using the
retained hardware evidence in `../evidence/galleon/`. Galleon transport remains
unavailable and no Galleon is attached. Background images, native preview/marker
animation and physical output acceptance also remain open. Do not enable USB
from VID/PID knowledge alone. Other full-parity gaps remain in FEATURE_PARITY.md.
Existing changes are preserved; nothing was committed, pushed or published.

## Latest full-parity increment: Galleon profiles and editor, 14 October 2026

The full-parity goal is still active. Galleon is now a distinct profile/editor
model, `galleon`, with original `GRETSCH`/`GRETSCH1G` identities preserved,
SDK type 12, a 3×4 key grid, a 2×2 encoder widget grid, and two separate physical
dial markers. Widget images are 360×192 in a 720×384 frame. It has no touch input.
A new runtime-only child coordinate override preserves the owning encoder's 2D
coordinates for nested Keypad actions. Existing model coordinates remain intact.
See `GALLEON.md` for implementation and `GALLEON_REFERENCE.md` for sources.

Installed release SHA-256: `62af9564e03d96307633c19d128e1e9f1bd4771b2b3b0b4c219b443f1117edaf`.
Session and plugin JSON were unchanged by installation. The current app process
was left alone; a full restart loads this increment. Reports/captures are under
`target/galleon/`, including the installed-build native smoke check.

Verification passed: all ten model host/SDK/export/restart cases, native Galleon
and Plus canvases, actual four-widget frame composition, 18 frontend device tests,
shared children/Trigger Rust checks and strict all-target Clippy. The complete
Action Trigger suite now passes all eleven original adaptor records. The complete
soundboard suite now passes, including captured original embedded MP3 PCM.
Their old fixture code had to use each profile's declared model, since importing
a foreign-model profile intentionally leaves the active profile unchanged.

Physical Galleon transport remains unavailable. Static investigation found
Corsair 1b1c:2b18 and 1b1c:2b4b, usage-page 0x0c, usage 1, interface 0; both use
factory 0x1405f16f0 and hardware table 0x1416a3320. Modern key/full-display/region
JPEG writers are shared. Base normal polling retains keypad 0x100, and Galleon
adds encoders 0x103; disabled callbacks are identifiers 0 and 0x112, NOT keypad.
An early interpretation to the contrary was corrected. Only Stream Deck+ is
currently connected. Initialization, extra-report handling, transforms and
physical dial-row switching need further work before enabling USB support.

REA evidence, assembly and vtable inventories are in `../evidence/galleon/`.
The session was saved to rea-snapshot.json and closed. Adapter secondary vtable
0x141672990 is important; its primary QObject table omits the rendering methods.
Next trace the physical dial-row selection and initialization/input path, using
this retained evidence. Other full-parity gaps remain in FEATURE_PARITY.md;
none of the physical unknowns means the overall goal is complete or blocked.

## Latest full-parity increment: Key Logic, 14 October 2026

The full-parity goal remains active. Key Logic is implemented using the recovered
300/500 ms classifier, three fixed child positions, the existing pulse/key ownership
system, and the independent SupportedInKeyLogicActions manifest flag. Native
right-click creation, nested settings, library drop, save/restart, ordinary SDK
children, unchanged Counter execution and Linux export/import passed.
See `KEY_LOGIC.md` and `KEY_LOGIC_REFERENCE.md` for evidence and limits.

Installed release SHA-256: `6500cea0fa5702058a657f351068b0674bcc8799953c55211e56e634d00abf34`.
Installation retained the saved session/plugin JSON byte-for-byte. The running app
was left alone; a full app restart is needed to load this increment. Reports and
native captures are under `target/key-logic/`. Prior local changes remain intact.

The shared Trigger/container Rust checks, Key Logic timing/ownership/opt-out tests,
frontend sequence/model tests and all-target Clippy pass. The existing broad
`tests/trigger_interop.py` passed its generated workflows but still failed at
`GRETSCH` import. Do not report that full suite as passing. This also blocks a
previous soundboard original-fixture run.

Next: implement Galleon support properly, starting with its profile/layout path.
`GALLEON_REFERENCE.md` records the authoritative original archive, retained native
geometry and official SDK type 12. It has a 3-column × 4-row key grid and four
logical encoder widgets in a 2 × 2 grid, controlled by two physical dials. It is
not a Plus alias. No Galleon source changes have been made yet. Preserve the
2D encoder coordinates, model identity and transport-unverified boundary.

## Active full-parity goal, 14 October 2026

The user explicitly requested full feature parity. The goal is active and must
remain active while required work remains. This is no longer a one-feature goal.
The original priority order still guides sequencing; deferred items remain visible
in the full checklist. No subagents were newly authorized.

This increment implements Open Application with native installed-app search,
literal arguments, KDE activation, 500 ms hold close/force-close/none, cancellation,
and restart preservation. Desktop IPC has its own bounded worker and cannot block
keyboard release. Launcher fixed arguments distinguish applications sharing one
interpreter. See `OPEN_APPLICATION.md` for platform and visual limitations.

Tests passed: 52 system Rust tests plus the host hold-cancellation test, 14 frontend
field tests, production frontend build, strict all-target Clippy, real owned Qt
window activation/close via KWin, force-close timing, process isolation, native
catalog/search/form saves, restart and system-action regressions. Reports are in
`target/open-application/`. Installer verification is in `install.json`; the current
running app was left alone. The new build takes effect after a full app restart.

Next implement Key Logic. `KEY_LOGIC_REFERENCE.md` records the recovered timing,
child dispatch and remaining serialization/runtime questions. REA bundle/snapshot
are in `../evidence/open-application/`; the session was saved and closed. Existing
uncommitted work remains preserved; nothing was pushed or published.

Installed release SHA-256: `ca9bcdab6a7e1084b7577babbed707d7742ee9de2766f3fcc54a3fb3032700eb`.

## Latest continuation, dial hotkeys and app icon, 14 October 2026

The user requested a new goal to continue the Linux port, then asked to fix the
missing app icon. This pass adds the original dial Hotkey queue behavior and
its Coalesce control. See `HOTKEY_COALESCE.md` for contracts and evidence.
The original Windows binary was analyzed statically through REA/Ghidra.

The installed and running release is
`7baa982e9ff2636a7637925a6ec91563604011681345e3b832cb700e91cc437b`.
It reopened the physical Plus and reconnected Discord, Codex, Spotify, Steam Hub
and Bluetooth. Rollback from before this pass is `~/.local/bin/deckforge.before-coalesce`.
No physical hotkey injection was performed. The complete port remains unfinished.

The existing SVG artwork now also ships as PNG. All three native WebKit window
builders embed it; the installer writes an absolute PNG icon path, refreshes icon
and KDE service caches, and the distribution includes both formats. The local
`deckforge-2.desktop` alias had the same old named icon and was updated with a
backup. Desktop identity already matched; do not infer icon emptiness from
KWin JavaScript's `QIcon()` string alone. Taskbar optical acceptance remains for
the user, since the panel was hidden in the available desktop captures.

Validation: 49 targeted Rust tests, 13 frontend field tests, frontend production
build, strict all-target Clippy, two-launch native Coalesce UI checks, system-action
process regressions, and the packaged distribution/isolated install/native plugin
check passed. Reports are under `target/hotkey-coalesce/`. Existing uncommitted
changes were retained; nothing was published.

## Latest continuation, 14 October 2026

The user resumed built-in/system and dial porting in **Investigate broken plugins**.
No new automatic goal was created. The installed release is now
`5e2f18640dc37a7b41713a03ac14e807f19fd37f70b417ed47b89120b87a24d2`.
The native editor is running this build. Saved profile data and plugin auth files
matched across installation; executable rollback is `~/.local/bin/deckforge.previous`.

Added Hotkey Switch, Close with optional force, Unicode clipboard Text, Timer,
and Mouse Wheel with held horizontal scrolling. Categories now match Stream Deck
and System. See `SYSTEM_ACTIONS_NEXT.md` for original-binary contracts and limits.
Tests cover native forms, host switch/close/timer behavior, and actual timer PCM
on an owned virtual output. Strict all-target Clippy passed before final packaging.
The broad soundboard suite reached its unchanged unsupported GRETSCH import
fixture after audio checks; the focused timer/output checks passed independently.

Bluetooth was independently remade for BlueZ; Spotify gained a local MPRIS
controller. ChatGPT & Codex now uses the Linux IPC socket and verified CLI discovery.
The live installed Codex plugin reports connected with a complete chat catalogue.
Its read-only validation sent no prompts, approvals or task changes. All original
plugin folders are retained under Deckforge's `plugin-backups`.

A Plus LCD background-clear fix also removes untouched boot/screensaver pixels
before normal key/strip replay. HID acceptance was verified; optical confirmation
was requested from the user. See `SCREEN_SAVER_PROTOCOL.md`.

Remaining priorities: direct Unicode typing, Coalesce, richer Open Application
activation/held-close behavior, Key Logic, further dial variants, and individual
Codex action acceptance. Voice/dictation observation remains unavailable on Linux.
New files and edits are still local/uncommitted in this checkout. Preserve them.
Private evidence is in `../evidence/system-actions-next/`; recent live/native/audio
reports are in `target/system-actions-next/` and `target/codex-plugin-linux/`.

## Previous handoff, animated-image phase

The user asked to finish the animated-image work and stop the active goal because
this chat was too long. Do not resume automatic goal work without a new request.
The full Stream Deck desktop port is unfinished. The last rough engineering
estimate was 60–70% overall, with substantial uncertainty around native plugins.

## Project and user constraints

- The repository root contains the app in `streamdeck-linux`; run app commands there.
- Public repository: https://github.com/JackSkellet/deckforge
- Local branch: `codex/streamdeck-linux`; publish to verified origin `main`.
  Inspect/fetch current history before continuing; preserve user changes.
- Native Rust host and Wry/WebKit desktop shell, with an embedded TypeScript UI.
  Dark theme. Build independently; no existing Linux Stream Deck implementation
  as a starting point. No Wine. Rust ports for platform-only plugin backends.
- Use the installed `i-have-adhd` skill. Prefer simple solutions without losing
  functionality. Do not spawn agents unless newly authorized.
- GitHub CI stays manual-only. The user handles long reliability tests.
- Studio LED is skipped. Effects and screensaver completion are deferred.
  Sharing and Smart Profiles go last. Larger plugin and built-in action gaps
  are the next priority. Audio routing was physically accepted by the user.

## Latest delivered work

Folder auto-exit defaults/overrides, a countdown ring, confirmed override reset
and Back-key long-press to the root page are implemented. Key ownership guards
prevent stray releases from navigating. Native/process checks cover Counter,
export/restart, held input and adapted Back through an Action Trigger.
See `FOLDER_EXIT.md` for contracts and limits.

Animated GIF key artwork now works from user images, imported profiles, manifest
images and SDK file/data-URL writes. Animated `setImage` is explicitly requested
as a Deckforge extension even though the official SDK excludes animation.
Encoder `setImage` animates the editor icon separately from LCD feedback.
Targets, user precedence, state changes, original bytes and restart are covered.
See `ANIMATED_IMAGES.md` for timing, budgets and remaining boundaries.

The installed release SHA-256 is `173e85ee2fc937884f2242f430bac91fc2fd4a3dfabf9d4ce946485402301cd4`.
Installation preserves saved state, Discord credentials and the running app.
The user can reopen Deckforge when convenient to load it.

## Evidence and verification

Private evidence is under `../evidence/key-animation/`:
- `sdk-final.json`: unchanged SDK 2.0.4, animated files/data URLs, state/target
  isolation, encoder icons, original-byte export/import and restart.
- `native-final/report.json`: actual WebKit pixels change, Counter works while
  the image animates, and restart works after deleting the original image.
- `static-regression.json`: static PNG/JPEG/WebP and dial behavior still pass.
- `rea-bundle.json` and `rea-snapshot.json`: native decoder timing/loop evidence.

Additional targeted Rust checks cover timing, finite loops, GIF disposal,
frame-count rejection, hardware/editor frames, user priority and page cleanup.
Appearance, display-target, Wheel, Trigger and update-asset checks passed.
Strict all-target Clippy passed. These are simulated-device/native-window checks;
no USB acceptance was newly claimed. REA was exported and closed.

## Remaining scope

Read `FEATURE_PARITY.md`, but distinguish current rows from its historical
baseline sections. Some old OS/account/audio baseline wording is stale; Discord
and Marketplace auth and the native mixer have since been implemented.

1. Broader real plugin coverage and native ports for Windows/macOS-only backends.
2. Text entry, Hotkey Switch, application closing/activation, Key Logic and
   remaining dial/display behavior. Animated WebP/APNG and feedback pixmaps are
   still open, as is exact Windows image/state-reentry parity.
3. Full backup/restore, migrations, undo, system clipboard, icon packs and file
   associations. Windows acceptance of exported profiles still needs evidence.
4. Remaining transports, Mobile/virtual/MCP support, Network Dock, firmware
   updating and physical device checks beyond the tested Plus.
5. User-deferred sharing, Smart Profiles, effects and screensaver completion.

## Operational safeguards

Do not print or publish credentials. User state is in
`~/.local/share/deckforge/session.json`; Discord private auth is under
`~/.local/share/deckforge/plugin-data/`. Public Discord packaging uses an
allowlist and excludes connection tokens. Do not rerun live auth casually.

For an app update, build frontend before Rust because the frontend is embedded.
Use the existing targeted checks and reuse valid results. Install atomically with
`scripts/install-desktop.py --without-bundled-plugins`, compare state/auth hashes
and modes before/after, verify the installed binary hash and leave the running
app alone. `~/.local/bin/deckforge.previous` is the executable rollback.
