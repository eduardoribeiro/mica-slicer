# Git, commits and pull requests

- Remotes: `origin` is the fork (push here). `upstream` (steenfeldt) and `bambu-mica` are fetch-only: pushing is disabled.
  Never target a PR at them. `gh pr create --repo eduardoribeiro/mica-slicer --base main`.
- Branch per piece of work (`phase-2-…`, `fix-…`, `ci-…`). Never commit straight to `main`.
- Commit or push only when the user asks. Do not commit `.env`, keys, `dist/`, `out/`, `target/`, `upstream/`.
- Commit messages: a short imperative subject, a body that says why. End with the attribution line the harness gives
  (`Co-Authored-By: …`). PR bodies end with the attribution line too.
- A PR says what changed, what was tested (and what was not), and what the reviewer should look at. Keep PRs to one
  topic; a fix that other PRs need goes in its own small PR so the others can rebase onto it.
- Rebasing your own unmerged PR branches is fine (`--force-with-lease`). Never force-push `main`.
- `docs/fork/` is updated in the same PR as the work it describes (phase tracker box, decisions-log row).
- Wait for `CI passed`. If macOS "was not acquired by Runner of type hosted", that is GitHub capacity, not a code
  failure: re-run the job. Read real failures from the logs before changing code (see the CI triage workflow).
