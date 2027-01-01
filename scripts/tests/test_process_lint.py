#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Provenance: original
"""Tests for scripts/process_lint.py. Run: python3 -I scripts/tests/test_process_lint.py"""
import io
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))
import process_lint as pl  # noqa: E402


class BranchNames(unittest.TestCase):
    def test_accepts_type_key_slug(self):
        for name in ("feat/VE-33-slot-preselection", "fix/VE-91-clippy-101-zbus", "chore/VE-16-release-0.1.0", "ci/VE-1-x"):
            self.assertEqual(pl.check_branch(name), [], name)

    def test_the_release_bots_branch_is_allowed_and_only_that_one(self):
        self.assertEqual(pl.check_branch("release/next"), [])
        for name in ("release/next-2", "release/0.1.0", "release", "releases/next", "release/next/x"):
            self.assertNotEqual(pl.check_branch(name), [], name)

    def test_rejects_missing_key_or_bad_shape(self):
        for name in ("phase-2-filament-provider", "feat/slot-preselection", "feat/VE-33", "feat/VE-33-", "Feat/VE-33-x",
                     "feat/VE-0-x", "feat/ve-33-x", "feature/VE-33-x", "feat/VE-33-Slot", "feat/VE-33-x-"):
            self.assertNotEqual(pl.check_branch(name), [], name)

    def test_main_is_protected_and_detached_head_is_fine(self):
        self.assertNotEqual(pl.check_branch("main"), [])
        self.assertEqual(pl.check_branch(""), [])
        self.assertEqual(pl.check_branch("HEAD"), [])


class Subjects(unittest.TestCase):
    def test_accepts_conventional_subjects_with_a_key(self):
        for text in (
            "feat(inventory): pre-select spools by slot (VE-33)",
            "fix: stop the wipe tower leaking (VE-12)",
            "feat(core)!: rename the setting (VE-88)",
            "docs(fork): mirror the upstream roadmap (VE-18, VE-19)",
            "chore(release): 0.1.0 (VE-29)",
            "feat(rebrand): Vellum names for saved options (VE-88) (#22)",  # as GitHub squash-merges it
        ):
            self.assertEqual(pl.check_subject(text), [], text)

    def test_rejects_the_rest(self):
        for text in (
            "Release 0.1.0",
            "feat(inventory): pre-select spools by slot",
            "feat(inventory): pre-select spools by slot (VE-)",
            "feat(inventory) pre-select (VE-33)",
            "feature(inventory): x (VE-33)",
            "feat(Inventory): x (VE-33)",
            "feat(inventory):x (VE-33)",
            "feat(inventory): (VE-33)",
            "feat: x (VE-33) trailing",
            "feat: x (ve-33)",
            "feat: x (VE-0)",
            "",
        ):
            self.assertNotEqual(pl.check_subject(text), [], repr(text))

    def test_revert_is_always_fine_and_git_prefixes_only_locally(self):
        self.assertEqual(pl.check_subject('Revert "feat: x (VE-1)"'), [])
        self.assertNotEqual(pl.check_subject("fixup! feat: x (VE-1)"), [])
        self.assertEqual(pl.check_subject("fixup! feat: x (VE-1)", local=True), [])
        self.assertEqual(pl.check_subject("Merge branch 'main' into x", local=True), [])
        self.assertNotEqual(pl.check_subject("Merge branch 'main' into x"), [])

    def test_parse_subject(self):
        s = pl.parse_subject("feat(core)!: rename it (VE-88, VE-89)")
        self.assertEqual((s.type, s.scope, s.breaking, s.summary, s.keys), ("feat", "core", True, "rename it", ["VE-88", "VE-89"]))
        s = pl.parse_subject("fix: a bug (VE-2)")
        self.assertEqual((s.type, s.scope, s.breaking), ("fix", None, False))
        self.assertIsNone(pl.parse_subject("nope"))


class Messages(unittest.TestCase):
    def test_first_line_skips_comments_and_blanks(self):
        with tempfile.NamedTemporaryFile("w", suffix=".msg", delete=False) as f:
            f.write("\n# a comment\nfix: x (VE-1)\n\nbody\n")
        try:
            self.assertEqual(pl.first_message_line(f.name), "fix: x (VE-1)")
        finally:
            os.unlink(f.name)


class InARepo(unittest.TestCase):
    """The git-facing parts, against a throwaway repository."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.old = os.getcwd()
        os.chdir(self.dir.name)
        for args in (["init", "-q", "-b", "main"], ["config", "user.email", "t@example.invalid"], ["config", "user.name", "t"],
                     ["config", "commit.gpgsign", "false"]):
            subprocess.run(["git", *args], check=True)
        self.commit("chore: first (VE-1)")

    def tearDown(self):
        os.chdir(self.old)
        self.dir.cleanup()

    def commit(self, subject):
        subprocess.run(["git", "commit", "-q", "--allow-empty", "--no-verify", "-m", subject], check=True)

    def test_range_reports_each_bad_commit(self):
        subprocess.run(["git", "checkout", "-q", "-b", "feat/VE-2-x"], check=True)
        self.commit("feat: good (VE-2)")
        self.commit("oops")
        problems = pl.check_commits(["main..HEAD"])
        self.assertEqual(len(problems), 1)
        self.assertIn("oops", problems[0])

    def test_current_branch(self):
        self.assertEqual(pl.current_branch(), "main")
        subprocess.run(["git", "checkout", "-q", "--detach"], check=True)
        self.assertEqual(pl.current_branch(), "")

    def test_commit_msg_hook_checks_branch_and_subject(self):
        msg = os.path.join(self.dir.name, "msg")
        open(msg, "w").write("feat: fine (VE-2)\n")
        self.assertEqual(pl.hook_commit_msg(msg), 1)  # still on main
        subprocess.run(["git", "checkout", "-q", "-b", "feat/VE-2-x"], check=True)
        self.assertEqual(pl.hook_commit_msg(msg), 0)
        open(msg, "w").write("feat: no key\n")
        self.assertEqual(pl.hook_commit_msg(msg), 1)

    def test_pre_push_checks_the_pushed_branch_and_skips_deletes_and_tags(self):
        subprocess.run(["git", "checkout", "-q", "-b", "wrong-name"], check=True)
        self.commit("also wrong")
        sha = subprocess.run(["git", "rev-parse", "HEAD"], check=True, capture_output=True, text=True).stdout.strip()
        zero = "0" * 40
        self.assertEqual(pl.hook_pre_push("origin", io.StringIO(f"refs/heads/wrong-name {sha} refs/heads/wrong-name {zero}\n")), 1)
        self.assertEqual(pl.hook_pre_push("origin", io.StringIO(f"(delete) {zero} refs/heads/wrong-name {sha}\n")), 0)
        self.assertEqual(pl.hook_pre_push("origin", io.StringIO(f"refs/tags/v1 {sha} refs/tags/v1 {zero}\n")), 0)


if __name__ == "__main__":
    unittest.main(verbosity=2)
