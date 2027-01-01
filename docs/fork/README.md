# Vellum (a fork of Mica Slicer): native filament management and single-extruder multi-material

This folder holds the fork's own goals, plans and progress, kept apart from upstream's `docs/` so
merges from `steenfeldt/mica-slicer` stay clean. Start here when you come back to the project.

| Document | What |
|---|---|
| [README.md](README.md) (this page) | Goals, principles, phases, status, decisions |
| [audit.md](audit.md) | How the codebase is built, where the fork's features plug in, the `ex3lite/Bambu-Mica` review |
| [state-and-decisions.md](state-and-decisions.md) | **Start here on a new machine**: current state, owner decisions, open questions, tool setup, what to do next |
| [windshift.md](windshift.md) | The tracker (workspace `VE`): epics, stories, milestones and working rules |
| [phase-1-post-processing.md](phase-1-post-processing.md) | The plan, file by file, for running post-processing scripts |
| [phase-2-filament-provider.md](phase-2-filament-provider.md) | The FilamentProvider / FilaMan plan |
| [ci-release.md](ci-release.md) | CI, release PR and release workflows |
| [rename-inventory.md](rename-inventory.md) | Rules and inventory for the rename to Vellum |
| [support-fins.md](support-fins.md) | Support Fins by gittrahan: plan and milestones M0-M18 |

## What we are building

