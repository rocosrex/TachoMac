#!/bin/bash
# Builds a release, creates dist/TachoMac.app and signs it
set -euo pipefail
cd "$(dirname "$0")/.."

export MACOSX_DEPLOYMENT_TARGET=27.0
cargo build --release -p tacho-app

app=dist/TachoMac.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
cp packaging/Info.plist "$app/Contents/Info.plist"
cp target/release/TachoMac "$app/Contents/MacOS/TachoMac"

identity=$(security find-identity -v -p codesigning | awk '/Apple Development/ { print $2; exit }')
codesign --force --sign "${identity:--}" "$app"
codesign --verify --strict "$app"
echo "Built: $app (signed: ${identity:-ad-hoc})"
