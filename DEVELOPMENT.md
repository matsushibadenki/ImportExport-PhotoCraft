# ImportExport-PhotoCraft development

ExtendScript handles the Illustrator document and file dialogs. The native ExternalObject library locates its sibling Rust executable using dladdr on macOS and GetModuleHandleExW on Windows. The library starts the engine directly without a shell. Each job has its own temporary directory, removed by the host after images have been embedded. Metadata uses percent-encoded UTF-8 fields over stdin/stdout. No network service runs.

## Build and verification

Use 64-bit Rust 1.95 or newer, Python 3, curl and tar. A Mac needs Xcode Command Line Tools. Run from the source root.

```sh
./scripts/build-mac.sh
export CARGO_HOME="$PWD/target/cargo"
cargo test --release --locked
cargo clippy --release --all-targets --locked --no-deps -- -D warnings
python3 tests/bridge.py
```

Run tests/illustrator.jsx from Illustrator via Other Script after running the Rust tests. The script creates and closes only its test documents. It writes into target/ai-<timestamp> and uses HiraginoSans-W4. Run `python3 tests/verify_artwork.py` with Pillow to compare the rendered files. The P3 conversion assertion applies to sRGB working spaces.

Dependencies are pinned to [PhotoCraft 0.24.6](https://github.com/storytold/photocraft/tree/f1707fe6d3c058b392aa10fcef045ddaaa404780) and [craft-libs](https://github.com/storytold/craft-libs/tree/0352075f0a8acbd2e88290c6036838079dc6b6ea). The preparation script checks downloaded archives and redirects the PhotoCraft workspace's shared dependencies to local paths. The first build needs network access. The application uses photocraft-format, photocraft-compose and craft-cms directly. See the [native format](https://github.com/storytold/photocraft/blob/f1707fe6d3c058b392aa10fcef045ddaaa404780/book/src/formats/pcraft.md) and [Illustrator scripting instructions](https://helpx.adobe.com/au/illustrator/desktop/automate-visualize-data/automate-actions/install-and-run-scripts.html).

Windows packaging is prepared in scripts/build-windows.ps1 for Developer PowerShell with Rust MSVC. The DLL, EXE, file dialogs and actual color conversions need testing on Windows. The host integration test currently targets the Mac package and font.

## Roadmap

🟢 [Done] macOS arm64, native .pcraft ZIP read/write, RGB ICC, rendered layers and appearance comparisons, Japanese, English and Simplified Chinese UI.

🟠 [Next] Preserve nested structure on repeated exports and extend native text and layer style mapping. Keep appearance comparisons as a regression check.

🔴 [Later] Register a .aip file format through the Illustrator SDK and add high-bit-depth and print workflows.

⭕️ [Pending] Windows host tests, Intel Mac tests, Apple Developer ID signing and notarization, independent verification in the PhotoCraft desktop application.