A fork of [Mica Slicer](https://github.com/steenfeldt/mica-slicer) (AGPL-3.0) that adds:

1. **Post-processing scripts** that actually run, compatible with PrusaSlicer and OrcaSlicer.
2. **Native filament inventory**: the slicer reads spools (vendor, material, colour, remaining weight,
   cost) from an external filament manager, warns before a print that needs more than a spool holds,
   and logs finished jobs back. FilaMan first, Spoolman second, perhaps a local SQLite store later.
3. **Single-extruder multi-material** (Creality CFS first, then AMS/MMU-style changers): flushing
   volumes, single-extruder tool changes, prime/wipe tower, flush into infill/objects.

Scope: this repository only. It is a standalone Rust effort, separate from any Creality Print or
FilaMan integration work elsewhere.

## Principles

1. **Native Rust, decoupled.** No inventory server is merged into this codebase. Mica stays a native
   CLI + GUI slicer and talks to filament managers over HTTP.
2. **Backend-agnostic inventory.** UI and engine code only know a `FilamentProvider` trait, defined in its
   own workspace crate; FilaMan, Spoolman or SQLite are implementations behind it.
3. **CLI/GUI parity and regression discipline.** `mica slice` and the app must keep producing
   byte-identical G-code (`crates/vellum-gui/src/cli_parity_tests.rs`, `cargo xtask parity`,
   reference hashes). Every feature lands in the shared path and gets tests on both sides.
4. **Upstream hygiene.** Ported code gets the SPDX + `// Provenance:` header and a PROVENANCE.md row
   (`cargo xtask provenance`), pinned in `upstream/UPSTREAM.lock`. Prefer generalizable changes that
   could go upstream.

## Phases and status

Status legend: ☐ not started · ◐ in progress · ☑ done

### Phase 1: Post-processing scripts ☑ (macOS-verified; Windows paths untested on hardware)
Plan and as-built notes: [phase-1-post-processing.md](phase-1-post-processing.md). User doc:
[../post-processing.md](../post-processing.md).
- ☑ Workspace audit, crate boundaries, test suite review ([audit.md](audit.md))
- ☑ Upstream semantics checked against PrusaSlicer 2.9.6 and Orca 2.4.2 (`PostProcessor.cpp` and its callers)
- ☑ Toolchain updated to Rust 1.100.1; full `cargo test --workspace` green (2,680 tests), `cargo xtask parity` (52) and `corpus --quick` green
- ☑ `vellum-postprocess` crate (running scripts, environment, renaming the output, errors) with unit tests
- ☑ CLI: `mica slice` / `--each-plate` / calibrate run scripts; `--allow-project-scripts`; MCP previews never run them
- ☑ GUI: Export, Export all plates, single and all-plates uploads; approval prompt for project scripts
- ☑ "Not run yet" warning removed; the setting is shown in the editor
- ☑ CLI integration tests + GUI↔CLI parity case + upload tests
- ☑ `docs/post-processing.md`, README/ROADMAP/PROVENANCE/THIRD_PARTY updated (CHANGELOG waits for the release that ships it)
- ☐ Windows run on real hardware (`.bat`, `.pl`, quoting)

### Phase 2: `FilamentProvider` trait and FilaMan ◐ (P2.0-P2.2 merged; plan: [phase-2-filament-provider.md](phase-2-filament-provider.md))
- New workspace crate `vellum-inventory` with the trait:
  - `list_spools()`: vendor, material, hex colour, remaining weight, price/cost
  - `active_slots(printer)`
  - `log_print_job(job)`
- `FilaManProvider` first (REST, `ApiKey` auth, `/api/v1`), `SpoolmanProvider` second.
- ☑ FilaMan API read (spools, slots, `slicer-link/jobs` for logging), checked against the user's own instance, plan written
- ☑ P2.0 Groundwork: crate `vellum-inventory` (trait, types, errors, mock provider, `inventory.toml`), 14 tests
- ☑ P2.1 FilaMan read client (test, spools, printers, slots, job logging) with a fake server; checked read-only against a real instance. HTTPS required off the local network
- ☑ P2.2 Filament manager screen in My filaments (address, key, test, sync); spools mirrored into My filaments with weight and cost, user edits kept
- ☐ P2.3 Printer link and slot → spool pre-selection
- ☐ P2.4 Pre-flight weight check (GUI, CLI, MCP)
- ☐ P2.5 Native print-job logging on export/upload (replaces the external script)
- ☐ P2.6 Polish, user doc, real-printer pass
- ☐ P2.7 Spoolman provider
- Where it plugs in (see [audit.md](audit.md#where-the-fork-plugs-in)): the existing "My filaments" library
  (`vellum-profiles/src/filament_library.rs`), secrets storage (`vellum-printers/src/secrets.rs`), per-filament weights
  (`vellum-gcode/src/time_estimate/filament`), and the delivery point Phase 1 created (job logging).

### Phase 3: Single-extruder multi-material (CFS / AMS / MMU) ☐
Reference: OrcaSlicer G-code for Creality CFS printers as the regression target.
1. Flushing volume matrix and single-extruder tool-change sequences (unload, ramming, cooling moves, load).
2. Prime/wipe tower for a single extruder.
3. Flush into infill / into objects.

Much of the multi-tool machinery already exists (wipe towers, Orca toolchanges, purge into infill); the work
starts at the explicit refusal in `vellum-core/src/wipe_tower/mod.rs` (`single_extruder_multi_material`).
Details in [audit.md](audit.md#phase-3-starting-point).

### CI/CD and releases ◐ (merged and running; signing and branch protection still open)
Plan and operating guide: [ci-release.md](ci-release.md).
- ☑ `ci.yml`: runs on pull requests and on pushes to `main`, cancels superseded runs, and ends in one `CI passed` check.
- ☑ `release-pr.yml` (VE-102): on every merge to `main` opens or updates ONE release PR from the Conventional Commits (version bump + CHANGELOG section on `release/next`); merging it releases.
- ☑ `release.yml`: a merge to `main` with a new version builds the packages and publishes a GitHub pre-release.
- ☑ First real runs on the fork; fixed what they showed (Windows backslashes, advisories, credits). A release only builds when the version changed (VE-13). macOS hosted runners are never assigned to this fork, so macOS is not checked in CI (VE-20).
- ☐ Branch protection on `main` requiring `CI passed` (needs the owner's go-ahead).
- ☑ Updater points at vellumslice.app (VE-96); Vellum's minisign keys are in `update-key.pub` (VE-94).
- ◐ Signing in CI and publishing `latest.json` (VE-97): code merged when this line is ☑; needs the owner's `release` environment and two secrets.

### Feature: Support Fins by gittrahan ☐ (on hold until Phases 2 and 3 are done)
Source: [gittrahan/support-fins](https://github.com/gittrahan/support-fins) (MIT), pinned at `6c816d0` (v1.0.20).
Full plan: [support-fins.md](support-fins.md).
- ☑ Source reviewed end to end, scope and architecture decided, all milestones planned
Phase A, the engine (crate `vellum-fins`, checked against their goldens):
- ☐ M0 Groundwork: crate skeleton, vendored goldens and models, licence and provenance, porting guide
- ☐ M1 Oracle recorder (their engine headless, scratch only, never in CI)
- ☐ M2 Foundations: mesh, inside test, overhangs, planes, tunables, polygon sections
- ☐ M3 The breakaway wall (contact line, crest, wall solid, clearance, tracks, placement)
- ☐ M4 Judging and the races (judge, end rows, rim, raster, lattice, arcs, downhill, curved)
- ☐ M5 Tines
- ☐ M6 Drawn lines, fill walls and ties (Auto's traced fins need them)
- ☐ M7 Sway braces
- ☐ M8 Cutouts
- ☐ M9 Auto mode end to end: all 54 golden scenes match at fin level (**engine done**)

Phase B, Support Fins in Vellum:
- ☐ M10 Slice-time integration: settings, `prepare_plate`, GUI group + preview, CLI, parity (ships experimental)
- ☐ M11 Full coverage, sway braces and cutouts exposed in Vellum
- ☐ M12 Bridged counterbores
- ☐ M13 Draw mode (viewport placement, gussets, paint, leave bare; saved in the 3MF)
- ☐ M14 Fins in a second filament (interface roles)
- ☐ M15 Baked export (3MF/STL) and MCP tools
- ☐ M16 Orientation advisor

Phase C, proof and upkeep:
- ☐ M17 Calibration prints and real print tests (drops "experimental")
- ☐ M18 Routine for new Support Fins releases

### Rebrand to Vellum ◐ (epic VE-4; rules in [rename-inventory.md](rename-inventory.md))
- ☑ VE-81 Inventory of every Mica reference and the compatibility rules for saved names
- ☑ VE-82 Crates, folders and binaries renamed to `vellum-*` (PR #9)
- ☑ VE-83 `VELLUM_*` environment variables with `MICA_*` aliases (crate `vellum-env`, [docs](../environment-variables.md))
- ☑ VE-84 User data folder, `vellum.toml` and Keychain service with a one-time import from Mica Slicer ([release.md](../release.md))
- ◐ VE-88 Saved names with read-old, write-new: `vellum_*` option keys, 3MF sidecar, painting and texture entries and metadata keys, G-code header `; generated by Vellum`, identity value, `printers.toml` `file_header`. All ten reference hashes moved (header text only, checked). What is read and what is tested: [rename-inventory.md](rename-inventory.md#names-vellum-still-reads)
- ☑ VE-85 Attribution: `NOTICE`, README credit, Credits tab (Mica Slicer, Bambu-Mica, Support Fins, FilaMan)
- ☑ VE-89 Wording: Mica / Mica Slicer to Vellum in UI, CLI help, About, docs and README body (rest of story VE-24). Left for VE-88 (G-code and 3MF identity, `mica_*` names) and VE-23 (release, updater, packaging names)
- ◐ VE-23 Packaging, Docker and bundle id (`io.github.eduardoribeiro.vellum`): `Vellum_<v>_…` package names, `Vellum.app`, AppImage and `vellum.desktop`, Docker image `ghcr.io/<owner>/vellum`, Unraid template. Mica's two update keys removed, so builds never install an update until VE-19 adds Vellum's own
- ◐ VE-25 GitHub repository renamed to `vellum` (done 2026-12-31, old URLs redirect); URLs in code and docs updated in this PR
- ◐ VE-92 New logo (green V) replaces the app icon, installer and disk image art; accent colour `#006b38` in the app and the web dashboard. Icons are rendered by `scripts/render-brand.swift` (macOS). Not yet seen on real Finder, Windows installer or a Linux dock; the accent has 2.6:1 contrast on the dark panel (fills and outlines only; text uses the brighter variant)

### Process and tracking ◐ (epic VE-1)
- ☑ VE-15 `AGENTS.md`, `CLAUDE.md` symlink, `.agents/`
- ☑ VE-18 Windshift as the tracker ([windshift.md](windshift.md))
- ◐ VE-86 Agent handoff: workflow rules, state and tool setup in the repo
- ☑ VE-16 VE keys enforced on branches, commits and PR titles (hooks in `.githooks/`, "Process (VE keys)" job in the CI gate)
- ☑ VE-17 Semantic versions and Conventional Commits driving releases (`scripts/release_plan.py`; the Release PR workflow works the version and CHANGELOG section out from the commits)

## Decisions log

| Date | Decision | Why |
|---|---|---|
| 2026-12-22 | Fork docs live in `docs/fork/`, not in upstream's docs | Keeps upstream merges conflict-free |
| 2026-12-22 | Scripts from the user's own presets run; scripts embedded in a 3MF project need approval (GUI dialog, remembered per exact script list; CLI `--allow-project-scripts`) | A downloaded 3MF could otherwise run arbitrary code on export |
| 2026-12-22 | Scripts run on file export **and** printer uploads (`SLIC3R_PP_HOST` set to the host type) | Same as upstream; every way G-code leaves Mica behaves the same |
| 2026-12-22 | Scripts run through `$SHELL -c` on macOS/Linux, as PrusaSlicer does | Existing user scripts keep working; the trust gate covers safety |
| 2026-12-22 | Post-processing goes in a new crate `vellum-postprocess`, called at the delivery step by both CLI and GUI | Keeps spawning processes out of the engine crates; one code path keeps parity |
| 2026-12-22 | MCP slices never run scripts | They are previews, not deliveries |
| 2026-12-22 | After the GUI approval prompt the user repeats the export instead of the app re-running it | Keeps the gate small and uniform across Export, Export all, and uploads |
| 2026-12-22 | CHANGELOG.md is not edited until a release ships this | Its sections are tied to release versions and read by `vellum-update`'s release tests |
| 2026-12-22 | All commits go to the fork (`origin`), never upstream; `docs/fork/` ships in the Phase 1 commit | User instruction |
| 2026-12-22 | Don't cherry-pick from `ex3lite/Bambu-Mica` for now | No multi-material logic there; its shared-geometry changes add risk ([audit.md](audit.md#takeaways-from-ex3litebambu-mica)) |
| 2026-12-22 | Releases come from CI on merge: a "Release X.Y.Z" PR bumps the version, merging it publishes a GitHub **pre-release** | `main` had no way to version or publish; one reviewed PR is the single trigger |
| 2026-12-22 | The project becomes **Vellum** (AGPL-3.0-only), full rename, attribution kept; GitHub repo renamed later | Owner's decision; the fork now has its own direction |
| 2026-12-22 | Windshift (workspace `VE`) tracks all work; epics = phases, stories = deliveries; VE key in every branch, commit and PR title | Owner's decision; one trackable source of truth |
| 2026-12-22 | Windshift status follows the work: In Progress when it starts, Done when merged | Owner's rule |
| 2026-12-22 | macOS bundle id `io.github.eduardoribeiro.vellum` | No domain yet; `com.micaslicer.app` is upstream's |
| 2026-12-22 | A push to `main` releases only if it changes the workspace version and no release exists | The inherited 0.0.6 was never published, so every merge looked like a release (VE-13) |
| 2026-12-22 | CI packages are the release script's `--dry-run` kind (not code-signed or notarized); update signatures come from a separate sign job (2027-01-01, VE-97) | No Apple, Windows or minisign secrets in the fork; never fake them |
| 2026-12-22 | Support Fins: core fins first, generated at slice time from the untouched model | Port their engine as a new crate `vellum-fins` (their print-tested algorithm, not a re-derivation) and add its mesh as an extra volume in `prepare_plate`; CLI/GUI parity comes from the shared call |
| 2026-12-22 | Support Fins port is checked against their own 54 golden scenes at fin level (counts exact, fin numbers within 1e-3 mm), not triangle hashes | Their engine's mesh moves under 1e-13 mm float noise (`ENGINE-SENSITIVITY.md`); they pin at fin level too |
| 2026-12-22 | Resin features of Support Fins are not ported | Vellum is FDM-only |
| 2027-01-01 | Releases are signed in CI: the main minisign key is a secret of the protected `release` environment (main only, owner approval); the backup key stays offline. `latest.json` is a release asset copied to the site at deploy time | Owner works on more than one Mac and does not want the key on each; a CI key is reachable by a hijacked workflow or account, so the environment rules and the offline backup (documented rotation) are the safeguards. The manifest is not committed to `main`, so a site change never wipes it and CI needs no push rights (VE-97) |
| 2027-01-01 | A release PR is opened automatically on every merge to `main` (branch `release/next`, rebuilt each time, closed when nothing is releasable); merging it releases. The manual Prepare release workflow is removed | Owner asked for the LocalPaw approach. Vellum derives the version and notes from Conventional Commits instead of changelog fragments, because commit subjects are already linted and carry the VE key; the cost is that hand edits to the PR's CHANGELOG are replaced on the next merge (VE-102) |
| 2026-12-22 | Support Fins is named and credited to gittrahan everywhere it appears (UI, docs, provenance, THIRD_PARTY) | User instruction; MIT notice kept |
| 2026-12-22 | Support Fins work starts only after Phase 2 and Phase 3; the order stays Phase 1 → 2 → 3 → Support Fins | User instruction; the plan is written, nothing is built yet |
| 2026-12-31 | Semver from Conventional Commits. Before 1.0: breaking = minor, feat/fix/perf = patch; from 1.0: breaking = major, feat = minor, fix/perf = patch. refactor/docs/test/build/ci/chore alone make no release | Owner asked for releases that mean something (VE-17); an explicit version always overrides, with a warning if lower. Easy to change in `scripts/release_plan.py` |
| 2026-12-31 | Every branch, commit and PR title carries a Windshift key, enforced by git hooks and a CI job in the gate; release PRs take their release story's key | VE-16 |

## Repository setup

- `origin`: `eduardoribeiro/vellum` (this fork).
- `upstream`: `steenfeldt/mica-slicer`, fetch only (push disabled).
- `bambu-mica`: `ex3lite/Bambu-Mica`, fetch only (push disabled). To check it for new work:
  `git fetch bambu-mica && git log --oneline upstream/main..bambu-mica/main`.
- Fork base: upstream `ff33da4` (0.0.6 + Rust 1.100 fixes).
