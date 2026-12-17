# Inline plugin layouts

Spotify 2.5 sends layout objects directly in `setFeedbackLayout` for its
multimedia dial and Neo Now Playing action. The host previously required a string
and rejected these commands with `Missing layout`. This is a shipped-plugin
extension: the published WebSocket and SDK 3 type references describe a layout
name or file path.

Deckforge now accepts an object alongside the existing named/file forms. It uses
the existing layout validator, renderer and plugin-root image loader. Inline JSON
is limited to 1 MiB, and the existing item-count, geometry, type and stacking
checks still apply. An omitted controller is inferred as Neo for an Infobar
action, giving it the 232×50 canvas. Explicit controller mismatches are rejected.
Studio's screenless dials keep their existing no-LCD behavior.

Objects remain in the runtime layout cache. The saved named layout remains the
fallback; inline definitions are not serialized into profiles or session files.
The plugin supplies them again on appearance. Switching back to a named layout
replaces the inline cache. Validation and rendering happen on a candidate action,
so an invalid replacement leaves its previous layout and feedback intact.

SVG artwork without a font family now uses the font database's resolved generic
sans-serif family. The previous usvg default named Times New Roman explicitly;
when that family was absent here, fallback selected a symbol font. Spotify's Neo
track text exposed the problem. Explicit SVG families and authored key-title
settings retain their existing handling; exact Windows font metrics are not
claimed.

Host tests cover rendered inline pixels, feedback updates, named-layout switching,
runtime-only serialization, malformed/oversized/mismatched layout rejection and
Neo geometry. A separate image regression compares implicit text with explicit
generic sans-serif output. `tests/spotify_local_actions_interop.py` exercises the
actual Spotify multimedia and Neo actions with private MPRIS and USB simulation.
The fixture also covers volume/input and Sleep Timer behavior. See
`target/plugin-compatibility/spotify-local-actions/` for receipts and rendered images.
