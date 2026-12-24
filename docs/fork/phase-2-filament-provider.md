# Phase 2: `FilamentProvider` and FilaMan

Status: **planned, not started** (plan written 2026-12-22). Phase 1 (post-processing) is done and in PR #1;
Support Fins waits until Phases 2 and 3 are finished.

Goal: Mica reads the user's real spools from a filament manager, warns before a print that needs more
filament than a spool has, and records the print afterwards. FilaMan first, Spoolman second, a local fallback
later, with no manager hard-coded into the engine or the UI.

## What FilaMan gives us (read from its source, v3.14.0, `Fire-Devils/filaman-system`, MIT, 2026-12-19)

The API is a REST API under `/api/v1`, with a Spoolman-compatible read-only plugin on the side.

- **Auth:** an API key, sent as `Authorization: ApiKey uak.<id>.<secret>`. FilaMan keys have **no scopes of their own**
  (confirmed by the user): a key acts with the permissions of the user who created it. Mica needs `spools:read` (list
  spools), `printers:read` (slots) and `print_jobs:create` (log a job) on that user. To limit what a key can do, create it
  as a FilaMan user whose role has only those. Mica reads the user's permissions from `/api/v1/me` and says which are missing.
- **Spools:** `GET /api/v1/spools` (paged: `page`, `page_size` up to 200; filters such as `status_id`,
  `type`, `search`; `include_archived`, `include_metrics`, `include_valuation`). Each spool has `remaining_weight_g`,
  `initial_total_weight_g`, `empty_spool_weight_g`, `purchase_price`, `lot_number`, `status_id`, `location_id`, and a
  nested `filament` with `designation`, `material_type`, `diameter_mm`, `density_g_cm3`, `price`, `finish_type`,
  extruder/bed temperature ranges, the `manufacturer` (name) and `colors[]` (each with `color.hex_code`, `color.name`).
  Multi-colour filaments have several colours plus `color_mode` and `multi_color_style`.
- **Printers and slots:** `GET /api/v1/printers`, `GET /api/v1/printers/{id}/slots`. A slot has `slot_no`,
  `is_active` and an `assignment` saying which spool is loaded (`spool_id`, `color_hex`, `material_type`,
  `filament_name`, `manufacturer_name`). This is what "active slots" means.
- **Logging a print, already built for slicers:** `POST /api/v1/slicer-link/jobs` with
  `{printer_id, job_name, slicer, slicer_version?, print_time_s?, filaments:[{index, weight_g?, length_mm?, material?,
  color_hex?}], script_version, slot_map?}`; the reply carries `job_id` and the mapping of each filament index to a
  spool (or `null` with `no_slot` / `slot_empty`). It creates an **open** job that the user confirms on FilaMan's
  Print Jobs page when the print has finished; only then is the weight taken off the spool. FilaMan's own
  slicer-link script (`docs/slicer-link.md`) does exactly this from a post-processing script. Phase 1 made scripts
  work in Mica, so today's workaround exists, but Phase 2 does it natively.
  `POST /slicer-link/ping` records contact without creating a job (used for "test connection").
- **Units:** weights in grams, lengths in millimetres, prices as stored (currency per filament: `price_currency`).

### Checked against the user's own FilaMan (2026-12-22, read-only, through its MCP server)

The user runs FilaMan on their local network with the Filaman MCP server connected. Read-only calls confirmed the
schemas above and showed what real data looks like. (Nothing was written to it.)
- **Printers are Creality**, driver `creality_cfs`: a K1, a K2 with **two CFS units (8 trays) plus an external spool**,
  and a SparkX i7 with one CFS. This is the same hardware Phase 3 targets, so slot handling matters in both phases.
- **Slots** have `slot_no` and a `slot_kind` in `custom_fields`: `tray` (0-7), `external` (1000, active) and `toolhead`
  (1034, **inactive**). Only active slots take part in the default filament → slot mapping (`default_slot_map`), which
  is exactly FilaMan's rule: filament `i` goes to the `i`-th active slot ordered by `slot_no`. Each slot's `assignment`
  carries `spool_id`, `spool_name`, `color_hex`, `material_type` and `present`.
- **Spools** can lack data: `remaining_weight_g`, `initial_total_weight_g` and `purchase_price` are often `null` (a new
  spool with no weight entered). Filament-level `price` and `price_currency` are `null` here too. Everything weight- or
  cost-related is therefore optional in Mica's types, and the weight check stays silent for an unknown weight.
