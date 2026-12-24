# Run in 64-bit Developer PowerShell with Rust MSVC and Python 3.
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    python scripts/prepare.py
    if ($LASTEXITCODE) { throw "Dependency preparation failed" }
    cargo build --release --locked
    if ($LASTEXITCODE) { throw "Engine build failed" }
    $pluginName = "ImportExport-PhotoCraft"
    $out = "dist/windows/$pluginName"
    New-Item -ItemType Directory -Path "$out/Notices" -Force | Out-Null
    rustc --edition 2024 --crate-type cdylib -O bridge/lib.rs -o "target/$pluginName.dll"
    if ($LASTEXITCODE) { throw "Bridge build failed" }
    Copy-Item "target/$pluginName.dll",target/release/importexport-photocraft-engine.exe,"photoshop/$pluginName.jsx","photoshop/$pluginName.jsxinc",README.md -Destination $out
    Copy-Item samples/Orbit.pcraft -Destination $out -Force
    Copy-Item .vendor/photocraft/crates/algo/data/LICENSE-libfacedetection.txt,.vendor/photocraft/assets/fonts/OFL*.txt,.vendor/photocraft/assets/dict/LICENSE*.txt -Destination "$out/Notices" -Force
    foreach ($dep in 'libs','photocraft') {
        foreach ($file in 'LICENSE-MIT','NOTICE') {
            Copy-Item ".vendor/$dep/$file" "$out/Notices/$dep-$file.txt"
        }
    }
    Compress-Archive -Path $out -DestinationPath "dist/$pluginName-windows.zip" -Force
} finally {
    Pop-Location
}
