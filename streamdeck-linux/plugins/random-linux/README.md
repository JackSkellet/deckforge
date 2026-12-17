# Password Generator for Linux

Local adaptation of authenticated Password Generator 1.3.0.0. Both action UUIDs,
generation algorithms, property inspectors and saved settings remain intact.
Only clipboard command selection and subprocess handling change.

Wayland sessions use `wl-copy`; X11 sessions use `xclip`. The executables live
inside this plugin, so the desktop launcher does not need an altered PATH.
Text travels over stdin, never command-line arguments. Child output pipes are
ignored so the persistent clipboard owner cannot keep action completion pending.
Clipboard setup has a five-second timeout; errors still reach the original
action's alert path. Clipboard owners retain their normal lifetime until replaced
or the desktop session ends. No automatic clearing or clipboard history policy
is added.

The patcher accepts only these pinned x86_64 Arch executables, verified against
signed packages before local staging:

- [xclip 0.13-6](https://archlinux.org/packages/extra/x86_64/xclip/), GPL-2.0-only;
  [source](https://github.com/astrand/xclip/tree/0.13).
- [wl-clipboard 1:2.3.0-1](https://archlinux.org/packages/extra/x86_64/wl-clipboard/),
  GPL-3.0-or-later; [source](https://github.com/bugaevc/wl-clipboard/tree/v2.3.0).

The repository does not redistribute the vendor plugin or clipboard binaries.
The local derivative includes license texts and provenance. It requires the
usual Arch runtime libraries: glibc, libX11/libXmu for X11 and libwayland-client
for Wayland. Other distributions/architectures need separately verified builds.

Run `scripts/patch-random-linux.py --help` for arguments. It authenticates the
original bundle, rejects unfamiliar source and tools, stages the derivative,
then saves the entire original under Deckforge's `plugin-backups` directory.
Quit Deckforge before restoring that original directory. An upstream reinstall
may replace the adaptation; revalidate the version before patching again.
