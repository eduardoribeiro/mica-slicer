# Phase 1: Running post-processing scripts

Status: **implemented and verified on macOS** (2026-12-22); committed on branch `phase-1-post-processing` of the fork. Back to the [overview](README.md) · Background in [audit.md](audit.md).

## Why

Mica parses `post_process` from PrusaSlicer/Orca profiles and 3MF projects but does not run it.
`vellum-core/src/safety.rs:454` warns "Post-processing scripts aren't run yet", the GUI hides the setting, and
README/ROADMAP list it as not supported. Users moving from PrusaSlicer/Orca rely on scripts for things like
timelapse or object cancel helpers, and for filament logging. Phase 2 replaces that last use with native job logging.

**Goal:** run scripts the way PrusaSlicer/Orca do, the same from `mica slice` and the app, on file export
and printer upload, without letting a downloaded 3MF run code silently.

## Behaviour (port of upstream `run_post_process_scripts`)

Source: prusaslicer@b028299c77 `src/libslic3r/GCode/PostProcessor.cpp` and orca@8500fcdcca same file (both checked;
identical apart from Bambu's `gcode_add_line_number`).

- Each `post_process` entry is split on `\r`/`\n`; each trimmed, non-empty line is one script, run in order.
- **macOS/Linux:** `$SHELL -c "<script> '<gcode path>'"` (fallback `/bin/sh`). The path is single-quoted with
  `'` escaped as `'\''`, and stderr is captured. Because it goes through a shell, existing user scripts keep working.
- **Windows:** the line is split with `CommandLineToArgvW` rules, and the command is refused if `argv[0]` does
  not exist. `.bat` runs through `cmd.exe /C`. `.pl` runs through Perl: PrusaSlicer bundles one and Mica does not,
  so Mica uses `perl` from PATH or gives a clear error (a documented difference). Anything else runs directly.
  Every argument is quoted per WinAPI rules and the G-code path goes last.
- **Environment:** `SLIC3R_PP_HOST` (`File`, or the host type for uploads: `PrusaLink`, `OctoPrint`, ...),
  `SLIC3R_PP_OUTPUT_NAME` (the final file name), and every config option as `SLIC3R_<KEY_UPPERCASE>`. Values
  containing NUL are skipped.
- **Working copy:** the G-code is copied to `<src>.pp` (next to the file Mica wrote, as upstream does with
  its temporary file), scripts edit that copy in place, then the caller moves or copies it to the destination
  and deletes it. Scripts therefore never touch the file the Preview reads.
- **Renaming:** a stale `<path>.output_name` is removed first. A script may write that file, and its first line
  becomes the new output name. A relative name resolves against the output's directory, which must exist.
  CLI/GUI: the final file on disk takes that name; upload: the remote name. The `.output_name` file is always removed.
- **Errors** (wording as upstream): a non-zero exit gives "Post-processing script %s on file %s failed.\nError
  code: %d\nOutput:\n%s". A script that deleted the file instead of editing it in place gets its own message. A
  spawn failure is also an error. Any error stops the delivery and removes the `.pp` copy, so no partly processed
  file is left behind.
- **Binary G-code (checked):** scripts get the file in the format being delivered (`.gcode` or `.bgcode`).
  PrusaSlicer's `BackgroundSlicingProcess.cpp` runs them on the exported file with no format check.
- **Uploads (checked):** upstream first copies the sliced file to a per-job source path, then runs scripts on that
  copy (`make_copy = false`) with `SLIC3R_PP_HOST` set to the print host's name, and uses a changed output name as
  the remote name. Mica does the same with the job folder copy.
- **Not run:** when re-saving an opened G-code file (as upstream), and in MCP slices (previews, not deliveries).
- No timeout (as upstream). The GUI can cancel, which kills the child process.

## Trust gate (decided 2026-12-22)

- A script is **from the project** when the final config's `post_process` came from a 3MF's embedded settings
  (CLI: `project_settings::Resolved.original`; GUI: the import path in `vellum-gui/src/import.rs`) and was not
  replaced by the user's own presets or `--set`.
- Scripts from the user's presets run.
- Scripts from the project:
  - CLI: skipped with a warning unless `--allow-project-scripts` is given.
  - GUI: a dialog lists the exact commands before the first export/upload. The approval is remembered by a SHA-256
    of the script list (in Mica's settings folder), so a changed script list asks again.

## What was built

Everything below is in place and covered by tests (see [Tests](#tests)).

1. **`crates/vellum-postprocess/`** (new; ported from `PostProcessor.cpp`; depends on `vellum-core` and `sha2`).
   - `lib.rs`: `scripts(config)`, `fingerprint(scripts)`, `run(&Job) -> Result<Option<Done>, Error>` (the
     `.pp` copy, scripts in order, `.output_name`, errors with upstream's wording, cancel flag),
     `export_copy(src, dest, config, cancel)` (the delivery the app's Export uses).
   - `command.rs`: POSIX `$SHELL -c` line; Windows `CommandLineToArgvW` port, `.bat`, `.pl`.
   - `env.rs`: `SLIC3R_<KEY>`, `SLIC3R_PP_HOST`, `SLIC3R_PP_OUTPUT_NAME`, on the child only.
2. **`vellum-cli`**: `post_process.rs` (`from_project`, `skipped_warning`, `run_on_output`); `slice_job` runs the
   scripts after `export_file` unless the slice is an MCP preview (`SliceArgs.run_scripts = false`) or the scripts
   are the project's and `--allow-project-scripts` is absent; `calibrate.rs` runs them too; `--set post_process=…`
   always counts as the user's own.
3. **`vellum-gui`**:
   - `scripts.rs` (new): `script_decision` / `script_config` / `scripts_ready` and the approval `Modal`; project
     origin = no edit in the sidebar, no plate override, and the project layer's scripts equal the plate's.
     Approvals are fingerprints in `Prefs.approved_scripts`; refusals last for the session.
   - `app.rs` `export()` and `plate_batch.rs` (Export all plates) deliver through `export_copy`; the gate runs
     before the file/folder dialog opens.
   - `printhost/job.rs`: `JobFile.post_process`, `prepare()` runs the scripts at the start of the single and
     batch upload threads (host = `PrusaLink` / `PrusaConnect` / `Moonraker` / `SnapmakerU1`), the script's
     name becomes the remote name, a failure is the new `Event::ScriptFailed` ("A post-processing script
     failed … Nothing was sent to the printer").
   - `settings/unimplemented.rs`: `post_process` is no longer hidden.
4. **`vellum-core/src/safety.rs`**: the "aren't run yet" warning is gone.
5. **Docs**: `docs/post-processing.md` (user doc), README.md and ROADMAP.md updated, PROVENANCE.md rows for the
   three ported files, THIRD_PARTY.md (`sha2` now also used by `vellum-postprocess`).
   CHANGELOG.md is left for the release that ships this: its sections are tied to release versions and read by
   the release tests (`vellum-update/src/release_tests.rs`).

Behaviour that differs from the first plan:
- The environment is set on the child process only (Mica forbids `unsafe`, so `set_var` is out).
- After approving or refusing in the GUI prompt the user repeats the export (the prompt says so) rather than the
  app re-running the action.
- The GUI builds the `SLIC3R_*` environment from the plate's settings at export time, not from the worker's final
  configuration (they differ only where the engine normalizes a setting, such as spiral vase's forced values).

## Tests

All pass on macOS (Rust 1.100.1); the platform-specific Windows paths are written but only the pure parts
(`split_windows`) run on macOS. CI's Windows job runs the self-calling script fixtures.

- **`vellum-postprocess` unit tests (22)**: splitting scripts, fingerprints, shell quoting, Windows command-line
  splitting, environment, working copy, ordering, rename (bare name, absolute path, missing folder, relative path,
  upload), stale `.output_name`, failures (exit code + stderr), deleted file, missing program, missing file,
  stdout log, environment seen by the script, cancel, `export_copy`.
  The scripts are the test binary itself (`current_exe()` + a `mode=…` argument that libtest treats as a filter),
  so there are no shell-script fixtures.
- **CLI** `crates/vellum-cli/tests/post_process.rs` (6): edit, rename, failing script leaves no G-code, no script
  leaves the file alone, and a project's script is skipped until `--allow-project-scripts` while the same script
  given with `--set` runs.
- **GUI** in `cli_parity_tests.rs`: a script set in the sidebar produces exactly the CLI's bytes through
  `export_copy`; a project's scripts ask first (approve / refuse / user edit). In `printhost/job.rs`: an upload
  runs the scripts and sends the name they chose; a failing script stops the upload before anything is sent.
- **No regressions**: the existing suite, including `reference_hashes` and the parity cases, must stay green (no
  script means no change).

## Verification

1. `rustup update stable` (done: 1.100.1); `scripts/fetch-upstream.sh --profiles prusa-profiles orca snapmaker-orca` (done).
2. `cargo xtask provenance && cargo fmt --all --check && cargo clippy --workspace --all-targets`.
3. `VELLUM_REQUIRE_FIXTURES=1 cargo test --workspace --locked --profile fast --no-fail-fast`, then `cargo xtask parity`.
4. By hand (macOS `sed` syntax):
   `mica slice tests/models/cube20.stl --set 'post_process="sed -i \"\" -e \"1s/^/; pp\\n/\""' -o /tmp/a.gcode`
   → `/tmp/a.gcode` starts with `; pp`. Export the same from the app and compare the two files.

## Open points

- Windows is untested on real hardware: `.bat`, `.pl` and the argument quoting follow upstream's code but have
  only run through macOS unit tests of the splitter.
- A script's stdout is shown by `mica slice` and by the app's plain Export; Export all plates and uploads drop it.
- Manually checked on macOS with a real `/bin/sh` script (`SLIC3R_PP_HOST=File`, `SLIC3R_LAYER_HEIGHT` visible, output shown, no stray files).
