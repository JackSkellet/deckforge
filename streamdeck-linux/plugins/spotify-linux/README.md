# Spotify for Linux

This is a local adaptation of the user's installed Elgato Spotify 2.5 plugin.
The repository contains a Linux controller and a guarded installer, not the vendor
bundle. Original actions, images, inspectors, settings and Spotify account UI stay
in the installed copy. The adaptation is visibly named **Spotify for Linux** in the manifest and all
root localization overlays; account and inspector translations are preserved.

The original plugin crashes at startup because its data-directory selection only
handles Windows and macOS. Its player router also only implements those systems.
The adaptation adds the Linux directory and router branches, using the session
D-Bus MPRIS interface through `busctl`. It requires no Windows runtime or new Node
dependencies.

## Supported local controls

Play, pause, toggle, stop, next/previous, volume, shuffle, repeat, seeking, opening
Spotify URIs, and current-track metadata/artwork use the local Spotify MPRIS
service. The existing plugin polling loop updates the deck. Spotify must be
running and have playable content. `xdg-open spotify:` handles launch.

MPRIS does not supply a user's saved library, liking tracks, Spotify search,
Spotify Connect device enumeration/transfer, or the cloud playback queue. These
remain the original plugin's Spotify Web API features and require its account
sign-in flow and any applicable Spotify account/API permissions. This adaptation
does not bypass those requirements. Live account sign-in and cloud features have not been verified here. The native
callback, synthetic token exchange and restart refresh are tested below. The vendor's developer clipboard tool still assumes
Windows/macOS. Hidden legacy macOS and Windows Repeat aliases now register on Linux, retaining
their original two-state and three-state cycles. They remain hidden from the
action palette and preserve imported action identities/settings.

## Install

Build Deckforge's release dependencies first. The installer uses its existing
protected-manifest reader in a temporary Rust helper, authenticates the original
manifest against the user's original application reference, and verifies every
required file hash before creating the local derivative.

```sh
python scripts/patch-spotify-linux.py \
  "$HOME/.local/share/deckforge/plugins/com.elgato.spotify.sdPlugin" \
  --reference-app /path/to/original-stream-deck-reference
```

The entire original directory moves into the sibling `plugin-backups` directory.
The derivative has a plain manifest with the original action declarations, an
explicit Linux identity, and no vendor integrity/Marketplace table. Deckforge's
protected-package validation is unchanged. The installer refuses unfamiliar
bundle layouts and is idempotent for an identical adaptation.

Restart **Spotify for Linux** in the plugin panel after installation. A vendor
package update replaces this adaptation; re-run the installer against the newly
installed original only if its guarded patterns still match.

## Verification

```sh
python tests/spotify_linux_interop.py
python tests/spotify_linux_interop.py \
  --plugin "$HOME/.local/share/deckforge/plugins/com.elgato.spotify.sdPlugin"
```

The tests use a private real D-Bus service and network namespace, never the user's
Spotify playback. With `--plugin`, a private bundle copy and HOME are used. They
verify metadata conversion, playback, volume clamping, shuffle, repeat, negative
seeking, URI dispatch and absent-player behavior. With `--plugin`, the real host
runs in USB simulation mode and its original Spotify Playback and repeated Volume
key actions reach the private MPRIS service through actual key-down/key-up events.
The original state-consumer methods also run against the controller, verifying
that volume and position feedback remain numeric. Receipts and the private host
log are saved under `target/plugin-compatibility/spotify-return-values/`.

Live read-only checks also found Spotify's MPRIS service and read its stopped
state/volume. Actual music playback, account sign-in, and physical key use remain
separate user checks.

## Rollback

Disable the plugin, move the derivative directory aside, then restore the entire
original directory from the printed `plugin-backups/spotify-...` location to
`plugins/com.elgato.spotify.sdPlugin`. Enable/restart it. This restores the vendor
package exactly, including its authenticated manifest; the original package will
again lack Linux support. Existing deck assignments and host settings are not
changed by the installer.


## Volume and seek feedback repair, 15 October 2026

The initial Linux controller returned `true` after writing volume or seeking.
The original plugin directly assigns `changeVolume` and `skipBySeconds` return
values into its numeric player state. That allowed the D-Bus command to succeed
while corrupting feedback until the next poll. The controller now returns the
clamped volume percentage and reads the actual Position after a seek, in seconds.
Nonfinite volume and unsafe/nonfinite seek offsets are rejected before dispatch.

