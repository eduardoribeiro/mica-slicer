---
name: fork-pr
description: Commit, push and open a pull request on the eduardoribeiro/mica-slicer fork (never upstream). Use when the user asks to commit, push, open a PR or "ship" a piece of work in this repository.
---

# Open a PR on the fork

Only when the user has asked to commit/push/open a PR.

1. `git status` and `git diff`: make sure only intended files are staged (no keys, `dist/`, `out/`, `upstream/`).
2. Run the checks that apply: `cargo fmt --all --check`, `cargo xtask provenance`, the touched crates' tests with
   `--profile fast`. Note what you did not run.
3. Branch (not `main`): `git checkout -b <topic>`.
4. Commit: imperative subject, a body saying why, then the `Co-Authored-By` line the harness provides.
5. `git push -u origin <topic>` (origin is the fork; `upstream` and `bambu-mica` cannot be pushed to).
6. `gh pr create --repo eduardoribeiro/mica-slicer --base main --head <topic> --title … --body …`. Body: what changed,
   how it was tested (and what was not), what to review; end with the PR attribution line.
7. Report the PR URL. Watch `gh pr checks <n> --repo eduardoribeiro/mica-slicer`; use the `ci-triage` skill if red.
