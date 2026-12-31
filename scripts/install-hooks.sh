#!/bin/sh
# Turns on the repository's git hooks (.githooks/): Windshift keys and Conventional Commits.
set -e
cd "$(git rev-parse --show-toplevel)"
git config core.hooksPath .githooks
echo "Git hooks on: commit-msg and pre-push now check the VE key (scripts/process_lint.py). Undo: git config --unset core.hooksPath"
