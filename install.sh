#!/bin/sh
# Install chess-rs and chess-cli on Linux or macOS, from the latest GitHub release:
#
#   curl -fsSL https://raw.githubusercontent.com/Abhishek-1804/chess-rs/main/install.sh | sh
#
# For you only, no sudo. Run it again to update; your games and settings stay.
#   Linux: chess-rs and chess-cli in ~/.local/bin, plus an app-menu entry and icon.
#   macOS: chess-rs.app in /Applications (or ~/Applications), chess-cli in ~/.local/bin.
# Every download is checked against the release's SHA256SUMS before anything is installed.
#
# Options (environment variables):
#   CHESS_RS_VERSION=0.2.0        install that version instead of the latest
#   CHESS_RS_RELEASE_URL=<url>    where the release files are (a mirror, or file:// for testing)
set -eu

repo=Abhishek-1804/chess-rs

say() { printf '%s\n' "$*"; }
fail() {
  printf 'chess-rs install: %s\n' "$*" >&2
  exit 1
}

if [ -n "${CHESS_RS_RELEASE_URL:-}" ]; then
  base=${CHESS_RS_RELEASE_URL%/}
elif [ -n "${CHESS_RS_VERSION:-}" ]; then
  base="https://github.com/$repo/releases/download/v${CHESS_RS_VERSION#v}"
else
  base="https://github.com/$repo/releases/latest/download"
fi

fetch() { # url file
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL --retry 3 -o "$2" "$1"
  elif command -v wget >/dev/null 2>&1; then
    wget -q -O "$2" "$1"
  else
    fail "needs curl or wget to download"
  fi
}

sha256() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d ' ' -f 1
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | cut -d ' ' -f 1
  else
    fail "needs sha256sum or shasum to check the download"
  fi
}

# Everything happens in main, called on the last line: a download cut short does nothing.
main() {
  os=$(uname -s)
  arch=$(uname -m)
  case "$os" in
    Linux)
      case "$arch" in
        x86_64 | amd64) want=linux-x86_64.tar.gz ;;
        aarch64 | arm64) want=linux-aarch64.tar.gz ;;
        *) fail "there is no download for Linux on $arch (x86-64 and ARM64 only)" ;;
      esac
      ;;
    Darwin) want=macos-universal.dmg ;;
    *) fail "this installer is for Linux and macOS. On Windows, run in PowerShell:
    irm https://raw.githubusercontent.com/$repo/main/install.ps1 | iex" ;;
  esac

  tmp=$(mktemp -d)
  mnt=""
  cleanup() {
    if [ -n "$mnt" ]; then hdiutil detach -quiet "$mnt" 2>/dev/null || true; fi
    rm -rf "$tmp"
  }
  trap cleanup EXIT
  trap 'exit 1' INT TERM

  # SHA256SUMS lists every file of the release with its checksum.
  fetch "$base/SHA256SUMS" "$tmp/SHA256SUMS" ||
    fail "could not download the list of files ($base/SHA256SUMS). Check your internet connection${CHESS_RS_VERSION:+, and that version $CHESS_RS_VERSION exists}."
  line=$(grep -E "^[0-9a-f]{64} [ *]?chess-rs-[^ /]*-$want\$" "$tmp/SHA256SUMS" | head -n 1 || true)
  [ -n "$line" ] || fail "this release has no $want download"
  expected=${line%% *}
  file=${line##* }
  file=${file#\*}

  say "Downloading $file..."
  fetch "$base/$file" "$tmp/$file" || fail "could not download $base/$file"
  actual=$(sha256 "$tmp/$file")
  [ "$actual" = "$expected" ] || fail "$file is damaged or not the published file (checksum mismatch); nothing was installed"

  bin="$HOME/.local/bin"
  case "$os" in
    Linux)
      tar -xzf "$tmp/$file" -C "$tmp"
      bash "$tmp/${file%.tar.gz}/install.sh"
      ;;
    Darwin)
      mnt="$tmp/mnt"
      mkdir -p "$mnt"
      hdiutil attach -nobrowse -readonly -quiet -mountpoint "$mnt" "$tmp/$file" || fail "could not open $file"
      apps=/Applications
      [ -w "$apps" ] || apps="$HOME/Applications"
      mkdir -p "$apps" "$bin"
      rm -rf "$apps/chess-rs.app"
      cp -R "$mnt/chess-rs.app" "$apps/"
      cp "$mnt/chess-cli" "$bin/chess-cli"
      chmod 755 "$bin/chess-cli"
      say "Installed $apps/chess-rs.app and $bin/chess-cli."
      say "Start chess-rs from Launchpad or Applications."
      case ":$PATH:" in *":$bin:"*) ;; *) say "(Add $bin to your PATH to run chess-cli by name.)" ;; esac
      ;;
  esac
  say "To remove it later: in chess-rs, About chess-rs > Uninstall, or run: $bin/chess-cli uninstall --yes"
}

main
