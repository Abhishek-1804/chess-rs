#!/usr/bin/env bash
# Package already-built release binaries into a download for one platform.
#
#   scripts/package.sh <target> <bin-dir> <out-dir>
#
# <target>   a Rust target triple, or universal-apple-darwin for a macOS universal build
# <bin-dir>  folder holding chess-rs and chess-cli (chess-rs.exe/chess-cli.exe on Windows)
# <out-dir>  where the archive is written
#
# Produces, with <v> the workspace version:
#   Linux    chess-rs-<v>-linux-<arch>.tar.gz   binaries, .desktop file, icon, install.sh
# Each also has README.txt, LICENSE and THIRD-PARTY-LICENSES.txt (`mise run licenses`).
#   Windows  chess-rs-<v>-windows-x86_64.zip    chess-rs.exe, chess-cli.exe
#   macOS    chess-rs-<v>-macos-universal.dmg   chess-rs.app (+ chess-cli)
# Used by .github/workflows/release.yml and `mise run dist`.
set -euo pipefail

target=${1:?target}
bin_dir=${2:?bin-dir}
out_dir=${3:?out-dir}
root=$(cd "$(dirname "$0")/.." && pwd)
assets="$root/crates/gui/assets"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -n1)
mkdir -p "$out_dir"
out_dir=$(cd "$out_dir" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

readme() { # $1 = platform-specific "how to start" text
  cat <<EOF
chess-rs $version
=================

Chess on your own computer: play bots from about 1300 to 3000 Elo, review your
games with an engine, analyse positions, and play friends online with a short code.
No account, no browser, no server.

$1

Your saved games (small PGN text files) are kept in:
  Linux    ~/.local/share/chess-rs/games
  macOS    ~/Library/Application Support/chess-rs/games
  Windows  %APPDATA%\\chess-rs\\data\\games
(plus a small settings.json beside that folder, with your board options and clock).

To uninstall: in the app, open "About chess-rs" at the bottom of the side panel and
click "Uninstall chess-rs...". It shows what it will delete, then removes the app,
chess-cli and your games and settings (you can keep the games).

chess-cli is the command-line tool for scripts and AI agents (play, rules, review, analysis, JSON):
run "chess-cli help" in a terminal.

Updates: when a new version is out, the app shows a notice with a Download
button. Install it the same way; your games stay where they are. (The app asks
GitHub for the latest version number on start; --no-update-check turns that off.)

Source, documentation and issues: https://github.com/Abhishek-1804/chess-rs
Licensed under the MIT licence (see LICENSE). The open-source libraries built into it,
and their licences, are listed in THIRD-PARTY-LICENSES.txt.
EOF
}

case "$target" in
  *-linux-*)
    arch=${target%%-*}
    name="chess-rs-$version-linux-$arch"
    dir="$work/$name"
    mkdir -p "$dir"
    install -m755 "$bin_dir/chess-rs" "$bin_dir/chess-cli" "$dir/"
    install -m644 "$assets/icon.png" "$dir/chess-rs.png"
    install -m644 "$root/LICENSE" "$root/THIRD-PARTY-LICENSES.txt" "$dir/"
    cat >"$dir/chess-rs.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=chess-rs
GenericName=Chess
Comment=Play chess against bots, review games, play friends online
Exec=chess-rs
Icon=chess-rs
Terminal=false
Categories=Game;BoardGame;
Keywords=chess;
StartupWMClass=chess-rs
EOF
    cat >"$dir/install.sh" <<'EOF'
#!/usr/bin/env bash
# Install chess-rs for the current user (no sudo): binaries in ~/.local/bin, plus an
# app-launcher entry. Run with --uninstall to remove them again (your games are kept).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
bin="$HOME/.local/bin"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
icons="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/512x512/apps"
if [ "${1:-}" = "--uninstall" ]; then
  rm -f "$bin/chess-rs" "$bin/chess-cli" "$apps/chess-rs.desktop" "$icons/chess-rs.png"
  echo "chess-rs removed. Saved games are still in ~/.local/share/chess-rs."
  exit 0
