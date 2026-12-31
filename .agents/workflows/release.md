# Workflow: cut a release (fork)

Details and caveats: [`docs/fork/ci-release.md`](../../docs/fork/ci-release.md). Summary:

1. Actions → **Prepare release** → inputs `story` (the release story in Windshift, `VE-n`) and optionally `version`
   (`X.Y.Z`, higher than the workspace version; empty = worked out from the Conventional Commits since the last release,
   see `python3 -I scripts/release_plan.py next`). It opens a `chore(release): X.Y.Z (VE-n)` PR on branch `chore/VE-n-release-X.Y.Z`
   that bumps `[workspace.package] version` and `Cargo.lock` and adds a `## X.Y.Z` CHANGELOG section.
2. Edit that CHANGELOG section into real notes (it becomes the release text and the app's What's new).
3. Wait for `CI passed`, then merge. The **Release** workflow builds macOS/Windows/Linux packages with
   `scripts/release.sh --dry-run --build-only` and creates the GitHub pre-release `vX.Y.Z`.
4. CI packages are unsigned and carry no update signature; the in-app updater is not yet pointed at the fork.
   Signed local releases follow `docs/release.md`.

Agents: do not run Prepare release, merge a release PR, create tags/releases, or change signing secrets unless asked.
