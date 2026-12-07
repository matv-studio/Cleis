#!/bin/bash
# Cleis: Linux servers (static musl, x86_64 and arm64), QNAP packages and the server archive, built in
# the user's WSL (Ubuntu 22.04, D-188). Same steps as the server-linux and server-qnap jobs of
# .github/workflows/release.yml: keep them in step. arm64 is cross-built with cargo-zigbuild.
# Usage: tools/local/linux-build.sh <commit> <output dir>   (output: a Windows path under /mnt/c is fine)
#        tools/local/linux-build.sh archive <commit> <output dir> <Windows server dir> [<macOS servers dir>]
#   The first builds the servers and QNAP packages and lays the server archive out in
#   ~/build/archive; the second (after the Windows build) adds windows-x64 and zips it.
# Repository copy and build cache: ~/build/cleis inside WSL (never cleaned here).
set -euo pipefail
if [ "$1" = archive ]; then
  sha=$2; out=$3; win=$4
  d=$(ls -d "$HOME/build/archive/Cleis-Server-"*"-${sha:0:7}")
  name=$(basename "$d")
  rm -rf "$d/windows-x64"
  mkdir -p "$d/windows-x64"
  install -m 755 "$win/cleis-server.exe" "$d/windows-x64/cleis-server.exe"
  install -m 644 "$win/THIRD_PARTY_LICENSES.txt" "$d/windows-x64/THIRD_PARTY_LICENSES.txt"
  # 04/12/2026 (mockup 60b): the macOS servers built on the iMac (macos-x64, macos-arm64).
  if [ -n "${5:-}" ]; then
    for m in macos-x64 macos-arm64; do
      [ -f "$5/$m/cleis-server" ] || { echo "missing $5/$m/cleis-server" >&2; exit 1; }
      rm -rf "$d/$m"; mkdir -p "$d/$m"
      install -m 755 "$5/$m/cleis-server" "$d/$m/cleis-server"
    done
  fi
  rm -f "$HOME/build/archive/$name.zip"
  (cd "$HOME/build/archive" && zip -qry "$name.zip" "$name")
  mkdir -p "$out/dist"
  cp "$HOME/build/archive/$name.zip" "$out/dist/"
  unzip -l "$out/dist/$name.zip" | grep -E "cleis-server|qpkg"
  echo "== OK server archive"
  exit 0
fi
sha=$1; out=$2
. "$HOME/.cargo/env"
repo=$HOME/build/cleis
[ -d "$repo/.git" ] || git clone --quiet https://github.com/matv-studio/Cleis.git "$repo"
cd "$repo"
git fetch --quiet --force --tags origin
git checkout --quiet --force "$sha"
git log -1 --format='%h %s'
ver=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
short=$(git rev-parse --short=7 HEAD)
export CARGO_INCREMENTAL=0 CARGO_TERM_COLOR=never
# cargo's count ("Building [...] N/M") in the log, for the window of watch.ps1 (07/12/2026).
export CARGO_TERM_PROGRESS_WHEN=always CARGO_TERM_PROGRESS_WIDTH=100

echo "== server x86_64 (musl)"
cargo build --release -p cleis-server --locked --target x86_64-unknown-linux-musl
echo "== server arm64 (musl, zig)"
cargo zigbuild --release -p cleis-server --locked --target aarch64-unknown-linux-musl
work=$(mktemp -d)
mkdir -p "$work/bin"
install -m 755 target/x86_64-unknown-linux-musl/release/cleis-server "$work/bin/cleis-server-x86_64"
install -m 755 target/aarch64-unknown-linux-musl/release/cleis-server "$work/bin/cleis-server-arm_64"
file "$work/bin/"*

echo "== QNAP packages"
rm -f dist/*.qpkg
PATH="$PATH:/usr/share/QDK/bin" packaging/qnap/build.sh "$ver" \
  x86_64="$work/bin/cleis-server-x86_64" arm_64="$work/bin/cleis-server-arm_64"
python3 tools/licenses.py -o "$work/THIRD_PARTY_LICENSES.txt" --target x86_64-unknown-linux-musl cleis-server

echo "== server archive (laid out; zipped after the Windows build)"
name="Cleis-Server-$ver-$short"
rm -rf "$HOME/build/archive"
d="$HOME/build/archive/$name"
mkdir -p "$d/linux-x64" "$d/linux-arm64" "$d/qnap"
install -m 755 "$work/bin/cleis-server-x86_64" "$d/linux-x64/cleis-server"
install -m 755 "$work/bin/cleis-server-arm_64" "$d/linux-arm64/cleis-server"
cp dist/*.qpkg "$d/qnap/"
cp deploy/README.md "$d/README.md"
cp -r deploy "$d/deploy"
cp THIRD_PARTY.md "$work/THIRD_PARTY_LICENSES.txt" "$d/"

mkdir -p "$out/server"
cp "$work/bin/"* dist/*.qpkg "$out/server/"
ls -la "$out/server"
echo "== OK Linux"
