# Animated key images

Saved user artwork, imported artwork and manifest images support GIF, animated
WebP and animated PNG on keys. These formats also work through plugin `setImage`,
using a file or a data URL. Animated PNG accepts `.png` and `.apng` filenames.
For encoders, `setImage` animates the circular editor icon; it does not change the
physical touch-strip layout.

Animated `setImage` is an intentional Deckforge extension requested by the user.
The [official SDK key guide](https://docs.elgato.com/streamdeck/sdk/guides/keys/#images)
excludes animated image formats from that command. Existing static image and
hardware/software target behavior remain supported.

## Playback and ownership

- Hardware and software targets keep independent playback clocks. A repeated
  `setImage` restarts only the assigned target. Title updates keep its clock.
- User artwork takes precedence over SDK artwork. Hidden plugin updates do not
  restart the user's animation. Reset reveals the applicable plugin/default image.
- Each action state uses its own image source. Showing a different state or
  returning to a hidden page starts the visible animation at its first frame.
- Frame composition handles partial frames, transparency and disposal.
  Delays have a 25 ms minimum. Infinite loops continue; finite loops stop on the
  last frame and retire their timer. A stalled renderer advances one frame and
  schedules that frame's delay from the new time rather than skipping frames.
- Trigger child images and Wheel cards use the same animated background lookup.
  An active Wheel carousel retains its frozen card snapshots until it settles.
  Appearance drafts remain still previews; playback begins on the saved canvas.

Original user/imported animation bytes survive export. SDK animation data is copied into the
private appearance-asset store so deleting the source file does not break a
restart. It remains runtime artwork rather than becoming a user override in an
Elgato-format export. Decoded frames and playback positions are transient; they
are never written over saved source pixels or original image bytes.

## Limits

Animated input is limited to 8 MiB, 16 megapixels per frame, 1024 frames, 64 megapixels
of total decoded frame work and 32 MiB of retained display frames per clip.
Display frames are reduced to at most 256 pixels per dimension; originals remain
unchanged. A shared cache retains at most 128 MiB of frame pixels and 2048 source
entries. Active clips are protected from eviction. These budgets are separate
from temporary decoder allocations and the existing still-image caches.

Malformed or oversized SDK/user edits are rejected before replacing an image.
An imported animation that cannot fit the runtime cache keeps its still image
and reports a diagnostic. Returning to its page can retry after capacity frees.

## Reference and validation

REA inspected Stream Deck 7.6.0.23012, executable SHA-256
`2963df27b13f97e5736e3f931348d89d2f693109f3cb9dc3c9899300e35ea9e3`.
Image-node routines `0x1405d18f0` and `0x1405d1ba0` retain per-frame delays and clamp
them to 25 ms. `0x1405d1f70` advances one frame at each deadline, decrements finite
loop counts at the end, and stops on the last frame. Those are static contracts,
not a live Windows comparison. The private evidence bundle is
`evidence/key-animation/rea-bundle.json`.

Tests cover frame boundaries, nonuniform delays, finite/infinite loops, disposal,
frame-count rejection, generated hardware/editor target isolation, state changes,
user priority and retirement on page changes. Existing appearance, display-target,
Trigger, Wheel and plugin-update checks cover affected integration paths.

`tests/key_animation_interop.py` uses unchanged SDK 2.0.4 methods in an isolated
real host. It checks file/data-URL animation, static replacement, targeted writes,
state changes, encoder app icons, source deletion, restart and original-byte
profile export/import. `tests/native_key_animation_interop.py` observes changing
pixels in the actual WebKit window and exercises unchanged Counter input while
artwork plays. Neither suite opens USB. Physical acceptance,
the separate native movie-element contract, and exact Windows state-reentry/
rendering parity remain open. Automatic pixmap playback is not an established
vendor parity requirement; see the native boundary below.

## WebP and animated PNG, 15 October 2026

Both formats reuse the GIF playback/cache/ownership engine and its existing
budgets. No new dependency or persistent settings schema is needed. WebP uses
the existing `image-webp` decoder with a transparent canvas and bounded memory;
APNG uses the existing [image 0.25.10 animation decoder](https://docs.rs/image/0.25.10/image/trait.AnimationDecoder.html).
The native image picker and icon-pack catalog recognize `.apng` files.

Finite WebP/APNG loop counts stop on the last frame; zero means infinite. APNG's
separate default image is excluded from playback, including when the animation
contains just one frame. GIF's existing loop behavior is unchanged. SDK animation
cache filenames now match their actual format instead of always using `.gif`.

Decoder tests verify loop/timing boundaries, alpha/disposal composition, APNG
poster exclusion, malformed/oversized input and static-image fallback. The host
suite accepts `--format gif|webp|png|apng` and checks file/data-URL input, targets,
state changes, encoder icons, original-byte export/import and source deletion plus
restart. The native suite accepts the same option and checks changing WebKit
pixels, Counter input during playback and restart after source deletion.

Receipts are in `target/animated-formats/`. Final tests use private HOME/XDG,
network isolation, an absent private D-Bus address, Xvfb and simulated USB. The
existing WebP compositor differs from libwebp by one color-channel level in the
opaque-blue fixture. WebP process/native comparisons allow that single level;
GIF and PNG comparisons remain exact. This does not claim pixel-identical vendor
rendering. Screensaver and feedback-layout animation support is unchanged.

The installed host is `ead3621cc9f36156578a0a4954c17f5a1e95994041d8db21bf271c7c073be772`.
`target/animated-formats/install.json` records its rollback path and unchanged
session/private-data bytes and modes. A full app quit/relaunch activates it;
the running user process was not restarted during installation.


## Feedback pixmap versus movie boundary, 16 October 2026

Static analysis of the supplied 7.6 executable distinguishes key-image animation
from feedback pixmaps. Pixmap loader `0x1405c1a00` creates a QImageReader, reads one
QImage, destroys the reader and converts that image to QPixmap. The setter stores
it at `+0x128`; the painter reuses that pixmap. This path does not use a frame-delay
or frame-advance loop. Automatic GIF/WebP/APNG playback for a `pixmap` is therefore
not established as missing vendor functionality.

The generic native element factory `0x1405b5580` separately registers `movie`
with constructor `0x1405b9d10`. That element owns QMovie, caches frames and reacts to
frameChanged; it is not the pixmap implementation. The complete plugin custom-JSON
validation path and codec-specific movie acceptance remain unproven. The current
[public layout schema](https://docs.elgato.com/streamdeck/sdk/references/layouts/)
documents text, pixmap, bar and gbar. Do not infer that every plugin can submit the
internal movie type merely because the generic factory contains it.

No original application was executed. Findings and exported evidence are retained
in `target/feedback-animation-reference/`. Deckforge's explicit animated setImage
extension remains unchanged; no feedback animation was added by this audit.
