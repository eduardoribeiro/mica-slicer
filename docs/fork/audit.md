# Codebase audit (2026-12-22, base `ff33da4`)

What the codebase looks like from the fork's point of view: the crates, how `mica slice` and the app
share one pipeline, how it is tested, and where each phase plugs in. Line numbers are as of `ff33da4`.
Back to the [overview](README.md).

## Workspace

`Cargo.toml`: members `crates/*` + `xtask`, edition 2024, `rust-version = 1.99`, `unsafe_code = "forbid"`,
clippy `all = warn`.

| Crate | Role |
|---|---|
| `vellum-core` | Engine: mesh loading, slicing, regions, walls, infill, supports, wipe tower plan, `Config`, `safety` checks, `input::prepare_plate` |
| `vellum-gcode` | Output: `export::export_file`, Prusa/Orca toolchanges, wipe tower G-code, time and filament estimates, binary G-code, validator |
| `vellum-profiles` | PrusaSlicer INI / Orca JSON import, inheritance, user profiles, 3MF project settings, **My filaments** (`filament_library.rs`, offline SpoolmanDB catalogue) |
| `vellum-template` | PrusaSlicer-compatible G-code template language |
| `vellum-printhost` | PrusaLink, Prusa Connect, Moonraker, Snapmaker U1; `colour.rs` syncs loaded spool colours |
| `vellum-printers` | `printers.toml`, printer secrets (`secrets.rs`), camera choice, polling |
| `vellum-cli` | The `mica` binary: slice, calibrate, validate, profiles, print, MCP server (`src/mcp`) |
| `vellum-gui` | egui desktop app; depends on `vellum-cli` |
| others | `vellum-camera`, `vellum-videodec`, `vellum-library`, `vellum-web`, `vellum-update`, `vellum-testkit` (test helpers), vendored `clipper2`, `boostvoronoi` |

## One pipeline for CLI and GUI

Both front ends build the print with `vellum_core::input::prepare_plate` and write G-code with
`vellum_gcode::export::export_file`. `export_file` writes in two passes: it streams to `<out>.gcode.part`
while a thread runs the time analysis, then writes the final text or Prusa binary file.

They differ only in how the finished G-code leaves Mica:

- **CLI**: `crates/vellum-cli/src/lib.rs:769` writes straight to `-o` (or `<model>.gcode`; `--each` writes one
  file per plate). `calibrate.rs:108` writes calibration prints the same way.
- **GUI**: `crates/vellum-gui/src/worker.rs:765` writes `print.gcode` (and `print.bgcode`) into a temporary
  folder for each slice, which the Preview reads. Delivery is a later copy:
  - Export: `app.rs:3561` `export()`, the copy at `:3613`
  - Export all plates: `plate_batch.rs:633`
  - Uploads: `printhost/job.rs:538` `upload_all`, `:824` `upload` (send `JobFile.path`)

So **features that act on finished G-code (post-processing, job logging) belong at the delivery step**, in
one function both front ends call. The Preview and statistics keep reading the unprocessed file.

## Tests and CI

- CI (`.github/workflows/ci.yml`): `cargo xtask provenance`, `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets`, then
  `cargo test --workspace --locked --profile fast --no-fail-fast` with `VELLUM_REQUIRE_FIXTURES=1` after
  `scripts/fetch-upstream.sh --profiles prusa-profiles orca snapmaker-orca`, then `cargo xtask corpus --quick`.
- Locally, tests whose upstream fixtures are missing print `SKIP` (the rule lives in `vellum-testkit`).
  Tests that need private data are `#[ignore]`.
- Parity: `crates/vellum-gui/src/cli_parity_tests.rs` runs the GUI headless against `vellum_cli::run` and
  compares bytes; `cargo xtask parity` runs the same in release, including the ignored Benchy cases;
  `crates/vellum-cli/tests/reference_hashes.rs` pins output hashes.
- Provenance: each source file starts with `// SPDX-License-Identifier: AGPL-3.0-only` and
  `// Provenance: original|ported|adapted` (+ `// Source:` / `// Changes:` lines); ported files need a
  PROVENANCE.md row. Upstream pins: `upstream/UPSTREAM.lock` (PrusaSlicer 2.9.6 `b028299c77`,
  OrcaSlicer 2.4.2 `8500fcdcca`, Snapmaker Orca 2.4.0, ...).
- Toolchain: `rust-toolchain.toml` is `stable`; the local toolchain was 1.95 at audit time, below the
  workspace's 1.99, so run `rustup update stable` first.

## Where the fork plugs in

### Phase 1: post-processing
- Parsed and kept, but not run: `vellum-core/src/safety.rs:454` warns "Post-processing scripts aren't run yet";
  the GUI hides the setting (`vellum-gui/src/settings/unimplemented.rs:139`, test at `:448`).