fi
mkdir -p "$bin" "$apps" "$icons"
install -m755 "$here/chess-rs" "$here/chess-cli" "$bin/"
install -m644 "$here/chess-rs.png" "$icons/chess-rs.png"
sed "s|^Exec=.*|Exec=$bin/chess-rs|" "$here/chess-rs.desktop" >"$apps/chess-rs.desktop"
command -v update-desktop-database >/dev/null && update-desktop-database "$apps" 2>/dev/null || true
echo "Installed. Start chess-rs from your app launcher, or run: $bin/chess-rs"
case ":$PATH:" in *":$bin:"*) ;; *) echo "(Add $bin to your PATH to run chess-rs and chess-cli by name.)" ;; esac
EOF
    chmod 755 "$dir/install.sh"
    readme "Start: run ./chess-rs from this folder, or ./install.sh to add chess-rs to your
app launcher (./install.sh --uninstall removes it)." >"$dir/README.txt"
    tar -C "$work" -czf "$out_dir/$name.tar.gz" "$name"
    echo "$out_dir/$name.tar.gz"
    ;;

  *-windows-*)
    arch=${target%%-*}
    name="chess-rs-$version-windows-$arch"
    dir="$work/$name"
    mkdir -p "$dir"
    cp "$bin_dir/chess-rs.exe" "$bin_dir/chess-cli.exe" "$root/LICENSE" "$root/THIRD-PARTY-LICENSES.txt" "$dir/"
    readme "Start: double-click chess-rs.exe. Windows may say it \"protected your PC\" because
this download is not code-signed: click \"More info\", then \"Run anyway\"." |
      sed 's/$/\r/' >"$dir/README.txt"
    (cd "$work" && 7z a -tzip -bso0 "$out_dir/$name.zip" "$name")
    echo "$out_dir/$name.zip"
    ;;

  *-apple-darwin)
    arch=${target%%-*}
    name="chess-rs-$version-macos-$arch"
    stage="$work/$name"
    app="$stage/chess-rs.app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    cp "$bin_dir/chess-rs" "$app/Contents/MacOS/chess-rs"
    cp "$bin_dir/chess-cli" "$stage/chess-cli"
    cp "$root/LICENSE" "$root/THIRD-PARTY-LICENSES.txt" "$stage/"
    iconset="$work/chess-rs.iconset"
    mkdir -p "$iconset"
    for s in 16 32 128 256 512; do
      sips -z $s $s "$assets/icon.png" --out "$iconset/icon_${s}x${s}.png" >/dev/null
      d=$((s * 2))
      [ $d -le 512 ] && sips -z $d $d "$assets/icon.png" --out "$iconset/icon_${s}x${s}@2x.png" >/dev/null
    done
    iconutil -c icns "$iconset" -o "$app/Contents/Resources/chess-rs.icns"
    cat >"$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>chess-rs</string>
  <key>CFBundleDisplayName</key><string>chess-rs</string>
  <key>CFBundleIdentifier</key><string>io.github.abhishek-1804.chess-rs</string>
  <key>CFBundleExecutable</key><string>chess-rs</string>
  <key>CFBundleIconFile</key><string>chess-rs</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.board-games</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSLocalNetworkUsageDescription</key>
  <string>Online games connect directly to your opponent's computer when you are on the same network.</string>
</dict>
</plist>
EOF
    # Ad-hoc signature: required for Apple Silicon to run the binary at all. It is not
    # a Developer ID signature, so Gatekeeper still asks the user to confirm once.
    codesign --force --deep --sign - "$app"
    readme "Start: drag chess-rs.app to Applications and open it. The first time, macOS says it
cannot check the app for malicious software because this download is not notarised:
open System Settings > Privacy & Security, scroll down and click \"Open Anyway\"." >"$stage/README.txt"
    ln -s /Applications "$stage/Applications"
    hdiutil create -quiet -volname "chess-rs $version" -srcfolder "$stage" -ov -format UDZO "$out_dir/$name.dmg"
    echo "$out_dir/$name.dmg"
    ;;

  *)
    echo "package.sh: unsupported target '$target'" >&2
    exit 1
    ;;
esac
