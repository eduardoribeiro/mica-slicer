# Windshift: the tracker for Vellum

Plans, milestones and tasks live in **Windshift**, workspace **Vellum**, key **`VE`** (workspace id 3). The files in
`docs/fork/` keep the design detail (why and how); Windshift keeps the status (what is done, what is next). When the two
disagree about status, Windshift wins.

## Structure

| Level | Windshift type | Maps to | Example |
|---|---|---|---|
| 1 | **Epic** | a phase or a big effort | VE-3 Phase 2: FilamentProvider |
| 2 | **Story** | one **delivery** (something that ships and can be verified) | VE-33 P2.3 Printer link and slot pre-selection |
| 3 | **Task** | a piece of work inside a story | VE-75 Local git hooks |
| - | Bug / Sub-task | defects, small steps below any level | |

Deliveries always attach to a **Story**, and a Story to an **Epic**. Pull requests reference the Story (or the Task) key.
**Milestones** are goals that group stories across epics; the milestone view is the roadmap. No dates unless there is a real
commitment: the upstream roadmap promises none.

## Epics

| Key | Epic |
|---|---|
| VE-1 | Platform: CI/CD, releases and engineering process |
| VE-2 | Phase 1: Post-processing scripts (done) |
| VE-3 | Phase 2: FilamentProvider and filament managers (FilaMan, Spoolman) |
| VE-4 | Rebrand: Mica Slicer fork becomes Vellum |
| VE-5 | Phase 3: Single-extruder multi-material (Creality CFS / AMS / MMU) |
| VE-6 | Support Fins by gittrahan (M0-M18) |
| VE-7 | Upstream roadmap: reference parity and tested-printer marking |
| VE-8 | Upstream roadmap: colour (mixed colours, colour library, paint-on ironing) |
| VE-9 | Upstream roadmap: settings sync between computers |
| VE-10 | Upstream roadmap: get models from websites |
| VE-11 | Upstream roadmap: unsupported today (M82, G-code flavours, Bambu sending) |

## Milestones

1. Vellum 0.1.0: foundations and first release (VE-12 to VE-29)
2. Phase 2 complete: FilaMan and Spoolman (VE-30 to VE-37)
3. Phase 3 complete: single-extruder multi-material (VE-38 to VE-41)
4. Support Fins MVP: engine + Auto mode in Vellum (Fins M0-M10, VE-55 to VE-65)
5. Support Fins complete (Fins M11-M18, VE-66 to VE-73)
6. Upstream roadmap: parity and colour (VE-42 to VE-47)
7. Upstream roadmap: sync, web models and unsupported features (VE-48 to VE-54)

The upstream project's `ROADMAP.md` ("What comes next" and "Not supported yet") is mirrored in epics VE-7 to VE-11. Re-read it
when merging from upstream and add what is new.

## Working rules

- Create or find the Story/Task **before** starting work; the branch, commits and PR carry its `VE-n` key
  (enforced by VE-16: see "Enforcement" below).
  - Branch: `type/VE-n-short-slug`, for example `feat/VE-33-slot-preselection`.
  - Commit and PR title: Conventional Commits plus the key, for example `feat(inventory): pre-select spools by slot (VE-33)`.
- Status: Open when created, In Progress when work starts, Done when merged and verified.
- A story with no merged PR is not Done. Say what was not tested in the story, as in the PR.
- Windows/macOS/hardware verification gaps are recorded on the story, not forgotten.

## Enforcement (VE-16)

`scripts/process_lint.py` (Python standard library, tests in `scripts/tests/`) holds the rules; three places run it:

| Where | What it checks | When |
|---|---|---|
| `.githooks/commit-msg` | the current branch name and the commit subject | every `git commit` (a `fixup!`, `squash!` or merge subject is fine locally) |
| `.githooks/pre-push` | the pushed branch name and the commit subjects no remote branch has yet; refuses `main` | every `git push` |
| **Process (VE keys)** job in `ci.yml` | the pull request's branch, its **title** (read from the API) and every commit in it; part of **CI passed** | every pull request |

Turn the hooks on once per clone: `scripts/install-hooks.sh` (sets `core.hooksPath`). `--no-verify` skips the hooks; the CI job is
the check that cannot be skipped. If the job fails on the title, rename the PR and **re-run the Process job** (editing a title does
not start CI by itself). Rules: branch `type/VE-n-slug` (lowercase), subject `type(scope)!: summary (VE-n)`, types feat, fix, perf,
refactor, docs, test, build, ci, chore, `Revert "…"` allowed. A release PR takes the key of the standing "Releases" story (VE-103): the Release PR workflow opens
`release/next` titled `chore(release): X.Y.Z (VE-103)`.

## Decisions (2026-12-22)

- The project is renamed **Vellum**. It stays AGPL-3.0-only. Full attribution to Mica Slicer (steenfeldt/mica-slicer) and every
  other inspiration is kept in PROVENANCE, THIRD_PARTY, the credits, source headers and the README.
- Rename scope is **full**: crates, binaries, environment variables (old `MICA_*` accepted as deprecated aliases), app identity,
  user data folder (one-time import from the Mica folder), docs and UI text, then the GitHub repository (`vellum`).
- The rename lands **after** PRs #2 (CI workflows), #3 (Phase 2) and #5 (agent docs) merge, as one PR, so those are not
  rebased through a rename.
- After Windshift is set up: VE keys on every branch/commit/PR (VE-16), Conventional Commits and semantic versions that drive
  releases (VE-17).
