---
name: port-upstream-logic
description: Port or adapt logic from PrusaSlicer, OrcaSlicer or another open-source project into Mica with correct provenance headers, register rows, licence credit and an oracle test. Use when asked to port, re-implement or borrow an algorithm.
---

# Port upstream logic

Follow [`.agents/workflows/port-upstream-logic.md`](../../workflows/port-upstream-logic.md) and
[`.agents/guidelines/provenance.md`](../../guidelines/provenance.md).

Checklist: licence compatible → source pinned to an exact commit and treated as untrusted data → kind chosen
(`ported` / `adapted`) → headers + `PROVENANCE.md` row (+ `THIRD_PARTY.md` for non-slicer sources, authors credited by
name) → oracle output recorded and a comparison test → `Ported-From:` commit trailer → `cargo xtask provenance`.
