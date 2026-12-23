# Environment variables

Vellum's environment variables are named `VELLUM_*`. Before the rename from Mica Slicer they were `MICA_*`.
Existing setups keep working: **every `VELLUM_X` also accepts the old `MICA_X` as a deprecated alias.**

- If both are set, `VELLUM_X` wins and `MICA_X` is ignored.
- The first time an old name is used, Vellum prints one line to standard error:
  `warning: the environment variable MICA_X is deprecated; use VELLUM_X instead`.
- An empty `VELLUM_X` still counts as set, so it can switch off a value that the old name would give.
- The aliases will be removed in a later release; rename them in your scripts, shells, Docker files and CI now.

The rule lives in one place, the `vellum-env` crate: code reads a variable through `vellum_env::var` or
`vellum_env::var_os` and never touches a `MICA_*` name directly. Build-time switches read with `option_env!` and the vendored
`clipper2` capture variables follow the same rule with a written-out fallback.

## The ones you are likely to use

| Variable | What it does | Old name |
|---|---|---|
| `VELLUM_CONFIG_DIR` | Use this folder for Vellum's settings and printers instead of the user folder | `MICA_CONFIG_DIR` |
| `VELLUM_PROFILE` | Cargo profile used by `cargo xtask` build-and-run tasks | `MICA_PROFILE` |
| `VELLUM_UPDATES` | `notify`: the updater announces new versions but never installs them (the Docker image sets this) | `MICA_UPDATES` |
| `VELLUM_UPDATE_URL`, `VELLUM_UPDATE_FORCE` | Update manifest address; try the updater anyway | `MICA_UPDATE_URL`, `MICA_UPDATE_FORCE` |
| `VELLUM_CRASH_LOG_DIR` | Folder for crash logs instead of the platform's log folder | `MICA_CRASH_LOG_DIR` |
| `VELLUM_WEB_ALLOW_PRINTING`, `VELLUM_WEB_ALLOW_HOSTS`, `VELLUM_WEB_OPEN_URL`, `VELLUM_WEB_LISTEN` | The web dashboard (`vellum-web`, Docker image) | `MICA_WEB_*` |
| `VELLUM_FILAMAN_URL`, `VELLUM_FILAMAN_KEY` | Filament manager address and key for the live inventory tests (never commit a key) | `MICA_FILAMAN_*` |
| `VELLUM_REQUIRE_FIXTURES` | Make a missing test fixture fail instead of skip (set in CI) | `MICA_REQUIRE_FIXTURES` |
| `VELLUM_PACKAGED`, `VELLUM_UPDATE_PUBKEY` | Build-time switches for packaged builds | `MICA_PACKAGED`, `MICA_UPDATE_PUBKEY` |

The many test and oracle variables (`VELLUM_PRIVATE_MODELS`, `VELLUM_PRUSASLICER`, `VELLUM_UPSTREAM_DIR`, …) are described next to the
tests that use them; each follows the same rule.

## What did not change

- Variable names you choose yourself in `printers.toml` (`api_key_env`, `password_env`) are read as written. A printer set up with
  `api_key_env = "MICA_COREONE_KEY"` keeps working.
- Shell and Python scripts in `scripts/` and the Docker run script read the new names; the Docker run script also accepts the old
  `MICA_WEB_OPEN_URL` and `MICA_WEB_LISTEN`. Release and signing variables used by `scripts/release.sh`
  (`VELLUM_SIGN_IDENTITY`, `VELLUM_NOTARY_PROFILE`, …) are new names only: re-export them in your own shell.