- `initial_total_weight_g` **includes the empty spool** (1170 g with a 170 g spool for 1000 g of filament);
  `remaining_weight_g` is filament only. Net weight = initial − empty.
- Statuses: `new`, `opened`, `drying`, `active`, `empty`, `archived` (ids 1-6).
- Responses are large (each spool nests its filament, manufacturer and catalogue snapshot). The client reads only the
  fields it needs and ignores the rest.
- Fixtures for the tests are built from this shape with made-up names and no addresses or serial numbers from the
  user's setup.

Spoolman (second provider) uses `/api/v1/spool`, `/filament`, `/vendor`, and `PUT /spool/{id}/use` with
`use_weight` or `use_length`; its OpenAPI is at `donkie.github.io/Spoolman`. It is simpler (no slots, no printers,
no open job), and Mica's "My filaments" catalogue is already built on its database (SpoolmanDB). Spoolman support is
M-P2.7 and re-uses the same trait.

## Where it plugs into Mica

| Existing code | Role in Phase 2 |
|---|---|
| `vellum-profiles/src/filament_library.rs` ("My filaments", `MyFilament`, `Library`) | Spools show up as filament choices; colour, material, density and TD map onto `MyFilament`. The library's header already says "Spools (remaining weight, from Spoolman) come later". |
| `vellum-printers/src/secrets.rs` (`SecretStore`: Keychain / `secrets.toml`) | Stores the FilaMan API key. `config.toml`-style settings keep only a reference, like `printers.toml`. |
| `vellum-printers/src/config.rs` (`printers.toml`, `Printer`) | Links a Mica printer to a FilaMan printer id (for slots and job logging). |
| `vellum-printhost` (`ureq` + rustls, `LoadedFilament`, `colour.rs`) | HTTP client conventions, timeouts, error type, and the colour matching used when a printer reports a loaded spool. |
| `vellum-gcode/src/time_estimate/filament*` | Per-filament weight, length and cost of the sliced job: the input of the pre-flight check and the job log. |
| Phase 1's delivery point (`vellum-postprocess::export_copy`, the upload thread in `printhost/job.rs`) | Where a finished export/upload triggers job logging. |
| `vellum-gui/src/money.rs` | Currency and cost display. |

## Design

**New crate `crates/vellum-inventory`** (name from the original brief; "inventory" is neutral), depending on `vellum-core`
only for shared types, `serde`, `serde_json` and `ureq`. No GUI types. No manager-specific names in its public trait.

```rust
pub trait FilamentProvider: Send + Sync {
    fn name(&self) -> &str;                                   // "FilaMan"
    fn test(&self) -> Result<ProviderInfo, Error>;            // reachable, key valid, version, permissions
    fn list_spools(&self, query: &SpoolQuery) -> Result<Vec<Spool>, Error>;
    fn active_slots(&self, printer: &PrinterRef) -> Result<Vec<Slot>, Error>;
    fn log_print_job(&self, job: &PrintJob) -> Result<LoggedJob, Error>;
}
pub struct Spool { id, vendor, name, material, colours: Vec<Colour>, multi: Option<MultiColour>,
                   diameter_mm, density, remaining_g: Option<f64>, initial_g: Option<f64>,
                   cost: Option<Cost>, nozzle_c: Option<Range>, bed_c: Option<Range>, archived }
pub struct Slot { index, spool: Option<SpoolRef>, colour, material }
pub struct PrintJob { name, printer: Option<PrinterRef>, slicer: "Mica Slicer <version>",
                      time_s, filaments: Vec<FilamentUse { index, weight_g, length_mm, material, colour }> }
```

- `FilaManProvider` implements it. `SpoolmanProvider` follows (P2.7). A `Mock` provider backs the tests. A
  local-file provider (SQLite or TOML) can come later without touching callers.
- Errors are typed (unreachable, unauthorised, missing permission, incompatible version, bad data) so the UI says
  something useful. Every request has timeouts; paging is followed to the end with a cap.
- **Network only on user actions** (Refresh, Test, slice of a job that logs), never in the background loop, and never
  on startup without a configured provider. Nothing is sent to FilaMan except: a spool list request, a slot request, and
  the job record. The job name comes from the output name; Mica sends no path, no model data, no settings.
- **Secrets:** the API key goes through `SecretStore` (never in a TOML file or the project). CLI: from an environment
  variable (`VELLUM_FILAMAN_KEY`) as `printers.toml` already allows for printers.
