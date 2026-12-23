# Rust conventions

- Edition 2024, stable toolchain ≥ 1.99. `unsafe_code = "forbid"`; clippy `all = warn` and CI builds with
  `RUSTFLAGS=-D warnings`, so a warning is a failing build. Fix it, do not `#[allow]` it without a reason in a comment.
- New crate: copy the manifest shape of a small neighbour (`vellum-postprocess`, `vellum-inventory`), include
  `[lints] workspace = true`, add `// SPDX…` + `// Provenance:` headers to every source file. A dependency used by one
  crate goes in that crate's `Cargo.toml`; only add it to root `[workspace.dependencies]` if two crates share it (an
  unused workspace dependency warns).
- Keep process spawning, network and file-system side effects out of the engine crates (`vellum-core`, `vellum-gcode`).
  They belong in leaf crates (`vellum-postprocess`, `vellum-inventory`, `vellum-printhost`).
- Errors: typed errors per crate with a person-readable `Display` (what happened and what to do), not `unwrap` on user
  input. The GUI shows these strings to makers.
- Both front ends must reach the behaviour through one shared function. If you are about to write the same logic in
  `vellum-cli` and `vellum-gui`, move it down into a shared crate first.
- Determinism matters: G-code is hashed. No `HashMap` iteration order, timestamps or thread-order effects in output.
- Network: `ureq` 3 (rustls, `.proxy(None)` for LAN hosts). Plain `http://` only for local-network hosts; anything
  else needs `https://`. Contact the network only on an explicit user action.
- Cross-platform: this builds on macOS, Linux and Windows. Windows paths contain backslashes: never run a user string
  through an unescape twice; test path handling with `\`-containing values.
- After any `Cargo.lock` change, run `cargo fetch` and `cargo xtask gen-credits` (the credits test compares to the
  lockfile).
