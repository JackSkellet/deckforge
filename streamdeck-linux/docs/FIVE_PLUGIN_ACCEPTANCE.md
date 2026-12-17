# Five installed plugins: acceptance checkpoint

15 October 2026. The local compatibility implementation milestone is complete
for Discord, OBS, Steam Hub, Bluetooth and Spotify. This is bounded Linux
acceptance, not a claim of full Elgato parity or live verification of every action.
Virtual Stream Deck, Mobile pairing and LED/ring control remain excluded.

The installed manifests retain 66 action identities, including hidden legacy
Spotify actions. Tests exercise the actual installed derivatives where available;
Discord and Bluetooth are independent Linux replacements. No additional
Marketplace plugin is required for this milestone.

| Plugin | Actions | Implemented and checked | Evidence boundary |
| --- | ---: | --- | --- |
| Discord 0.1.3 | 17 | Native RPC routes, held-control cleanup, native forms, notifications/statistics, voice artwork, original Disconnect settings and profile round trip | Mock RPC and private image providers. Earlier live consent/authentication and voice-settings read passed; live operation of all controls remains unverified. |
| OBS 3.0.3.31 derivative | 19 | Real native OBS bridge: recording/pause/chapters, local streaming, replay save, scenes/profiles/collections, sources/mixer/media/filter, studio transitions, screenshots and Virtual Camera output | Native OBS 32.2.1 with generated sources in isolation. Real files/frames decoded. No live streaming account, physical capture input or Flatpak acceptance. |
| Steam Hub 1.3.0.0 derivative | 11 | Library/game/shortcut/status URIs, random/page/slot/dial, latest achievement, Now Playing, Play Timer and Updating feedback | Synthetic library/cache, owned game-like processes and captured URI dispatch. No real game/download/presence change. |
| Bluetooth 1.0.2 | 4 | BlueZ command/error paths, device/radio/disconnect-all/battery actions, native forms, shared theme, status motion and lifecycle cleanup | Simulated writes; earlier live read-only BlueZ discovery passed. Real connection/radio writes and battery-capable hardware remain user acceptance. |
| Spotify 2.5.0.86 derivative | 15 | MPRIS playback/volume/shuffle/repeat, legacy identities, multimedia/Neo layouts, timer expiry, auth callback/refresh and cloud action routing; stale list/search and overlapping volume fixes | Private D-Bus/HTTP providers. Live OAuth eligibility, library/Connect permissions and actual music playback remain unverified. |

## Verification receipts

Receipts live under `target/plugin-compatibility/` and are local artifacts, not
committed vendor packages or portable test guarantees:

- Discord: `discord-stats/` and `discord-avatars/`; 69 backend tests plus native
  inspector, host-render and profile round-trip evidence.
- OBS: `obs-virtualcam/` contains the full final bridge/action run, actual camera
  frame, isolation proof and postflight. Callback regression: `obs-callbacks/`.
- Steam: `steam-library/` and `steam-updating/`; Bluetooth: `bluetooth-motion/`
  and `bluetooth-theme/`, plus helper/installer and native inspector tests.
- Spotify: `spotify-return-values/`, `spotify-auth/`, `spotify-cloud/`,
  `spotify-source-race/`, `spotify-search-race/`, `spotify-volume-queue/`,
  `spotify-local-actions/` and `spotify-repeat-shuffle/`. The final Shuffle check
  covers key toggles, external state, feedback, imported identity and restart.
- `five-plugin-audit/inventory.json` records the current installed manifest/action
  inventory and hashes. Installed host equals the tested release; Spotify/Steam
  helpers and the Bluetooth source tree match the installed copies. Earlier
  receipts remain evidence for their stated versions and affected paths.

## Remaining limits and activation

The Steam observer requires accessible same-user process metadata and a Steam
game ID in the environment. Sandboxes without those identifiers can be missed;
lingering children can prolong Running feedback. Download manifests can lag the
client UI. These are explicit limits of the current observer, not verified
support for every Steam/Proton/Flatpak process arrangement.

Live-provider permissions and physical controls remain acceptance work. Discord
extension availability and Spotify endpoint/account eligibility cannot be proved
by mock-provider responses. Alternate account/cache versions, all configuration
combinations and exact vendor pixel/timing equivalence are also unclaimed.

Installed updates retain complete rollback copies and preserve existing profiles
and credentials. The running app has not been restarted to activate the latest
host/plugin files. Fully quit Deckforge, including its background host, and launch
it again; merely closing and reopening the editor window may retain the old host.

The user-loaded v4l2loopback module remains available for this boot. The dedicated
`/dev/video77` test output was stopped and idle after testing; physical video nodes
were unchanged. No boot configuration was added.

Broader SDK/Marketplace compatibility and remaining desktop feature parity are
separate work, tracked in [plugin compatibility](PLUGIN_COMPATIBILITY.md) and
[feature parity](FEATURE_PARITY.md).