- **Config:** a new `inventory.toml` next to `printers.toml`: provider kind, base URL, secret reference, default
  printer link. Parsed and validated like `printers.toml` (HTTPS recommended; plain HTTP allowed on a local network with a
  visible note).
- **Cache:** the last successful spool list is cached on disk (JSON, with fetch time) so the filament picker works
  offline and the UI can show "synced 2 h ago".

## Behaviour (the three integration steps from the brief)

1. **Read-only sync into the filament selector.** Settings → Inventory: URL, key, Test connection, Refresh. Spools appear in the
   existing "My filaments" pickers (a "FilaMan" group), with colour swatch, vendor, material, remaining weight and cost.
   Choosing one sets the project filament's profile, colour, density and (if known) cost per kg, exactly like picking
   a "My filaments" entry. A mapping from FilaMan material/vendor to Mica filament profiles reuses
   `suggest_profile`. When the printer has a FilaMan link, `active_slots` pre-selects which spool each slot uses; the
   existing loaded-spool colour sync stays as is for printers that report it.
2. **Pre-flight weight check.** After slicing, Mica compares each filament's grams with the chosen spool's
   `remaining_g` and shows the result in the print summary and before Send/Export: "Filament 2 needs 84 g; spool
   *Galaxy Black* has 61 g". It is a warning, never a block, and skipped for filaments without a linked spool. Includes a
   margin setting (default 5 %) for purge/prime. Same text on the CLI (`mica slice` prints it) and in MCP results.
3. **Native job logging.** On Export, Export all and Upload (and `mica slice --log-job`), Mica sends the job to the
   provider with per-filament grams and the slot/spool mapping. The result (open job created, id, any
   `no_slot`/`slot_empty`) is shown in a notice. Off by default, enabled per provider; failures never fail the export
   (same rule as FilaMan's own script) and are reported as a warning with a Retry in the GUI. This replaces the external
   slicer-link post-processing script for FilaMan users; the script keeps working.

## File-by-file plan

| Area | Change |
|---|---|
| `crates/vellum-inventory/` (new) | trait, types, errors, `filaman.rs`, `mock.rs`, cache, `config.rs` (`inventory.toml`), tests |
| `Cargo.toml`, `THIRD_PARTY.md`, `PROVENANCE.md` | workspace member, any new notices; FilaMan API facts are not code, nothing is copied |
| `crates/vellum-profiles/src/filament_library.rs` | `MyFilament.source` (Local / Provider id), spool link fields; load/merge of provider spools |
| `crates/vellum-gui/src/…` | Settings → Inventory panel; "FilaMan" group in filament pickers; weight warning in the print summary; job-log notice |
| `crates/vellum-cli/src/lib.rs` | `--inventory` / `--log-job` flags, the pre-flight text; `mica inventory test|spools|slots` subcommands |
| `crates/vellum-cli/src/mcp/…` | read-only tools: list spools, check weight (job logging stays out of MCP) |
| `crates/vellum-gcode/src/time_estimate/filament*` | expose per-filament grams/length in a form the check can use (if not already public) |
| Tests | provider contract tests against recorded FilaMan JSON fixtures (from its own test schemas) with an in-process fake HTTP server; weight-check unit tests; CLI test; GUI↔CLI parity for the check text |
| Docs | `docs/inventory.md` (user doc), README/ROADMAP, this folder |

## Milestones

Each milestone is its own branch and PR on the fork, green on tests and parity before the next one starts.

- **P2.0 Groundwork (done):** crate `vellum-inventory` with types, trait, errors and the `Mock` provider; `inventory.toml`
  parsing and tests; docs skeleton. *Exit:* builds, provenance and clippy clean, contract tests run against the mock.
- **P2.1 FilaMan read client (done, live-checked read-only on 2026-12-22):** `FilaManProvider::test`, `list_spools` (paging, colours, multi-colour, archived
  filter), `active_slots`; fixtures recorded from FilaMan's response schemas; fake HTTP server tests; error mapping;
  secret handling. *Exit:* a CLI `mica inventory spools` lists real spools from a live FilaMan.
- **P2.2 Settings and sync in the GUI (done):** Settings → Inventory (URL, key via Keychain, Test, Refresh), disk cache,
  "FilaMan" spools in the filament pickers, mapping to filament profiles and colours. *Exit:* a spool picked in
  the GUI sets profile and colour; offline use shows the cached list with its age.
- **P2.3 Slots and printer link:** link a Mica printer to a FilaMan printer; slot→spool pre-selection for multi-slot
  printers. *Exit:* a printer with loaded slots pre-fills filaments 1..n.
- **P2.4 Pre-flight weight check:** the comparison, margin setting, warning in the summary, before Send/Export, CLI
  and MCP output. *Exit:* a job heavier than the spool warns; unlinked filaments are silent; CLI and GUI text identical.
- **P2.5 Native job logging:** `log_print_job` over `/slicer-link/jobs`, hooked at the Phase 1 delivery points
  (Export, Export all, uploads) and `mica slice --log-job`; notice with Retry; never blocks delivery. *Exit:* an export creates
  an open job in FilaMan with the right grams per slot; a failure is reported without losing the file.
- **P2.6 Polish and docs:** `docs/inventory.md`, release notes text (CHANGELOG when a release ships it), accessibility and
  empty/error states, a real-printer pass. *Exit:* checklist in this file ticked; PR to the fork's `main`.
- **P2.7 Spoolman provider:** `SpoolmanProvider` (spools, vendors, `PUT /spool/{id}/use`), same UI, same tests with
  Spoolman fixtures; spool-level logging replaces the open-job flow (no confirm step, so it is opt-in per print with a
  clear notice). *Exit:* provider choice in Settings, contract tests pass for both providers.
- **Later (not planned now):** a local fallback provider (SQLite or TOML).

### As built in P2.2

- Spools are **mirrored into "My filaments"** as entries that carry a `SpoolLink` (`filament_library.rs`: provider, spool
  id, remaining and net weight, price per kg, status, last sync, `gone`). They live in `filaments.toml` with the user's
  own filaments, so lists, matching and the colour popup work unchanged and offline; there is no separate cache.
- A sync adds new spools, refreshes the manager's fields on known ones (brand, name, material, colours, density, weight,
  cost) and **keeps everything the user set** (profile, TD, finish, notes, last used). A spool that disappears or is
  archived is marked "no longer in the manager", never deleted. New entries get a suggested filament profile for the
  current printer.
