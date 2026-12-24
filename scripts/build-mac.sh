#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
python3 scripts/prepare.py
export CARGO_HOME="${CARGO_HOME:-$PWD/target/cargo}"
cargo build --locked --release
plugin_name="ImportExport-PhotoCraft"
out="$PWD/dist/$plugin_name"
bundle="$out/$plugin_name.bundle"
bin="$bundle/Contents/MacOS"
mkdir -p "$bin" "$out/Notices" "$out/samples"
cp samples/*.pcraft "$out/samples/"
cp "illustrator/$plugin_name.jsx" "illustrator/$plugin_name.jsxinc" "$out/"
cp bridge/Info.plist "$bundle/Contents/"
rustc --crate-type cdylib --edition 2024 -O bridge/lib.rs -o "$bin/$plugin_name"
cp target/release/pcraft-engine "$bin/pcraft-engine"
codesign --force -s - "$bin/pcraft-engine"
codesign --force -s - "$bundle"
codesign --verify --strict --deep "$bundle"
for dep in photocraft libs; do
    for name in LICENSE-MIT NOTICE; do
        cp ".vendor/$dep/$name" "$out/Notices/$dep-$name.txt"
    done
done
if test -f README.md; then cp README.md "$out/"; fi
ditto -c -k --keepParent "$out" "$PWD/dist/$plugin_name-macOS-$(uname -m).zip"
