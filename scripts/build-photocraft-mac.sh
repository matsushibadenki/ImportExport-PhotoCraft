#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
python3 scripts/prepare.py --desktop

workspace="$PWD/target/photocraft-desktop"
source_dir="$workspace/source"
export CARGO_HOME="${CARGO_HOME:-$PWD/target/cargo}"
export CARGO_TARGET_DIR="$workspace/build"
export CARGO_PROFILE_DEV_DEBUG=0
export CARGO_PROFILE_DEV_OPT_LEVEL="${CARGO_PROFILE_DEV_OPT_LEVEL:-0}"
export CARGO_INCREMENTAL=0
export CRAFT_I18N_DIR="$workspace/craft-i18n"
export CRAFT_I18N_REQUIRED=1
cargo build --locked -p photocraft --bin photocraft --manifest-path "$source_dir/Cargo.toml"

app="$PWD/dist/PhotoCraft Linked Contents.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$CARGO_TARGET_DIR/debug/photocraft" "$app/Contents/MacOS/PhotoCraft"
cp "$source_dir/assets/app-icon/photocraft.icns" "$app/Contents/Resources/PhotoCraft.icns"
cp "$source_dir/"{LICENSE-MIT,LICENSE-APACHE,NOTICE,ATTRIBUTION.md} "$app/Contents/Resources/"
cp "$CRAFT_I18N_DIR/LICENSE-MIT" "$app/Contents/Resources/craft-i18n-LICENSE-MIT"
cp "$CRAFT_I18N_DIR/LICENSE-APACHE" "$app/Contents/Resources/craft-i18n-LICENSE-APACHE"
python3 - "$source_dir" "$app" <<'PY'
import plistlib
import sys
from pathlib import Path

source, app = map(Path, sys.argv[1:])
template = (source / "packaging/macos/Info.plist.in").read_text()
info = plistlib.loads(template.replace("@VERSION@", "0.24.6+linked-contents")
                      .replace("@SHORT_VERSION@", "0.24.6").replace("@BUILD_SHA@", "f1707fe-linked-contents").encode())
for key in ("CFBundleDocumentTypes", "UTExportedTypeDeclarations", "UTImportedTypeDeclarations", "CFBundleURLTypes"):
    info.pop(key, None)
info.update(CFBundleIdentifier="local.importexport.photocraft-linked-contents",
            CFBundleName="PhotoCraft Linked Contents", CFBundleDisplayName="PhotoCraft Linked Contents")
(app / "Contents/Info.plist").write_bytes(plistlib.dumps(info))
PY
plutil -lint "$app/Contents/Info.plist"
/usr/bin/xattr -cr "$app"
codesign --force -s - "$app"
codesign --verify --strict --deep "$app"
ditto -c -k --keepParent "$app" "$PWD/dist/PhotoCraft-Linked-Contents-macOS-$(uname -m).zip"
