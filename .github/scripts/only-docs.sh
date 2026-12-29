#!/usr/bin/env bash
# Says "true" if only documents changed between a commit and this one.
#
#   only-docs.sh <commit>
set -euo pipefail

# Without renames, or code moved into docs/ would show only its new name.
changed=$(git diff --name-only --no-renames "$1" HEAD)
if [ -n "$changed" ] && ! grep -qvE '^docs/|\.md$' <<<"$changed"; then
  echo true
else
  echo false
fi
