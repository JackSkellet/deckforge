# Icon designer

Open **Icon designer…** in the sidebar to create or edit a saved design. From an
action's Appearance section, **Create icon…** also provides **Use icon**. This
saves the design and adds its PNG to the captured action/state draft. Save the
action to apply it; ordinary action Undo/Redo remains available.

The 288 × 288 transparent canvas supports text, imported images, lines,
rectangles, rounded and outline rectangles, circles/ellipses, triangles and
linear gradients. Layers have position, scale, rotation, opacity, visibility,
flips, fill and stroke controls. Text uses installed fonts with size, bold,
italic and underline. Gradients have 2–16 editable color stops.

Drag layers to move them, use corner handles to resize around their center, or
use the round handle to rotate. Shift preserves proportions or snaps rotation
to 15-degree steps. Arrow keys nudge by one pixel, or ten with Shift. The layer
list selects overlapping/hidden objects and supports duplicate, forward/backward
ordering and deletion. Alignment uses rotated bounds. Local Undo/Redo retains
up to 50 edits; it does not undo the underlying action while the designer is open.

**Save design** keeps an editable recipe. **Duplicate design** starts a separate
draft without overwriting the previous design; Save design publishes that copy.
**Export PNG…** exports the
current canvas without applying it to an action. Removing a saved design keeps
artwork already used by actions. Closing the dialog or recreating the native
editor retains the current draft for that host session; save a design before
fully quitting Deckforge if it must survive restart.

## Storage and boundaries

Design records live under `<state>/icon-compositions`. Source images are decoded
through the existing bounded image reader and retained as PNGs up to 512 pixels
per dimension, identified by their content hashes. GIF/WebP inputs expose the
existing still-frame selector. A composition is static; animated key artwork
continues to use the ordinary icon library/appearance path. Source files and icon
packs can be deleted after capture without breaking a saved design.

Saved designs contain up to 64 layers and 128 KiB of JSON. The library holds up
to 256 designs. PNG outputs are fixed at 288 × 288 and validated before publication.
Managed records use private files, the existing nonblocking store lock and atomic
replacement. Saving/removing checks the reviewed record revision. A stable
creation identity makes retrying an unchanged Save after a lost reply idempotent.

Published PNGs are immutable content-addressed appearance assets. Editing or
removing the editable design cannot change PNGs already assigned to actions.
Selection and profile export use the existing appearance transaction and original
PNG bytes. Source assets and published PNGs are retained; automatic cache cleanup
is not implemented. Bitmap decoding stays outside the host mutex. Editor image
reads share the bounded four-request queue, leaving room for saves and input.

The editor is independent code using browser Canvas, without a graphics-editor
framework or new dependencies. It does not execute supplied Key Creator code or
fetch web fonts. New Arabic-specific rendering work remains excluded.

## Reference and verification

The supplied Key Creator script SHA-256 is
`6243dbd1e8cc5215d9e323b836e46b2e2a3ec26ceb9407419a8be8f43a4fecf2`.
Its `toolClicked` and `addPathOfType` methods establish the tool families and
288 × 288 working canvas. Inspector code names fill, opacity, stroke and six
alignment directions. This is static reference evidence; exact original pixels,
gestures and complete saved-composition behavior are not established.

REA's Wakaru recovery provider was unavailable. The existing local Prettier Babel
parser extracted exact method ranges without executing the bundle; REA analyzed
the bounded inert subset. Semantic coverage is partial/unknown. Findings, source
ranges and the REA summary are retained under `../evidence/icon-composer/`.

Backend tests cover image ownership, malformed geometry, output dimensions,
revision checks, idempotent saves, symlink/export restrictions and retaining
published PNGs after deleting a design. Frontend tests cover transformed bounds,
local edit/Enter behavior, delayed Save ownership, PNG chooser dispatch, the
existing WebKit-safe UUID helper and bounded image loading. Native tests create
an actual composition, exercise transforms and local Undo, decode output pixels,
check exact PNG profile export, delete original sources, reload editable layers
and verify that editing a design does not replace existing action artwork.
A second profile export compares the original PNG bytes after the recipe edit.
Window recreation preserves an unsaved text edit and restores exactly one
designer dialog. Selection handles are absent from the exported PNG.
Native file-picker interaction is not automated; the native source path uses
real icon-library selection. Pointer capture is emulated for synthetic events.

The final native receipt is `target/icon-composer/native/proof.json`; screenshots
are `build.png`, `reload.png` and `composed.png` in the same directory. Installation
and rollback details are recorded in `target/icon-composer/install.json`. The
tested and installed host SHA-256 is
`d8822ada3c81f5b466f7122bfc3c70f0f582361a9840629cc0a0d8d8e6f6c92e`.
Private session/plugin bytes and modes were unchanged. The running app was not
restarted; fully quit and relaunch Deckforge to activate the update.

Editable Fabric/Elgato composition import/export, SVG path decomposition, grouped
multi-selection, web-font downloads and exact native-rendering equivalence remain
open. This is a delivered icon-authoring workflow, not full Key Creator parity.
