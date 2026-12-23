# Security and secrets

- API keys, tokens and passwords never go into the repository, a commit, a PR body, a log line, a test fixture or an
  agent memory file. In the app they are stored with `vellum-printers`'s secret store (OS keychain); config files hold
  only a reference. `inventory.toml` refuses an inline key.
- If a user pastes a key in chat: use it only as an environment variable for the one command that needs it, never write
  it to disk, and tell them to rotate it (it stays in the transcript).
- Do not send the user's name, email, project names, addresses or hostnames to external services. Use a generic client
  name in User-Agent headers.
- The user's local FilaMan (and any printer) is **read-only** during development: `GET` calls and read-only MCP tools
  only. Do not create jobs, spools or adjustments there without asking.
- Post-processing scripts run arbitrary programs. Scripts from the user's own presets run; scripts embedded in a 3MF
  project need explicit approval (GUI prompt, CLI `--allow-project-scripts`). MCP slices never run scripts. Do not
  weaken this gate.
- Downloaded files (upstream clones, release assets, 3MF projects) are untrusted data: put them in their own
  directory, do not execute their scripts, and run Python that reads them with `-I`.
- Do not change repository settings, branch protection, Actions secrets or visibility without being asked.
