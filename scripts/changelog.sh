#!/usr/bin/env bash
# Print the release notes (Markdown) for one version, taken from CHANGELOG.md.
#
#   scripts/changelog.sh              # the "Unreleased" section: what the next release will say
#   scripts/changelog.sh v0.2.0       # the notes for version 0.2.0 (the release workflow uses this)
#
# CHANGELOG.md has one "## <version> - <date>" section per version, written for users.
# Fails if the section is missing or empty, so a release can't go out without notes.
# `mise run changelog` previews the notes before you tag.
set -euo pipefail
cd "$(dirname "$0")/.."

ref=${1:-}
repo_url=https://github.com/Abhishek-1804/chess-rs

if [ -z "$ref" ]; then
  heading="Unreleased"
else
  heading=${ref#v}
fi

# Lines after "## <heading>" (alone, or followed by " - date") up to the next "## " heading.
notes=$(awk -v h="$heading" '
  /^## / { if (found) exit; name = substr($0, 4); sub(/ - .*/, "", name); if (name == h) { found = 1; next } }
  found { print }
' CHANGELOG.md | sed -e '/./,$!d' | sed -e :a -e '/^\n*$/{$d;N;ba' -e '}')

if [ -z "$notes" ]; then
  if grep -qE "^## $heading( |$)" CHANGELOG.md; then
    echo "changelog.sh: the \"$heading\" section of CHANGELOG.md is empty; write what's new first" >&2
  else
    echo "changelog.sh: CHANGELOG.md has no \"## $heading\" section" >&2
  fi
  exit 1
fi

# GitHub release pages keep single line breaks, so join wrapped lines back together: a
# line continues the previous one unless it is blank, a heading or a new list item.
printf '%s\n' "$notes" | awk '
  function flush() { if (buf != "") print buf; buf = "" }
  /^[[:space:]]*$/ { flush(); print ""; next }
  /^(#|[-*+] |[0-9]+\. |\|)/ { flush(); buf = $0; next }
  { line = $0; sub(/^[[:space:]]+/, "", line); buf = (buf == "") ? line : buf " " line }
  END { flush() }
'

# For a released version, link the full list of code changes since the previous final release.
if [ -n "$ref" ] && git rev-parse -q --verify "refs/tags/$ref" >/dev/null; then
  case "$ref" in
    v*-*) prev=$(git describe --tags --abbrev=0 --match 'v*' "$ref^" 2>/dev/null || true) ;;
    *) prev=$(git describe --tags --abbrev=0 --match 'v*' --exclude 'v*-*' "$ref^" 2>/dev/null || true) ;;
  esac
  if [ -n "$prev" ]; then
    printf '\n**All code changes:** %s/compare/%s...%s\n' "$repo_url" "$prev" "$ref"
  fi
fi
