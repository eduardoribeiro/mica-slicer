#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Provenance: original
"""Release plan for Vellum: the next semantic version and the CHANGELOG section, worked out from
the Conventional Commits since the last release (VE-17).

    release_plan.py next [--current X.Y.Z] [--base REF]   print the next version (reasons on stderr)
    release_plan.py notes X.Y.Z [--base REF]              print the CHANGELOG.md section for it
    release_plan.py base [--current X.Y.Z]                print the commit the last release is at
    release_plan.py current                               print the workspace version in Cargo.toml

The last release is the tag v<current> when it exists, otherwise the commit that set the
workspace version to <current>. Versions follow semver; before 1.0 a breaking change (`!` or a
`BREAKING CHANGE:` footer) bumps the minor version, and feat, fix and perf bump the patch version.
From 1.0 on a breaking change bumps the major, a feat the minor, and fix and perf the patch.
Other types (refactor, docs, test, build, ci, chore) never make a release by themselves.
Standard library only; run with `python3 -I`. Rules and flow: docs/fork/ci-release.md.
"""
from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
from dataclasses import dataclass
from typing import Dict, List, Optional, Tuple

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import process_lint as pl  # noqa: E402

VERSION_RE = re.compile(r"^([0-9]+)\.([0-9]+)\.([0-9]+)$")
BREAKING_RE = re.compile(r"(?m)^BREAKING[ -]CHANGE: (.+)$")

# CHANGELOG sections, in order: (heading, the commit types that go in it).
SECTIONS = (
    ("Breaking changes", ()),  # filled from the breaking commits, whatever their type
    ("New", ("feat",)),
    ("Fixes", ("fix",)),
    ("Performance", ("perf",)),
    ("Under the hood", ("refactor", "build", "ci", "docs", "test", "chore")),
)
INTRO = "Edit this text before merging: it becomes the release notes and the app's What's new."


@dataclass
class Commit:
    sha: str
    subject: pl.Subject
    breaking_note: Optional[str]

    @property
    def breaking(self) -> bool:
        return self.subject.breaking or self.breaking_note is not None


def git(*args: str) -> str:
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout


def workspace_version(cargo_toml: str) -> Optional[str]:
    m = re.search(r"(?ms)^\[workspace\.package\][ \t]*\n(.*?)(?=^\[|\Z)", cargo_toml)
    if not m:
        return None
    v = re.search(r'(?m)^version\s*=\s*"([^"]+)"', m.group(1))
    return v.group(1) if v else None


def version_at(rev: str) -> Optional[str]:
    try:
        return workspace_version(git("show", f"{rev}:Cargo.toml"))
    except subprocess.CalledProcessError:
        return None


def base_ref(current: str, head: str = "HEAD") -> Optional[str]:
    """The last release: tag v<current>, else the newest commit that changed the workspace version."""
    tag = f"v{current}"
    if subprocess.run(["git", "rev-parse", "-q", "--verify", f"refs/tags/{tag}^{{commit}}"], capture_output=True).returncode == 0:
        return tag
    for sha in git("log", "--no-merges", "--format=%H", head, "--", "Cargo.toml").split():
        if version_at(sha) != version_at(f"{sha}^"):
            return sha
    return None


def read_commits(base: Optional[str], head: str = "HEAD") -> Tuple[List[Commit], int]:
    """The Conventional Commits in base..head (newest first) and how many others were skipped."""
    rng = f"{base}..{head}" if base else head
    out = git("log", "--no-merges", "--format=%H%x1f%s%x1f%b%x1e", rng)
    commits: List[Commit] = []
    skipped = 0
    for record in out.split("\x1e"):
        record = record.strip("\n")
        if not record:
            continue
        sha, subject, body = (record.split("\x1f") + ["", ""])[:3]
        parsed = pl.parse_subject(subject)
        if parsed is None:
            skipped += 1
            continue
        m = BREAKING_RE.search(body)
        commits.append(Commit(sha[:8], parsed, m.group(1).strip() if m else None))
    return commits, skipped


