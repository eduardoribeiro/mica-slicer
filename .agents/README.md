# .agents

Guidance for AI agents (and a useful read for people) working on this fork. The short, always-loaded rules are in
[`../AGENTS.md`](../AGENTS.md); this folder holds the detail.

| Folder | What |
|---|---|
| [`guidelines/`](guidelines/) | How we write code here: Rust conventions, testing, provenance, security, git and PRs |
| [`workflows/`](workflows/) | Step-by-step procedures: add a feature, port upstream logic, triage CI, cut a release |
| [`skills/`](skills/) | Self-contained skills (`SKILL.md` with frontmatter) an agent can load for a recurring task |

Claude Code reads skills from `.claude/skills/`, which is git-ignored upstream. To use these, symlink them locally:
`mkdir -p .claude && ln -s ../.agents/skills .claude/skills`.

Keep this folder short and true: when a rule here stops matching the repo (a command changes, a workflow is
replaced), fix it in the same PR. Project plans and decisions do **not** go here; they live in
[`../docs/fork/`](../docs/fork/README.md).
