# Plugin lifecycle

In Plugins, **Disable** stops the selected plugin and its property inspectors.
Installed files, profile assignments, action settings and global settings remain.
The disabled preference survives application restart. **Enable** reloads the
plugin and presents its visible controls again. A failed launch is shown as a
failure; it does not silently change the enabled preference.

Disabled actions remain visible in the library and assigned controls. New
assignments, test presses, inspector opening, URL callbacks and Restart are
unavailable until Enable is selected. Existing assignments can still be edited,
moved, copied or removed. Other plugins continue running.

## Automatic crash recovery

An enabled plugin whose owned process exits unexpectedly now gets up to three
automatic restart attempts, delayed by 1, 2 and 4 seconds. The Plugins panel shows
the pending countdown and keeps Disable and Restart available. After three
failed attempts, the plugin stays failed with its last error and a log/Restart
instruction. Sixty seconds of continuously connected operation resets the retry
budget. A brief connection or a running but disconnected process does not reset it.

Recovery reuses the existing restart path, validates the package again, assigns
a new process/connection identity and replays visible actions across devices.
Action and global settings remain at their existing identities. Crash detection
immediately retires held inputs, affected sequences and inspectors; a late key
release cannot act on the replacement process. Already-issued external effects
are not undone or replayed by the host.

Disable, Remove and application shutdown cancel pending recovery. Manual Restart
or Enable starts a fresh retry budget. Missing packages, invalid manifests and
unavailable runtimes remain actionable load failures; they are not retried in a
loop. An automatic attempt that cannot load stops immediately. A process that
stays alive but fails to register retains its existing 15-second diagnostic;
a socket-only disconnect permits reconnect without spawning a duplicate process.

These retry delays and reset rules are Deckforge policy. Exact automatic recovery
timing in Elgato's application has not been established.

## Cleanup and persistence

The host saves the preference before stopping the plugin. A failed save leaves
the current process and session intact. Disable releases owned held inputs,
cancels queued sequences using that plugin, closes inspectors and sends action
disappearances for every active device. It then revokes the old connection and
registration before stopping the owned child process. Queued callbacks are
discarded rather than replayed on Enable.

Outgoing cleanup has a bounded 150 ms socket drain before process termination.
A successful drain means the socket sink was flushed, not that a third-party
plugin completed its external effects. A timeout is logged and does not prevent
stopping an unresponsive plugin. Per-launch identities reject messages from old
processes, including writes attempted during shutdown.

This durable disable preference is Deckforge policy. The original application's
Stop and Restart operations are documented, but identical persistence and cleanup
semantics have not been established for the original application.

## Remove and reinstall

**Remove** opens an inline confirmation for the selected plugin and its exact
folder. It retains profile assignments, action/global settings, application
mappings and host-managed private plugin data. Missing actions show question
marks on device previews, including Action Trigger children; saved artwork and
titles remain available for reinstall. Pedal retains its software preview.

A real, user-owned folder directly inside this session's `plugins` directory is
moved to `removed-plugins/<unique-id>/<original-folder>`. The backup directories
are private and existing backups are never overwritten. Other canonical plugin
folders are detached without moving their files. Missing entries can also be
removed. The dialog states which behavior applies. Paths are canonicalized at
load time, so classification uses the resolved folder rather than a historical
symlink used to select it.

The host saves the plugin's removal before stopping its runtime. If saving fails,
the running plugin and inspectors remain intact. If archiving fails after that
save, the error states that the plugin was removed from Deckforge but its files
remain at their original location. A crash between these steps can likewise
leave inert files behind; it does not erase profile data. Reattach that folder
through **Choose folder** or move it before installing a fresh package.

Reinstall the original package through Plugins to restore matching action UUIDs
and reuse host-managed settings/data at the original install path. Files written
inside the old plugin folder are preserved in its backup and are not blindly
merged into a new package. Native Remove does not log out of external services.
Explicit CLI `--plugin` paths attach those folders on launch and override the
saved plugin list; remove that explicit argument to keep an external folder
detached. Normal desktop launches use the saved list.

Live socket ownership follows launch/session identity rather than vector
position. Removing one plugin therefore cannot redirect another plugin's
messages. Remaining inspector indices are updated for every device while the
host mutex is held.

## Update from a package and restore a previous version

Managed plugins have **Update from package**. Deckforge validates and stages the
package while the current plugin keeps running. It checks the plugin UUID,
action collisions, protected-file integrity where applicable, and availability
of the declared Linux/portable runtime and default dial layouts. The review shows current and incoming
versions, including downgrades or same-version replacement, plus added and
removed actions. Applying requires that review's explicit confirmation. A
restart, enable/disable change or removal invalidates an old review.

