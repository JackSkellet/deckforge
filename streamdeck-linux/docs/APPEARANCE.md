# Action appearance

![Native appearance editor with an isolated Counter sample](../assets/screenshots/appearance.png)

Select a key or dial and expand **Appearance**. Choose a custom icon or change
the title's font, size, style, underline, colour, alignment and visibility. The
preview uses the same Rust renderer as the device. **Save changes** applies the
draft; previewing alone does not update the hardware or saved profile.

Multi-state actions have an **Appearance state** selector. Editing another state
does not switch the active key. If the plugin changes its live state during an
edit, refresh the state and preview before saving. Drafts remain attached to their
original target state.

The app preserves the plugin's live settings while saving appearance changes.
Changing an action setting alone does not create a custom title. Actions that
reserve their title for the plugin keep the text field disabled while allowing
font and icon customization.

## Actions inside containers

Select a saved child in an Action Wheel, Multi Action, Switch/Random, Dial Stack,
Action Trigger or Key Logic, then choose **Edit child appearance…**. The dialog
uses the same title/font/icon editor and Rust preview as device controls.
**Save appearance** writes only that child; **Cancel** discards the draft.
**Revert** restores the saved appearance without changing the profile.

Save or revert pending container changes before opening this editor so its child
identity matches the saved tree. Drafts retain their child, device and target
state across native window recreation. If the action disappears, saving is
unavailable until it becomes visible again. Changed live states require the
existing refresh/preview step. Late image-picker results cannot edit another
child's newly opened dialog. Cancelling clears incomplete font-size input too. Saving rejects incomplete
fields retained on another appearance state.

Saved appearance changes use the existing ownership, export and grouped history
paths. Settings and siblings remain intact. The native child-appearance fixture
checks distinct font-size/family pixels, icon-library selection, draft restoration,
save/cancel, parent redraw, sibling preservation and restart/export after deleting
the original image. Dial Stack children also expose the separate background crop and feedback-icon
visibility controls in their selected-child editor; see
[encoder appearance](ENCODER_APPEARANCE.md).

## Global font defaults

Open **Preferences → Style** to set default key typography and dial title
visibility/colour. Changes stay in the draft until **Apply font defaults**;
**Revert font changes** returns to the currently saved defaults. An unfinished
Style draft survives hiding and reopening the editor in the same host process.
Saved defaults apply across devices/profiles and survive an app restart.

Explicit action styles remain unchanged, including imported styles whose values
happen to match the defaults. **Reset title style** in the appearance editor
removes the selected style override on Save. Another state's custom style at
state 0 may then be inherited; reset does not always mean global defaults.
`LinkedTitle: true` redirects style edits/reset to state 0, and dial style edits
also use state 0. Titles, icons, settings and unrelated state fields are retained.

The supplied Stream Deck 7.6 state parser treats presence of any FontFamily,
FontSize, FontStyle, FontUnderline, ShowTitle, TitleAlignment, TitleColor or
OutlineThickness as a whole custom style. Missing fields are filled from the
current global keypad style at parse time, rather than changing with future
globals. Effective style selects the requested state's custom style, then custom
state 0, then controller-global defaults. The setter/reset honors LinkedTitle;
the effective getter itself does not force its reads to state 0.

Deckforge materializes missing fields when hydrating a custom style and preserves
explicit values and unknown fields. It retains its existing Linux creation policy
of copying declared manifest styles into new instances; the native upstream
creation path has not been fully traced. OutlineThickness participates in custom-style
detection and renders on key titles as described below. Linux default font
metrics remain the existing Arial/12 policy. Neo infobar styling is unchanged. Application defaults
are separate from profile export: inherited states remain inherited, while custom
state styles are portable. SDK notifications are sent for changed visible actions.

