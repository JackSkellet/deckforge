# Profile-library backups

Open **Profile backups…** in the sidebar. Save action edits before creating a
backup, because the archive contains saved profiles.

**Create backup…** exports every associated device's profiles, including pages,
folders, pins, settings, assigned artwork and embedded media. **Choose backup to
restore…** shows the incoming profiles and unavailable action types. Check the
replacement confirmation before selecting **Restore profiles**.

Restore replaces the whole library and clears its edit history and action drafts.
Unrelated drafts, such as an unfinished standalone icon design, are retained.
A recovery backup of the current library is created first under
`<state>/profile-recovery`; its path is shown after completion. Use the same restore
workflow to return to that recovery backup. Recovery copies are retained.

Device identities present in the backup retain their profile assignments. Unknown
devices become offline entries; copy their profiles to a connected device when
needed. Associated devices absent from the backup receive an empty default profile.
Native profiles without a device identity use the selected compatible device or
an offline entry for their model.

Plugin installations, account sessions and global credentials are kept separately.
Action settings remain part of each profile. Icon packs and editable icon designs
are separate libraries; images already assigned to profiles are embedded.

Read-only inspection remains available without starting the host:

```sh
deckforge profile-backup /path/to/profiles.streamDeckProfilesBackup
```

It reports profile identities, names, models, page/action counts and dependencies,
without printing settings or resource names. The CLI reports plugin availability
as `not_checked`; the desktop review compares against its loaded action catalog.

## Automatic update backups

The desktop installer now creates a private saved-library backup before replacing
an executable when an existing session is present. It prefers the installed
version's backup command and uses the new binary when upgrading from an older
version without that command. Failure stops installation before the executable,
launcher or packaged assets are replaced. Reinstalling identical executable bytes
does not create another update backup.

Copies and their small receipts are stored in `<state>/profile-backups`, with a
private directory and files. They use the same `.streamDeckProfilesBackup` format
and restore review as manual backups. The dialog lists the latest 20 copies;
**Review backup** opens the usual confirmation before any profiles are replaced.

Use **Schedule** to opt into hourly, six-hourly, daily or weekly copies while
Deckforge is running. Scheduling defaults to Off. **Keep copies** defaults to All;
choosing a limit applies retention only after a successful backup. Recovery copies,
exports outside this folder, unreceipted files and modified archives are preserved.
**Back up saved profiles now** creates an immediate managed copy. Preferences and
last success/error state survive restart. Failed scheduled exports retry after
five minutes; missed intervals do not create a burst of copies.

The export reads one atomically saved session and does not launch the host,
plugins or devices. It can run while Deckforge is open. It includes saved profiles
for every device and excludes the separate global account map. Unsaved editor
drafts and edits made after that snapshot are not included. The installer does
not restart the running app. On the first startup of a different executable
build, Deckforge makes another saved-library snapshot before migration or other
session writes. This protects edits made between installation and later relaunch.
Failure leaves the previous build marker and session intact. Ordinary restarts
of an unchanged executable do not make redundant startup copies.

The same command can be invoked explicitly:

```sh
deckforge backup-saved --state /path/to/deckforge-state --reason manual
```

The archive is roundtrip-checked and its device/navigation metadata validated
before publication. Existing paths are never replaced. Invalid sessions or unsafe
backup directories fail without rewriting the source session. Older flat saved
sessions are projected into a backup using the existing library migration code,
while the original session stays untouched. If no device identity was saved, the
backup uses an explicit offline legacy identity rather than guessing hardware.