- The screen is the **Filament manager** button in the My filaments window (address, key, Save, Test connection, Sync
  spools, Disconnect, status). Test and Sync run on a worker thread; nothing contacts the manager until pressed.
- The key goes to the secret store (Keychain / `secrets.toml`) and never to `inventory.toml`; headless runs keep it in memory.
- List rows and the details header show "932 g of 1000 g left" for linked entries.
- Not in P2.2: printer link and slots (P2.3), the weight check (P2.4), job logging (P2.5), a CLI command.

## Reaching FilaMan: local or HTTPS (decided 2026-12-22)

- Mica talks to FilaMan only at an address the user gives. Plain `http://` is accepted **only on the local network**
  (localhost, a `.local`/`.lan`/`.home` name, a single-label name, or a private/loopback IP). Anything else needs
  `https://`, because the API key travels with every request. This is enforced when the settings are read and again
  when the client is built.
- A hosted FilaMan (some users may run one on the internet or in a cloud service) works the same way through its
  `https://` address and an API key the user creates in its settings. I could not find a public hosted "FilaMan Cloud"
  in a web search, so its URL, sign-up and any differences are unverified; nothing is hard-coded for it.
- The key is created by the user in FilaMan (Settings, API keys). It acts with that user's permissions (no per-key
  scopes), so Mica needs a user that can read spools and printers and create print jobs. Mica's connection test reads
  those permissions from `/api/v1/me` and says which are missing.

## Risks and open questions

- **API stability.** FilaMan is moving quickly (v3.14.0, weekly releases). The client reads defensively (optional fields,
  unknown fields ignored), checks the reported version in `test`, and fixtures are tied to a recorded version.
- **Open job semantics.** The slicer-link job stays open until the user confirms it in FilaMan, so a failed or cancelled
  print costs nothing; the notice in Mica says so.
- **Multi-colour and non-standard spools** (dual colour, gradients, refills) map to `MyFilament.colours/multi`; edge
  cases fall back to the first colour plus a note.
- **Currency and price per kg vs per spool.** Spool price and filament price differ; Mica cost uses price per kg when
  the filament gives it, else computes from spool price and initial weight, and says which.
- **Slot mapping beyond AMS-like printers.** For printers without FilaMan slots, filament index `i` maps to slot `i` as FilaMan
  does by default; an explicit per-project mapping UI is a follow-up if needed.
- **Live testing:** the user's FilaMan on their network is the live target for P2.1's exit. Mica's tests never depend on it:
  they run on fixtures and an in-process fake server. The address and key are never committed.
