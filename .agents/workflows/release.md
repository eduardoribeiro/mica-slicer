# Workflow: cut a release (fork)

Details and caveats: [`docs/fork/ci-release.md`](../../docs/fork/ci-release.md). Summary:

1. Nothing to start: on every merge to `main` the **Release PR** workflow works out the next version from the Conventional
   Commits (`python3 -I scripts/release_plan.py next`) and opens or updates ONE PR, `chore(release): X.Y.Z (VE-103)`, on the bot
   branch `release/next` (version, `Cargo.lock`, a `## X.Y.Z` CHANGELOG section). With nothing releasable it closes that PR.
2. The CHANGELOG section is the commit subjects, grouped by type; edits in the PR are replaced when more work merges. To change
   the wording, fix the commit subjects before they land.
3. To ship, merge the release PR (wait for `CI passed` if it runs). The **Release** workflow builds macOS/Windows/Linux packages with
   `scripts/release.sh --dry-run --build-only` and creates the GitHub pre-release `vX.Y.Z`.
4. The Release workflow's `sign` job (environment `release`, needs the owner's approval) signs the update packages
   with Vellum's minisign key and publishes `latest.json`; the Website workflow serves it. CI packages are not
   code-signed or notarized. Details: `docs/fork/ci-release.md`. Signed local releases follow `docs/release.md`.

Agents: do not run Release PR by hand, merge the release PR, create tags/releases, or change signing secrets unless asked.
