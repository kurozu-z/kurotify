#!/usr/bin/env bash
set -euo pipefail
gh release view --json tagName,assets | python3 scripts/update-downloads.py
if ! git diff --quiet -- README.md README_RU.md docs/index.html; then
  git config user.name 'github-actions[bot]'
  git config user.email '41898282+github-actions[bot]@users.noreply.github.com'
  git commit -m "docs: refresh release downloads" -- README.md README_RU.md docs/index.html
  # The release is out by now, whether or not this gets past the rules of the branch.
  git push origin HEAD || echo "::warning::The README links have to be changed in a pull request"
fi
