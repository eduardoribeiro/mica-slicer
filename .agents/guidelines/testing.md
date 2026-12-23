# Testing

- Run the narrowest thing first: `cargo test -p <crate> --profile fast`, then the workspace with
  `VELLUM_REQUIRE_FIXTURES=1 cargo test --workspace --locked --profile fast --no-fail-fast` before a PR.
- Fixtures come from `scripts/fetch-upstream.sh --profiles prusa-profiles orca snapmaker-orca`. Use
  `vellum_testkit::require_*` helpers: a missing fixture prints `SKIP` locally and **fails** under `VELLUM_REQUIRE_FIXTURES=1`.
  Never skip a test by matching an error message.
- **Reference hashes** (`crates/vellum-cli/tests/reference_hashes.rs`): asserted on macOS arm64 only. If G-code
  changes on purpose, update the prefixes in the same commit and say why. If it changes by accident, that is the bug.
- **Parity**: `crates/vellum-gui/src/cli_parity_tests.rs` and `cargo xtask parity` compare GUI-headless output with
  `vellum_cli::run`. A new delivery path (export, upload, calibration) needs a parity case.
- **Fake servers over real ones.** Tests for network clients use an in-process fake server (see
  `vellum-inventory/src/filaman/tests.rs`). Live tests are `#[ignore]` and read their URL/key from environment
  variables; they must be read-only.
- **Scripts in tests** must work on all three OSes: have the test binary re-invoke itself instead of calling `sh`.
- GUI changes: add a headless test where the panel code allows, and render a screenshot to check layout:
  `target/fast/vellum-gui --screenshot out.png tests/models/3DBenchy.stl` (see `docs/gui-viewport.md`).
- Say plainly what was and was not run (for example "Windows not tested on hardware").
