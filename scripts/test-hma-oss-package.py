#!/usr/bin/env python3
"""Guard the HMA-OSS repack: no manager app, installer hashes stay truthful."""

import hashlib
import importlib.util
import tempfile
import unittest
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "build_hma_oss", ROOT / "scripts/build-hma-oss.py"
)
BUILD = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(BUILD)

OLD_ACTION = b"#!/system/bin/sh\necho old manager launcher\n"
CUSTOMIZE = (
    b'[ -f "$MODPATH/customize.d/35-install-manager-app.sh" ] || abort "! missing"\n'
    b'. "$MODPATH/customize.d/35-install-manager-app.sh"\n'
    b'echo done\n'
)


def fixture_archive(path):
    """A minimal stand-in for the upstream release archive."""
    files = {
        "action.sh": OLD_ACTION,
        "classes.dex": b"dex\n0123456789",
        "customize.sh": CUSTOMIZE,
        "customize.d/35-install-manager-app.sh": b"#!/system/bin/sh\npm install manager.apk\n",
        "manager.apk": b"fake-apk-bytes",
        "module.prop": b"id=hma_oss_zygisk\nversion=oss-179\n",
    }
    verify = ["#!/system/bin/sh\n"]
    for name in sorted(files):
        digest = hashlib.sha256(files[name]).hexdigest()
        verify.append(f"do_verify {name} {digest}")
    files["customize.d/00-verify-resources.sh"] = ("\n".join(verify) + "\n").encode()
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as archive:
        for name, data in files.items():
            archive.writestr(name, data)
    return files


def entries(path):
    with zipfile.ZipFile(path) as archive:
        return {info.filename: archive.read(info.filename) for info in archive.infolist()}


class RepackTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.archive = Path(self.temp.name) / "hma-oss-zygisk.zip"
        self.original = fixture_archive(self.archive)
        BUILD.repack(self.archive)
        self.repacked = entries(self.archive)

    def test_manager_app_is_removed(self):
        self.assertNotIn("manager.apk", self.repacked)
        self.assertNotIn("customize.d/35-install-manager-app.sh", self.repacked)
        self.assertNotIn(b"35-install-manager-app", self.repacked["customize.sh"])
        self.assertIn(b"echo done", self.repacked["customize.sh"])

    def test_action_script_points_to_the_webui(self):
        self.assertEqual(self.repacked["action.sh"], BUILD.ACTION_SCRIPT)
        self.assertIn(b"Sky Integrity Suite WebUI", self.repacked["action.sh"])

    def test_every_verify_line_matches_its_entry(self):
        script = self.repacked["customize.d/00-verify-resources.sh"].decode()
        self.assertNotIn("manager.apk", script)
        for line in script.splitlines():
            if not line.startswith("do_verify "):
                continue
            _, name, digest = line.split()
            self.assertIn(name, self.repacked, f"verify line for missing entry {name}")
            actual = hashlib.sha256(self.repacked[name]).hexdigest()
            self.assertEqual(actual, digest, f"hash mismatch for {name}")

    def test_payload_entries_are_untouched(self):
        for name in ["classes.dex", "module.prop"]:
            self.assertEqual(self.repacked[name], self.original[name], name)

    def test_repack_is_idempotent_in_content(self):
        BUILD.repack(self.archive)
        self.assertEqual(entries(self.archive), self.repacked)


if __name__ == "__main__":
    unittest.main()