- 3MF project settings: CLI `vellum-cli/src/project_settings.rs` (`Resolved.original` is the project's embedded
  config), GUI `vellum-gui/src/import.rs`. Needed to tell project scripts from preset scripts.
- Plan: [phase-1-post-processing.md](phase-1-post-processing.md).

### Phase 2: filament inventory
- **My filaments** already exists (`vellum-profiles/src/filament_library.rs`, UI `vellum-gui/src/panels/my_filaments.rs`,
  `docs/my-filaments.md`): owned filaments with brand, material, colours, profile. Inventory spools should feed
  or link to these entries, not duplicate them.
- Loaded-spool colour sync from printers: `vellum-printhost/src/colour.rs`.
- Secrets (API keys): `vellum-printers/src/secrets.rs`.
- HTTP: `ureq` is already in `Cargo.lock`.
- Per-filament weight and cost after slicing: `vellum-gcode/src/time_estimate/filament.rs` (+ `filament/orca.rs`).
- Job logging hooks in at the delivery step that Phase 1 builds.

### Phase 3 starting point
Already in place (more than the roadmap suggests):
- Prusa WipeTower and Orca WipeTower2 ports: `vellum-core/src/wipe_tower/`, `vellum-gcode/src/wipe_tower.rs`,
  `vellum-gcode/src/orca_toolchange.rs` (toolchange retraction, tower travel, ooze prevention); docs
  `docs/wipe-tower.md`, `docs/multitool.md`.
- Purge into infill (`vellum-cli/tests/purge_into_infill.rs`), toolchange preheat, tool per object/part, colour painting.

Missing (the single-extruder path):
- `vellum-core/src/wipe_tower/mod.rs:355` refuses `single_extruder_multi_material`
  ("wipe tower supports independent tools, not MMU").
- Ramming, unload/load and cooling-tube moves are not applied (`cooling_tube_length` and
  `filament_ramming_parameters` are in the GUI's unimplemented list).
- Flush matrices (Prusa `wiping_volumes_matrix`, Orca `flush_volumes_matrix`) are not applied.
- ROADMAP.md and README list MMU as "not supported yet".

## Takeaways from `ex3lite/Bambu-Mica`

Reviewed on 2026-12-22 with the `bambu-mica` remote fetched. It forks exactly our base `ff33da4` and is
12 commits ahead, all from 2026-12-03. The diff covers 524 files, +198k/−2k lines; most of it is Bambu Studio
UI/bed assets and comparison G-code, and Rust code is a small share.

**What they solved**
- Single-filament **Bambu Marlin** export for P1S and A1 mini, compared against Bambu Studio 2.9.2.
  `Flavor::BambuMarlin` is chosen from where the printer profile came from (`native.studio_bbl_machine`).
- Bambu metadata, timelapse, time estimate (with AMS filament load/unload *times*), validator.
- Ports of Studio path generation: gap fill (`fill/studio_gap*.rs`), arcs, medial axis, perimeter-grid changes.
- Studio profile discovery in shared `vellum-profiles` (`orca/discovery.rs` `STUDIO_BBL`).
- A Bambu Studio look-alike GUI (Prepare/Preview, Studio SVG assets including the Bambu logo).

**What they did not solve**
- No single-extruder AMS/MMU slicing: no flush matrix, no single-extruder tower, no toolchange work.
  Their README says "AMS device sync remains planned" and "spool selection by remaining weight is planned".
- No LAN/MQTT/FTP upload, no Bambu print-3MF packaging, no filament inventory.

**Quality and parity**
- Good: G-code changes are mostly gated on the flavour and carry provenance headers (it adds a
  `bambustudio` upstream pin). Parity is kept: `cli_parity_tests.rs` gains
  `studio_bambu_cubes_export_through_the_preview_worker_and_cli`.
- Risk: it edits shared geometry (`medial_axis`, `perimeters`, `fill/rectilinear`, `smooth_path`, `writer`) with
  per-call gating that is harder to audit. All 12 commits are from one day, so the diffs are large and lightly reviewed.
  `AGENTS.md` makes Bambu the product focus.

**Worth generalizing**
1. Choosing the firmware flavour from where the printer profile came from (`Flavor::from_config_value`), useful for
   Creality CFS / K-series quirks.
2. The oracle harness (`tests/oracles/bambu-studio-2.9.2/compare_gcode.py` + `comparison.json`) as a model for
   an Orca / Creality Print reference.
3. The filament load/unload time model (`time_estimate/bambu.rs`, from Studio `resolve_ams_load_unload`) for
   CFS/MMU print-time estimates in Phase 3.
4. The Bambu metadata modules, only if we target Bambu printers.

**Avoid**: the shared-geometry Studio ports (more risk to Prusa/Orca output), the GUI re-skin and trademark
assets. Nothing there helps Phase 3 directly. Check again if they start AMS work
(`git fetch bambu-mica && git log --oneline upstream/main..bambu-mica/main`).