A regression test failed on the old `true` return. The repaired controller passes
private real-D-Bus checks, original state-consumer replay and original Volume key
input through the real host. This covers numeric feedback, not live Spotify's
seek timing or account/cloud authorization. A plugin restart or reopening Deckforge
activates the installed helper. The previous adaptation is retained at
`plugin-backups/spotify-20261015T191114307917Z`; the authenticated original backup
is unchanged. All 15 action IDs and session/private-data bytes/modes are preserved.


## Account callback acceptance, 15 October 2026

```sh
python tests/spotify_auth_interop.py --plugin /path/to/com.elgato.spotify.sdPlugin
```

This fixture replays the original `beginAuthorization` method without its browser
opener, checks the generated PKCE challenge/state/redirect URI, then seeds those
settings into a temporary native Deckforge instance. The unchanged plugin backend
receives real native `streamdeck://plugins/message/com.elgato.spotify/auth`
callbacks. Wrong state, denied consent and missing code are rejected before token
exchange. A valid callback exchanges a synthetic code, resolves a synthetic
profile, bootstraps empty playlists, and persists the synthetic token. After the
host stops, the fixture expires that private token and restarts; the original
plugin refreshes it and persists the rotated refresh token.

Only HTTP responses are replaced, using a Node preload in the private process.
The real bundled auth logic, SDK events, host IPC and settings storage execute.
Explicit empty replies cover the plugin's background account/library reads;
unexpected HTTP requests fail the test. Native host logs are checked for callback,
PKCE and token leakage. No browser consent is submitted, no Spotify endpoint is
contacted, and user files remain untouched. Networking, D-Bus, display, HOME and
plugin data are isolated. Receipt: `target/plugin-compatibility/spotify-auth/`.

This proves the local sign-in plumbing, not live Spotify consent/client eligibility,
account permissions, nonempty cloud library rendering or Connect playback. The
begin method is source replay, not a click through the original inspector. No
production code change or installation was required by this acceptance check.


## Imported legacy Repeat actions, 15 October 2026

The bundle declared both legacy Repeat actions but registered their handlers only
on their original operating systems. An imported macOS Repeat key therefore did
nothing on Linux. The guarded installer now also registers both existing classes
on Linux. No replacement handler or setting conversion is introduced.

`tests/spotify_repeat_interop.py --plugin PATH` reproduced the missing registration
before the repair and passes with the installed source. The fixture exports and
imports profiles with the original action UUIDs, then drives actual key events
against a private MPRIS provider. macOS toggles None → Playlist → None; Windows
and current Repeat cycle None → Playlist → Track → None. Key feedback follows
those modes. An external Track mode appears as On for the two-state macOS action,
which then toggles it off. Unknown settings and execution survive host restart.
The manifest's action visibility, states and OS metadata remain unchanged.

The test uses generated profile archives with original identities; it is not an
archive exported by a live Windows/macOS installation. It does not change live
Spotify playback. Receipt: `target/plugin-compatibility/spotify-repeat/`.
Installed bundle SHA-256:
`7e4d45ef50c555edf32622f8ac0249fa98e08b8cb54ef95d37c3106d1c6bbcd8`.
The prior adaptation is retained at
`plugin-backups/spotify-20261015T192506332197Z`. All 15 action IDs and private
settings are preserved. Restart the plugin or reopen Deckforge to activate it.


## Cloud-action selection and error handling, 15 October 2026

`tests/spotify_cloud_interop.py --plugin PATH` runs the original backend through
real host key input with private MPRIS and synthetic HTTP responses. Two owned
playlists and a current track exercise Like/Unlike, playlist Add/Remove, and
Play Collection with an explicit playlist and playback device. A 401 write causes
one token refresh and retry. A denied playlist write rolls back optimistic key
state, displays an alert, and can be retried successfully. The test verifies exact
request targets/bodies; it never contacts Spotify or changes a real account.

The two-playlist case exposed an initialization race in the original list-action
lifecycle. A late `lb.ready` continuation reapplied the original appearance
settings after a newer settings edit, selecting the first playlist instead of the
chosen one. The local adaptation now applies the current instance's settings and
checks that the same instance still owns the action. A removed/replaced instance
cannot apply stale settings. `tests/spotify_source_race.cjs ORIGINAL PATCHED`
reproduces both failures with the actual source class and deferred readiness;
the cloud integration proves the selected second playlist reaches the request.

