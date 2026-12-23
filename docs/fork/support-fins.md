# Feature: Support Fins by gittrahan

Status: **planned, not started.** Full plan written 2026-12-22. Nothing below is implemented yet.

Vellum gets the [Support Fins](https://github.com/gittrahan/support-fins) engine by **gittrahan** (MIT),
ported to Rust and built into slicing. Everywhere it appears (UI, CLI, docs, release notes, provenance) it is
named **Support Fins** and credited to gittrahan, with a link to the project.

- Source pin: `gittrahan/support-fins` commit `6c816d02b4984d25a5268260b21e14765c613c22` ("release v1.0.20",
  2026-12-17). Every ported file cites this commit and its source path. A newer release means a deliberate pin
  bump ([M18](#m18-tracking-new-support-fins-releases)).
- The source is print-tested; the port must reproduce it, not reinvent it. Their own golden tests are the bar.

Contents: [What Support Fins is](#what-support-fins-is) · [Architecture](#architecture-in-vellum) ·
[How we prove the port](#how-we-prove-the-port-matches) · [Milestones](#milestones) ·
[Module map](#module-map-every-engine-file-has-a-milestone) · [Risks](#risks-and-open-questions)

## Decisions so far (user, 2026-12-22)

| Question | Choice |
|---|---|
| What to build | The whole Support Fins engine, in milestones; core first |
| How it reaches the print | **At slice time**, generated from the untouched model (no edit to the user's mesh or 3MF) |
| Algorithm | **Port theirs** (print-tested, months of work), do not re-derive |
| Naming | **Support Fins by gittrahan**, credited everywhere |

## What Support Fins is

Read from the source at the pin (`README.md`, `docs/ROADMAP.md`, `docs/FIN-SPEC.md`, `web/fins.js`, `web/prop.js`).

- **One primary support: a vertical breakaway wall** (their "prop"). It rises from the plate, always
  perpendicular to it, and stops `gap` (0.2 mm PLA, 0.3 mm PETG) below the overhang; the part bridges that last
  layer, so the wall snaps off. The wall top is **contoured** to the underside above it, sampled at both tip
  corners. It has a flared foot and chamfer shoulder scaled to its height, is as long as the contact line it
  serves, and attaches to the bed only.
- **Placement rule:** "is any part of this overhang further than the maximum unsupported span from a support?",
  not "which region deserves a support". Candidate walls race each other and a judge keeps the best
  (`prop/judge.js` and the races in `prop/`).
- **Tines (optional, on by default):** horizontal one-layer combs along a wall's top that reach into the part with
  no retraction, so the part cannot tip off. They must equal the layer height. Slant3D's fin, which the project
  started from, is the "Stabilize" idea; tines are now an anti-tip addition, not the support itself.
- **Around the walls:** wedges under broad downward faces no wall reached, short stocky last-resort walls, a bed
  pad (conforming oval or brim style; Off/Auto/Light/Sure hold) under parts that barely touch the plate, ribs on
  tall walls, sway braces for tall slender parts, cutouts (diamond, triangle, arch, lattice, honeycomb),
  bridged counterbores, optional rounded/widened bed feet.
- **Modes:** Auto (place for me; "traced" long parallel fins are Auto's default), Full coverage (every
  overhang, with joined walls and ties), Draw (hand-placed walls, gussets, leave-bare marks).
- **Settings:** 24 shared settings (`plugins/shared/engine/options.json`): mode, overhang threshold, nozzle, tines,
  tine grip, tine direction, pin depth, layer height, support gap, side clearance, bottom gap, line anchors, bed
  pad, sway (on, grip from, tine spacing, depth), cutouts, wide-face coverage, widen bed feet, plate only, separate
  walls, long walls, bridge counterbores. Material tunables (PLA, PETG) in `web/materials.js`.
- **Delivery today:** a website (printfins.com), plugins for Orca, Cura, PrusaSlicer, Blender, Fusion, FreeCAD,
  Rhino, SolidWorks, Onshape, SolidCraft, a CLI and an MCP server. All of them **bake** fins into an STL/3MF.
  None generate them inside the slicing pipeline. That is what makes Vellum's version distinct.
- **Not ported:** resin (vertical tines/pins, resin feet): Vellum is FDM-only. The web UI, i18n, its 3MF/STEP
  readers and the plugins themselves (Vellum has its own).
- **Related but separate:** OrcaSlicer PR #17234 (lewis252310, "fin-support-v0.1.0") is a different, native C++
  fin implementation driven by painted strips. Support Fins tested it (`prototype/native-orca/`): unmerged preview,
  not print-tested, one recorded collision with a nearby obstacle. It is not our source; at most a reference for
  how fins look in a slicer's G-code.

### Engine size

The engine is the import closure of `web/fins.js`: 77 files, about 920 KB of their own JavaScript plus
Clipper 6.4.2 (vendored, 202 KB). With the extras that are not in that closure (orientation, counterbores,
gussets, support-material parts) it is about 1.1 MB. Their tests are 161 files (about 18,000 lines), and
`tests/golden/` holds 54 recorded scenes.

## Architecture in Vellum

```
model mesh (untouched) ──► vellum-fins::build(mesh, pose, FinSettings, PrintContext) ──► FinMesh (+ report)
                                                                                         │
vellum-core input::prepare_plate ◄─── extra volume "Support Fins" on the object ◄──────────┘
        │  (same call for vellum slice, the GUI worker and MCP → byte parity for free)
        ▼
slicing → perimeters/infill (fin region settings) → vellum-gcode export
```

- **New crate `crates/vellum-fins`:** a pure-geometry Rust port. It does no I/O and has no UI, and it depends on `vellum-core`
  geometry types only. Its module tree mirrors the source tree (`fins/`, `prop/`, top-level files), so each Rust file
  maps to one JS file and upstream changes can be diffed per file, the same way Vellum tracks PrusaSlicer/Orca.
- **Polygons:** the engine's only Clipper user is `fins/sections.js` (union, difference, offset). It goes through
  Vellum's `geometry/clip.rs` (clipper2), with a compatibility test for the ops it uses.
- **Inputs from Vellum, not from the user:** layer height and first layer height (the tine height), nozzle diameter,
  material (from `filament_type`: PLA/PETG tunables, others mapped or PLA by default), the object's placement on the
  bed, and the bed size. These are the same things their Orca plugin reads from Orca.
- **Slice-time integration:** `prepare_plate` calls `vellum-fins` for each object whose Support Fins are on and adds the
  result as a generated volume. It is printed as support-role extrusion (so support speed, cooling, filament and the
  interface filament rules apply), with fin-specific region settings (walls printed as perimeters, no infill
  gaps), and it is never written back to the user's model.
- **Interplay with Vellum's own supports:** an object with Support Fins on does not also get Vellum's grid/tree supports
  by default. That matches their Orca plugin's default `apply_to: "no-supports"`.
- **Caching:** the result is cached per (mesh hash, pose, settings, context) so GUI re-slices of other changes don't
  rebuild fins.
- **Determinism:** fixed iteration order and no hash-map iteration in geometry. Parallel only where the reduction order
  is fixed (`vellum_core::parallel`), so CLI and GUI give identical bytes.

## How we prove the port matches

1. **Their golden scenes are the acceptance test.** `tests/golden/*.json` (54 scenes: cube at 20/30/40°, Draw,
   PETG, lbracket, sphere, torus, staircase, sway bar, and the 22 stress models upright and at 40°) record walls,
   tines, unserved count, triangle counts, and each fin's kind/height/length/tines/from/to, plus a SHA-256 of the
   geometry. They are vendored into Vellum as test data with the MIT notice.
2. **Fin level, not triangle level.** Their own `plugins/shared/ENGINE-SENSITIVITY.md` shows the engine's mesh
   moves under 1e-13 mm float noise (tine comb triangles, some keep/drop decisions), so even they pin output at the
   fin level. Our bar is the same:
   - counts (walls, tines, unserved, fins) must be equal;
   - each fin's numbers must match within 1e-3 mm;
   - triangle counts and the geometry hash are recorded and reported, but they are a stretch goal, not a gate.
3. **Extended oracle (M1).** For finer checks than the goldens (intermediate stages such as the overhang analysis,
   wall patches and contact lines, plus volume, bounding box and watertightness), a recorder runs their engine headless
   on the same scenes and saves JSON. It runs only on a developer machine from a scratch checkout at the pin, never
   in CI and never inside Vellum's build. Vellum ships no JavaScript.
4. **Their invariant tests, ported.** Each ported module brings the matching `tests/*.test.js` properties as Rust
   tests (gap respected, no wall inside the part, tines one layer tall, watertight solids, and so on).
5. **Vellum's own discipline.** `cargo xtask provenance`, `fmt`, `clippy`, `cargo test --workspace`, `cargo xtask parity`.
   Reference hashes must not move: nothing changes unless Support Fins is on.
6. **Real prints** of port-generated fins on the source project's calibration coupons. This is the only removability
   proof; the feature is labelled experimental until those succeed.

## Milestones

Each milestone lands on its own branch and PR to the fork, and is green on everything above before the next starts.
Sizes are the JavaScript being ported (see the module map).

The order follows the engine's real dependencies. Auto mode's default ("traced" fins, `fins/traced.js`) already
uses the Full-coverage fill code, the sway braces and the drawn-line geometry, so all of those are ported (M6–M8)
before Auto can match their output (M9). Later milestones expose them as Vellum features; they don't port them again.

**Phase A: the engine (no user-visible change yet)**

### M0. Groundwork
- Vendor test data under `crates/vellum-fins/tests/data/`: their 54 goldens, the 22 stress models, and the generated
  scene models (`tests/_util.js` builds cube, lbracket, sphere, torus, staircase, bar), with `LICENSE-support-fins`
  (MIT text).
- Crate skeleton `crates/vellum-fins` (SPDX, provenance headers, workspace member), `THIRD_PARTY.md` and
  `PROVENANCE.md` rows, an `upstream/UPSTREAM.lock` entry for `support-fins`, a `scripts/fetch-upstream.sh` target.
- A porting guide, `docs/fork/support-fins-porting.md`:
  - JS→Rust conventions: `f64` everywhere as JS does, the same `Math.*` semantics, `Float64Array` → `Vec<f64>`,
    no early rounding, module-level mutable state (`applyTunables`) → an explicit `Tunables` value.
  - The module map, and how to record and run the oracle.
- **Exit:** the crate builds, provenance passes, the goldens load in a Rust test (reported as pending until M9).

### M1. Oracle recorder
- `cargo xtask fins-oracle --source <checkout>`: runs their engine headless (Deno, which their tests use; it needs
  your OK to install) in a scratch directory on the golden scenes. It records stage outputs as JSON under
  `tests/data/oracle/`: overhang analysis, wall patches, contact lines, walls per region, tines, and final solids
  (volume, bbox, watertight).
- **Exit:** the recorder reproduces their goldens exactly, which proves it calls the engine the way the site does
  (`tests/_scene.js`).

### M2. Foundations (≈137 KB of their code, plus replacing Clipper)
- The base layer everything else uses:
  - triangle index and bucket grids, solids, pieces, islands;
  - the ray-parity inside test, overhang analysis, wall-patch planes, seating on the plate;
  - nozzle scaling, layer levels, the tunable tables (`FIN`, `PAD`, `PROP`, `MATERIAL`);
  - polygon sections on clipper2, progress and diagnostics.
- **Exit:** overhang analysis and wall patches equal the oracle on every scene; the matching tests are ported and pass.

### M3. The breakaway wall (≈187 KB)
- The primary primitive end to end for one track:
  - surface heights and the contact line settled to exactly `gap`;
  - the crest band and the wall solid (upside-down T);
  - clearance stations, tracks, placement, mold and floor;
  - part-attached walls, squat near-bed walls, foot seating;
  - near-face checks, the check that a wall body doesn't run inside the part, and plate ribs.
- **Exit:** for each oracle track the wall solid matches (volume, bbox, watertight); the wall tests pass.

### M4. Judging and the races (≈134 KB)
- The 062 judge and its grid, flush end rows, rim walls, region patches, the tube rivalry, and bridges with the bridge race.
- Raster walls, lattice, circular recesses, arc walls, gently bent small tubes, line anchors.
- Downhill and curved walls, and their tracing.
- **Exit:** the set of walls kept per region equals the oracle.

### M5. Tines (≈28 KB)
- The grip comb along a wall's top, tine ends that kiss the part, and tines held out of the capture.
- **Exit:** tine counts per wall equal the oracle.

### M6. Drawn lines, fill walls and ties (≈105 KB)
- Drawn-line geometry (`draw.js`, `drawarc.js`: the engine side only, no UI).
- Full coverage's fill walls, zigzag ties, long-wall rows and the heading field, and step splitting.
- **Exit:** Full-mode oracle scenes match, and the drawn-wall oracle (`cube-x40-draw`'s line) matches.

### M7. Sway braces (≈65 KB)
- Sway braces: columns, hit tests, cropping of the part triangles a rib can see.
- **Exit:** the `bar-sway` golden matches.

### M8. Cutouts (≈28 KB)
- Wall cutouts: diamond, triangle, arch, lattice, honeycomb.
- **Exit:** oracle scenes for each pattern match.

### M9. Auto mode end to end (≈184 KB): **the engine is done here**
- The `buildFins` orchestration:
  - coverage classes and the reach rule, wedges, last-resort short walls;
  - the bed pad (Off/Auto/Light/Sure hold, conforming and brim styles), tall-wall ribs;
  - the printability check, leave-bare masks, and traced fins (Auto's default).
- **Exit:** **all 54 golden scenes match at fin level.**
- Speed is recorded against their engine on the same machine. Rust should be faster; a slowdown is a bug to fix
  before M10.

**Phase B: Support Fins in Vellum**

### M10. Slice-time integration (Auto mode; ships as experimental)
- **Settings:** the 24 options as Vellum settings, plus `support_fins_enable`.
  - Named `support_fins_*`, with their names, defaults and units, wired through the registry and `resolve.rs`.
  - Regenerate `docs/setting-names.md`. Profile import ignores them, since they are Vellum-only.
- **Context taken from Vellum, not the user:**
  - layer height, first layer height and nozzle diameter;
  - the material tunables from `filament_type` (PLA/PETG; other types map to the nearest, or PLA);
  - the object's pose on the bed, and the mesh after Vellum's negative volumes (their `cut.js` is not needed).
- **`prepare_plate` injection:**
  - The fins are added as a generated volume and printed as support-role extrusion with fin region settings.
  - By default an object with Support Fins doesn't also get Vellum's own supports (their Orca plugin's
    `apply_to: "no-supports"`).
  - Works with raft, brim and sequential printing. With variable layer heights, tines snap to real layer boundaries.
  - Results are cached per (mesh, pose, settings, context).
- **GUI:**
  - A **"Support Fins by gittrahan"** settings group with a link and help text, and per-object enable in the object list.
  - The fins drawn in the 3D view before slicing, and their site's report: walls, tines, unserved overhang.
- **CLI:** `--set support_fins_enable=1 …`; `vellum slice` prints the same report.
- **Tests:** a CLI integration test, a GUI↔CLI byte-parity case, reference hashes unchanged, `cargo xtask parity` green.
- **Exit:** the cube at X40 with Support Fins slices byte-identically from CLI and GUI and passes Vellum's G-code validator.

### M11. Full coverage, sway braces and cutouts in Vellum
- Mode selector (Auto / Full coverage) with separate walls and long walls; sway settings, plus the slender-part
  hint suggesting sway for tall thin parts; the cutout pattern; widen bed feet; plate only.
- **Exit:** each option has a CLI test, a parity case, and a GUI control in the Support Fins group.

### M12. Bridged counterbores (≈20 KB)
- Port counterbore detection and the stepped bridging (`bridgeCounterbores`, on by default).
- **Exit:** their counterbore fixtures (`tests/fixtures/counterbore_*.stl`) match the oracle; tests ported.

### M13. Draw mode (≈25 KB engine, plus Vellum viewport tools)
- Hand-placed walls and arcs, gussets (fins standing off a side of the part), paint-to-walls, and leave-bare marks.
  These are tools in Vellum's 3D view.
- Placements are saved per object in the 3MF project as Vellum metadata, so a project reopens with them and the CLI
  slices it identically.
- **Exit:** draw, gusset and paint placements survive save and reload; GUI and CLI slices are byte-identical.

### M14. Fins in a second filament (≈18 KB)
- Their support-material parts and interface roles map onto Vellum's support/interface filament, so a fin crest can
  print in a breakaway interface material.
- **Exit:** multi-filament fin prints slice with the crest in the chosen filament, and the wipe tower accounts for it.

### M15. Baked export and MCP
- **Export with Support Fins:** writes the same fin mesh into a 3MF (separate volumes) or one STL, like their plugins
  do, for people who slice elsewhere. Their attribution goes in the 3MF metadata.
- **MCP:** Support Fins settings on Vellum's MCP slice tools, plus a `fins_preview` tool (the report and, optionally, the mesh).
- **Exit:** an exported 3MF re-imported into Vellum (fins off) gives the same G-code as slice-time fins.

### M16. Orientation advisor (≈17 KB)
- Their ranked orientation suggestions (overhang count, finnable overhangs, height, bed contact; suggested, never
  applied) in Vellum's orient tool as a "Support Fins" ranking.
- **Exit:** the same ranked poses as their engine on the stress models.

**Phase C: proof and upkeep**

### M17. Calibration prints and real print tests
- Their calibration coupons (gap, tine, pad, grip, span, tall, cutout, round, bore, foot, orient, sampler, …) are generated
  through Vellum's `calib` module, so users tune Support Fins numbers on their own printer.
- Print a matrix on at least PLA and PETG and record the results here. The "experimental" label is dropped when they pass.

### M18. Tracking new Support Fins releases
- A routine to bump the pin:
  1. Fetch the new release and diff their engine per file against the module map.
  2. Port the changes.
  3. Re-record the oracle and the goldens, with a reason.
- This is the same habit as Vellum's upstream updates.

## Module map: every engine file has a milestone

"skip": resin-only (`prop/pins`, `prop/resinfoot`), an internal option with no public control (`prop/turn*`), or something Vellum already does itself (`scale`: Vellum scales the model; `cut`: Vellum applies negative volumes before the fins see the mesh).

| Milestone | Source file (`web/`) | Size (KB) | Note |
|---|---|---|---|
| M2 | `fins/config.js` | 2 |  |
| M2 | `fins/diagnostics.js` | 5 |  |
| M2 | `fins/seating.js` | 5 |  |
| M2 | `fins/sections.js` | 8 |  |
| M2 | `gridsize.js` | 1 |  |
| M2 | `inside.js` | 28 |  |
| M2 | `islands.js` | 13 |  |
| M2 | `materials.js` | 1 |  |
| M2 | `nozzle.js` | 5 |  |
| M2 | `overhangs.js` | 10 |  |
| M2 | `pieces.js` | 5 |  |
| M2 | `planes.js` | 16 |  |
| M2 | `prop/config.js` | 19 |  |
| M2 | `prop/levels.js` | 5 |  |
| M2 | `solids.js` | 8 |  |
| M2 | `support-roles.js` | 2 |  |
| M2 | `triindex.js` | 3 |  |
| M2 | `vendor/clipper-lib-6.4.2/clipper.js` | 202 | replaced by Vellum `geometry/clip.rs` (clipper2) |
| M3 | `prop.js` | 22 |  |
| M3 | `prop/attached.js` | 11 |  |
| M3 | `prop/bodycut.js` | 5 |  |
| M3 | `prop/brace.js` | 12 |  |
| M3 | `prop/clearance.js` | 13 |  |
| M3 | `prop/contact.js` | 13 |  |
| M3 | `prop/crest.js` | 8 |  |
| M3 | `prop/foot-seat.js` | 13 |  |
| M3 | `prop/mold.js` | 8 |  |
| M3 | `prop/nearface.js` | 10 |  |
| M3 | `prop/place.js` | 14 |  |
| M3 | `prop/squat.js` | 8 |  |
| M3 | `prop/surface.js` | 11 |  |
| M3 | `prop/sweep.js` | 14 |  |
| M3 | `prop/tracks.js` | 25 |  |
| M4 | `fins/downhill.js` | 4 |  |
| M4 | `prop/anchors.js` | 6 |  |
| M4 | `prop/arc.js` | 6 |  |
| M4 | `prop/bridge.js` | 6 |  |
| M4 | `prop/bridgerace.js` | 7 |  |
| M4 | `prop/circular.js` | 11 |  |
| M4 | `prop/curved.js` | 3 |  |
| M4 | `prop/downhill.js` | 9 |  |
| M4 | `prop/endrows.js` | 5 |  |
| M4 | `prop/judge.js` | 9 |  |
| M4 | `prop/judgegrid.js` | 3 |  |
| M4 | `prop/lattice.js` | 13 |  |
| M4 | `prop/raster.js` | 19 |  |
| M4 | `prop/regions.js` | 8 |  |
| M4 | `prop/rim.js` | 9 |  |
| M4 | `prop/rival.js` | 7 |  |
| M4 | `prop/trace.js` | 5 |  |
| M4 | `prop/tubecurve.js` | 4 |  |
| M5 | `fins/heldtines.js` | 3 |  |
| M5 | `kiss.js` | 4 |  |
| M5 | `prop/tines.js` | 21 |  |
| M6 | `draw.js` | 25 |  |
| M6 | `drawarc.js` | 3 |  |
| M6 | `fins/field.js` | 3 |  |
| M6 | `fins/fill.js` | 60 |  |
| M6 | `fins/rows.js` | 7 |  |
| M6 | `fins/stepsplit.js` | 2 |  |
| M6 | `prop/ties.js` | 5 |  |
| M7 | `sway.js` | 48 |  |
| M7 | `swaycolumn.js` | 7 |  |
| M7 | `swaycrop.js` | 2 |  |
| M7 | `swayhit.js` | 7 |  |
| M8 | `cutout.js` | 28 |  |
| M9 | `fins.js` | 36 |  |
| M9 | `fins/coverage.js` | 14 |  |
| M9 | `fins/leavebare.js` | 6 |  |
| M9 | `fins/pad.js` | 27 |  |
| M9 | `fins/printability.js` | 9 |  |
| M9 | `fins/shortwalls.js` | 4 |  |
| M9 | `fins/tall.js` | 7 |  |
| M9 | `fins/traced.js` | 56 |  |
| M9 | `fins/wedges.js` | 25 |  |
| M11 | `slender.js` | 3 |  |
| M12 | `counterbore-cut.js` | 4 |  |
| M12 | `counterbore.js` | 16 |  |
| M13 | `gusset.js` | 14 |  |
| M13 | `paintwalls.js` | 11 |  |
| M14 | `support-material-mesh.js` | 10 |  |
| M14 | `support-materials.js` | 8 |  |
| M16 | `orient.js` | 17 |  |
| skip | `cut.js` | 11 |  |
| skip | `prop/pins.js` | 5 |  |
| skip | `prop/resinfoot.js` | 4 |  |
| skip | `prop/turn-frame.js` | 4 |  |
| skip | `prop/turn.js` | 19 |  |
| skip | `scale.js` | 4 |  |

Totals (KB): M2 339, M3 187, M4 134, M5 28, M6 105, M7 65, M8 28, M9 184, M11 3, M12 20, M13 25, M14 18, M16 17, skip 47

## Risks and open questions

- **Size.** About 920 KB of JavaScript to port by hand: Phase A (M2–M9) is the bulk. Each milestone gates on the oracle,
  so a mistake shows up in the milestone that made it.
- **Float behaviour.** JS and Rust `f64` arithmetic match, but `Math.sin`/`cos`/`atan2` can differ in the last bit
  between platforms. Their own engine already varies at 1e-13, so the gate is at fin level (above). Triangle-hash
  equality is a stretch goal.
- **Clipper 6.4.2 vs clipper2.** Small differences in offsets/booleans are possible in `fins/sections.js` users
  (printability, foot seating). There is a compatibility test in M2; if it fails, port the subset of Clipper 6.4.2 they use.
- **Runtime.** Their engine runs in a Web Worker per build; slicing time in Vellum must stay reasonable on big
  parts. Measure at M9, optimise only after it matches.
- **Settings ownership.** Support Fins numbers vs Vellum's support numbers (gap vs `support_material_contact_distance`):
  kept separate, named `support_fins_*`, so neither overrides the other silently.
- **Tine height with variable layer heights / adaptive layers:** decided in M10 (tines follow the real layer they land on).
- **Deno for the oracle (M1)** is a new developer tool on your machine; it needs your OK before installing.
- **Upstream cadence.** v1.0.20 is recent and the project moves quickly; M16 keeps the port honest.
