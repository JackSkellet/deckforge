# Steam Hub for Linux

Local adaptation of the installed Steam Hub 1.3.0.0 plugin. The repository contains
only the Linux observer and guarded installer. Vendor code, images, inspectors
and bundled profiles are not redistributed.

The original bundle discovers Linux Steam libraries and launches Steam URLs, but
its app-state reader returns an empty map outside Windows. Its four-second status
poll and one-second timer are also Windows-only. The adaptation enables those
loops on Linux and observes same-user processes carrying SteamAppId or SteamGameId.
It also detects whether the native Steam client is running. The original library
reader supplies app manifests for Updating feedback; no second VDF parser or
library-discovery implementation is added.

All 11 action identities and existing settings remain intact. Now Playing and
Play Timer update as game processes appear and exit. Launch actions can use the
same running-state feedback. The observer reads bounded environment data, retains
only game IDs and never logs process environments. It ignores inaccessible,
foreign-user, exited and zombie processes and checks process start identity.

## Installation

```sh
python scripts/patch-steam-linux.py \
  "$HOME/.local/share/deckforge/plugins/com.unai-gonzalez.steam-hub.sdPlugin" \
  --reference-app /path/to/original-stream-deck-reference
```

The installer reuses Deckforge's authenticated manifest and required-file checks.
It rejects unfamiliar bundle patterns, stages the derivative and retains the
entire original under `plugin-backups/steam-hub-<timestamp>`. An identical second
installation is a no-op. The derivative is explicitly named Steam Hub for Linux;
its plain manifest does not claim the vendor's original integrity signature.
Deckforge's normal protected-package validation is unchanged.

Restart the plugin or reopen Deckforge to load the installed adaptation. A vendor
update replaces it; only rerun the installer if its compatibility guards pass.
To roll back, stop the plugin and restore its complete original backup directory.

## Evidence and limits

`tests/steam_linux_state.mjs` reproduces the original empty Linux map, checks the
patched state/timer paths, validates fixture identities and observes an owned
sleep process with a test SteamAppId through real `/proc`.

`tests/steam_linux_interop.py` authenticates and adapts a private copy of the real
plugin. A separate network namespace, temporary Steam library and USB-simulated
Deckforge host verify registration, Now Playing image changes, advancing Play Timer
frames and clearing activity after the owned process exits. No game is launched,
no account is contacted and no physical deck is used.

Updating now maps the manifest's `Update Running` bit (256), excluding `Update
Paused` (512), and requires a live same-user Steam client. `Update Required` or
`Update Started` alone do not mean an active update. Running-game observation
remains independent. Existing file-based download progress is retained.
The low-bit names are corroborated by [Lutris's manifest reader](https://github.com/lutris/lutris/blob/master/lutris/util/steam/appmanifest.py);
local Steam content logs also distinguish queued, running and started states.
This is a Linux mapping, not proof of exact Windows registry timing equivalence.

The private real-host test feeds active, paused, queued, started-only and completed
manifest states and an owned executable named steam. It verifies the original
amber badge and suppresses stale update flags when that process exits. It never
starts the real Steam client or downloads a user game. A real download remains an
acceptance boundary: manifests may lag the client UI or retain old state. Sandboxed games whose process metadata is
inaccessible, games without the Steam ID environment, lingering child processes,
additional action combinations and live game/client acceptance remain open.
Latest-achievement parsing and core library/URI actions have the evidence below.
The process state cache lasts two seconds; the original status loop refreshes
every four seconds. Physical gameplay remains a user acceptance check.

REA summary Evidence `ev_fccd17c13be602cef68b71246245e86c29b9989b0c10d0871194d0b9a43dcc6d`
records the original package. Semantic analysis was partial after its heap limit;
the focused original-function replay and real-host tests establish the named
behavior independently. Original bundle SHA-256:
`762a8810c6aba9efd9cb2bc39124c7c8e1be21ea963c62f77451c7dd5ab8ea39`.


For upgrading an existing adaptation, prepare a new copy from its authenticated
original backup and run the guarded installer on that copy. Keep the existing
adaptation as a second rollback directory before replacing it. The installer
intentionally refuses to overwrite a differing adaptation in place.


## Library, URI and achievement acceptance

`tests/steam_library_interop.py --plugin PATH` runs the installed adaptation against
three generated app manifests and a synthetic local account/stats cache. It covers
Launch, Random (no immediate repeat), fixed library slots, Next Page, Library
shortcut, explicit Away status, game Community Hub, library dial rotation/launch/
store tap, and latest achievement for an owned test process. The achievement uses
two binary-VDF entries; the later unlock's name and distinct icon are verified in
the actual rendered image. No production change was needed for these paths.

Steam executable and fallback `xdg-open` dispatch both reach test-owned capture
scripts. The test checks exact single-argument URIs, then restarts without the
private Steam executable to verify fallback. It never launches the real client,
changes presence, opens a real game page or starts a game. All Steam data, account
identity, art, processes and networking are private; the helper only observes the
owned sleep process as a fixture game. Receipt, captured URI list and rendered
achievement: `target/plugin-compatibility/steam-library/`.

Together with the activity/timer/updating fixtures, every declared action type
has basic Linux acceptance evidence. This is not every configuration combination:
collection filters, alternate sort orders, long-press variants, achievement ratios,
changing account/cache formats and actual Steam client behavior remain separate.