Installed bundle SHA-256:
`810976e5c51c68db9ca1c226a441b7a5d06e3393c7524b83ca161dfd831f2e57`.
Prior adaptation: `plugin-backups/spotify-20261015T195101535162Z`.
All 15 action IDs, helper, manifest, inspectors and private settings are unchanged.
Restart the plugin or reopen Deckforge to activate the repaired lifecycle.
Receipts: `target/plugin-compatibility/spotify-cloud/` and `spotify-source-race/`.

The original bundle uses both `/me/tracks/contains` and newer library routes.
Synthetic acceptance proves its local routing/feedback, not live endpoint
availability, account eligibility, consent or Spotify permissions. Core Queue, Search and Connect paths have additional acceptance below. Other
variants and live-service behavior still need separate checks.


## Search responses, Queue and Connect, 15 October 2026

The populated cloud fixture now verifies a Queue dial jumping to the second track
with the current playlist context/track offset, a Connect dial selecting an
inactive device, and a Connect key selecting its configured device. Search runs
two queries with deliberately reversed response order and verifies that the key
plays the latest result on the selected playback device.

That test reproduced another original lifecycle bug: `runSearch` applied an old
response after the user had entered a new query. The local adaptation captures
the action instance and settings object and checks both after asynchronous work.
Stale responses cannot save results or change the active query; a removed instance
cannot update its replacement. An outdated empty-result retry is also cancelled
before another request. Current searches retain the original retry behavior.
`tests/spotify_search_race.cjs ORIGINAL PATCHED` deterministically reproduces all
three failures using the original method and checks the repair. The real-host
cloud fixture passes the delayed-response case and result playback.

Installed bundle SHA-256:
`e389b0c0238b4b6f785744a1a492148dffd0be9dd67a9b697df16354ae2ca795`.
Prior adaptation: `plugin-backups/spotify-20261015T195745232214Z`.
All 15 action IDs, helper, manifest, inspectors and private settings are retained.
Restart the plugin or reopen Deckforge to activate. Receipts are in
`target/plugin-compatibility/spotify-cloud/` and `spotify-search-race/`.

These checks use the original actions, SDK and actual host input with private
MPRIS/synthetic HTTP. They establish local request/selection behavior, not a live
Spotify device transfer, audible playback or provider permissions. Other search
result types, queue contexts and Connect lifecycle variants remain separate.


## Multimedia, volume ordering and Sleep Timer

The multimedia dial and Neo Now Playing action send inline layout objects. The
host now accepts these through its existing bounded layout renderer; see
[inline layouts](../../docs/INLINE_LAYOUTS.md). SVG text without a font family
uses a readable system sans-serif fallback instead of an arbitrary symbol font.

Rapid relative volume writes previously read the same initial value and lost
steps. The Linux controller now queues its volume read/write operations, including
absolute changes, while keeping independent state reads available. A failed write
still reaches its caller and does not prevent the next queued change.
`tests/spotify_volume_queue.mjs ORIGINAL UPDATED` reproduces lost increments and
checks ordering and failure recovery. This does not serialize changes made by
other applications; each queued relative adjustment reads the current volume.

`tests/spotify_local_actions_interop.py --plugin PATH` drives the actual original
multimedia dial through metadata, volume increments/decrements, five rapid turns,
play/pause and held left/right touch commands. It checks Sleep Timer cancellation
and a full one-minute expiry against a private player, then verifies Neo artwork
and metadata updates. No live playback, account or physical device is changed.
The `--neo-only` continuation reuses a completed local-phase receipt only when the
host, plugin and helper hashes match. Receipts are stored under
`target/plugin-compatibility/spotify-local-actions/`.


The verified host and queued-volume helper were installed on 15 October 2026.
Host SHA-256: `2fa7ff03ec3c2eb45cd0142c15a8258e42afc19a89859f15ab22220361a88e21`.
Helper SHA-256: `7812ea9af6dba386c5545f530cc9d170e3841e82390f3479941b69e64b9dddfd`.
The original adapted JavaScript bundle is unchanged by this update. Whole-plugin
rollback is `plugin-backups/spotify-20261015T201926402235Z`; host rollback is
`~/.local/bin/deckforge.before-inline-layouts-20261015T201926402235Z`. The older
`deckforge.previous` was preserved. Restart Deckforge to activate both updates;
reopening only the editor window does not restart its background host.
