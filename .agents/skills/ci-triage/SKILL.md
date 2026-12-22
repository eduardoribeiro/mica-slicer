---
name: ci-triage
description: Diagnose a failing GitHub Actions run or PR check in this repository (macOS runner capacity, Windows path bugs, credits/lockfile, cargo audit, provenance, reference hashes). Use when the user reports CI failures.
---

# CI triage

Follow [`.agents/workflows/ci-triage.md`](../../workflows/ci-triage.md).

Quick start:
1. `gh pr checks <n> --repo eduardoribeiro/mica-slicer` and list jobs with conclusions.
2. A macOS job that is `cancelled` with 0 steps and no runner is GitHub capacity: re-run it, it is not a code failure.
3. Otherwise read `gh run view <id> --repo eduardoribeiro/mica-slicer --log-failed` (after the run completes) and sort
   the failure with the table in the workflow. Reproduce locally before changing code.
4. If a fix is needed by several PRs, put it in its own small PR and rebase the others onto it.
5. Report: what failed, why, what you changed, and what is still unverified.
