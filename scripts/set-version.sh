#!/usr/bin/env bash
# Set the version of the whole project (both crates share it).
#
#   scripts/set-version.sh 0.2.0        # or: mise run version -- 0.2.0
#   scripts/set-version.sh 0.2.0-rc.1   # a test version (becomes a GitHub pre-release)
#
# Versions follow Semantic Versioning (https://semver.org): MAJOR.MINOR.PATCH.
# The new version must be higher than the current one.
set -euo pipefail
cd "$(dirname "$0")/.."

new=${1:-}
new=${new#v}
semver='^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?$'
if ! [[ "$new" =~ $semver ]]; then
  echo "usage: scripts/set-version.sh <MAJOR.MINOR.PATCH[-pre]>, e.g. 0.2.0 or 0.2.0-rc.1" >&2
  exit 1
fi
old=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)
# sort -V orders 0.2.0-rc.1 after 0.2.0, so compare the MAJOR.MINOR.PATCH parts only,
# and allow the same numbers only when moving from a test version to its release.
older=$(printf '%s\n%s\n' "${old%%-*}" "${new%%-*}" | sort -V | head -n1)
if [ "$new" = "$old" ] || [ "$older" != "${old%%-*}" ] ||
  { [ "${old%%-*}" = "${new%%-*}" ] && [[ "$old" != *-* ]]; }; then
  echo "error: $new is not higher than the current version $old" >&2
  exit 1
fi
sed -i.bak "0,/^version = \"$old\"/s//version = \"$new\"/" Cargo.toml && rm Cargo.toml.bak
cargo update -q --workspace
echo "Version: $old -> $new"
echo "Next: commit, then tag and push:  git tag v$new && git push origin v$new"
