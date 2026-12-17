# Text clipboard restoration

Open **Preferences > Startup & about > Text paste** and enable **Restore clipboard
after Text actions**. It defaults off. The delay defaults to 250 ms and accepts
0–10000 ms. Preferences apply to Text paste actions on every device; clipboard-free
typing and explicit Clipboard copy actions keep their existing behavior.

## Behavior

- Capture the original clipboard before the first paste in a queue. Keep every
  transferable format, including text, HTML, file URIs, images and custom bytes.
- Serve temporary paste text from memory. Consecutive Text actions retain the
  original capture until the queue drains, then restore it after the delay.
- A newer external copy cancels restoration. The next Text action captures that
  newer selection. Failed, oversized or changing captures suppress the paste
  without publishing temporary text.
- Capture and serving run outside the keyboard worker. Key releases, dial release
  deadlines and Stop remain responsive while a provider stalls. Shutdown cancels
  capture and attempts a bounded restoration only while the temporary selection
  is still owned. Clipboard contents are never saved in session files or logs.
- GTK sometimes advertises X11 commands such as SAVE_TARGETS in a Wayland offer.
  These protocol commands are excluded; actual advertised content is retained.

The implementation uses ext-data-control with a wlr-data-control fallback on
Wayland, and CLIPBOARD selection ownership on local X11. Wayland desktops without
a data-control protocol report an error instead of falling back to an unrelated
XWayland clipboard. Clipboard managers may retain data after Deckforge exits;
without one, application-owned clipboard data ends with the application.

## Original behavior

The supplied Stream Deck7.6 executable defines these global configuration keys:

- `text_action_restore_clipboard_enabled`, initialized at0x14011db40. The paste
  manager constructor at0x1403956b0 uses a false configuration fallback.
- `text_action_delay_ms_before_restore_clipboard`, initialized at0x14011dbb0.
  The same constructor uses250ms as the fallback delay.

ESDPasteManager0x140252390 retains the prior clipboard before a paste queue and
restores it after the queue drains when restoration is enabled. MIME clone helper
0x140373e00 copies HTML, colors, images, text and URLs, then any remaining advertised
formats. Restoring only plain text would lose part of that contract.

These are static observations, not execution of the Windows application or evidence
of a particular user's runtime settings. Private evidence is retained in
`../evidence/text-typing/clipboard-restore-analysis.json`. The executable SHA-256 is
`2963df27b13f97e5736e3f931348d89d2f693109f3cb9dc3c9899300e35ea9e3`.

## Linux capture contract

`src/system_clipboard/mime_wayland.rs` reads every format from one Wayland offer.
It synchronizes and checks selection generation after transfers. If ownership
changes, it rejects the whole snapshot rather than returning mixed data. It never
changes the clipboard. Empty selection is distinct from reported transfer failures.
A provider that silently closes a transfer without data looks like a valid empty
payload. Generation checks detect selection changes, not a provider mutating its
content without replacing the offer.

Capture buffers remain in memory. Limits are32 formats,256 bytes per format name,
16MiB total and a3-second capture deadline. Local socket connection is bounded at
500ms, with a separate2-second setup bound. Transfers use nonblocking receive pipes
and check cancellation. A timed-out capture can recover using the same connection;
seat/manager failures remain latched. Only one unambiguous seat is accepted.
Inherited `WAYLAND_SOCKET` connections are rejected rather than sharing another
client's protocol stream. PRIMARY metadata is discarded and its contents are never
requested; an oversized PRIMARY offer does not invalidate the regular clipboard.

The backend prefers `ext-data-control` and includes a `wlr-data-control` fallback.
The owned KWin session advertises only the former. The ext backend has runtime
acceptance evidence; the wlr binding compiles but lacks runtime acceptance here.
X11 uses the local X server, XFixes ownership events and bounded selection transfers.
It preserves target type, bit width and bytes, including incremental INCR transfers.

## Evidence

`tests/clipboard_mime_reference.py` creates a private session bus, runtime directory
and virtual KWin compositor. Rust checks the compositor socket's peer PID/UID before
any clipboard access. No user clipboard, physical input or USB device is used.

The fixture verifies exact text, HTML, file-URI, PNG and custom binary MIME bytes
through a temporary Text write and reference restoration. It also proves that
independent `wl-clipboard-rs` reads can combine old text with new HTML even when the
format list is unchanged. The offer-scoped backend rejects that race and recovers
on its next capture. PRIMARY isolation, excessive format rejection, empty selection,
provider timeout, cancellation and recovery are covered. A stalled-provider case
pauses only the test's owned child and always cleans it up.

The reference writer uses `wl-clipboard-rs0.9.3`; it is not the production restore
implementation. That library's convenience API uses temporary files and separate
read connections. It is suitable for controlled fixture data but does not satisfy
the intended coherent, memory-only snapshot/restore lifecycle by itself. See its
[read APIs](https://docs.rs/wl-clipboard-rs/0.9.3/wl_clipboard_rs/paste/index.html) and
[prepared-copy lifecycle](https://docs.rs/wl-clipboard-rs/0.9.3/wl_clipboard_rs/copy/struct.PreparedCopy.html).

`target/clipboard-mime-reference/proof.json` records actual protocol availability,
source/test-binary hashes and verified cases. It also exercises the production restoration worker. The 16 MiB limit now has an oversized-provider rejection check.

## Production verification, 15 October 2026

- `tests/clipboard_mime_reference.py` checks exact text/HTML/URI/PNG/custom bytes,
  consecutive pastes, external takeover, empty selection, oversized providers,
  capture failures, recovery, key releases during stalled capture and shutdown.
  It uses a private KWin compositor and a PID-verified provider process.
- `tests/clipboard_restore_x11.py` checks 8/16/32-bit formats, 1 MiB incremental
  transfers in both directions, queue restoration, external takeover and empty
  selections against a private PID-verified Xvfb server.
- `tests/focused_clipboard_interop.py` checks real Text paste/Enter and restoration
  through the system action worker in GTK, plus existing Konsole paste behavior.
- Preference tests cover validation, persistence, stale updates and save-failure
  rollback. `tests/native_clipboard_restore_interop.py` exercises the native toggle,
  delay field and restart without touching the clipboard.

These checks use isolated desktops and test keyboard writers. Physical device
acceptance and runtime validation of wlr-data-control remain separate. The native
protocol cannot atomically compare-and-swap a Wayland selection; ownership is
checked immediately before publication. A source mutating bytes without changing
its advertised selection also cannot be identified as a new selection.
