#!/usr/bin/env bash
# Print the changelog (Markdown) for one release, built from the commit messages
# since the previous version tag.
#
#   scripts/changelog.sh [<ref>]     # default HEAD: "what would the next release say?"
#   scripts/changelog.sh v0.2.0      # the notes for an existing tag
#
# Each commit's subject becomes a heading and its body (the bullet list) the details;
# Co-Authored-By and other trailers are dropped. The release workflow uses this as the
# GitHub release notes, and `mise run changelog` previews it before you tag.
set -euo pipefail

ref=${1:-HEAD}
repo_url=https://github.com/Abhishek-1804/chess-rs
# The newest version tag strictly before $ref (none for the first release). A final
# release (v1.2.0) lists everything since the previous final release, skipping
# pre-releases (v1.2.0-rc.1); a pre-release lists what changed since any earlier tag.
case "$ref" in
  v*-*) prev=$(git describe --tags --abbrev=0 --match 'v*' "$ref^" 2>/dev/null || true) ;;
  *) prev=$(git describe --tags --abbrev=0 --match 'v*' --exclude 'v*-*' "$ref^" 2>/dev/null || true) ;;
esac
range=${prev:+$prev..}$ref

if [ -n "$prev" ]; then
  echo "## Changes since $prev"
else
  echo "## Changes"
fi
echo

count=0
while IFS= read -r -d $'\x1e' entry; do
  entry=${entry#$'\n'}
  [ -z "$entry" ] && continue
  subject=${entry%%$'\n'*}
  body=${entry#"$subject"}
  echo "### $subject"
  printf '%s\n' "$body" | sed -E '/^(Co-Authored-By|Signed-off-by|Reviewed-by):/Id' | sed -e '/./,$!d' | sed -e :a -e '/^\n*$/{$d;N;ba' -e '}'
  echo
  count=$((count + 1))
done < <(git log --no-merges --format='%s%n%b%x1e' "$range")

[ "$count" -eq 0 ] && echo "_No changes._" && echo
if [ -n "$prev" ] && [ "$ref" != HEAD ]; then
  echo "**Full diff:** $repo_url/compare/$prev...$ref"
fi