[Elgato's guide](https://help.elgato.com/hc/en-us/articles/360048424432-Elgato-Stream-Deck-How-to-Back-Up-and-Restore-Profiles#h_01G6XDX2VQWSE3M4WVCAKDRY7R)
identifies update-time profile copies as automatic backups. Scheduled snapshots
supplement that protection rather than replace it.

## Supported archive input

The reader accepts ZIPs containing `Profiles/<uuid>.sdProfile/` trees and a shared
`Resources/` directory. It also accepts the older layout with `.sdProfile`
directories directly at the archive root. It accepts umbrella manifest versions
2.0 and 3.0, plus a validated subset of version 1.0 described below. Manifest
version must not be confused with the older ZIP directory layout.

Every profile uses the existing page/action parser. Unknown profile fields,
original assets and global archive entries remain available internally. Bundles
share the archive storage instead of copying every resource for every profile.
Each bundle exposes its own files and referenced resources; modern bundles add
standalone package metadata for the existing single-profile loader.

Limits are 256 profiles, 10,000 archive entries, 32 MiB per file, 512 MiB compressed
and expanded archive data, and 128 MiB per profile including referenced resources.
The reader rejects unsafe paths, symlinks/special files, duplicates, case collisions,
ambiguous roots, missing pages/resources and unsupported umbrella versions.

## Reference evidence

[Elgato's backup guide](https://help.elgato.com/hc/en-us/articles/360048424432-Elgato-Stream-Deck-How-to-Back-Up-and-Restore-Profiles)
describes a confirmation before replacing existing profiles. Backups preserve
action assignments but do not include plugin installations.

Static analysis of the supplied Windows 7.6 executable, SHA-256
`2963df27b13f97e5736e3f931348d89d2f693109f3cb9dc3c9899300e35ea9e3`, establishes:

- `0x14039dd10` stages profile and resource stores as `Profiles` and `Resources`
  before calling ZIP writer `0x1403cb540`.
- `0x1403c0650` extracts the backup, uses `Profiles` when present, and otherwise
  moves top-level `.sdProfile` directories into it. Missing `Resources` is created.
- `0x1403ee0e0` loads the resulting profile store. `0x14043e490` dispatches umbrella
  versions 1.0, 2.0 and 3.0 through separate readers.
- The version 1 reader at `0x14044b9f0` uses flat `DeviceModel` and `DeviceUUID`
  fields and a different page migration. Its page importer, navigation helpers,
  title reader and 48 action UUID aliases are traced in
  `target/profile-backups/v1-reference/findings.md`, with exported REA evidence.

REA records and a reusable analysis snapshot are in
`../evidence/profile-backups/`. This is static format evidence. No vendor code
was executed and no vendor-generated complete backup has been tested yet.

## Transactions and preservation

Export reuses the individual-profile exporter, merges shared resources without
ID/file collisions and validates the complete archive before publishing it.
Existing destinations receive a private recovery copy. Package metadata and
unknown files remain preserved. Repeated export/restore cycles keep resource
paths and retained metadata bounded instead of nesting them on every cycle.

`Deckforge/Library.json` preserves Linux device ownership, active navigation,
smart-profile rules and bundled-profile ownership. It has its own version and
validation. These extra fields do not imply that the official application uses
them. Original-format archive acceptance by that application remains untested.

Restore binds approval to the source hash and reviewed destination profile list.
It validates all device projections, stages owned archives and saves the canonical
library once. Save failure rolls back memory without releasing held inputs or
publishing plugin lifecycle events. After commit it refreshes all device runtimes;
any later refresh failure is reported as a saved restore that needs a refresh.

Profile IDs remain stable, while runtime contexts and media cache namespaces are
fresh. Staging cannot overwrite resources used by current actions. The original
backup is retained privately so unused and unknown global data can survive later
exports. Source archives and old assets are retained; cache cleanup is not part of
this operation. Preparation defers source-file publication until profile parsing
has succeeded.

Desktop opening and file drops now enter this same review. Repeated opening of
the same file preserves its review identity; another backup requires resolving
the current review. See [file opening](FILE_OPEN.md).

Real vendor-produced backup fixtures and official-app import acceptance remain
open. Physical device acceptance belongs to the user.

## Version 1 migration

Backup inspection converts the old root Actions page and nested
`Profiles/<UUID>.sdProfile` pages into the current in-memory format. It reads page
order from the old Next-page links, maps flat device metadata and retains profile
identity, application binding and ownership fields. Folder assets remain relative
to their original directories. Review still requires explicit restore consent;
inspection does not change the source archive or saved library.

The old root page receives a deterministic local UUID so review and restore agree.
An explicit empty pinned page represents the native reader's zero Default value.
These are Deckforge representations, not the reference app's random-ID behavior.
Unknown fields, assets and orphaned pages remain preserved. Every changed original
manifest is copied byte-for-byte beneath that profile's `Deckforge/LegacyV1/`.
Later exports contain normalized manifests and these archival originals; repeated
cycles do not migrate or scale fonts again.

Explicit legacy font fields (`FFamily`, `FStyle`, `FSize`, `FUnderline`, `TitleShow`)
become current title parameters. Size is rounded after multiplying by 4/3, as in
the reference migration. Missing fields use Deckforge's title defaults; matching
the vendor's omitted-style defaults and exact font metrics remains unverified.
The 48 traced historical action aliases are applied only to action records,
clearing their stale Plugin metadata. Arbitrary plugin settings remain opaque.
Known Routine/RoutineAlt action arrays become the host's two sequence groups;
generated nested-action cases are tested, but all historical sequence variants
and absolute image-path relocation are not claimed supported.

Conflicting Next-page targets, missing folder targets, mixed old/new schemas,
invalid coordinates, unsupported title styles and archival path collisions fail
before restore. The reference reader silently drops some malformed actions and
orphaned pages; Deckforge rejects unsafe conversions and retains valid orphans.
Ordinary duplicate folder links remain valid host links, with navigation bounded
by the existing 64-level folder limit. Imported action availability still depends
on installed plugins and their Linux compatibility.

## Verification

Saved-library tests restore two devices, preserve action settings and account
globals, and reject malformed metadata/symlink destinations before publication.
`tests/automatic_backup_interop.py` runs the compiled exporter with a running and
an offline private host, verifies three profiles/two devices, private-global
exclusion, no plugin execution and invalid-state refusal. Installer tests cover
backup-before-replacement, failure stopping the update, first-upgrade fallback and
identical-binary suppression. Receipts are under `target/profile-backups/automatic-*`.

Managed-policy tests cover due times, failure cooldown, clock rollback, build-change
snapshots, malformed state, locking and retention's ownership/hash checks. The
native test `tests/native_automatic_backups_interop.py` runs the actual background
worker, changes schedule/retention through the rendered controls, creates copies,
verifies the retained list and reopens its restore review after restart. Screenshots
and receipts are under `target/profile-backups/scheduler-native/`. The compiled
offline test also exercises the real startup entrypoint with late saved edits.

Rust tests exercise modern and legacy archive layouts, original byte retention,
shared resources, nested actions, safe inspection output, and malformed archives.
The ordinary profile parser tests guard the shared-parser refactor.

Version 1 tests additionally cover linked page order, folders, title conversion,
action aliases, legacy sequences, opaque settings, collisions and full restore
followed by repeated exports. They caught and fixed a resource walker inserting
`Controllers: null` into legacy Actions pages. The native fixture
`tests/native_v1_backup_interop.py` checks actual page/folder navigation, rendered
font parameters, export and restart after deleting its source backup, on a private
desktop with no plugins or devices. These fixtures are generated from static
evidence; they are not vendor-produced complete backups.

`tests/profile_backup_interop.py` runs the compiled CLI against generated backups
containing five unchanged official SDK profile fixtures. It checks both archive
layouts, source hashes, a constructed version 3 profile with a shared resource,
settings exclusion and rejected missing-resource/traversal/version 1 inputs. The
command must leave its input and private HOME unchanged. Receipts are retained in
`target/profile-backups/interop.json`.

The workflow adds exporter tests for conflicting resources, unavailable plugins,
nested actions, animated-image bytes, destination protection and repeated cycles.
Host tests cover two-device restore, smart rules, read-only bundled ownership,
recovery, persistence-failure rollback without lifecycle events, cache separation,
offline devices and unused global archive data. Four frontend tests cover review,
explicit consent, recreation, errors, retry and automatic-backup settings.

`tests/native_profile_backups_interop.py` exercises the actual WebKit dialog with
three profiles across two simulated devices. It verifies hide/show review
retention, unchecked consent after recreation, restored identities/settings,
unrelated draft retention, recovery contents, original image bytes, excluded
account globals, and restart after deleting input files. Dialog controls are
checked at 500px and normal width. OS file chooser interaction is not automated.

Current workflow receipts, screenshots, build logs and installation/rollback
information are in `target/profile-backups/workflow/`. Private HOME/XDG, a network
namespace, private Xvfb and simulated devices isolate the native fixture. The
running user app is not restarted during installation.

## Session save recovery, 16 October 2026

The canonical session file now uses a fresh, private temporary file in its own
directory for each save. The host writes and flushes the complete JSON before
atomically replacing the session file, then flushes the containing directory.
Existing `session.tmp` files or symlinks are left untouched. New session files use
mode 0600, including when an old temporary file had different permissions.

Flushing the file alone does not flush the renamed directory entry; see the
[Linux fsync contract](https://man7.org/linux/man-pages/man2/fsync.2.html).
Replacement is the commit point. Failures before it return an error and leave the
canonical file intact. A directory flush error after replacement is logged as
unconfirmed durability; it does not trigger an in-memory rollback to stale data.

Plugin/backend and property-inspector action/global settings now restore their
previous host values on pre-commit failure, before sending change notifications.
This includes absent global settings and nested child settings mirrored into
parent records. Profile/page rename failures likewise restore their names and do
not create an Undo entry. This is focused transaction coverage, not an audit of
every other mutation path.

`tests/session_save_interop.py` uses a test-only preload shim in a private simulated
host. It checks syscall order, interrupts a partial write and a flushed-but-not-
published write, interrupts after replacement, and injects file/directory flush
errors. Every restart reads a complete old or new session and preserves action
settings plus opaque plugin globals. Failed ordinary writes clean their temporary
file; abrupt termination can leave an ignored private temporary file behind.
The test does not simulate loss of the kernel's disk cache or physical power loss.

The SDK3 native inspector/two-plugin settings fixture and native Counter Undo/Redo
fixture still pass through the new writer. Host tests cover stale temporary
symlinks, private permissions, publication failure cleanup, settings rollback and
profile/page rename history. Evidence: `target/session-save/`. No live user
profile, credentials, desktop session or USB transport is used for fault injection.

## Library edit transactions, 16 October 2026

Profile/page creation, deletion, duplication and reorder, folder creation,
pinning/exclusions and profile/page/folder navigation now prepare a replacement
library before publishing it. The host validates and saves the graph, including
page cursors and folder paths, before releasing held controls or sending plugin
appearance/disappearance events. Failed publication restores the old graph and
keeps navigation, held controls and Undo history unchanged. Successful page-order
changes still redraw indicators when the active page itself stays the same.

The existing profile-change transaction is shared with these operations. Its
post-commit refresh no longer performs a second session save. Other callers of
the ordinary refresh path retain their existing behavior; this change is not a
blanket transaction wrapper for every editor, device or plugin-install command.
A refresh error after a committed save is explicitly reported as already saved.

The SDK's first declared-profile switch now stages the imported profile, binding
and cursor together. If publication fails, only its uncommitted owned source copy
is removed; the original package is preserved. Returning to the previous profile
clears the previous-profile reference in that same commit. Read-only, ownership,
device-model and page-index checks remain in force.

The failure matrix covers 13 edit/navigation cases, plus two-device held-input
isolation and first-use SDK import cleanup. Every checked baseline edit leaked
some library/navigation/history state; the corrected paths preserve it. Page and
profile creation also pass six process interruption/I/O-error scenarios each.
Native editor tests cover create/duplicate/delete dialogs, reorder with Undo/Redo,
indicator redraw, folders, pin exclusions, cursor restoration, restart and
byte-exact original artwork export. Existing folder auto-exit/Counter, native pin
controls and unchanged LightsOut/SDK bundled-profile flows pass. Evidence is in
`target/library-transactions/`; tests use private state and simulated devices.

## Canvas edit recovery, 16 October 2026

Assigning, replacing or removing a canvas control now uses the staged library
commit. Validation and session publication happen before replacing live controls,
closing inspectors, releasing held inputs or announcing plugin lifecycle changes.
A failed save leaves the working action, its frame, held input and pending wheel
pulse intact. Successful replacement releases the old owner before disappearance
and new appearance; a later release cannot target the replacement action.

Editor `settings` and `settings_patch` requests now share the SDK settings rollback
helper. Pending Open Application holds and dial-shortcut cleanup run only after
settings publication. If shortcut cleanup itself fails after that commit, the
error explicitly states that settings were saved; settings notifications still
reflect the committed value.

Five real-host file-flush-failure cases reproduce the old in-memory changes and
now preserve both memory/history and canonical file bytes. Host tests additionally
cover open inspectors, wheel child pulses, inert pending app holds, balanced
replacement lifecycle and an unaffected second device. Native Counter tests inject
a failed Save, verify the draft/live settings/history remain separate, retry, and
exercise assignment/replacement/removal, Undo and restart. Evidence is under
`target/canvas-transactions/`.

The native fault test uses existing test-only progress IPC to arm its private
preload shim; the editor's restrictive network policy remains unchanged. No
production failpoint is introduced. These are individual-command guarantees;
combined multi-request Save batches and raw container editing remain separate
mutation paths requiring their own evidence.
