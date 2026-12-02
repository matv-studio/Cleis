#!/bin/bash
# Cleis: Linux servers (static musl, x86_64 and arm64), QNAP packages and the server archive, built in
# the user's WSL (Ubuntu 22.04, D-188). Same steps as the server-linux and server-qnap jobs of
# .github/workflows/release.yml: keep them in step. arm64 is cross-built with cargo-zigbuild.
# Usage: tools/local/linux-build.sh <commit> <output dir>   (output: a Windows path under /mnt/c is fine)
# Repository copy and build cache: ~/build/cleis inside WSL (never cleaned here).
set -euo pipefail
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

echo "== server archive"
name="Cleis-Server-$ver-$short"
d="$work/out/$name"
mkdir -p "$d/linux-x64" "$d/linux-arm64" "$d/qnap"
install -m 755 "$work/bin/cleis-server-x86_64" "$d/linux-x64/cleis-server"
install -m 755 "$work/bin/cleis-server-arm_64" "$d/linux-arm64/cleis-server"
cp dist/*.qpkg "$d/qnap/"
cp deploy/README.md "$d/README.md"
cp -r deploy "$d/deploy"
cp THIRD_PARTY.md "$work/THIRD_PARTY_LICENSES.txt" "$d/"
(cd "$work/out" && zip -qry "$name.zip" "$name")

mkdir -p "$out/server" "$out/dist"
cp "$work/bin/"* dist/*.qpkg "$out/server/"
cp "$work/out/$name.zip" "$out/dist/"
ls -la "$out/server" "$out/dist/$name.zip"
echo "== OK Linux"
