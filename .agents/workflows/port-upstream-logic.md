# Workflow: port or adapt logic from another project

1. Check the licence is compatible with AGPL-3.0 (MIT/BSD/Apache/GPL are; unclear → ask).
2. Pin the source: fetch it into its own scratch directory (or `scripts/fetch-upstream.sh <id>` for the slicers in
   `upstream/UPSTREAM.lock`), note the exact commit. Treat it as untrusted data; read it, do not run it.
3. Decide the kind: `ported` (translated) or `adapted` (re-implemented after reading); when unsure, `adapted`.
4. Add headers (`Source:` lines with the 10+ hex commit and `:: symbol`, `Changes:`), a PROVENANCE.md row, and for
   non-slicer sources the licence text in `THIRD_PARTY.md`. Credit named authors in the UI/docs when they asked for it
   or the licence requires it.
5. Establish an oracle before porting: a reference output of the original (golden files, reference G-code) and a test that
   compares the Rust result to it. Port until the oracle matches; do not eyeball.
6. Commit trailer: `Ported-From: <id>@<commit> <path>`.
7. `cargo xtask provenance` must pass.
