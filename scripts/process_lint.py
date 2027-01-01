#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Provenance: original
"""Process lint for Vellum: every branch, commit and pull request title carries a Windshift key.

    branch   type/VE-n-short-slug            feat/VE-33-slot-preselection
    subject  type(scope)!: summary (VE-n)    feat(inventory): pre-select spools by slot (VE-33)

The same checks run in three places (docs/fork/windshift.md, docs/fork/ci-release.md):
the git hooks in .githooks/ (install: scripts/install-hooks.sh), the "Process" job of ci.yml
(part of the "CI passed" gate), and the release PR made by release-pr.yml.

Usage (standard library only; run with `python3 -I`):
    process_lint.py branch [NAME]        check a branch name (default: the current branch)
    process_lint.py title TEXT           check a pull request title or a commit subject
    process_lint.py range BASE HEAD      check the subject of every commit in BASE..HEAD
    process_lint.py hook-commit-msg FILE the commit-msg hook
    process_lint.py hook-pre-push REMOTE URL   the pre-push hook (reads the refs on stdin)
"""
from __future__ import annotations

import re
import subprocess
import sys
from dataclasses import dataclass
from typing import List, Optional

# The Conventional Commits types Vellum uses (docs/fork/windshift.md). `!` after the type or
# scope, or a BREAKING CHANGE footer, marks a breaking change.
TYPES = ("feat", "fix", "perf", "refactor", "docs", "test", "build", "ci", "chore")

_TYPES = "|".join(TYPES)
_KEY = r"VE-[1-9][0-9]*"

# The release bot's branch (release-pr.yml rebuilds it from main on every merge). Its pull request
# title and commit still carry a Windshift key: chore(release): X.Y.Z (VE-n).
RELEASE_BRANCH = "release/next"
BRANCH_RE = re.compile(rf"^(?:{_TYPES})/{_KEY}-[a-z0-9](?:[a-z0-9._-]*[a-z0-9])?$")
SUBJECT_RE = re.compile(
    rf"^(?P<type>{_TYPES})"
    r"(?:\((?P<scope>[a-z0-9][a-z0-9._/-]*)\))?"
    r"(?P<bang>!)?"
    r": (?P<summary>\S.*?)"
    rf" \((?P<keys>{_KEY}(?:, {_KEY})*)\)"
    # GitHub's squash merge adds the pull request number to the title: "... (VE-88) (#22)".
    r"(?: \(#[0-9]+\))?$"
)

SUBJECT_HELP = (
    "A commit subject and a pull request title look like:\n"
    "    type(scope): summary (VE-n)\n"
    "  for example  feat(inventory): pre-select spools by slot (VE-33)\n"
    f"  types: {', '.join(TYPES)}  (add ! before the colon for a breaking change)\n"
    "  VE-n is the Windshift story or task for the work (workspace Vellum)."
)
BRANCH_HELP = (
    "A branch is named  type/VE-n-short-slug  (lowercase), for example  feat/VE-33-slot-preselection.\n"
    f"  types: {', '.join(TYPES)}\n"
    "  VE-n is the Windshift story or task for the work (workspace Vellum)."
)

# Branches that are never lint targets: the default branch is protected by a pull request, and
# a detached HEAD (a rebase in progress) has no name.
PROTECTED = ("main", "master")


@dataclass
class Subject:
    """A parsed Conventional Commits subject (VE-17 builds releases from these)."""

    type: str
    scope: Optional[str]
    breaking: bool
    summary: str
    keys: List[str]


def parse_subject(text: str) -> Optional[Subject]:
    m = SUBJECT_RE.match(text.strip())
    if not m:
        return None
    return Subject(
        type=m.group("type"),
        scope=m.group("scope"),
        breaking=bool(m.group("bang")),
        summary=m.group("summary"),
        keys=m.group("keys").split(", "),
    )


def check_branch(name: str) -> List[str]:
    """Problems with a branch name; empty when it is fine."""
    if name in ("", "HEAD"):
        return []  # detached HEAD
    if name in PROTECTED:
        return [f"'{name}' is the protected branch: work on a branch and open a pull request.\n  {BRANCH_HELP}"]
    if BRANCH_RE.match(name) or name == RELEASE_BRANCH:
        return []
    return [f"branch '{name}' has no Windshift key.\n  {BRANCH_HELP}"]


def check_subject(text: str, local: bool = False) -> List[str]:
    """Problems with a commit subject or PR title. `local` also allows git's own fixup!/squash!."""
    text = text.rstrip("\r\n")
    if text.startswith('Revert "') or (local and text.startswith(("Merge ", "fixup! ", "squash! ", "amend! "))):
        return []
    if parse_subject(text) is not None:
        return []
    return [f'"{text}" is not a Conventional Commit with a Windshift key.\n  {SUBJECT_HELP}']


def _git(*args: str) -> str:
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout


def current_branch() -> str:
    try:
        return _git("symbolic-ref", "--short", "-q", "HEAD").strip()
    except subprocess.CalledProcessError:
        return ""  # detached


def subjects(rev_args: List[str]) -> List[tuple]:
    """(short sha, subject) of each non-merge commit selected by `git rev-list`-style arguments."""
    out = _git("log", "--no-merges", "--format=%h%x09%s", *rev_args)
    return [tuple(line.split("\t", 1)) for line in out.splitlines() if "\t" in line]


def check_commits(rev_args: List[str], local: bool = False) -> List[str]:
    problems = []
    for sha, subject in subjects(rev_args):
        for p in check_subject(subject, local=local):
            problems.append(f"commit {sha}: {p}")
    return problems


def report(problems: List[str]) -> int:
    for p in problems:
        print(f"vellum: {p}", file=sys.stderr)
    if problems:
        print("vellum: (see docs/fork/windshift.md; `git commit --no-verify` skips the local hooks, CI still checks)", file=sys.stderr)
    return 1 if problems else 0


def first_message_line(path: str) -> str:
    with open(path, encoding="utf-8", errors="replace") as f:
        for line in f:
            if line.strip() and not line.startswith("#"):
                return line.rstrip("\r\n")
    return ""


def hook_commit_msg(path: str) -> int:
    problems = check_branch(current_branch())
    problems += check_subject(first_message_line(path), local=True)
    return report(problems)


ZERO = re.compile(r"^0+$")


def hook_pre_push(remote: str, stdin) -> int:
    problems: List[str] = []
    for line in stdin:
        parts = line.split()
        if len(parts) != 4:
            continue
        _local_ref, local_sha, remote_ref, _remote_sha = parts
        if ZERO.match(local_sha) or not remote_ref.startswith("refs/heads/"):
            continue  # a deletion, or a tag
        problems += check_branch(remote_ref[len("refs/heads/"):])
        # Only commits no remote branch has yet (a new branch, or what was added since the last push).
        problems += check_commits([local_sha, "--not", f"--remotes={remote}"], local=False)
    return report(problems)


def main(argv: List[str]) -> int:
    if len(argv) >= 2 and argv[1] == "branch":
        return report(check_branch(argv[2] if len(argv) > 2 else current_branch()))
    if len(argv) == 3 and argv[1] == "title":
        return report(check_subject(argv[2]))
    if len(argv) == 4 and argv[1] == "range":
        return report(check_commits([f"{argv[2]}..{argv[3]}"]))
    if len(argv) == 3 and argv[1] == "hook-commit-msg":
        return hook_commit_msg(argv[2])
    if len(argv) >= 3 and argv[1] == "hook-pre-push":
        return hook_pre_push(argv[2], sys.stdin)
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
