# Discord voice-channel and server artwork

Discord for Deckforge 0.1.2 implements the imported Voice Channel `icon` modes.
Select **Dynamic** in Plugin settings to show participants when that action's
channel is selected. **Static**, and dynamic actions for another channel, use the
configured server's icon. Missing images use local placeholders; disconnect
restores the bundled artwork.

Dynamic artwork shows up to three participants, prioritizing current speakers
and then recent speakers, with a total participant count. It updates on join,
leave, speaking, mute and deafen events. The one/two/three-avatar geometry follows
the inspected original; colors, badges and placeholder artwork are independent.
A full snapshot of the same channel preserves newer speaking metadata and removes
departed members. A channel change clears that metadata. Explicitly tagged events
for a previous channel and late channel details are rejected. Successful join/
leave replies update the scoped voice subscriptions immediately; failed selections
preserve them. Request revisions prevent an old selected-channel query from
undoing a newer observed channel selection.

Imported `channel: "[leave]"` now means Disconnect, as in the original plugin.
It sends `SELECT_VOICE_CHANNEL` with a null channel ID. New explicit Disconnect selections save `[leave]` in version 0.1.3. The Linux
editor's existing empty-string value remains valid and survives unrelated edits.
Both show current activity while joined to any voice channel. The native inspector
value survives profile export, fresh import, restart and re-export; acceptance by
the official Windows/macOS application still requires its own check.

## Server Statistics

Version 0.1.3 uses the configured server image with independent Messages and
Active/Online badges. Disabling a counter removes its badge. An unavailable online
count is `?`, distinct from zero. With both counters disabled, the card shows the
server name; a missing image uses initials. Connection and permission errors
restore the bundled icon and keep their explicit status title.

Counts remain the existing observed-session metrics. Message counts are not fetched
historical unread totals, and active users are distinct recent message authors.
Artwork uses the same bounded loader/cache as voice icons; switching servers
cannot retain the previous server's image. Badges are composed into the image so
a user title does not replace the count data. Artwork is independently designed;
exact vendor Server Statistics pixel composition is not claimed.

## Image loading and lifecycle

- Fetches begin only after authenticated Discord connection. They use public
  Discord CDN avatar/server paths with no authorization or cookies. Server URLs
  must match the configured guild and the exact HTTPS CDN origin. The generated
  paths follow [Discord's image reference](https://docs.discord.com/developers/reference#image-formatting),
  including legacy and migrated-account default avatars.
- Up to four downloads run concurrently, coalesced by image identity. Each has a
  five-second timeout and 2 MiB response limit. Redirects are rejected. PNG/JPEG/
  WebP/GIF inputs must fit 1024×1024; only a static frame is used. Images normalize
  to a 96×96 PNG before reaching the renderer, which receives no external URL.
- The plugin retains at most 64 normalized images in memory. Failed entries are
  cached for 60 seconds while retained. Disconnect clears the cache and cancels
  requests; context changes cancel unused work. Request identities and connection
  generations reject old completions, including same-URL replacement races.
- Both action states receive the current artwork. Identical frames are suppressed.
  Static/reset operations cannot reveal an old dynamic image from the other state.
  User icon overrides retain Deckforge's normal precedence.

The plugin does not write an image cache to disk. Deckforge's existing private
session persistence can retain rendered SDK pixels, as for other plugin artwork.
Portable profile-export checks confirm these runtime avatars are excluded.

## Evidence

Original package: Discord 2.4.0.123. The macOS universal container SHA-256 is
`35c9f69c0ef02f67b6f9307ad6b249b4d015f76a78feeb6e42f3f0c099fe5235`.
Its x86_64 slice begins at byte 16384, is 3529136 bytes, and hashes to
`19d51c7f3c6f69d9329ec58276e667f67e7c8e2dc9db8df73b511739e4310216`.
Older notes called the container hash a slice hash; these identities distinguish them.

REA inspected `VoiceChannelAction::updateIcon`, `updateState`,
`Images::drawVoiceActivity` and `DiscordContext::voiceSpeakingStart`. Retained
Evidence IDs:

- `ev_ae50e87cfcab59b6d4342a8763634dcbdea597b6c7b56e2164a7bc2eaf164d40`
- `ev_c7e6b71c0021403819e3120bf172f15c2adf14a60d28c5222b5aadb010c142fb`
- `ev_34a032a220c1f4b7a74d1e1ff2367558e9faf1b2bfa9fdb15f1485c20a8edab9`
- `ev_689d4a73981fd3b11206ed2b70a54dcf9e74f3e7acc87c50a5dc9cf5860a5142`

These are static observations, not execution of the vendor binary. The large
rendering analysis has truncated value-flow metadata; its retained pseudocode was
read in pages. Private evidence is in `../evidence/discord-avatars/rea.json`.
[Discord RPC](https://docs.discord.com/developers/topics/rpc) supplies voice-state,
channel and speaking event structures.

## Verification and remaining boundaries

- Rust tests cover identities, bounds, redirects, normalization, default avatars,
  failed-image caching, selection/ranking, flags, channel changes and stale results.
  A private real HTTP provider exercises the runtime's coalescing and delivery.
- `tests/discord_avatar_render.py` replays production-engine frames through the
  actual host renderer. Pixel checks cover decoded images and each layout/state,
  and portable export excludes runtime artwork. Replay is explicit; it is not a
  claim that a live Discord account supplied those images.
- `tests/native_discord_render_interop.py` runs the real native plugin and host
  against a private Discord IPC peer. It verifies participant placeholders,
  speaking/mute changes, static reset, imported Disconnect and held-input cleanup.
- Actual WebKit inspector checks verify the enabled Dynamic option and saved
  fields. Reports and a contact sheet are under
  `target/plugin-compatibility/discord-avatars/`.

Real-account avatar delivery and physical deck acceptance remain unverified.
Animated avatars, exact vendor badges and exact tie-breaking/Windows pixel
identity are not established. Untagged voice events rely on Discord's active
subscription ordering; an event with no channel identity cannot independently
prove which channel emitted it.

Version 0.1.3 receipts are under `target/plugin-compatibility/discord-stats/`.
`tests/discord_disconnect_roundtrip.py` consumes the actual WebKit inspector proof
and verifies original-format persistence with a native plugin and fresh host state.
The extended render fixture checks all count combinations, unknown versus zero,
server placeholders and portable-export isolation. The real native plugin/IPC
fixture now verifies that message events change the statistics image.
