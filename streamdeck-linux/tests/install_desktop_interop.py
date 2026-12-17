#!/usr/bin/env python3
"""Installer URI registration checks, with all process operations intercepted."""
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location("install_desktop", ROOT / "scripts/install-desktop.py")
INSTALLER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(INSTALLER)


class InstallerUriTests(unittest.TestCase):
    def test_update_uses_installed_backup_command_before_any_replacement(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary); source = root / 'new'; source.write_bytes(b'new')
            installed = root / 'old'; installed.write_bytes(b'old')
            state = root / 'state'; state.mkdir(); (state / 'session.json').write_text('saved state')
            calls = []
            def run(args, **kwargs):
                calls.append(args)
                if args[-1] == '--help':
                    return subprocess.CompletedProcess(args, 0, 'backup-saved', '')
                self.assertEqual(installed.read_bytes(), b'old')
                path = state / 'profile-backups/test.streamDeckProfilesBackup'
                path.parent.mkdir(); path.write_bytes(b'archive verified by exporter')
                return subprocess.CompletedProcess(args, 0, json.dumps({'created': True, 'path': str(path)}), '')
            with patch.object(INSTALLER.subprocess, 'run', side_effect=run):
                result = INSTALLER.backup_before_update(source, installed, state)
            self.assertTrue(result['created'])
            self.assertEqual(calls[0], [str(installed), '--help'])
            self.assertEqual(calls[1], [str(installed), 'backup-saved', '--state', str(state), '--reason', 'before-update'])
            self.assertEqual((state / 'session.json').read_text(), 'saved state')

    def test_failed_backup_stops_install_before_binary_and_desktop_changes(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary); source = root / 'new'; source.write_bytes(b'new')
            installed = root / '.local/bin/deckforge'; installed.parent.mkdir(parents=True); installed.write_bytes(b'old')
            state = root / 'data/deckforge'; state.mkdir(parents=True); (state / 'session.json').write_text('preserve')
            desktop = root / 'data/applications/deckforge.desktop'; desktop.parent.mkdir(); desktop.write_text('old desktop')
            def run(args, **kwargs):
                if 'backup-saved' in args:
                    raise subprocess.CalledProcessError(1, args)
                return subprocess.CompletedProcess(args, 0, 'backup-saved', '')
            with patch.dict(os.environ, {'HOME': str(root), 'XDG_DATA_HOME': str(root / 'data')}), patch('sys.argv', ['install-desktop.py', '--binary', str(source)]), patch.object(INSTALLER.subprocess, 'run', side_effect=run):
                with self.assertRaises(subprocess.CalledProcessError): INSTALLER.main()
            self.assertEqual(installed.read_bytes(), b'old')
            self.assertEqual(desktop.read_text(), 'old desktop')
            self.assertEqual((state / 'session.json').read_text(), 'preserve')
            self.assertFalse(installed.with_name('deckforge.previous').exists())

    def test_unchanged_binary_does_not_create_redundant_update_backup(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary); source = root / 'new'; source.write_bytes(b'same')
            installed = root / 'old'; installed.write_bytes(b'same')
            (root / 'session.json').write_text('saved')
            with patch.object(INSTALLER.subprocess, 'run') as run:
                self.assertIsNone(INSTALLER.backup_before_update(source, installed, root))
                run.assert_not_called()

    def test_first_upgrade_uses_new_binary_when_installed_version_has_no_backup_command(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary); source = root / 'new'; source.write_bytes(b'new')
            installed = root / 'old'; installed.write_bytes(b'old'); (root / 'session.json').write_text('saved')
            calls = []
            def run(args, **kwargs):
                calls.append(args)
                if args[-1] == '--help':
                    return subprocess.CompletedProcess(args, 0, 'backup-saved' if args[0] == str(source) else 'desktop', '')
                path = root / 'profile-backups/update.streamDeckProfilesBackup'
                path.parent.mkdir(); path.write_bytes(b'fixture')
                return subprocess.CompletedProcess(args, 0, json.dumps({'created': True, 'path': str(path)}), '')
            with patch.object(INSTALLER.subprocess, 'run', side_effect=run):
                self.assertTrue(INSTALLER.backup_before_update(source, installed, root)['created'])
            self.assertEqual(calls[-1][0], str(source))

    def install(self, existing, query_code=0):
        with tempfile.TemporaryDirectory(prefix="deckforge-install-uri-") as temporary:
            root = Path(temporary)
            source = root / "source"
            source.write_bytes(b"isolated binary fixture")
            calls = []

            def run(arguments, **_):
                calls.append(arguments)
                if arguments[:3] == ["xdg-mime", "query", "default"]:
                    return subprocess.CompletedProcess(arguments, query_code, existing + "\n", "")
                return subprocess.CompletedProcess(arguments, 0, "", "")

            with patch.dict(os.environ, {"HOME": str(root), "XDG_DATA_HOME": str(root / "data")}), patch("sys.argv", ["install-desktop.py", "--binary", str(source)]), patch.object(INSTALLER.shutil, "which", side_effect=lambda name: "/fake/xdg-mime" if name == "xdg-mime" else None), patch.object(INSTALLER.subprocess, "run", side_effect=run):
                INSTALLER.main()
            entry = (root / "data/applications/deckforge.desktop").read_text()
            self.assertIn("MimeType=x-scheme-handler/streamdeck;", entry)
            self.assertIn("application/x-streamdeck-backup;",entry)
            self.assertIn(f'Exec="{root}/.local/bin/deckforge" %u\n', entry)
            self.assertEqual((root / ".local/bin/deckforge").read_bytes(), source.read_bytes())
            receipt = json.loads((root / "data/deckforge/install-receipt.json").read_text())
            self.assertEqual(receipt["version"], 1)
            self.assertEqual(len(receipt["files"]), 6)
            self.assertTrue((root / ".local/bin/deckforge-uninstall").is_file())
            return calls

    def test_registers_when_no_existing_default(self):
        calls = self.install("")
        self.assertIn(["xdg-mime", "default", "deckforge.desktop", "x-scheme-handler/streamdeck"], calls)

    def test_refreshes_its_own_default(self):
        calls = self.install("deckforge.desktop")
        self.assertIn(["xdg-mime", "default", "deckforge.desktop", "x-scheme-handler/streamdeck"], calls)

    def test_preserves_other_default(self):
        calls = self.install("other-streamdeck.desktop")
        self.assertFalse(any(call[:2] == ["xdg-mime", "default"] for call in calls))

    def test_does_not_guess_default_when_query_fails(self):
        calls = self.install("", query_code=1)
        self.assertFalse(any(call[:2] == ["xdg-mime", "default"] for call in calls))


if __name__ == "__main__":
    unittest.main()