The replacement exchanges the two directories atomically on the same filesystem.
Only the selected plugin stops; other plugins keep their processes and sessions.
Disabled plugins stay disabled. Profile assignments, current settings and
host-managed plugin data stay at their existing identities. Removed action UUIDs
remain assigned but unavailable. Derived icons and layouts refresh across all
profiles and devices; custom/imported artwork and authored settings remain.

The previous directory is retained under private `plugin-updates` storage.
**Restore version** validates and reviews it before exchanging the directories
back. An immediate process-spawn failure restores the preceding files and attempts
to reload that runtime automatically. Later crashes or failure to register are
reported normally and can be handled with Restore; successful spawning is not a
health guarantee. Restoration keeps current profile edits instead of reverting
the session to an old snapshot. A valid previous version remains available even
if the current manifest is damaged and the plugin appears as unavailable.

A journal written before the exchange identifies the two directories. Normal
restart and process-crash checks recover the predecessor after a completed swap;
uncommitted candidates are never advertised as a previous version. Startup also
repairs unsaved derived image/layout changes before rendering devices. These are
process-recovery checks, not a power-loss durability claim for every filesystem.
At most four reviews can wait simultaneously; unused reviews expire after ten
minutes and their uncommitted staging files are cleaned up. Retained versions
are not deleted automatically.

External/developer folders are not overwritten by package updates. Update those
files yourself and use **Restart**, which reloads their metadata and derived
assets. [Marketplace sign-in and browser installs](MARKETPLACE.md) now download
packages through the user's saved Elgato website session and use this same review
mechanism for replacements. Automatic update discovery remains unfinished.

## Validation

`tests/plugin_enable_interop.py --require-wire-cleanup` uses a cooperative probe
and the unchanged official Counter sample on two simulated devices. It verifies
the probe processes queued cleanup frames before its cooperative shutdown exits.
The probe exits as soon as its held inputs, visible actions and inspectors have
been cleared, with a bounded fallback deadline. SIGTERM can arrive before the
remote message handlers run; socket flush does not establish that ordering.
The fixture also verifies stale registrations and shutdown writes are rejected,
native inspector children are reaped, disabled state survives restart, and other
plugin PIDs and settings are unchanged.

`frontend/tests/native_plugin_lifecycle_interop.py` exercises the actual native
Disable and Enable buttons, preserves an unsaved editor draft and checks the
assigned control and action library states. No physical device or live user
session is changed by these fixtures.

`tests/plugin_uninstall_interop.py` removes the first of two live plugins, keeps
the other backend and its existing native inspector on a second device running,
then performs settings and global-settings exchanges through their original
sockets. It checks input cleanup, archive contents, retained data, stale-session
rejection, absence on ordinary restart and package reinstall with the original
action contexts. Native removal confirmations, managed archiving, external
detachment and retained editor drafts are checked by
`frontend/tests/native_plugin_remove_interop.py` using temporary plugins.
Component tests also cover Cancel/Escape, stale confirmation and busy/error states.

`tests/plugin_update_interop.py` runs successive package versions and a separate
unchanged Counter backend. It checks review/cancel/stale-request behavior,
version markers from the actual processes, two-device settings, disabled-state
retention, missing-action recovery, immediate executable failure recovery and
restart-time Restore discovery. `frontend/tests/native_plugin_update_interop.py`
checks the native review/Cancel/Confirm Restore flow and retained editor drafts;
component tests cover the package chooser flow. Filesystem and host tests cover
journal orientation, recovery boundaries, private storage, failed saves,
changed reviews and derived asset recovery before startup rendering.

`tests/plugin_recovery_interop.py` kills only generated, owned Node children in a
private network/HOME/XDG environment. It verifies recovery and action/global
settings across two simulated decks, stale registration rejection, retirement of
held inputs, an unaffected peer PID, Disable cancellation, three delayed retries,
manual repair and shutdown cancellation. Measured launch gaps were 1.26, 2.501
and 4.498 seconds, including monitor/startup overhead. Runtime unit tests exercise
the healthy-minute reset without a wall-clock sleep. The existing
`tests/plugin_runtime_interop.py` also passes with the new policy. Component tests
check the retry countdown and available Disable/manual Restart controls.

Receipts: `target/plugin-recovery/proof.json`, `runtime.json` and `install.json`.
The tested host is installed with a rollback copy; session/private-data bytes and
modes are unchanged. The user app was not restarted. Full quit/relaunch activates
the new host. This does not establish live-provider recovery or physical effects.
