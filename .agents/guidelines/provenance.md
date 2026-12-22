# Provenance and licensing

Authoritative text: [`../../PROVENANCE.md`](../../PROVENANCE.md). Short version for agents:

- Header on every `.rs`/`.wgsl` file: `// SPDX-License-Identifier: AGPL-3.0-only` then
  `// Provenance: original`. (Vendored `clipper2`/`boostvoronoi` use BSL-1.0.)
- Translating code from PrusaSlicer/OrcaSlicer/another project is `ported`; re-implementing its algorithm after
  reading it is `adapted`; when unsure, pick `adapted`. Both need `// Source: <id>@<10+ hex commit> <path> :: <symbol>`
  lines matching `upstream/UPSTREAM.lock`, a `// Changes:` line, and a row in the PROVENANCE.md register.
- Commits that bring in upstream logic carry `Ported-From: <id>@<commit> <path>` trailers.
- Ideas from a third-party repo with its own licence (for example Support Fins by gittrahan, MIT) need that licence
  text in `THIRD_PARTY.md`, the author credited by name in the UI and docs, and the source commit pinned. Read the
  source, re-implement or port it; never run downloaded code in this repository.
- `cargo xtask provenance` must pass.
