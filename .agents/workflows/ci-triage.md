# Workflow: triage a red CI run

```sh
gh pr checks <n> --repo eduardoribeiro/mica-slicer
gh run view <run-id> --repo eduardoribeiro/mica-slicer --json jobs --jq '.jobs[]|"\(.name) \(.status) \(.conclusion)"'
gh run view <run-id> --repo eduardoribeiro/mica-slicer --log-failed        # only after the run has completed
```

Sort the failure first:

| Symptom | Meaning | Action |
|---|---|---|
| macOS job cancelled, 0 steps, "not acquired by Runner of type hosted" | GitHub capacity | `gh run rerun <id> --failed`. `CI passed` does not block on it. |
| Windows-only failures with `D:\a\…` paths | path/escaping bug | reproduce the value on macOS with backslashes in a test |
| `credits::…crate_list_matches_the_lockfile` | `Cargo.lock` changed | `cargo fetch && cargo xtask gen-credits`, commit both generated files |
| `cargo audit` fails | a vulnerable crate | `cargo update -p <crate>` to the patched version; yanked/unmaintained are warnings only |
| provenance | missing/wrong header or register row | see [provenance.md](../guidelines/provenance.md) |
| reference hashes (macOS) | G-code changed | intended → update prefixes with the reason; else it is a regression |
| the same failure on every PR | `main` is red or a fix sits in another PR | land the fix in its own small PR first |

Never "fix" CI by skipping a test, loosening an assertion or deleting the check. Read the log, reproduce locally, and
say plainly what you could not reproduce. Caches: PRs read what `main` saved, so the first run after a merge is slow.
