#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Provenance: original
"""Tests for scripts/release_plan.py. Run: python3 -I scripts/tests/test_release_plan.py"""
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))
import release_plan as rp  # noqa: E402

CARGO = '[workspace]\nmembers = []\n\n[workspace.package]\nversion = "{v}"\nedition = "2024"\n\n[workspace.dependencies]\nfoo = {{ version = "1" }}\n'


def commit(c):
    """A Commit from (subject,) or (subject, body); the body is read for a BREAKING CHANGE footer."""
    m = rp.BREAKING_RE.search(c[1]) if len(c) > 1 else None
    return rp.Commit("abc12345", rp.pl.parse_subject(c[0]), m.group(1).strip() if m else None)


class Bumps(unittest.TestCase):
    def level(self, current, *subjects):
        return rp.bump_level(current, [commit(s if isinstance(s, tuple) else (s,)) for s in subjects])[0]

    def test_before_one_point_oh(self):
        self.assertEqual(self.level("0.0.6", ("feat: a (VE-1)",)), "patch")
        self.assertEqual(self.level("0.0.6", ("fix: a (VE-1)",)), "patch")
        self.assertEqual(self.level("0.0.6", ("perf: a (VE-1)",)), "patch")
        self.assertEqual(self.level("0.3.1", "fix: a (VE-1)", "feat(core)!: b (VE-2)"), "minor")
        self.assertEqual(self.level("0.3.1", "fix: a (VE-1)", ("chore: b (VE-2)", "text is not a footer")), "patch")
        self.assertEqual(self.level("0.3.1", "fix: a (VE-1)", ("feat: b (VE-2)", "the old file is gone")), "patch")

    def test_breaking_footer_counts(self):
        self.assertEqual(self.level("0.3.1", "fix: a (VE-1)", ("chore: b (VE-2)", "BREAKING CHANGE: settings moved")), "minor")
        self.assertEqual(self.level("1.2.0", ("chore: b (VE-2)", "BREAKING CHANGE: settings moved")), "major")

    def test_from_one_point_oh(self):
        self.assertEqual(self.level("1.2.3", ("feat: a (VE-1)",)), "minor")
        self.assertEqual(self.level("1.2.3", ("fix: a (VE-1)",)), "patch")
        self.assertEqual(self.level("1.2.3", ("feat!: a (VE-1)",)), "major")

    def test_housekeeping_alone_makes_no_release(self):
        for t in ("docs", "test", "ci", "build", "chore", "refactor"):
            self.assertIsNone(self.level("0.0.6", (f"{t}: a (VE-1)",)), t)
        self.assertIsNone(rp.bump_level("0.0.6", [])[0])

    def test_bump(self):
        self.assertEqual(rp.bump("0.0.6", "patch"), "0.0.7")
        self.assertEqual(rp.bump("0.0.6", "minor"), "0.1.0")
        self.assertEqual(rp.bump("1.4.9", "major"), "2.0.0")
        self.assertEqual(rp.bump("1.4.9", "minor"), "1.5.0")
        with self.assertRaises(ValueError):
            rp.parse_version("1.2")


class Notes(unittest.TestCase):
    def test_sections_in_order_with_scope_keys_and_breaking(self):
        text = rp.notes("0.1.0", [
            commit(("docs(fork): the plan (VE-5)",)),
            commit(("fix(gui): a crash (VE-4)",)),
            commit(("feat(inventory): pre-select spools (VE-33, VE-34)",)),
            commit(("feat(core)!: rename the key (VE-88)", "BREAKING CHANGE: mica_x is now vellum_x")),
            commit(("perf: faster (VE-9)",)),
        ])
        self.assertTrue(text.startswith("## 0.1.0\n\n" + rp.INTRO))
        order = [text.index(h) for h in ("### Breaking changes", "### New", "### Fixes", "### Performance", "### Under the hood")]
        self.assertEqual(order, sorted(order))
        self.assertIn("- **inventory:** Pre-select spools (VE-33, VE-34)", text)
        self.assertIn("**Breaking:** mica_x is now vellum_x", text)
        self.assertNotIn("Rename the key (VE-88)\n\n### New", text)  # a breaking feat is listed once, under Breaking changes
        self.assertEqual(text.count("Rename the key"), 1)

    def test_no_commits(self):
        self.assertIn("no Conventional Commits", rp.notes("0.1.0", []))


class InARepo(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.old = os.getcwd()
        os.chdir(self.dir.name)
        for args in (["init", "-q", "-b", "main"], ["config", "user.email", "t@example.invalid"], ["config", "user.name", "t"],
                     ["config", "commit.gpgsign", "false"]):
            subprocess.run(["git", *args], check=True)

    def tearDown(self):
        os.chdir(self.old)
        self.dir.cleanup()

    def commit(self, subject, version=None, body=None):
        if version:
            open("Cargo.toml", "w").write(CARGO.format(v=version))
            subprocess.run(["git", "add", "Cargo.toml"], check=True)
        msg = subject + (f"\n\n{body}" if body else "")
        subprocess.run(["git", "commit", "-q", "--allow-empty", "--no-verify", "-m", msg], check=True)

    def test_workspace_version_ignores_dependency_versions(self):
        self.assertEqual(rp.workspace_version(CARGO.format(v="0.0.6")), "0.0.6")
        self.assertIsNone(rp.workspace_version("[package]\nversion = \"1.0.0\"\n"))

    def test_base_is_the_commit_that_set_the_version_when_there_is_no_tag(self):
        self.commit("old stuff", version="0.0.5")
        self.commit("chore(release): 0.0.6 (VE-1)", version="0.0.6")
        release = subprocess.run(["git", "rev-parse", "HEAD"], check=True, capture_output=True, text=True).stdout.strip()
        self.commit("feat(core): a thing (VE-2)")
        self.commit("not conventional")
        self.commit("fix(gui): a crash (VE-3)", body="BREAKING CHANGE: the crash was relied on")
        self.assertEqual(rp.base_ref("0.0.6"), release)
        commits, skipped = rp.read_commits(rp.base_ref("0.0.6"))
        self.assertEqual([c.subject.summary for c in commits], ["a crash", "a thing"])
        self.assertEqual(skipped, 1)
        self.assertEqual(rp.bump_level("0.0.6", commits)[0], "minor")
        self.assertEqual(commits[0].breaking_note, "the crash was relied on")

    def test_a_tag_wins_and_squash_numbers_still_parse(self):
        self.commit("chore(release): 0.0.6 (VE-1)", version="0.0.6")
        self.commit("feat: kept out by the tag (VE-2)")
        subprocess.run(["git", "tag", "v0.0.6"], check=True)
        self.commit("fix(ci): after the tag (VE-3) (#7)")
        self.assertEqual(rp.base_ref("0.0.6"), "v0.0.6")
        commits, _ = rp.read_commits("v0.0.6")
        self.assertEqual([c.subject.summary for c in commits], ["after the tag"])

    def test_cli_next_and_exit_code(self):
        self.commit("chore(release): 0.0.6 (VE-1)", version="0.0.6")
        self.commit("docs: only docs (VE-2)")
        self.assertEqual(rp.main(["release_plan", "next"]), 3)
        self.commit("feat: new (VE-3)")
        self.assertEqual(rp.main(["release_plan", "next"]), 0)


if __name__ == "__main__":
    unittest.main(verbosity=2)
