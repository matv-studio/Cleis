#!/bin/zsh
# Cleis: macOS build and disk image on the user's Intel iMac (D-188; same steps as the macos job
# of .github/workflows/release.yml, keep them in step).
# Usage: tools/local/mac-package.sh <intel|apple-silicon> <output dir>
# The servers (this Mac's and a NAS's) come from the Seamline version named in Cargo.toml
# (tools/seamline.py, D-257).
# Run from the repository copy, the commit checked out. Google secret (never in git):
# ~/Documents/MATV_LOCAL/_Outils/secrets/cleis.env (CLEIS_GOOGLE_CLIENT_SECRET=...).
set -euo pipefail
label=$1; out=$2
case $label in
  intel)         triple=x86_64-apple-darwin;  arch=x86_64; minimum=10.15; qarch=x86_64; dir=macos-x64 ;;
  apple-silicon) triple=aarch64-apple-darwin; arch=arm64;  minimum=11.0;  qarch=arm_64; dir=macos-arm64 ;;
  *) echo "unknown label: $label" >&2; exit 2 ;;
esac
secrets=~/Documents/MATV_LOCAL/_Outils/secrets/cleis.env
if [ -f "$secrets" ]; then set -a; source "$secrets"; set +a; else echo "WARNING: no $secrets (Google sign-in unavailable in this build)" >&2; fi

ver=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
sha=$(git rev-parse --short=7 HEAD)
name="Cleis-$ver-$sha-macos-$label"
echo "== $name ($triple, macOS $minimum+)"

CARGO_INCREMENTAL=0 MACOSX_DEPLOYMENT_TARGET=$minimum caffeinate -i \
  cargo build --release -p cleis-app --locked --target $triple
rel=target/$triple/release
seam=$(mktemp -d)/seamline
python3 tools/seamline.py fetch "$seam"
for b in "$rel/cleis" "$seam/$dir/seamline-server"; do
  got=$(lipo -archs "$b")
  [ "$got" = "$arch" ] || { echo "$b is $got, expected $arch" >&2; exit 1; }
done

stage=$(mktemp -d)/stage
app=$stage/Cleis.app
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/server"
cp "$rel/cleis" "$app/Contents/MacOS/Cleis"
install -m 755 "$seam/$dir/seamline-server" "$app/Contents/MacOS/seamline-server"
sed -e "s/@VERSION@/$ver/g" -e "s/@MINIMUM@/$minimum/g" packaging/macos/Info.plist > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
printf 'APPL????' > "$app/Contents/PkgInfo"
cp packaging/macos/Cleis.icns "$app/Contents/Resources/"
# The servers of a NAS or of another machine (mockup 60b: a Mac's too).
for f in "$seam/server"/*; do install -m 755 "$f" "$app/Contents/Resources/server/"; done
cp README.md THIRD_PARTY.md crates/cleis-app/assets/fonts/OFL.txt "$app/Contents/Resources/"
cp "$seam/SERVER.md" "$app/Contents/Resources/SERVER.md"
python3 tools/licenses.py -o "$app/Contents/Resources/THIRD_PARTY_LICENSES.txt" --target $triple cleis-app
codesign --force --sign - --timestamp=none "$app/Contents/MacOS/seamline-server"
for f in "$app/Contents/Resources/server"/seamline-server-macos-*; do codesign --force --sign - --timestamp=none "$f"; done
codesign --force --sign - --timestamp=none "$app"
codesign --verify --strict --verbose=2 "$app"

cat > "$stage/Privacy & Security.webloc" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>URL</key><string>x-apple.systempreferences:com.apple.preference.security?General</string></dict></plist>
PLIST
plutil -lint "$stage/Privacy & Security.webloc"
tiffutil -cathidpicheck packaging/macos/dmg-background.png packaging/macos/dmg-background@2x.png -out "$stage/../bg.tiff"

venv=~/Documents/MATV_LOCAL/_Outils/python/dmgbuild
# The Command Line Tools' Python (3.9) is too old for dmgbuild 1.6.7: Python 3.12 from uv (_Outils).
[ -x "$venv/bin/dmgbuild" ] || { uv venv -q --python 3.12 "$venv"; uv pip install -q --python "$venv/bin/python" dmgbuild==1.6.7; }
mkdir -p "$out"; rm -f "$out/$name.dmg"
for i in 1 2 3 4 5; do
  if "$venv/bin/dmgbuild" -s packaging/macos/dmg_settings.py -D app="$app" \
    -D "pane=$stage/Privacy & Security.webloc" -D background="$stage/../bg.tiff" "Cleis $ver" "$out/$name.dmg"; then break; fi
  [ "$i" = 5 ] && exit 1; sleep $((i * 5))
done
hdiutil verify "$out/$name.dmg"
mnt=$(mktemp -d)
hdiutil attach -nobrowse -readonly -mountpoint "$mnt" "$out/$name.dmg"
codesign --verify --strict --verbose=2 "$mnt/Cleis.app"
test -x "$mnt/Cleis.app/Contents/Resources/server/seamline-server-x86_64"
test -f "$mnt/Privacy & Security.webloc" && test -f "$mnt/.DS_Store" && test -L "$mnt/Applications"
for i in 1 2 3 4 5; do hdiutil detach "$mnt" && break; sleep $((i * 3)); done
shasum -a 256 "$out/$name.dmg"
echo "== OK $out/$name.dmg"
