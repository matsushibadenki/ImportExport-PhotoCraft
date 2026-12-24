# ImportExport-PhotoCraft 開発ガイド

## ビルド

Rust 1.95以上、Python 3、tar、curlが必要です。macOSではXcode Command Line Toolsを使います。初回のみ依存ソースを取得します。公式ソースのリビジョンは `scripts/prepare.py`、Rust依存は `Cargo.lock` に固定しています。

```sh
./scripts/build-mac.sh
export CARGO_HOME="$PWD/target/cargo"
cargo test --locked --release
cargo clippy --locked --release --all-targets --no-deps -- -D warnings
python3 tests/bridge.py
```

Windows x64はMSVC用Developer PowerShellで `./scripts/build-windows.ps1` を使います。実機試験は保留中です。

## 構成とデータの扱い

- `photoshop/` がPhotoshopのスクリプトメニュー、ファイル選択、複製とPSD保存を担当します。画素をJavaScriptで扱いません。
- `bridge/lib.rs` はPhotoshopのExternalObject ABIに合わせたRust製のネイティブライブラリです。固定された隣接実行ファイルをシェルを介さず呼び出します。パーサーと描画用スレッドは変換ごとに終了します。
- `src/main.rs` はパーセントエンコードしたパスと操作名を標準入力から受け付けます。`src/lib.rs` は [PhotoCraft](https://github.com/storytold/photocraft/tree/f1707fe6d3c058b392aa10fcef045ddaaa404780) のネイティブ形式・合成・PSD変換と [craft-libs](https://github.com/storytold/craft-libs/tree/0352075f0a8acbd2e88290c6036838079dc6b6ea) を利用します。
- 書き出しはPSDのヘッダー、キャンバス寸法、デコード結果を確認し、プレビューと原寸合成を要求して符号化します。新しいバンドルを再読込し、サイズ・深度・最上位レイヤー数を検証します。新規保存は既存ファイルを置換しません。確認済みの上書きは同じディレクトリ内で一時ファイルを置換します。
- macOSのバンドルはローカルテスト用のアドホック署名です。配布には署名・公証と依存ライセンスの確認が必要です。

## 再現試験

同梱サンプルは `cargo run --release --locked --example fixture` で再生成できます。Photoshopの「ファイル → スクリプト → 参照…」から `tests/photoshop.jsx` を実行します。テストは新規文書のみを操作し、結果と出力先を `target/photoshop-result.txt` に記録します。PASSの後、以下を実行してください。

```sh
cargo test --locked --release --test photoshop_output -- --ignored --nocapture
```

Photoshop 28.1.0で、RGB 8bitテストの再保存・統合保存と元の表示結果はRGBA8で一致しました。16bit Display P3サンプルはICCが一致し、合成後に透明度を掛けたRGBA8各成分の最大差は1階調でした。全作品での保証値ではありません。

## ロードマップ

- 🟢 [Done] macOS arm64、RGB 8/16bit、レイヤーとグループ、非表示、不透明度、乗算、ICC、統合コピー、日英中の操作画面
- 🟠 [Next] Adobe Photoshop C++ SDKを使うファイル形式プラグインと、標準保存ダイアログでの6文字の拡張子の検証
- 🔴 [Later] 編集可能なテキスト、スマートオブジェクト、調整レイヤーの互換性テストを拡充
- ⭕️ [Pending] Windows x64とIntel Macの実機検証、Developer ID署名と公証
