# SPDX-License-Identifier: AGPL-3.0-only
# Provenance: original
"""Tests of scripts/ci-sign-release.sh with a throwaway key (never a real one).

Needs cargo-packager (`cargo install --locked cargo-packager@0.11.8`); without it the tests
say so and stop. CI does not run them (it has no cargo-packager in the Process job); run them
when the script or update-manifest.py changes:  python3 -I scripts/tests/test_ci_sign_release.py
"""

import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "scripts" / "ci-sign-release.sh"
VERSION = "0.0.1"
PASSWORD = "throwaway-test-password"

if shutil.which("cargo-packager") is None:
    print("cargo-packager is not installed: these tests did not run", file=sys.stderr)
    sys.exit(0)


def make_key(directory, name):
    """A throwaway key pair: (private key path, the public key line the app embeds)."""
    path = pathlib.Path(directory) / f"{name}.key"
    subprocess.run(
        ["cargo", "packager", "signer", "generate", "--ci", "--password", PASSWORD,
         "--path", str(path)],
        check=True, capture_output=True,
    )
    return path, pathlib.Path(str(path) + ".pub").read_text().strip()


class CiSignRelease(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp = pathlib.Path(self._tmp.name)
        self.dist = self.tmp / "dist"
        self.dist.mkdir()
        (self.tmp / "CHANGELOG.md").write_text(f"# Changelog\n\n## {VERSION}\n\n- Test release.\n")
        self.key, self.pub = make_key(self.tmp, "main")

    def tearDown(self):
        self._tmp.cleanup()

    def package(self, name):
        (self.dist / name).write_bytes(os.urandom(64))

    def run_script(self, pub=None, key=None, password=PASSWORD, extra_env=None):
        env = {
            "PATH": os.environ["PATH"],
            "HOME": os.environ.get("HOME", str(self.tmp)),
            "CARGO_PACKAGER_SIGN_PRIVATE_KEY": str(key or self.key),
            "CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD": password,
            "VELLUM_RELEASE_REPO": "owner/vellum",
            "VELLUM_UPDATE_PUBKEY": pub if pub is not None else self.pub,
            "VELLUM_RELEASE_CHANGELOG": str(self.tmp / "CHANGELOG.md"),
            **(extra_env or {}),
        }
        return subprocess.run(["bash", str(SCRIPT), str(self.dist), VERSION], env=env,
                              capture_output=True, text=True)

    def test_signs_what_is_there_and_writes_the_manifest(self):
        self.package(f"Vellum_{VERSION}_x86_64.AppImage")
        self.package(f"Vellum_{VERSION}_x64-setup.exe")
        result = self.run_script()
        self.assertEqual(result.returncode, 0, result.stderr)
        for name in (f"Vellum_{VERSION}_x86_64.AppImage", f"Vellum_{VERSION}_x64-setup.exe"):
            self.assertTrue((self.dist / f"{name}.sig").stat().st_size > 0)
        self.assertIn("signed by the trusted main key", result.stdout)
        self.assertIn("arm64.app.tar.gz is not there", result.stdout)
        manifest = json.loads((self.dist / "latest.json").read_text())
        self.assertEqual(sorted(manifest["platforms"]), ["linux-x86_64", "windows-x86_64"])
        self.assertEqual(manifest["version"], VERSION)
        for platform in manifest["platforms"].values():
            self.assertIn("/releases/download/v" + VERSION + "/", platform["url"])
            self.assertTrue(platform["signature"])
        self.assertNotIn(PASSWORD, result.stdout + result.stderr)

    def test_a_key_that_is_not_on_the_trusted_list_stops_the_release(self):
        self.package(f"Vellum_{VERSION}_x86_64.AppImage")
        _, other_pub = make_key(self.tmp, "other")
        result = self.run_script(pub=other_pub)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("not from a trusted key", result.stderr)
        self.assertFalse((self.dist / "latest.json").exists())

    def test_a_wrong_password_stops_the_release(self):
        self.package(f"Vellum_{VERSION}_x86_64.AppImage")
        result = self.run_script(password="not-the-password")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("signing", result.stderr)
        self.assertIn("Wrong password", result.stderr)  # cargo-packager's own reason is shown
        self.assertNotIn("not-the-password", result.stdout + result.stderr)

    def test_the_preflight_names_a_password_with_whitespace_without_printing_it(self):
        self.package(f"Vellum_{VERSION}_x86_64.AppImage")
        result = self.run_script(password=PASSWORD + "\n")
        output = result.stdout + result.stderr
        self.assertIn("whitespace around it: yes", output)
        self.assertIn("leading or trailing whitespace", output)
        self.assertNotIn(PASSWORD, output)

    def test_the_preflight_flags_a_key_that_is_not_a_minisign_secret(self):
        self.package(f"Vellum_{VERSION}_x86_64.AppImage")
        bad = self.tmp / "bad.key"
        bad.write_text("this is not a key\n")
        result = self.run_script(key=bad)
        output = result.stdout + result.stderr
        self.assertIn("header NOT ok", output)
        self.assertNotEqual(result.returncode, 0)

    def test_a_key_file_with_a_newline_at_the_end_is_named_as_the_problem(self):
        # The packager decodes the key file as it is, so one extra newline ("Invalid symbol 10") fails
        # the signing; the release workflow therefore writes the key without one. The real key header
        # is "rsign encrypted secret key", which the preflight must accept.
        self.package(f"Vellum_{VERSION}_x86_64.AppImage")
        newline = self.tmp / "newline.key"
        newline.write_text(self.key.read_text().strip() + "\n")
        result = self.run_script(key=newline)
        output = result.stdout + result.stderr
        self.assertIn("header ok", output)
        self.assertIn("ends with a newline", output)
        self.assertNotEqual(result.returncode, 0)

    def test_the_key_as_the_workflow_writes_it_signs(self):
        self.package(f"Vellum_{VERSION}_x86_64.AppImage")
        bare = self.tmp / "bare.key"
        bare.write_text(self.key.read_text().strip())
        result = self.run_script(key=bare)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertNotIn("extra whitespace", result.stdout + result.stderr)

    def test_no_packages_is_an_error(self):
        result = self.run_script()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("no update package", result.stderr)

    def test_keeping_signatures_signs_only_the_new_package(self):
        linux = f"Vellum_{VERSION}_x86_64.AppImage"
        self.package(linux)
        self.assertEqual(self.run_script().returncode, 0)
        before = (self.dist / f"{linux}.sig").read_text()
        self.package(f"Vellum_{VERSION}_arm64.app.tar.gz")
        result = self.run_script(extra_env={"VELLUM_KEEP_SIGNATURES": "1"})
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("kept its signature", result.stdout)
        self.assertEqual((self.dist / f"{linux}.sig").read_text(), before)
        self.assertTrue((self.dist / f"Vellum_{VERSION}_arm64.app.tar.gz.sig").stat().st_size > 0)
        manifest = json.loads((self.dist / "latest.json").read_text())
        self.assertEqual(sorted(manifest["platforms"]), ["linux-x86_64", "macos-aarch64"])

    def test_a_backup_key_is_trusted_too(self):
        self.package(f"Vellum_{VERSION}_x86_64.AppImage")
        _, main_pub = make_key(self.tmp, "first")
        result = self.run_script(pub=main_pub + "\n" + self.pub)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("signed by the trusted backup key", result.stdout)


if __name__ == "__main__":
    unittest.main()
