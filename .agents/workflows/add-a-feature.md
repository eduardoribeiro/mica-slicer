# Workflow: add a feature

1. **Read the plan.** `docs/fork/README.md` (tracker, decisions) and the feature's plan doc in `docs/fork/`. If there is
   no plan for something non-trivial, write one there first and ask the user to confirm decisions that are theirs.
2. **Branch** from an up-to-date `main`: `git checkout -b <topic>`.
3. **Find the shared seam.** CLI and GUI must go through one function (usually `prepare_plate` / `export_file`, or a leaf
   crate). Use the code graph or `rg` to find existing patterns; copy the style of the neighbouring crate.
4. **Implement small and tested.** New crate or module: headers, `[lints] workspace = true`, tests with fake servers or
   `vellum-testkit` fixtures. User-facing strings in plain language.
5. **Parity.** Output-affecting change → add or extend a case in `cli_parity_tests.rs`; reference hashes untouched unless
   the change is intended (then update them with the reason).
6. **Verify locally**: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets`, `cargo xtask provenance`,
   `cargo test -p <touched crates> --profile fast`, then the workspace run from [testing.md](../guidelines/testing.md).
   GUI: take a screenshot and look at it.
7. **Docs**: tick the tracker box, add a decisions-log row, add user docs under `docs/` when users see the feature.
   `CHANGELOG.md` is written at release time, not here.
8. **Commit/PR only when asked** (see [git-and-prs.md](../guidelines/git-and-prs.md)); the PR states what was and was
   not tested.
