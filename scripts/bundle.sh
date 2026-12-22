#!/bin/bash
# 릴리스 빌드 → dist/TachoMac.app 생성 → 서명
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
echo "완료: $app (서명: ${identity:-ad-hoc})"
