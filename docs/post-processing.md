# Post-processing scripts

A post-processing script is a program that edits the finished G-code, for example to add a
printer-specific line, log the print somewhere, or rename the file. Vellum runs the scripts of
the `post_process` setting (**Output options › Post-processing scripts**) the way PrusaSlicer
and OrcaSlicer do, so scripts written for them keep working.

Code: `crates/vellum-postprocess` (the runner), `crates/vellum-cli/src/post_process.rs` (`mica
slice`), `crates/vellum-gui/src/scripts.rs` (the app). Ported from PrusaSlicer 2.9.6 and Orca
2.4.2 `src/libslic3r/GCode/PostProcessor.cpp`, which are the same apart from a Bambu-only step.

## When scripts run

Whenever the G-code leaves Vellum:

| Where | |
|---|---|
| `vellum slice` (also `--each-plate`) and `vellum calibrate` | on the file written with `-o` |
| App: File › Export G-code, Export all plates | on the copy that is written to your folder |
| App: Print / Send all plates (PrusaLink, Prusa Connect, Moonraker, Snapmaker U1) | on a copy, before it is uploaded |

They do not run on the Preview's file (it shows the slice as sliced), when you re-save an
opened G-code file, or in `vellum mcp` (its slices are previews).

## Writing the setting

One script per line (the editor is a multi-line box). On the command line, entries are
separated by `;` and an entry with spaces is quoted:

```sh
vellum slice model.stl --set 'post_process="python3 /home/me/tag.py"' -o out.gcode
```

Vellum adds the G-code file's path as the last argument. That path is a temporary working copy
(`<file>.gcode.pp`), as in PrusaSlicer; a script that needs the final file name reads
`SLIC3R_PP_OUTPUT_NAME`.

- **macOS and Linux:** the line runs as `$SHELL -c "<line> '<path>'"` (`/bin/sh` without `$SHELL`),
  so pipes, `;` and environment variables in the line work as in PrusaSlicer.
- **Windows:** the line is split like a Windows command line; the program must exist. A `.bat`
  runs through `cmd.exe /C`. A `.pl` runs through `perl` from `PATH` (PrusaSlicer bundles its own
  Perl; Vellum does not).

Scripts run in order, each on the result of the one before. A script edits the file in place.

## What a script can read

- The G-code path (the last argument).
- Every setting as an environment variable: `SLIC3R_` plus the setting's name in capitals
  (`SLIC3R_LAYER_HEIGHT`, `SLIC3R_FILAMENT_TYPE`, …). In the app the values are the plate's
  settings as they stand when you export; Vellum sets them for the script only.
- `SLIC3R_PP_HOST`: `File` for a file, or the printer connection (`PrusaLink`, `PrusaConnect`,
  `Moonraker`, `SnapmakerU1`).
- `SLIC3R_PP_OUTPUT_NAME`: the name the file will get.

## Renaming the output

A script that writes one line to `<G-code path>.output_name` renames the result. A bare name goes
next to the intended file; otherwise give an absolute path in a folder that exists. For an upload
the line is the name on the printer. Vellum removes the `.output_name` file.

## When a script fails

A script that exits with a non-zero code stops the export or upload, and the message shows the
command, the exit code and what it wrote to stderr. So does a script that deletes the file instead
of editing it in place. Nothing is left behind half-processed: `vellum slice` removes its unprocessed
file, the app writes nothing to your folder and sends nothing to the printer. What a script prints
to stdout is shown with the other messages.

## Scripts that come with a project

A 3MF project, such as one downloaded from a model site, can carry its own `post_process`. Vellum does
not run a command just because a file you opened names it:

- **`vellum slice`** skips them with a warning that lists the commands. `--allow-project-scripts`
  runs them. Scripts from your own profiles, or given with `--set post_process=…`, always run.
- **The app** shows the commands when you first export or send, with **Run them**, **Don't run them**
  and **Cancel**. Run is remembered for that exact list in your settings (`approved_scripts`); a
  changed list asks again. Don't run lasts until Vellum closes. After you choose, export or send again.
  Scripts you edit in the app's settings are yours and never ask.

## Differences from PrusaSlicer and OrcaSlicer

- Environment variables are set on the script only, never on Vellum itself.
- A script's stdout is shown; stderr is shown when it fails.
- Windows `.pl` scripts need `perl` on `PATH`.
- Orca's Bambu-only line numbering step (`gcode_add_line_number`) is not part of this.
- The Cancel button of an upload also stops a running script.
