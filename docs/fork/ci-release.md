# CI/CD, versioning and releases

Before this work the fork had CI checks on every push but nothing on merge, and releasing was a manual,
local `scripts/release.sh` run ([docs/release.md](../release.md)). Now there are three workflows in
`.github/workflows/`.

## How it works

| Workflow | Runs on | Does |
|---|---|---|
| `ci.yml` | pull requests, pushes to `main`, manual | Provenance, **Process (VE keys)** on pull requests, fmt, clippy, tests and the quick corpus on macOS, Linux and Windows. Newer pushes cancel older runs of a PR. A final job, **CI passed**, is the one check to require. |
| `release-pr.yml` | pushes to `main`, manual | Works out from the Conventional Commits since the last release whether anything is releasable (feat, fix, perf or a breaking change). If so it keeps **one** pull request open, `chore(release): X.Y.Z (VE-n)`, on the bot branch `release/next`: the new workspace version, `Cargo.lock`, and a `## X.Y.Z` CHANGELOG section grouped by type. The branch is rebuilt from `main` on every merge. With nothing releasable it closes any open release PR. Run by hand with a `version` to force one. |
| `release.yml` | pushes to `main`, manual | Reads the workspace version. Only a push that **changes** the version (the merge of a release PR) and whose `vX.Y.Z` has no GitHub release yet goes on; every other merge does nothing. Then it requires the CHANGELOG section, builds macOS (arm64 `.app`/`.dmg`), Windows (NSIS, cross-built) and Linux (AppImage) with `scripts/release.sh --dry-run --build-only`, and creates the pre-release `vX.Y.Z` (tag on the merged commit) with the packages, `SHA256SUMS` and the CHANGELOG section as notes. Any other merge does nothing. |

Release flow, automatic: merge work to `main` as usual → **Release PR** opens or updates the release pull request → merge it when you
want to ship → **Release** builds, signs (after your approval in the `release` environment) and publishes. Merging the release PR
is the version bump; there is nothing to run by hand. The release notes are the commit subjects, so write them as you would write
release notes: edits made to CHANGELOG.md in the release PR are replaced when more work merges to `main`. The story key on the
PR is the repository variable `RELEASE_STORY` (default VE-103, the standing "Releases" story). The bot branch `release/next` is
the one branch name the process lint accepts without a key.

Versioning: the workspace version in `Cargo.toml` is the single source. Tags are `vX.Y.Z`. All releases are
pre-releases, as upstream's are (alpha software).

### Semantic versions from Conventional Commits (VE-17)

