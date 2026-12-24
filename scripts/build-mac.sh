#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
python3 scripts/prepare.py
export CARGO_HOME="${CARGO_HOME:-$PWD/target/cargo}"
cargo build --locked --release
out="$PWD/dist/ImportExport-PhotoCraft"
bundle="$out/ImportExport-PhotoCraft.bundle"
bin="$bundle/Contents/MacOS"
mkdir -p "$bin" "$out/Notices"
cp photoshop/ImportExport-PhotoCraft.jsx photoshop/ImportExport-PhotoCraft.jsxinc "$out/"
cp bridge/Info.plist "$bundle/Contents/"
rustc --crate-type cdylib --edition 2024 -O bridge/lib.rs -o "$bin/ImportExport-PhotoCraft"
cp target/release/importexport-photocraft-engine "$bin/importexport-photocraft-engine"
codesign --force -s - "$bin/importexport-photocraft-engine"
codesign --force -s - "$bundle"
codesign --verify --strict --deep "$bundle"
for dep in photocraft libs; do
    for name in LICENSE-MIT NOTICE; do
        cp ".vendor/$dep/$name" "$out/Notices/$dep-$name.txt"
    done
done
cp .vendor/photocraft/crates/algo/data/LICENSE-libfacedetection.txt .vendor/photocraft/assets/fonts/OFL*.txt .vendor/photocraft/assets/dict/LICENSE*.txt "$out/Notices/"
if test -f README.md; then cp README.md "$out/"; fi
if test -f samples/Orbit.pcraft; then cp samples/Orbit.pcraft "$out/"; fi
ditto -c -k --keepParent "$out" "$PWD/dist/ImportExport-PhotoCraft-macOS-$(uname -m).zip"
