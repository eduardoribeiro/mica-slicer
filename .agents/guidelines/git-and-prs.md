# Git, commits and pull requests

- Remotes: `origin` is the fork (push here). `upstream` (steenfeldt) and `bambu-mica` are fetch-only: pushing is disabled.
  Never target a PR at them. `gh pr create --repo eduardoribeiro/mica-slicer --base main`.
- Every change starts from a Windshift Story or Task (workspace `VE`). Branch `type/VE-n-short-slug` (for example
  `feat/VE-33-slot-preselection`); commit subjects and PR titles are Conventional Commits with the key
  (`feat(inventory): pre-select spools by slot (VE-33)`). Types: feat, fix, docs, refactor, test, ci, chore, perf.
  Never commit straight to `main`. (Automatic enforcement is story VE-16; follow the rule before it lands.)
- Windshift status follows the work: **In Progress** when you start, **Done when the PR is merged** (not when it is
  opened). Record untested platforms on the story.
- Commit or push only when the user asks. Do not commit `.env`, keys, `dist/`, `out/`, `target/`, `upstream/`.
- Commit messages: a short imperative subject, a body that says why. End with the attribution line the harness gives
  (`Co-Authored-By: …`). PR bodies end with the attribution line too.
- A PR says what changed, what was tested (and what was not), and what the reviewer should look at. Keep PRs to one
  topic; a fix that other PRs need goes in its own small PR so the others can rebase onto it.
- A branch that depends on an unmerged PR is stacked: base the PR on that PR's branch; GitHub retargets it to `main`
  when the first merges. Say so in the PR body.
- Rebasing your own unmerged PR branches is fine (`--force-with-lease`). Never force-push `main`.
- `docs/fork/` is updated in the same PR as the work it describes (phase tracker box, decisions-log row).
- Wait for `CI passed`. If macOS "was not acquired by Runner of type hosted", that is GitHub capacity, not a code
  failure: re-run the job. Read real failures from the logs before changing code (see the CI triage workflow).
