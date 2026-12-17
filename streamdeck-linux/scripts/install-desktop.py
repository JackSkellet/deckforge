#!/usr/bin/env python3
"""Install a built native executable and desktop launcher for the current user.

Saved profiles are backed up before replacing an executable. Profiles and account
settings are never rewritten. A replaced executable is kept as .previous.
No root access, shell command interpolation, or startup service is required.
"""
import argparse
import filecmp
import hashlib
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import tempfile
from contextlib import contextmanager


def backup_before_update(source, executable, state):
    session = state / 'session.json'
    try:
        session.stat()
    except FileNotFoundError:
        return None
    if executable.is_file() and filecmp.cmp(source, executable, shallow=False):
        return None
    # The installed version is preferred for reading its own saved-state schema.
    # The source handles the first upgrade from versions predating this command.
    runner = None
    for candidate in dict.fromkeys([executable, source]):
        if not candidate.is_file():
            continue
        help_result = subprocess.run([str(candidate), '--help'], capture_output=True, text=True, timeout=10)
        if help_result.returncode == 0 and 'backup-saved' in help_result.stdout:
            runner = candidate
            break
    if runner is None:
        raise RuntimeError('No compatible saved-profile backup command; update stopped before replacing files.')
    result = subprocess.run([str(runner), 'backup-saved', '--state', str(state), '--reason', 'before-update'],
                            capture_output=True, text=True, timeout=120, check=True)
    backup = json.loads(result.stdout)
    path = Path(backup.get('path', ''))
    if backup.get('created') is not True or not path.is_file() or path.parent.resolve() != (state / 'profile-backups').resolve():
        raise RuntimeError('Automatic profile backup was not created; update stopped.')
    return backup


def file_kind(path):
    try:
        return path.lstat().st_mode
    except FileNotFoundError:
        return None


class InstallTransaction:
    def __enter__(self):
        self.undo = []
        self.work = {}
        return self

    def workspace(self, parent):
        parent.mkdir(parents=True, exist_ok=True)
        if parent not in self.work:
            self.work[parent] = Path(tempfile.mkdtemp(prefix='.deckforge-install-', dir=parent))
        return self.work[parent]

    def replace(self, pending, target, *, previous=False, directory=False):
        saved = None
        existing = file_kind(target)
        prior = target.with_name(target.name + '.previous')
        if previous:
            prior_mode = file_kind(prior)
            if prior_mode is not None and not stat.S_ISREG(prior_mode):
                raise ValueError(f'Unsafe install backup path: {prior}')
        if existing is not None:
            check = stat.S_ISDIR if directory else stat.S_ISREG
            if not check(existing):
                raise ValueError(f'Unsafe install destination: {target}')
            saved = self.workspace(target.parent) / f'old-{len(self.undo)}'
            if directory:
                target.rename(saved)
            else:
                os.link(target, saved, follow_symlinks=False)
        self.undo.append((target, saved, directory))
        pending.replace(target)
        if previous and saved is not None:
            copy = saved.with_suffix('.link')
            os.link(saved, copy, follow_symlinks=False)
            self.replace(copy, prior)

    def __exit__(self, error_type, error, traceback):
        if error_type is not None:
            for target, saved, directory in reversed(self.undo):
                if directory and target.exists():
                    shutil.rmtree(target)
                if saved is not None:
                    saved.replace(target)
                elif not directory:
                    target.unlink(missing_ok=True)
        for folder in self.work.values():
            shutil.rmtree(folder)


@contextmanager
def pending_file(target, mode, *, text=False):
    target.parent.mkdir(parents=True, exist_ok=True)
    temporary = None
    try:
        options = {'mode': 'w', 'encoding': 'utf-8'} if text else {}
        with tempfile.NamedTemporaryFile(dir=target.parent, prefix='.deckforge-', suffix=target.suffix,
                                         delete=False, **options) as output:
            temporary = Path(output.name)
            yield temporary, output
            os.fchmod(output.fileno(), mode)
            output.flush()
            os.fsync(output.fileno())
    except BaseException:
        if temporary is not None:
            temporary.unlink(missing_ok=True)
        raise


def atomic_copy(source, target, mode, transaction):
    with pending_file(target, mode) as (temporary, output):
        with source.open('rb') as source_file:
            shutil.copyfileobj(source_file, output)
    try:
        transaction.replace(temporary, target, previous=True)
    finally:
        temporary.unlink(missing_ok=True)