Commit subjects and PR titles are Conventional Commits with a Windshift key ([windshift.md](windshift.md#enforcement-ve-16)), so the
commits since the last release say what kind of release it is. `scripts/release_plan.py` reads them (standard library, tests in
`scripts/tests/`):

| Commits since the last release | Before 1.0 (now) | From 1.0 |
|---|---|---|
| a breaking change (`!` after the type, or a `BREAKING CHANGE:` footer) | minor (0.1.0 → 0.2.0) | major |
| `feat` | patch (0.0.6 → 0.0.7) | minor |
| `fix`, `perf` | patch | patch |
| only `refactor`, `docs`, `test`, `build`, `ci`, `chore` | no release | no release |

The highest rule wins. **Release PR** uses the result (and does nothing when there is nothing to release); a `version` typed into a manual run
always wins, but must be higher than the current version. 1.0.0 is always a deliberate choice.
The last release is the tag `v<version>` if it exists, otherwise the commit that set the current workspace version (the fork has
no tags yet). Commits that are not Conventional Commits (the history before VE-16) are skipped.

The CHANGELOG section is generated from the same commits, grouped **Breaking changes**, **New** (`feat`), **Fixes**, **Performance**
and **Under the hood** (refactor, build, ci, docs, test, chore), one bullet per commit with its scope and VE key. It is a draft:
edit it in the release PR into notes a maker would read, because it becomes the release text and the app's What's new.
Try it locally: `python3 -I scripts/release_plan.py next` and `python3 -I scripts/release_plan.py notes X.Y.Z`.

## What CI releases are not

- **Not code-signed or notarized** (macOS Gatekeeper and Windows SmartScreen will warn), and the Docker image is not
  rebuilt (`docker.yml` does not fire for releases made with the default token; run it manually if needed).
- **Update signatures and `latest.json` come from the sign job, not the build jobs** (VE-97). See
  "Signing in CI" below. Until the `release` environment has its two secrets, releases are published
  without signatures (the job warns) and the updater sees no update.
- The macOS signing identity, notary profile and Windows signing command stay local-machine concerns
  (`docs/release.md`); a signed release can still be made locally and attached with `scripts/release.sh`.

## The macOS runner shortage

GitHub's macOS arm64 runners are often short of capacity: the job waits 15 minutes and is cancelled with "not acquired by
Runner of type hosted". The macOS tests still run on every PR, but for now **a macOS job that never started does not block**
`CI passed` (it shows as a warning; re-run the job when runners are free). A macOS job that ran and failed still blocks, and so
does any other job that did not run. The check reads the run's jobs through the API: cancelled, zero steps, no runner. Make it
strict again by deleting that exception in the `ci-ok` job once macOS capacity is reliable. The macOS reference hashes are only
asserted there, so a long run of unstarted macOS jobs means they are not being checked.

**Releases.** The same shortage must not block a release. `publish` runs when the Linux/Windows packages succeeded and the macOS job
either succeeded or was cancelled (no runner); a macOS job that ran and failed still blocks. In that case the release notes say
there is no macOS package, and it is added later by re-running "Package (macOS)" or by building on a Mac with `scripts/release.sh`.

What was tried (VE-20): a probe job on `macos-latest`, `macos-15`, `macos-26` and `macos-15-intel` never got a runner either, and
`macos-14` is retired, so switching labels does not help; the cause looks account-level (check Settings > Billing). The release
script cross-compiles the arm64 app (`--target aarch64-apple-darwin`) and runs nothing on the host, so the macOS release job
could in principle use an Intel runner without changing the app; that is unproven and should be tried with a manual
`workflow_dispatch` run first. The tool caches in `release.yml` include `runner.arch` so an arm64 `cargo-packager` is never
restored on an Intel runner. Until a runner works, run `cargo test -p vellum-cli --test reference_hashes --profile fast` on
an arm64 Mac for changes that could move G-code.

## One-time repository setup (owner)

1. **Enable Actions** if needed: the fork has never run a workflow (0 runs). Settings > Actions > General.
2. Settings > Actions > General > Workflow permissions: tick **Allow GitHub Actions to create and approve pull requests**
   (needed by Release PR).
3. Optional secret `RELEASE_TOKEN` (fine-grained token, contents + pull requests write on this repo). Pull requests
   opened with the default token do not start CI; with the secret they do. Without it the release PR has no checks, so it
   cannot be merged while branch protection requires `CI passed` (set the secret first, or merge as an admin).
4. **Branch protection** on `main`: require a pull request and the `CI passed` check. Not changed by us.

## Caveats

- Written and parsed (YAML) but **not yet run on GitHub**; the first run will likely need small fixes, especially the
  Windows/Linux packaging job (apt packages, `cargo-xwin`, Docker AppImage build) and runner time.
- `release.yml` triggers on the merge itself and does not wait for the merge's own CI run; branch protection on
  `main` is what guarantees the code was tested.

## Signing in CI (VE-97)

The **Release** workflow has a `sign` job between the build jobs and `publish`:

1. It runs in the GitHub environment **`release`**, which holds two secrets, `UPDATE_SIGNING_KEY` (the
   contents of the main minisign key file) and `UPDATE_SIGNING_KEY_PASSWORD`. The environment is limited to
   the `main` branch and needs the owner's approval, so no branch or pull request can read them. The offline
   backup key is **not** in GitHub.
2. It runs `scripts/ci-sign-release.sh`: signs each update package (`.app.tar.gz`, `-setup.exe`, `.AppImage`,
   any subset), refuses a signature whose key ID is not on the list in `update-key.pub`, and writes `latest.json`
   (`scripts/update-manifest.py`). Tests: `python3 -I scripts/tests/test_ci_sign_release.py` (needs cargo-packager).
3. `publish` attaches the packages, the `.sig` files and `latest.json` to the pre-release and starts the **Website**
   workflow, which copies `latest.json` from the newest release into `site/updates/alpha/` and deploys it to
   `https://vellumslice.app/updates/alpha/latest.json`. Nothing is committed to `main`.

Without a macOS runner the release goes out with Linux and Windows only, and the manifest has no macOS entry, so
macOS builds do not update in the app until the macOS package is attached. The **Package macOS** workflow (Actions >
Package macOS > Run workflow, input: the version) does that whenever a runner is free: it builds the package from the
release's tag, signs it in the `release` environment (with your approval), attaches it, rewrites `latest.json` and
starts the website deploy. It refuses a release that already has a macOS package. Both macOS jobs use the Intel runner
`macos-15-intel`, a different queue from the arm64 runners that often have nothing free for this repository;
`scripts/release.sh` builds for `aarch64-apple-darwin` on either host and never runs the binary, so the package is the
same. GitHub has said Intel macOS runners are going away (believed 2027): move the label when that happens. The macOS
*tests* still need arm64 (their reference hashes), so they stay on `macos-latest` and are still skipped when it never starts.

If the CI key could be exposed: follow "Lost or leaked main key" in [docs/release.md](../release.md) (sign one
release with the backup key that lists a new main key), then replace the two secrets.

If the sign job fails, read its log: it prints what it can tell without showing a secret (the key file's size and
header, and whether the password has whitespace around it) and cargo-packager's own reason, for example `Wrong
password for that key`. The usual causes are a password typed into the secret with a trailing space or newline, a
key pasted with extra lines, or the password in the secret not being the one the key was made with. Check the pair
on your Mac first: `cargo packager signer sign --private-key ~/.vellum-release/vellum-update.key <any file>`, type the
password from the password manager when asked. If that works, set the two secrets again (paste, do not retype). After
fixing them, run the Release workflow by hand (Actions > Release > Run workflow on `main`): it publishes the version
that has no release yet. Turn off "Enable debug logging" when re-running; it only makes the log long.

Setup the owner does once: create the `release` environment (Settings > Environments) with deployment branches
limited to `main` and yourself as required reviewer, then add the two secrets to it. Never paste the key into an
issue, a PR, a log or a chat.
