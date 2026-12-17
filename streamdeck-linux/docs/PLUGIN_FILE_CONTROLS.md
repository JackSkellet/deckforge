# Plugin inspector file controls

Visible native property inspectors now use a GTK file chooser with the input's
file-type filter and single/multiple-selection setting. The selected input's
`value` exposes its full Linux path with URI escaping, which lets unchanged
`sdpi-file` controls decode and save it. Ordinary browser `C:\fakepath` values
otherwise leave plugins with only a filename. The native `FileList` and File
reading APIs still come from WebKit's actual file selection.

The adapter is injected only for the private plugin scheme and host, in visible
inspectors and their related popup documents (including visible popups opened by
HTML backends). Same-origin local iframes and shadow-DOM inputs use the same selection
tracking. Remote or opaque frames do not receive the full-path adapter; their
untracked requests retain the browser's ordinary chooser. Each adapted chooser has
an independent request ID; navigation or a removed input cancels completion.
Only native chooser or file-drop selections supply paths. No arbitrary file-read
bridge is added. Cancelling preserves the existing selection; resets, clearing a value,
assigning a new FileList, and changing the input type clear the recorded path and
invalidate its pending selection.

The expected full-path value is documented by the [SDPI file component](https://sdpi-components.dev/docs/components/file).
The implementation uses WebKitGTK's FileChooserRequest API and requires WebKitGTK
4.1 version 2.40 or later, alongside the existing GTK3 dependency. It does not
rewrite a plugin's files or replace its controls with Deckforge forms.

## Verification

Run the explicit native test with a desktop session:

```sh
cargo test native_file_controls -- --ignored --nocapture
```

It opens a temporary native WebKit window and uses the retained, unchanged
SDPI Components file from the official Data Sources sample, SHA-256
`f6c0dfd2ed68e18084b9952842b86e3850cf837d674704700c2a0718e0a24f6b`.
A test picker supplies temporary paths through the real WebKit file-chooser
request; this does not claim manual acceptance of the system chooser dialog.
The test verifies native change/cancel events, full paths in ordinary and SDPI
inputs, readable file contents, multiple selection, accept-filter propagation,
Unicode/space/percent/hash filenames, clear/reset, programmatic FileList
replacement, local iframes, unrelated-frame isolation and stale request IDs.
The files, browser profile and native window are isolated from real user state.

Existing native HTML/inspector SDK messaging tests cover the subsequent settings
transport. A live third-party action consuming a selected path still needs its
own functional acceptance. Native file-drop coverage is described separately below.


## Folder selection

Inspector `<input type="file" webkitdirectory>` controls now open a GTK folder
chooser. File MIME filters are omitted for folder selection; WebKit's multiple
selection flag is retained. The adapter reads the directory flag from the tracked
input because WebKitGTK's FileChooserRequest API does not expose it.

The input value provides the selected folder's full Linux path, with the same URI
escaping as ordinary file selections. WebKit still owns directory enumeration,
FileList, `webkitRelativePath` and File reading; no host filesystem walker or new
file-read bridge is added. Empty folders retain their selected path even with an
empty FileList. Cancel preserves the previous selection, while reset/clear and
input-type changes discard it. A pending selection is rejected if the input's
file/directory mode changes before completion.

This supports standard directory inputs supplied by plugins. It does not add an
undocumented `directory` option to the unchanged SDPI file component.
[WebKit's chooser API](https://webkitgtk.org/reference/webkit2gtk/2.42.5/method.FileChooserRequest.select_files.html)
continues to grant browser access only to the paths selected through the native
chooser. Real-user folder dialog acceptance remains separate from automated tests.

The extended ignored Rust fixture verifies nested readable files and relative
paths, Unicode folder names, empty folders, cancellation, reset, input-type changes
and stale directory requests. It also opens the production GTK folder chooser,
checks its actual SelectFolder/multiple/no-file-filter configuration, and accepts
only its owned fixture folder through GTK test instrumentation. Existing ordinary
and unchanged-SDPI file controls, local frames and remote-frame isolation pass in
the same run. `tests/native_file_controls_interop.py --test-binary <cargo-test-artifact>`
runs that test in private HOME/XDG, network and Xvfb scopes with D-Bus absent.
Receipts are under `target/file-controls/`.


## Popup windows

Local plugin popup windows now use the same native file/folder chooser adapter.
Related WebKit views preserve `window.opener`, the plugin's scoped assets, browser
settings and autoplay policy. Each popup owns its own GTK window: opening or
closing a sibling does not destroy another popup. Nested popups close with their
parent, and closing the inspector/helper closes its descendants. Closing a popup
while its native chooser is open cancels the selection and removes the dialog.

The adapter remains scoped to plugin URLs. An unrelated HTTP popup receives no
private full-path adapter and retains ordinary browser behavior. Popup creation
does not inject the original inspector's SDK registration identity. Full-path
adaptation for private inline `about:blank` popup documents is covered by the later inline-popup checks below.

The prior native popup path inherited the JavaScript input adapter but bypassed
the native chooser handler. A generated popup selecting a percent-containing
filename reproduced a URI-decoding failure. The replacement connects each view's
native picker and makes repeated adapter injection idempotent.

The ignored `native_popup_file_controls_and_window_lifetimes` fixture checks full
paths and readable files, directory relative paths, opener relationships, sibling
independence, nested closure, cancellation, a real chooser open during popup
closure, and an unrelated HTTP popup. The runner executes native GTK tests in
separate processes to respect GTK thread ownership:

```sh
python3 tests/native_file_controls_interop.py --test-binary <cargo-test-artifact> \
  --case all --host-binary target/release/deckforge --output target/plugin-popups/final
```

The optional compiled-host check runs generated HTML backend/PI messaging and
popup interaction through the real helper launch path. It skips CDN-dependent
Counter UI instrumentation and the separate official tutorial suite; it makes no
new tutorial-navigation or live third-party-account claim. Receipts and the
reproduced baseline failure are under `target/plugin-popups/`.


## Native file drops

Dropping a local file onto a plugin's HTML file input now updates its full Linux
path as well as its FileList. Previously, WebKit read the new file while the
adapter returned the old chooser path, so a plugin could save the wrong path.
Selections are now tied to actual browser FileList/File identities. Clearing or
replacing the list cannot retain a previous native path.

The GTK adapter captures bounded local URI lists without reading the files. At
release it checks the input under the pointer, including local iframes and open
shadow roots, before providing paths to the private plugin document. WebKit still
owns native drop completion, trusted DOM events, FileList and file reading. An
unrelated HTTP iframe retains browser-style values and receives no full-path
adapter. Drops into ordinary inputs preserve file order, including duplicate
basenames. Page zoom is accounted for.

The installed WebKitGTK 2.54.1 does not populate shadow-tree and directory inputs
through its ordinary drop path. Those controls use a one-use, five-second native
chooser handoff for the files just dropped. It is bound to the pending drop and
current document; a script cannot supply an arbitrary path through it. Existing
input/window `preventDefault()` handlers can cancel before assignment. The
handoff invokes the browser's picker without displaying a second dialog, and
WebKit creates the FileList, including nested directory contents and empty-folder
selections. No filesystem walker or synthetic file contents are introduced.

The adapter waits at most two seconds for input authorization before returning
the drop to WebKit. Limits are 256 local URIs, 2 MiB of URI payload and 8 KiB per
UTF-8 path. Unsupported payloads retain normal browser handling. Directory inputs
currently expose one selected root path. Custom drop widgets have the verified
subset described below; declarative/pre-existing closed shadow roots, unusual
propagation handlers and native Wayland/file-manager gesture acceptance remain
outside it. Ordinary chooser support remains
available when an older WebKit lacks `showPicker()`.

[WebKit's GTK drop implementation](https://raw.githubusercontent.com/WebKit/WebKit/webkitgtk-2.54.1/Source/WebKit/UIProcess/API/gtk/DropTargetGtk3.cpp)
preloads URI data and schedules an idle leave notification before drop. The host
preserves that sequence while authorizing the input. Its
[DOM drag controller](https://raw.githubusercontent.com/WebKit/WebKit/webkitgtk-2.54.1/Source/WebCore/page/DragController.cpp)
retargets shadow-tree elements to their host; the native fixture exposed the
resulting file-assignment gap. This is an adaptation of public browser APIs,
not vendor desktop code.

The ignored `native_file_drop_preserves_paths_and_file_contents` test uses a
separate GTK source process and real X11 drag events on private Xvfb. Eleven drops
cover a previous chooser selection, percent/Unicode names, duplicate basenames,
open shadow inputs, same-origin iframes, input/window cancellation, a later drop,
foreign-frame isolation, directories and empty directories at 125% page zoom.
Programmatic FileList replacement also loses the prior approved path. Source
helper pointer events require the runner's private-display marker. Native chooser,
popup and compiled HTML backend/PI checks still pass. Receipts are under
`target/plugin-file-drops/`; use the native runner with `--case all` to repeat them.


## Embedded web-page file inputs

Untracked file inputs now fall back to WebKit's ordinary chooser. Previously, an
HTTP iframe embedded in a local inspector immediately received `cancel` because
the private top-level adapter had no input to identify. The fallback preserves
native file selection, FileList reading and cancel behavior without passing paths
to the private adapter or installing it in the embedded page.

Only an absent input descriptor enables that fallback. A known stale/removed
control, navigation change or script failure still cancels the request. Canceled
private clicks no longer leave an input candidate for a later iframe request;
a click-generation check prevents an older cancellation clearing a newer click.
Controls that clear their value during the opening click retain their new chooser
request and full-path behavior. Clearing an already active selection still
invalidates its recorded metadata and outstanding completion.

The ignored `native_foreign_frame_file_chooser_uses_browser_behavior` test uses
real pointer clicks and GTK dialogs on private Xvfb. It checks a canceled private
click followed by an embedded HTTP file selection, readable bytes, cancel with
selection preservation, and a private clear-on-click control afterward. The
HTTP frame has no adapter and the parent's path-completion callback stays unused
for both remote operations. Existing chooser, popup, eleven-drop and compiled-host
HTML/PI checks pass. Evidence is under `target/plugin-frame-chooser/`; the native
runner includes this test in `--case all` or runs it alone with `--case frames`.

## Dynamically created closed shadow roots, 16 October 2026

File inputs inside roots created with `attachShadow({mode: "closed"})` now receive
the same path adaptation as ordinary inputs. The adapter registers listeners as
private-page roots are created and retains weak references for drop hit-testing.
It preserves the requested shadow mode; outside code still sees `host.shadowRoot`
as null. Nested roots use the same tracking. No closed root is attached as a new
public DOM property.

A real-pointer reproduction opened the chooser but returned an unadapted filename;
URI decoding failed on its percent character. The new fixture selects and reads
a file through two nested closed roots, cancels a later chooser, chooses an empty
folder, and checks cancelled and successful form resets. Reset listeners capture
the inner form during dispatch because the event target can be retargeted after
leaving a closed root. This prevents a reset empty folder from retaining its path.

The eleven-case real GTK/X11 drop fixture also runs with a closed root at 125%
zoom, preserving readable files, cancel vetoes and foreign-frame isolation. The
root stays closed throughout. Original ordinary/SDPI controls, open-root drops,
popup ownership and embedded remote-frame behavior have passing coverage; final
compiled-host HTML backend/PI and popup messaging checks pass too.

Evidence is in `target/closed-shadow/`. The native runner supports `--case shadow`
and `--case closed-drops`, both included in `--case all`. Tests use private HOME,
XDG, network and Xvfb with absent D-Bus; no physical device or user desktop input
is involved. Declarative or pre-existing closed roots that bypass the intercepted
`attachShadow` call and unusual propagation handlers
and native Wayland/manual acceptance remain outside this verified subset.

## Inline popup documents, 16 October 2026

Private plugin popups created with `window.open()` can now build file controls
through DOM APIs while retaining an `about:blank` URL. Inherited private blank
and `srcdoc` frames also use the adapter. Popups written with `document.write()`
retain support; their document replacement now restores the click, dragover,
reset and native-request listeners. A real pointer-click regression reproduced
missing tracking after document replacement and passes with listener restoration.
Repeated registration reuses the same handlers so listeners do not accumulate.

An `about:blank` URL alone is not trusted. For that route, native calls check the
effective origin in a separate WebKit JavaScript world. The check and request
handoff run synchronously in one evaluation, including each path completion.
A temporary hidden DOM node carries the request/result and is removed immediately.
DOM event targets bridge the worlds without exposing isolated-world JavaScript
objects through `CustomEvent.detail`. Ordinary private resource URLs keep their
established direct adapter calls.

A negative native test creates a blank child from an HTTP popup, then forges the
normal page's `window.origin`, adapter object and request listener. The isolated
origin gate rejects the call before delivering the path marker. A first diagnostic
that navigated a plugin-created popup back to blank did not represent a foreign
origin: WebKit restored its creator's private origin. The final negative test uses
an HTTP-created child and verifies its original HTTP origin explicitly.

Native tests cover written and DOM-created popups, files/folders, sibling/nested
lifetimes, cancel, closing during a chooser, private inherited frames and a popup
rewriting itself while retaining its blank URL. The eleven-case real drop matrix
also runs inside a blank popup with a closed root at 125% zoom. FileList contents
remain browser-owned, and remote content retains ordinary browser behavior.

Evidence: `target/inline-popup/`. The native runner adds `--case inline`,
`--case dom-popup` and `--case blank-drops`; `--case all` includes nine native
fixtures. All run with private HOME/XDG/network/Xvfb and absent D-Bus. Declarative
or pre-existing closed roots, strict-trust/hover drop frameworks and native Wayland/
manual acceptance remain outside the verified subset.

## Custom file-drop widgets, 16 October 2026

Local plugin drop widgets can now receive browser-created files even when the
widget is a div, a shadow-tree element or an element inside a local frame. The
native URI-list drop authorizes the existing one-use chooser handoff. A temporary
hidden file input receives exactly those dropped files through WebKit; its real
File objects are transferred into a drop replay for the original target. No
second dialog, filesystem walker or JavaScript-generated file contents are used.

The adapter preserves path associations by File identity. A widget can reorder
files with identical names, assign them to an input or copy that FileList into
another input without losing the corresponding full path. New synthetic File
objects do not inherit paths by filename or contents. Form resets, input changes,
target removal, a newer native drop and the existing document/expiry guards keep
stale requests from being applied to the wrong target. The window listener is
restored after document.open/write, including inherited-origin popups.

The replay's `isTrusted` is false; the adapter does not forge a trusted event.
Widgets that require a trusted drop, custom directory enumeration, declarative
closed roots and unusual propagation/hover acceptance remain outside this
verified subset. In particular, a widget must accept the browser's native
URI-list drag before its drop can be handed off. This does not establish every
third-party drag/drop framework's behavior.

[WebKitGTK 2.54.1 DataTransfer source](https://raw.githubusercontent.com/WebKit/WebKit/webkitgtk-2.54.1/Source/WebCore/dom/DataTransfer.cpp)
explicitly disables disk-file access from drag DataTransfer objects on GTK/WPE.
The baseline fixture received only string items and an empty FileList. The
adapter uses the existing native chooser authorization instead of enabling
browser-wide disk-file drag access. Foreign HTTP frames keep WebKit behavior:
standard file inputs can read selected files, but neither their values nor custom
drop zones receive private paths or the adapter.

The expanded native fixture performs 15 actual GTK/X11 file drops at 125% zoom.
It covers plain/duplicate-name files, open/closed shadow inputs, local/foreign
frames, input/window cancellation, directories/empty folders, custom widgets,
reordered/copied FileLists, synthetic replacement and a foreign custom drop zone.
It passes as a main window, closed-root window and inherited-origin blank popup,
for 45 native drags total. Existing chooser and foreign-frame suites also pass.
Evidence is in `target/custom-drop/`; tests use private HOME/XDG/network/Xvfb,
absent DBus and no real USB or user's desktop pointer.
