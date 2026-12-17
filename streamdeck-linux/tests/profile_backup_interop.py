#!/usr/bin/env python3
"""Inspect generated native-layout backups containing unchanged official profiles.

The containing backups are fixtures, not exports produced by the vendor app.
No host, plugin, USB device, account or network service is started.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import zipfile


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/release/deckforge"))
    parser.add_argument("--output", type=Path, default=Path("target/profile-backups/interop.json"))
    args = parser.parse_args()
    binary = args.binary.resolve()
    fixtures = Path(__file__).resolve().parent / "fixtures/official-profiles"
    entries = {}
    fixture_hashes = {}
    for name in ["sd-mini", "sd", "sdxl", "sdp", "sd-neo"]:
        source = fixtures / f"{name}.streamDeckProfile"
        fixture_hashes[source.name] = digest(source)
        with zipfile.ZipFile(source) as archive:
            for member in archive.infolist():
                if not member.is_dir():
                    assert member.filename not in entries
                    entries[member.filename] = archive.read(member)

    with tempfile.TemporaryDirectory(prefix="deckforge-backup-inspect-") as directory:
        root = Path(directory)
        home = root / "home"
        home.mkdir()
        env = {**os.environ, "HOME": str(home), "XDG_CONFIG_HOME": str(home / "config"),
               "XDG_DATA_HOME": str(home / "data"), "XDG_CACHE_HOME": str(home / "cache"),
               "DBUS_SESSION_BUS_ADDRESS": "unix:path=/nonexistent-deckforge-backup-test"}

        def archive(name, files):
            path = root / f"{name}.streamDeckProfilesBackup"
            with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as output:
                for key, value in files.items():
                    output.writestr(key, value)
            return path

        def inspect(path, valid=True):
            before = digest(path)
            result = subprocess.run([str(binary), "profile-backup", str(path)], env=env,
                                    capture_output=True, text=True, timeout=30)
            assert digest(path) == before, "Inspection changed source backup"
            assert not list(home.rglob("*")), "Inspection wrote user state"
            assert (result.returncode == 0) == valid, result.stderr
            return json.loads(result.stdout) if valid else result.stderr

        receipts = []
        for layout in ["legacy", "modern"]:
            files = {(f"Profiles/{key}" if layout == "modern" else key): value
                     for key, value in entries.items()}
            path = archive(layout, files)
            info = inspect(path)
            assert info["layout"] == layout
            assert info["sha256"] == digest(path)
            assert len(info["profiles"]) == 5
            assert info["plugin_availability"] == "not_checked"
            assert info["unavailable_action_uuids"] is None
            assert all(p["pages"] > 0 and p["actions"] > 0 for p in info["profiles"])
            receipts.append({"layout": layout, "profiles": len(info["profiles"]),
                             "source_sha256": info["sha256"]})

        # A separate constructed profile checks shared resources, nested settings
        # opacity and safe summary output without changing the official fixtures.
        profile_id = "d314e721-3f0a-4fb5-b6f4-cb71cdb4975d"
        page_id = "cb641cd8-73d8-4de8-bf39-caa6067e5671"
        prefix = f"Profiles/{profile_id}.sdProfile/"
        secret = "private-setting-must-not-appear-in-summary"
        files = {
            prefix + "manifest.json": json.dumps({"Version": "3.0", "Name": "Shared resources",
                "Device": {"Model": "20GBD9901", "UUID": "fixture-device"},
                "Pages": {"Current": page_id, "Default": page_id, "Pages": [page_id]}}).encode(),
            prefix + f"Profiles/{page_id}/manifest.json": json.dumps({"Controllers": [{
                "Type": "Keypad", "Actions": {"0,0": {"UUID": "org.example.missing.action",
                    "Plugin": {"UUID": "org.example.missing"}, "Settings": {"token": secret},
                    "Resources": {"document": "shared"}, "States": [{}]}}}]}).encode(),
            "Resources/manifest.json": b'{"resources":{"shared":{"file":"shared/file.txt"}}}',
            "Resources/shared/file.txt": b"Original resource bytes\x00\xff",
        }
        resource = archive("resources", files)
        info = inspect(resource)
        assert secret not in json.dumps(info)
        assert info["profiles"][0]["required_plugin_uuids"] == ["org.example.missing"]
        assert info["profiles"][0]["action_uuids"] == ["org.example.missing.action"]

        invalid = dict(files)
        invalid.pop("Resources/shared/file.txt")
        inspect(archive("missing-resource", invalid), valid=False)
        invalid = {**files, "../outside": b"must not extract"}
        inspect(archive("traversal", invalid), valid=False)
        invalid = dict(files)
        manifest = json.loads(invalid[prefix + "manifest.json"])
        manifest["Version"] = "1.0"
        invalid[prefix + "manifest.json"] = json.dumps(manifest).encode()
        error = inspect(archive("v1-mixed-schema-rejected", invalid), valid=False)
        assert "1.0" in error or "legacy" in error.lower(), error
        assert not (root.parent / "outside").exists()

    assert all(digest(fixtures / name) == value for name, value in fixture_hashes.items())
    proof = {"ok": True, "binary_sha256": digest(binary), "layouts": receipts,
             "official_fixture_hashes": fixture_hashes, "shared_resource_summary": True,
             "settings_excluded": True, "invalid_inputs_rejected": True,
             "input_bytes_unchanged": True, "private_home_untouched": True,
             "vendor_generated_backup": False, "restore_tested": False}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(proof, indent=2) + "\n")
    print(json.dumps(proof, indent=2))


if __name__ == "__main__":
    main()