def parse_version(text: str) -> Tuple[int, int, int]:
    m = VERSION_RE.match(text)
    if not m:
        raise ValueError(f"'{text}' is not X.Y.Z")
    return int(m.group(1)), int(m.group(2)), int(m.group(3))


def bump_level(current: str, commits: List[Commit]) -> Tuple[Optional[str], List[str]]:
    """('major'|'minor'|'patch'|None, reasons)."""
    major, _, _ = parse_version(current)
    pre_one = major == 0
    reasons: List[str] = []
    breaking = [c for c in commits if c.breaking]
    types = {c.subject.type for c in commits}
    if breaking:
        reasons.append(f"{len(breaking)} breaking change(s)" + (" (before 1.0: a minor bump)" if pre_one else ""))
        return ("minor" if pre_one else "major"), reasons
    if "feat" in types:
        reasons.append("new features" + (" (before 1.0: a patch bump)" if pre_one else ""))
        return ("patch" if pre_one else "minor"), reasons
    if types & {"fix", "perf"}:
        reasons.append("fixes or performance changes")
        return "patch", reasons
    return None, ["only refactor/docs/test/build/ci/chore commits: nothing user-visible to release"]


def bump(current: str, level: str) -> str:
    major, minor, patch = parse_version(current)
    if level == "major":
        return f"{major + 1}.0.0"
    if level == "minor":
        return f"{major}.{minor + 1}.0"
    return f"{major}.{minor}.{patch + 1}"


def bullet(c: Commit) -> str:
    s = c.subject
    summary = s.summary[0].upper() + s.summary[1:]
    scope = f"**{s.scope}:** " if s.scope else ""
    text = f"- {scope}{summary} ({', '.join(s.keys)})"
    if c.breaking_note:
        text += f"\n  **Breaking:** {c.breaking_note}"
    return text


def notes(version: str, commits: List[Commit]) -> str:
    lines = [f"## {version}", "", INTRO, ""]
    placed: Dict[str, List[Commit]] = {name: [] for name, _ in SECTIONS}
    for c in commits:
        if c.breaking:
            placed["Breaking changes"].append(c)
            continue
        for name, types in SECTIONS:
            if c.subject.type in types:
                placed[name].append(c)
    for name, _ in SECTIONS:
        if placed[name]:
            lines += [f"### {name}", ""] + [bullet(c) for c in placed[name]] + [""]
    if not commits:
        lines += ["### Changes", "", "- (no Conventional Commits since the last release)", ""]
    return "\n".join(lines)


def current_version() -> str:
    with open("Cargo.toml", encoding="utf-8") as f:
        v = workspace_version(f.read())
    if not v:
        raise SystemExit("release_plan: no [workspace.package] version in Cargo.toml")
    return v


def main(argv: List[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    nxt = sub.add_parser("next")
    nxt.add_argument("--current")
    nxt.add_argument("--base")
    nt = sub.add_parser("notes")
    nt.add_argument("version")
    nt.add_argument("--base")
    bs = sub.add_parser("base")
    bs.add_argument("--current")
    sub.add_parser("current")
    args = ap.parse_args(argv[1:])

    if args.cmd == "current":
        print(current_version())
        return 0
    current = getattr(args, "current", None) or current_version()
    if args.cmd == "base":
        print(base_ref(current) or "")
        return 0
    base = getattr(args, "base", None) or base_ref(current)
    commits, skipped = read_commits(base)
    print(f"release_plan: {len(commits)} Conventional Commit(s) since {base or 'the beginning'}"
          + (f", {skipped} other commit(s) skipped" if skipped else ""), file=sys.stderr)
    if args.cmd == "notes":
        parse_version(args.version)
        print(notes(args.version, commits))
        return 0
    level, reasons = bump_level(current, commits)
    for r in reasons:
        print(f"release_plan: {r}", file=sys.stderr)
    if level is None:
        return 3
    print(bump(current, level))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
