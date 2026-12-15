#!/bin/bash
# Prepares the iMac for an iOS build (request of 15/12/2026, 12:52 and 12:57): checks Xcode,
# adds the Rust targets for the iPhone and its simulator. Needs no sudo (the session has none).
# What it cannot do, and says so: install Xcode (App Store, the user's Apple ID), accept the
# Xcode licence (`sudo xcodebuild -license accept`, by the user), sign a build (an Apple ID added
# in Xcode > Settings > Accounts; free: builds on the user's own iPhone, valid 7 days; the Apple
# Developer Program costs 99 USD a year: not without the user's agreement).
# Usage: setup-ios.sh [--check]   (--check: says what is missing, installs nothing)
set -u
check=0
[ "${1:-}" = "--check" ] && check=1
missing=0
say() { printf '== %s\n' "$*"; }

# 1. Xcode itself (not only the Command Line Tools: the iOS SDK and the simulators come with it).
if [ -d /Applications/Xcode.app ]; then
  say "Xcode: $(/usr/bin/xcodebuild -version 2>/dev/null | head -1)"
  if [ "$(xcode-select -p 2>/dev/null)" != "/Applications/Xcode.app/Contents/Developer" ]; then
    say "xcode-select points at $(xcode-select -p 2>/dev/null): to change, by the user:"
    echo "   sudo xcode-select -s /Applications/Xcode.app/Contents/Developer"
    missing=1
  fi
  if ! /usr/bin/xcodebuild -checkFirstLaunchStatus >/dev/null 2>&1; then
    say "Xcode's first launch (licence, components) is not done: by the user:"
    echo "   sudo xcodebuild -license accept && sudo xcodebuild -runFirstLaunch"
    missing=1
  fi
  if ! xcrun --sdk iphoneos --show-sdk-path >/dev/null 2>&1; then
    say "The iOS SDK is missing: Xcode > Settings > Components > iOS."
    missing=1
  fi
else
  say "Xcode is not installed: App Store > Xcode (free, about 15 GB), with the user's Apple ID."
  missing=1
fi

# 2. Rust targets: the iPhone, and the simulator of an Apple-silicon Mac (and of an Intel one).
targets="aarch64-apple-ios aarch64-apple-ios-sim"
[ "$(uname -m)" = "x86_64" ] && targets="$targets x86_64-apple-ios"
if command -v rustup >/dev/null 2>&1; then
  have=$(rustup target list --installed)
  for t in $targets; do
    if echo "$have" | grep -qx "$t"; then
      say "Rust target $t: there"
    elif [ $check = 1 ]; then
      say "Rust target $t: missing"; missing=1
    else
      say "Rust target $t"; rustup target add "$t" || missing=1
    fi
  done
else
  say "rustup is missing (https://rustup.rs)"; missing=1
fi

# 3. Signing: an Apple ID in Xcode, the iPhone plugged in once and trusted.
if security find-identity -v -p codesigning 2>/dev/null | grep -q "Apple Development"; then
  say "Signing identity: $(security find-identity -v -p codesigning | grep 'Apple Development' | head -1 | sed 's/^ *[0-9]*) [0-9A-F]* //')"
else
  say "No signing identity yet: Xcode > Settings > Accounts > + Apple ID (free account: 7-day builds)."
  missing=1
fi

[ $missing = 0 ] && say "Ready for an iOS build." || say "Something above is still to do."
exit $missing
