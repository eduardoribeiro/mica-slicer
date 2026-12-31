# State, decisions and setup (read this when you pick the project up on a new machine)

Written for a person or an AI agent starting from a fresh checkout. It holds what the code and the other docs do not:
where the project stands, decisions the owner made, open questions, and what tools an agent needs. Windshift has the
live status; this page is the snapshot and the "why". Update it in the same PR as the work that changes it.

_Last updated: 2026-12-23 (after PR #8 merged; PRs #9 and this one open)._

## Where things stand

| Area | State | Where to look |
|---|---|---|
| Phase 1: post-processing scripts | Done and merged (macOS-verified; Windows hardware untested) | [phase-1-post-processing.md](phase-1-post-processing.md), VE-2 |
| Phase 2: FilamentProvider and FilaMan | P2.0-P2.2 merged (crate, FilaMan client, spool sync into My filaments). P2.3-P2.7 not started | [phase-2-filament-provider.md](phase-2-filament-provider.md), VE-3 |
| CI/CD and releases | Merged and running. A merge to `main` publishes a release only when the workspace version changed | [ci-release.md](ci-release.md), VE-1 |
| Rebrand to Vellum | Inventory merged. Crate and binary rename in PR #9 (VE-82). Env vars, saved names, text, packaging and the repo rename are still to do | [rename-inventory.md](rename-inventory.md), VE-4 |
| Phase 3: single-extruder multi-material | Not started | [audit.md](audit.md#phase-3-starting-point), VE-5 |
| Support Fins (gittrahan) | Planned, on hold until Phases 2 and 3 are done | [support-fins.md](support-fins.md), VE-6 |
| Version | Still `0.0.6` (inherited). No release or tag has been published from the fork | VE-17, VE-19 |

Order of work: Phase 2 → Phase 3 → Support Fins. The rebrand and process work run alongside because the owner asked for them.

## Decisions the owner made (and why)

- **Name:** the project is **Vellum**, still AGPL-3.0-only, with full attribution kept to Mica Slicer and the other
  inspirations (PrusaSlicer, OrcaSlicer, Snapmaker Orca, Support Fins by gittrahan, SpoolmanDB, FilaMan).
- **Rename depth: full** (crates, binaries, env vars with `MICA_*` kept as deprecated aliases, app identity, user data folder with
  a one-time import, docs and UI text, GitHub repo). Done after the earlier PRs merged, as separate small PRs.
- **macOS bundle id:** `io.github.eduardoribeiro.vellum` (Vellum has no domain; `com.micaslicer.app` is upstream's).
- **GitHub repo rename** to `eduardoribeiro/vellum` is approved in principle but is an outward-facing step: ask the owner right
  before doing it (VE-25).
- **Everything lands on the fork** (`origin`). `upstream` and `bambu-mica` are fetch-only with pushing disabled. Never open PRs or
  issues on `steenfeldt/mica-slicer`.
- **Post-processing trust gate:** scripts from the user's own presets run; scripts embedded in a 3MF project need approval (GUI
  dialog per exact script list; CLI `--allow-project-scripts`); MCP slices never run scripts; scripts run on export and on
  upload.
- **FilaMan is read-only in development.** The owner's FilaMan keys have no scopes, so a key cannot be limited. Never call a write
  tool or log a test job there without asking.
- **Tracker:** Windshift is the source of truth (see [windshift.md](windshift.md)). VE keys in every branch, commit and PR title;
  Conventional Commits; status In Progress when work starts and Done when merged.
- **CI honesty:** GitHub never gave this fork a macOS runner. `CI passed` tolerates only a macOS job that never started, and a
  macOS job that runs and fails still blocks. Run the macOS reference hashes locally when a change could move G-code.

## Open questions and things only the owner can do

- Branch protection on `main` requiring `CI passed`; enabling it is the owner's call.
- Release secrets and signing: `RELEASE_TOKEN` (so release PRs trigger CI), Apple and Windows signing, the updater minisign key
  (VE-19). Until then packages are unsigned dry-run builds and the in-app updater still points at upstream.
- Rotate the FilaMan API key that was shared in chat while this was built (it has admin permission).
- Why no macOS hosted runner is ever assigned (possible plan or account limit): check Settings → Billing, and the GitHub
  status page. Tracked as VE-20.

## Tool setup for an agent

Nothing below contains a secret; keys never go in the repo, a commit, a log or memory.

- **Rust:** stable ≥ 1.99 (`rustup update stable`). Use `--profile fast` for tests.
- **Test data:** `scripts/fetch-upstream.sh --profiles prusa-profiles orca snapmaker-orca` once (~330 MB). Set
  `VELLUM_REQUIRE_FIXTURES=1` so missing data fails instead of skipping (this variable becomes `VELLUM_REQUIRE_FIXTURES` in VE-83,
  with the old name still accepted).
- **GitHub:** `gh` logged in as the owner, repo `eduardoribeiro/mica-slicer` (renamed to `vellum` later). Always pass `--repo`.
- **Windshift MCP:** an MCP server named `Windshift` with access to workspace **Vellum** (id 3, key `VE`). Statuses: Open, In
  Progress, Done (Backlog and Todo cannot be set at creation). Item types: Epic, Story, Task, Bug, Sub-task. If the server is
  not available, ask the owner; do not invent keys.
- **FilaMan MCP and API:** the owner runs FilaMan on their local network (address not stored here: ask). The slicer talks to its
  REST API with an `ApiKey` header; the key lives in the OS keychain through `vellum-printers` secrets. HTTPS is required off the
  local network. Read-only during development (above).
- **Reference repositories** (fetch only): `git fetch upstream` and `git fetch bambu-mica`; add them with the push URL set to
  `DISABLED` if a new clone lacks them.

## Picking up: what to do next

1. `git fetch origin`, read `docs/fork/README.md`, this page, and the Windshift board (items In Progress first).
2. Open PRs: merge order matters. The rename PR (#9, VE-82) goes before anything that edits crate paths.
3. Next stories, in order: VE-23 packaging (in progress; the update channel and signing keys are VE-19, so Vellum builds install no updates until then), VE-25 repo rename (ask first), VE-88 saved-name migrations (changes the G-code header, so update reference
   hashes in the same commit). VE-83, VE-84, VE-85 and VE-89 are merged.
4. In parallel: VE-16 (VE-key enforcement) and VE-17 (semantic versions and conventional commits driving releases).
5. Then Phase 2 P2.3 (printer link and slot pre-selection), P2.4 (pre-flight weight check), P2.5 (print-job logging), then Phase 3.

## Gotchas that cost time before

- After any `Cargo.lock` change run `cargo fetch && cargo xtask gen-credits`, or the credits test fails.
- `parse_value` once unescaped string lists twice and ate Windows backslashes; never unescape a path twice.
- The Release workflow runs on every push to `main`; it only builds when the version changed and has no release yet. Do not bump the
  version outside a "Release X.Y.Z" PR.
- Stale PR branches fail checks that `main` already fixed: rebase onto `main` before debugging.