Native contract evidence is in `target/global-fonts/native-reference/findings.md`.
The official [global font guide](https://help.elgato.com/hc/en-us/articles/15583731519373-Elgato-Stream-Deck-Global-Font-Settings)
establishes the Style preferences workflow and preservation of custom keys.
The isolated native fixture uses unchanged SDK 2.0.4 to verify Apply/Revert,
custom-key isolation, dial visibility, retained drafts, reset preview/save,
notifications, restart and exported inheritance. Host tests cover multiple
devices, partial custom styles, linked reset, stale saves and persistence failure.
Original installer profile/page/asset round trips also pass. Physical acceptance
and exact Windows font metrics remain separate.

## Imported title outlines

Key titles now render saved `OutlineThickness` using the selected font's glyph
paths, behind the text fill. Zero disables the stroke; the default is 2, and
negative values render with that default while remaining unchanged in saved data.
The outline is translucent dark gray, independent of the title colour. Font
family/size/style changes, underlines and multiline titles keep their outline.
Changing a title font in the editor preserves an imported outline value.

Static inspection of the supplied 7.6 TextLayer establishes a centered stroke
with RGBA(30,30,30,180), width scaled by key height/72, and default square caps /
bevel joins. Deckforge uses the same validated font bytes for glyph rasterization
and path extraction, and strokes the whole path before compositing the title
fill. Natural canvas clipping remains; no extra text margin is added. Retained
font bytes count against the existing cache budget. Extreme imported widths are
bounded to four canvas dimensions for rendering; export keeps the original
integer. Exact Windows font rasterization and physical acceptance remain open.

Dial feedback title styling does not receive this key outline: the traced native
feedback path sends only title visibility and colour. The seven-field SDK
`titleParametersDidChange` payload also remains unchanged. The local style model
and original-format profile states retain the outline separately.

Evidence: `target/title-outline/native-reference/findings.md` (static, session
closed), renderer tests and `tests/title_outline_interop.py`. The latter imports
zero/thin/thick/default/negative widths over white artwork, verifies changed
pixels, edits font size/family through native WebKit, restarts, and checks the
exported widths, unknown fields, settings and exact original PNG bytes. The
unchanged-SDK global-font fixture also passes with the new renderer.

## Custom appearance and plugin updates

Custom user titles and icons take priority over SDK updates, following Elgato's
[key-action contract](https://docs.elgato.com/streamdeck/sdk/guides/keys/).
Plugin updates remain stored underneath. **Reset title** and **Reset icon** restore
the available underlying appearance. Imported profile title/image fields are
treated as user overrides; resetting those falls back to the installed plugin's
manifest. A newly chosen icon over an imported icon first resets to that imported
baseline.

Deckforge sends `titleParametersDidChange` using the official
[title-parameter fields](https://docs.elgato.com/streamdeck/sdk/references/websocket/plugin/#titleparametersdidchange).
Sparse style changes preserve untouched fields and unknown profile metadata.
Copied actions and nested actions retain their appearance independently.

## Fonts and images

These controls style the separate **Title** field. An empty title produces no
visible font change, and a hidden title must be shown before its style is visible.
The editor now explains both cases. Text drawn into a plugin-supplied SVG/PNG uses
that plugin's own typography. For example, UDP 1.3.0.0 draws received-message text
inside its SVG with Arial/sans-serif at 15px, independently of Title parameters.
Changing that received-text font requires a plugin-level setting or renderer change.

The native font-scope test changes a visible title from 12 to 30 points and from
DejaVu Sans to DejaVu Serif, verifies different rasterized glyphs and saved metadata,
and checks that fixed text inside the background image stays unchanged. Its empty
title case explains the user-reported no-change behavior without rewriting images.
Receipt/screenshots: `target/title-font-visibility/native/`.


Font families come from Fontconfig. The editor reports when a requested font is
substituted. Font discovery and parsing are cached and do not hold the shared
render cache lock while accessing files or running Fontconfig.

Original custom image bytes are stored in the session's managed asset directory
and embedded into exported profiles. SVG/GIF/JPEG originals are preserved rather
than replaced with screenshots. Decoded caches are bounded separately so a large
photo cannot make the saved session unreadable.

User overrides and original profile assets are exported. New transient SDK title
and image caches stay in Deckforge session storage; exporting them as user
overrides would incorrectly block future plugin updates after import. Older
profiles cannot always distinguish a previously exported runtime frame from an
intentional custom icon, so Reset remains the explicit way to remove an imported
override.

## Current boundaries

- Key font sizing uses a documented Linux policy, not verified Windows pixel
  metrics. Horizontal text now uses font shaping for combining accents, ligatures
  and font-defined positioning. Per-character fallback, mixed-script/direction
  paragraph layout and exact Windows visual equivalence remain open.
- Saved GIF artwork now animates with bounded decoding and preserved original
  bytes. Deckforge also supports animated SDK `setImage` as a requested extension.
  See [animated images](ANIMATED_IMAGES.md) for timing, target ownership and limits.
- Key SDK target 0 updates both displays, target 1 only hardware, and target 2
  only the editor. State-specific updates and independent resets are supported.
  Dial SDK images update the circular editor icon; feedback controls the LCD.
  See [display target contracts and tests](PLUGIN_DISPLAY_TARGETS.md).
- Composite Action Trigger and Dial Stack displays render their child actions;
  parent artwork does not replace those composite layouts.

Short process/native UI tests verify rendered colours and alignment, SDK event
payloads, override/reset precedence, inactive-state isolation, read-only previews,
live Counter updates during editing, byte-preserving export and restart. Physical
appearance acceptance remains with the connected device/user workflow.

## Styled feedback-title overflow, 16 October 2026

Dial layout titles now retain the layout's `text-overflow` behavior after a user
font style is applied. Clipping keeps its previous behavior; ellipsis fits a
prefix plus `…` using the selected font's spacing, and fade attenuates overflowing
glyphs and their underline at the right edge. Short titles are unchanged. The
item background, neighbors, title visibility and custom-title priority remain
independent of overflow handling.

Elgato's [layout text reference](https://docs.elgato.com/streamdeck/sdk/references/layouts/#text)
specifies clip, ellipsis and fade separately from title font/color/alignment
overrides. Previously the styled-title renderer ignored `text-overflow`, so all
three modes produced the clipped result. The regression test reproduces that
failure. Prefix fitting now keeps shaped glyph clusters intact and reshapes the
prefix with its ellipsis, using bounded binary search rather than repeatedly
trimming a long tail. Fade uses the existing ordinary-layout text policy of one
font-size-wide gradient.
Exact Windows font metrics and fade width are not claimed.

`tests/title_overflow_interop.py` exercises unchanged SDK 2.0.4 feedback updates,
manifest fonts, custom family/size/bold/italic/underline, title override priority,
short-title behavior and restart. Three actual WebKit dial previews show the
three modes. Renderer tests verify untouched backgrounds/neighbors and hidden
text; existing key-title, appearance and display-target tests pass. Tests use
private HOME/XDG/network/Xvfb, absent D-Bus and simulated USB. Evidence and rendered
images are retained in `target/title-overflow/`.

## Accents and ligatures, 16 October 2026

Key titles and dial feedback now shape complete horizontal lines with Harfrust,
the HarfBuzz implementation already used by Deckforge's SVG dependency. The same
validated font face supplies glyph IDs, advances, mark offsets, rasterized fills
and title outlines. Fontdue continues rasterization; font-provided kerning and
substitution now come from the shaper instead of a character-at-a-time loop.
Font-family/size/style controls and underline positioning remain supported.

Equivalent spellings such as `Café` / `Café` and `Åse` / `Åse` now produce identical
pixels with the tested DejaVu fonts. The font's `ffi` ligature also matches its
explicit ligature character. Ellipsis keeps complete shaped clusters, so it does
not detach an accent or split a ligature. Original title strings are preserved
byte-for-byte in saved profiles and exports; this is rendering, not normalization
of user data. Text limits and offscreen glyph culling remain in place.

This closes a concrete part of the typography gap. The supplied native TextLayer
uses QPainter text paths/drawing. Qt's primary
[text shaping explanation](https://www.qt.io/blog/text-improvements-in-qt-6.7)
describes font glyph substitution and positioning. This does not establish exact
Windows font metrics or raster output. The current renderer keeps its horizontal
left-to-right line policy; paragraph bidi, script-run segmentation, per-character
font fallback and Arabic work are not added by this change.

Before/after evidence is under `target/title-shaping/`. The installed baseline
failed all three equivalent-text pairs. `tests/title_shaping_interop.py` imports
the pairs, checks actual preview pixels, changes font size/family through native
WebKit, restarts and exports exact original title strings and source PNG bytes.
Renderer tests cover multiple marks, ligatures, outlined text and cluster-safe
ellipsis. `tests/layout_text_interop.py` checks equivalent accented strings through
unchanged SDK2.0.4 and actual WebKit dial previews in clip/ellipsis/fade modes.
The long feedback stress case remains bounded; all fixtures are isolated and use
simulated devices.

## Feedback font weights, 16 October 2026

Plugin feedback text now matches numeric font weights within the default feedback
font's family. Previously every value below 600 used the regular face and every
value from 600 upward used the bold face, so a requested light weight was ignored.
The [SDK text contract](https://docs.elgato.com/streamdeck/sdk/references/layouts/#text)
defines whole-number weights from 100 to 1000. Fontconfig's
[OpenType-weight conversion](https://github.com/fontconfig/fontconfig/blob/main/src/fcweight.c)
converts that scale to its native matching scale, including intermediate values.

The existing bounded font resolver/cache supplies the nearest available face.
Weights 400 and 700 retain the configured regular/bold fast paths. Family names
come from the selected font's family metadata and retain the existing pattern
escaping. User title overrides remain authoritative for the `title` item.
Existing numeric-input fallback/clamping remains; no saved font setting or plugin
value is rewritten. Variable-axis interpolation and exact Windows typography
remain outside this implementation.

`tests/feedback_weight_interop.py` sends 11 weights through unchanged SDK2.0.4,
checks distinct 200/400/700 pixels, verifies untouched title/neighbors, then checks
actual native previews after restart and exported user style. The old installed
build renders 200 and 400 identically; the new light face reduces the fixture's
summed text intensity from 151036 to 80485 while regular/bold remain unchanged.
Native images were visually reviewed. Long-text/overflow/accent checks still
pass; the 16-line stress case measured 21.5 ms in isolation. Evidence is under
`target/feedback-weight/`, with no real USB or live user profile involved.