def stage_bridge(source, destination, transaction):
    def copy_directory(fd, target):
        target.mkdir(mode=0o700)
        with os.scandir(fd) as entries:
            for item in entries:
                flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK
                path = target / item.name
                if item.is_dir(follow_symlinks=False):
                    child = os.open(item.name, flags | os.O_DIRECTORY, dir_fd=fd)
                    try:
                        copy_directory(child, path)
                    finally:
                        os.close(child)
                else:
                    with os.fdopen(os.open(item.name, flags, dir_fd=fd), 'rb') as original:
                        if not stat.S_ISREG(os.fstat(original.fileno()).st_mode):
                            raise ValueError(f'Unsafe OBS bridge source: {item.name}')
                        with path.open('xb') as output:
                            shutil.copyfileobj(original, output)
                        path.chmod(0o644)

    mode = file_kind(source)
    if mode is None:
        return False
    if not stat.S_ISDIR(mode):
        raise ValueError(f'Unsafe OBS bridge source: {source}')
    metadata_mode = file_kind(source / 'build.json')
    if metadata_mode is None:
        return False
    if not stat.S_ISREG(metadata_mode):
        raise ValueError(f'Unsafe OBS bridge build receipt: {source / "build.json"}')
    pending = transaction.workspace(destination.parent) / 'obs-bridge'
    fd = os.open(source, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        copy_directory(fd, pending)
    finally:
        os.close(fd)
    transaction.replace(pending, destination, directory=True)
    return True


def desktop_quote(path):
    # Desktop Entry exec quoting is not shell quoting. Escape its two layers.
    value = str(path)
    if any(c in value for c in "\n\r="):
        raise ValueError("Unsupported character in executable path")
    value = value.replace("%", "%%")
    value = "".join("\\" + c if c in '\\"`$' else c for c in value)
    return '"' + value.replace("\\", "\\\\") + '"'


def register_uri_handler():
    """Never replace another app's deliberate scheme registration."""
    if not shutil.which("xdg-mime"):
        return "URI handler advertised; xdg-mime is unavailable."
    try:
        current = subprocess.run(
            ["xdg-mime", "query", "default", "x-scheme-handler/streamdeck"],
            capture_output=True, text=True, timeout=5, check=False,
        )
        if current.returncode != 0:
            return "URI handler advertised; existing default could not be queried."
        default = current.stdout.strip()
        if default and default != "deckforge.desktop":
            return f"Existing Stream Deck URI handler preserved: {default}"
        subprocess.run(
            ["xdg-mime", "default", "deckforge.desktop", "x-scheme-handler/streamdeck"],
            capture_output=True, text=True, timeout=5, check=True,
        )
        return "Stream Deck URI handler registered: deckforge.desktop"
    except (OSError, subprocess.SubprocessError):
        return "URI handler advertised; desktop default registration failed."


def register_file_handler(mime):
    """Advertise support without taking another application's existing default."""
    if not shutil.which("xdg-mime"):
        return f"{mime} advertised; xdg-mime is unavailable."
    try:
        current = subprocess.run(["xdg-mime", "query", "default", mime],
                                 capture_output=True, text=True, timeout=5, check=False)
        if current.returncode != 0:
            return f"{mime} advertised; default could not be queried."
        default = current.stdout.strip()
        if default:
            return f"Existing {mime} handler preserved: {default}"
        subprocess.run(["xdg-mime", "default", "deckforge.desktop", mime],
                       capture_output=True, text=True, timeout=5, check=True)
        return f"{mime} handler registered: deckforge.desktop"
    except (OSError, subprocess.SubprocessError):
        return f"{mime} advertised; default registration failed."


def main():
    root = Path(__file__).resolve().parents[1]
    parser = argparse.ArgumentParser(description=__doc__)
    default_binary = root / "deckforge" if (root / "deckforge").is_file() else root / "target/release/deckforge"
    parser.add_argument("--binary", type=Path, default=default_binary)
    parser.add_argument("--without-bundled-plugins", action="store_true")
    args = parser.parse_args()
    source = args.binary.resolve(strict=True)
    subprocess.run([str(source), "--version"], check=True)
    home = Path.home()
    data = Path(os.environ.get("XDG_DATA_HOME") or (home / ".local/share"))
    if not home.is_absolute() or not data.is_absolute():
        raise ValueError("HOME and XDG_DATA_HOME must be absolute paths")
    executable = home / ".local/bin/deckforge"
    state = data / 'deckforge'
    state.mkdir(parents=True, exist_ok=True, mode=0o700)
    if not stat.S_ISDIR(state.lstat().st_mode):
        raise ValueError(f'Unsafe Deckforge data directory: {state}')
    os.chmod(state, 0o700)
    if executable.is_symlink():
        raise ValueError(f'Unsafe install destination: {executable}')
    backup = backup_before_update(source, executable, state)
    if backup:
        print(f"Saved profile backup before update: {backup['path']}")
    icon = data / "icons/hicolor/256x256/apps/deckforge.png"
    entry = data / "applications/deckforge.desktop"
    uninstall = executable.with_name("deckforge-uninstall")
    svg = data / "icons/hicolor/scalable/apps/deckforge.svg"
    mime_root = data / "mime"
    mime_package = mime_root / "packages/deckforge.xml"
    content = (
        "[Desktop Entry]\nType=Application\nName=Deckforge\n"
        "Comment=Configure Stream Deck devices and compatible plugins\n"
        f"Exec={desktop_quote(executable)} %u\nIcon={icon}\n"
        "Terminal=false\nCategories=Utility;\nStartupWMClass=deckforge\n"
        "MimeType=x-scheme-handler/streamdeck;application/x-streamdeck-action;application/x-streamdeck-profile;application/x-streamdeck-backup;application/x-streamdeck-plugin;application/x-streamdeck-iconpack;\n"
    )
    package = None
    with InstallTransaction() as transaction:
        if not args.without_bundled_plugins:
            package_name = "discord-for-deckforge.streamDeckPlugin"
            candidates = [source.parent / "bundled-plugins" / package_name, source.parent / package_name]
            package = next((p for p in candidates if p.is_file()), None)
            if package:
                bundled = state / "bundled-plugins"
                bundled.mkdir(exist_ok=True, mode=0o700)
                if not stat.S_ISDIR(bundled.lstat().st_mode):
                    raise ValueError(f'Unsafe bundled plugin directory: {bundled}')
                atomic_copy(package, bundled / package_name, 0o644, transaction)
        bridge_staged = stage_bridge(source.parent / "obs-bridge", state / "obs-bridge", transaction)
        atomic_copy(source, executable, 0o755, transaction)
        atomic_copy(root / "scripts/uninstall-desktop.py", uninstall, 0o755, transaction)
        atomic_copy(root / "assets/deckforge.png", icon, 0o644, transaction)
        atomic_copy(root / "assets/deckforge.svg", svg, 0o644, transaction)
        with pending_file(entry, 0o644, text=True) as (temporary_entry, output):
            output.write(content)
        try:
            if shutil.which("desktop-file-validate"):
                subprocess.run(["desktop-file-validate", str(temporary_entry)], check=True)
            transaction.replace(temporary_entry, entry, previous=True)
        finally:
            temporary_entry.unlink(missing_ok=True)
        atomic_copy(root / "assets/deckforge-mime.xml", mime_package, 0o644, transaction)
        owned = [executable, uninstall, entry, icon, svg, mime_package]
        receipt = state / "install-receipt.json"
        record = {"version": 1, "files": {str(path): hashlib.sha256(path.read_bytes()).hexdigest() for path in owned}}
        with pending_file(receipt, 0o600, text=True) as (temporary_receipt, output):
            json.dump(record, output, indent=2)
            output.write("\n")
        try:
            transaction.replace(temporary_receipt, receipt)
        finally:
            temporary_receipt.unlink(missing_ok=True)
    if package:
        print("Included Discord package installed; existing plugins and private credentials preserved.")
    if bridge_staged:
        print("Linux OBS bridge package staged for Plugins > Configure.")
    if shutil.which("update-mime-database"):
        subprocess.run(["update-mime-database", str(mime_root)], check=True)
    else:
        print("File types advertised; update-mime-database is unavailable.")
    if shutil.which("update-desktop-database"):
        subprocess.run(["update-desktop-database", str(entry.parent)], check=True)
    # Long-running desktops can cache an icon miss from before installation.
    if shutil.which("xdg-icon-resource"):
        subprocess.run(["xdg-icon-resource", "forceupdate", "--theme", "hicolor", "--mode", "user"], check=False)
    if shutil.which("kbuildsycoca6"):
        subprocess.run(["kbuildsycoca6"], check=False)
    print(register_uri_handler())
    for mime in ("application/x-streamdeck-action", "application/x-streamdeck-profile", "application/x-streamdeck-backup", "application/x-streamdeck-plugin", "application/x-streamdeck-iconpack"):
        print(register_file_handler(mime))
    print(f"Installed native application: {executable}\nDesktop launcher: {entry}")


if __name__ == "__main__":
    main()
