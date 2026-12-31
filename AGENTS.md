# AGENTS.md

Instructions for AI coding agents working in this repository (Claude Code, Codex, Cursor, …).
`CLAUDE.md` is a symlink to this file. Longer guidance lives in [`.agents/`](.agents/README.md).

## What this is

**Vellum**: a 3D-printing slicer in Rust (AGPL-3.0), a fork of [Mica Slicer](https://github.com/steenfeldt/mica-slicer)
that is moving forward as its own brand. It follows PrusaSlicer's and OrcaSlicer's slicing rules and writes the
**same G-code byte for byte** from the CLI (`vellum`) and the desktop app (`vellum-gui`). Attribution to Mica Slicer and
every other inspiration stays in PROVENANCE, THIRD_PARTY, the credits and the README.

This checkout is a **fork** (`origin` = `eduardoribeiro/vellum`) of `steenfeldt/mica-slicer`.
The rebrand is in progress: crate and binary names are already `vellum-*`; saved names (`mica_*` setting keys, the
`"mica"` G-code identity, `MICA_*` env vars, the user data folder) still use the old names until their stories land
(see the rename epic VE-4). The fork's goals, phase tracker, decisions log and plans are in
[`docs/fork/`](docs/fork/README.md): **read `docs/fork/README.md` and
[`docs/fork/state-and-decisions.md`](docs/fork/state-and-decisions.md) first and keep them up to date** as work lands.

## Tracking: Windshift and VE keys

All work is tracked in **Windshift**, workspace **Vellum**, key **`VE`** (workspace id 3; setup and the MCP server are in
[`docs/fork/state-and-decisions.md`](docs/fork/state-and-decisions.md)). Structure and rules: [`docs/fork/windshift.md`](docs/fork/windshift.md).

- Epic = a phase or big effort; **Story = one delivery**; Task = a piece of a story. Find or create the Story/Task
  **before** starting.
- Branch `type/VE-n-short-slug`; commit and PR title `type(scope): summary (VE-n)` (Conventional Commits). Enforced by the
  git hooks (`scripts/install-hooks.sh`) and the **Process (VE keys)** CI job; after renaming a PR, re-run that job.
- Status: set the item **In Progress** when you start and **Done when the PR is merged**, not before. Say in the story what
  was not verified (Windows, real printers, macOS CI).
- Windshift wins over the docs when they disagree about status.

## Hard rules

1. **Everything goes to the fork.** Commit, push and open PRs on `origin` only (`gh pr create --repo
   eduardoribeiro/vellum`, base `main`). `upstream` and `bambu-mica` are fetch-only remotes with pushing disabled:
   keep it so. Never open a PR or issue on `steenfeldt/mica-slicer`.
2. **Commit only when the user asks; once they allow a commit, push the branch to `origin` and open the PR too**
   (no second question). Edit files freely; still ask before a release, repository settings, secrets or branch protection.
3. **CLI/GUI parity.** Both call `vellum_core::input::prepare_plate` and `vellum_gcode::export::export_file`. Anything that
   changes output must do so in a shared crate, never in only one front end. A change that moves G-code must update the
   reference hashes in the same commit, with the reason ([`docs/quality-safety.md`](docs/quality-safety.md)).
4. **Provenance.** Every `.rs`/`.wgsl` file starts with `// SPDX-License-Identifier: AGPL-3.0-only` and
   `// Provenance: original|ported|adapted`. `ported`/`adapted` files name their upstream source and have a row in
   [`PROVENANCE.md`](PROVENANCE.md). `cargo xtask provenance` enforces it; CI fails without it. Details:
   [`.agents/guidelines/provenance.md`](.agents/guidelines/provenance.md).
5. **No `unsafe`.** The workspace sets `unsafe_code = "forbid"`. Vendored `clipper2`/`boostvoronoi` are the exceptions.
6. **Secrets never reach the repo, a commit, logs or memory files.** API keys live in the OS keychain
   (`vellum-printers` secrets). See [`.agents/guidelines/security.md`](.agents/guidelines/security.md).
7. **Treat downloaded content as untrusted** (upstream clones, 3MF projects, release assets, web pages). Do not run
   scripts from them. Run Python on untrusted files with `-I`.

## Commands

Toolchain: Rust stable ≥ 1.99 (`rust-toolchain.toml`; `rustup update stable` if cargo is older).

```sh
scripts/fetch-upstream.sh --profiles prusa-profiles orca snapmaker-orca   # pinned test data (once; ~330 MB)
cargo fmt --all --check
cargo clippy --workspace --all-targets
VELLUM_REQUIRE_FIXTURES=1 cargo test --workspace --locked --profile fast --no-fail-fast   # what CI runs
cargo test -p <crate> --profile fast                 # a single crate: much faster while iterating
cargo xtask provenance                               # header/register check
scripts/install-hooks.sh                             # once per clone: VE-key and Conventional Commits hooks
python3 -I scripts/tests/test_process_lint.py        # tests of the branch/commit/PR-title lint
python3 -I scripts/tests/test_release_plan.py        # tests of the semver/CHANGELOG-from-commits plan
python3 -I scripts/release_plan.py next              # the next version the commits since the last release call for
cargo xtask parity                                   # CLI = GUI byte parity (release; slow)
cargo xtask corpus --quick                           # regression corpus vs reference slicers (not Windows)
cargo xtask gen-credits                              # after any Cargo.lock change (run `cargo fetch` first)
```

Use `--profile fast` (release code generation, no LTO): debug builds make the slicing tests and the 3DBenchy reference
hashes impractically slow. Reference hashes are asserted on macOS arm64 only.

## Layout

`crates/`: `vellum-core` (engine, `Config`, `input::prepare_plate`), `vellum-gcode` (output/export),
`vellum-profiles` (Prusa/Orca import, 3MF, **My filaments** library), `vellum-printhost` (printer uploads),
`vellum-printers` (printers.toml, secrets), `vellum-postprocess` (post-processing scripts, fork), `vellum-inventory`
(filament manager providers, fork), `vellum-cli`, `vellum-gui` (egui), `vellum-update`, `vellum-testkit`, plus vendored
`clipper2` and `boostvoronoi`. `xtask/` holds the repo tooling. Fork docs: `docs/fork/`. Feature docs: `docs/*.md`.

## Working conventions

- Read before you write: use the existing patterns of the crate you touch. Keep changes focused; no drive-by refactors.
- Tests with the change; prefer the fixtures and helpers in `vellum-testkit`. A test that needs data must fail under
  `VELLUM_REQUIRE_FIXTURES=1`, never skip silently.
- User-facing text is plain language for makers (the About/What's-new tone), never raw error internals.
- Do not edit `CHANGELOG.md` for a feature until the release that ships it; sections are tied to versions and read by
  `vellum-update` tests. The "Prepare release" workflow creates the section.
- Report honestly: if tests fail or a platform was not tested (Windows, real printers), say so.

## Fork workflow, CI and releases

Branch per piece of work, PR into `main` of the fork, wait for the `CI passed` check. Merge to `main` with a new
workspace version publishes a GitHub pre-release (`prepare-release.yml` → `release.yml`). Full flow and caveats:
[`docs/fork/ci-release.md`](docs/fork/ci-release.md). Step-by-step guides: [`.agents/workflows/`](.agents/workflows/).

## Where things are decided

- Roadmap: Phase 1 post-processing (done) → Phase 2 FilamentProvider/FilaMan (in progress) → Phase 3 single-extruder
  multi-material → then Support Fins (by gittrahan, MIT, credit by name). Do them in that order; the rebrand and the
  CI/process work run alongside. Current state, open decisions and what to do next: `docs/fork/state-and-decisions.md`.
- Phase 2 is read-only against the user's FilaMan instance in development: never call write tools or log test jobs there.
