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
- 読み込み時は転送データの形式に合わせて `.psd` または `.psb` を付けます。書き出し時にPhotoshopが一時PSDを保存できなかった場合は、キャンセル時を除きPSBで再試行します。レイヤー保持と統合コピーの両方で同じ転送処理を使います。
- 書き出しはPSDまたはPSBのヘッダー、キャンバス寸法、デコード結果を確認します。新しいバンドルを再読込し、サイズ・深度・カラーモード・ICC・最上位レイヤー数を検証します。原寸プレビューはオプションです。新規保存は既存ファイルを置換しません。確認済みの上書きは同じディレクトリ内で一時ファイルを置換します。
- 最大800万画素のRGB文書では、Photoshopが白背景に合成して保存したRGB値とアルファを、PSDに記録された深度で読み込みます。黒と白の背景上で比較し、8bitでは2階調、16bitでは8階調、32bitでは値の大きさに応じた許容差を超えたピクセル数を報告します。32bitの比較は1.0を超えるHDR値も扱います。
- レイヤーを保持して書き出す場合は、外観差があると保存前に確認を表示します。レイヤー保持を選ぶと転送用PSDから保存を再実行し、統合を選ぶとPhotoshopで表示レイヤーを統合したコピーを使います。
- 読み込み時、内容と一致しないテキストのPSD記述子を再生成します。PostScript名がない場合は、インストール済みの同じファミリー・ウェイト・傾きのフォントから補います。テキストやシェイプの描画キャッシュがない場合は、メモリ上限内で生成します。
- 相対パスは選択した `.pcraft` のフォルダを基準に解決します。ローカルのPSD／PSBは外部リンクとして転送し、必要に応じてPhotoshopのリンク処理で再接続します。`.pcraft` への書き出しでは、保存先のフォルダ配下にあるPSD／PSBを相対パスで記録します。リンク先が `.pcraft` の場合は、読み込める素材を埋め込みに変換します。
- 書き出したバンドルを開き直し、レイヤーの内容と設定、チャンネル、パス、レイヤーカンプ、埋め込み素材を含むPSD補助ブロックを照合します。
- macOSのバンドルはローカルテスト用のアドホック署名です。配布には署名・公証と依存ライセンスの確認が必要です。

## 再現試験

同梱サンプルは `cargo run --release --locked --example fixture` で再生成できます。編集機能の試験用文書は `PHOTOCRAFT_HOST_FIXTURE=1 cargo test --locked --release --test editable` で生成します。Photoshopの「ファイル → スクリプト → 参照…」から `tests/photoshop.jsx` を実行します。テストは試験用文書のみを操作し、結果と出力先を `target/photoshop-result.txt` に記録します。PASSの後、以下を実行してください。

```sh
cargo test --locked --release --test photoshop_output -- --ignored --nocapture
```

Photoshop 28.1.0で、RGB 8bitテストの再保存・統合保存と元の表示結果はRGBA8で一致しました。16bit Display P3サンプルはICCが一致し、合成後に透明度を掛けたRGBA8各成分の最大差は1階調でした。全作品での保証値ではありません。

## 両アプリの往復試験

PhotoCraft 0.24.6とPhotoshop 2027（28.1.0）で実施しました。Photoshopの外部リンクが、PhotoCraftではPSD内部IDとして残り、元のローカルパスを参照できない問題を修正しました。ローカルパスをPhotoCraft用に復元し、同じ素材を参照している場合はPhotoshopに元のリンクレコードを戻します。

再現するには、上記の編集用試験文書を生成し、プラグインをビルドします。PhotoCraftデスクトップ版を専用の設定フォルダと操作範囲で起動します。

```sh
test_dir="$PWD/target/dual-app"
mkdir -p "$test_dir/config" "$test_dir/documents"
PHOTOCRAFT_CONFIG_DIR="$test_dir/config" /path/to/PhotoCraft.app/Contents/MacOS/PhotoCraft \
  --control 46263 --control-token-file "$test_dir/config/control.token" \
  --automation-read-root "$test_dir/documents" --automation-write-root "$test_dir/documents"
```

別のターミナルで `python3 tests/dual-app.py origin` を実行してPhotoCraftで編集・保存し、Photoshopで `tests/dual-app.jsx` を実行します。次に `python3 tests/dual-app.py return` でPhotoCraftから書き戻し、Photoshopでもう一度同じスクリプトを実行します。最後に `python3 tests/dual-app.py verify` で公開された文書の値を比較します。

検証項目は、Unicodeテキストと文字スタイル、クリッピングされた明るさ／コントラスト、2つのドロップシャドウと無効なカラーオーバーレイ、埋め込み文書のレイヤー名と不透明度、ガウスぼかしのスマートフィルター、外部ローカルリンクです。

### 外部リンクを維持するコンテンツ編集

`bash scripts/build-photocraft-mac.sh` は、固定したPhotoCraft 0.24.6のソースに `photocraft/linked-contents.patch` を適用し、別アプリとしてビルドします。対象のローカルPSD／PSBを「コンテンツを編集」から通常の文書タブで開くので、「ファイル → 保存」で元の形式とパスに保存できます。元ファイルが他のアプリで変更された場合も、PhotoCraftの通常の保存確認が適用されます。親文書の表示をPhotoCraftでも更新する場合は、親に戻って「変更されたコンテンツを更新」を実行します。公式版PhotoCraftでは、外部ファイルを「ファイル → 開く」で直接開いて同じ保存手順を使えます。

Photoshopで親 `.pcraft` を読み込むと、プラグインが更新済みのローカルPSD／PSBを検出し、Photoshopのリンク更新を呼び出します。親文書が保存時の表示キャッシュを持っていても、Photoshopは元の外部ファイルを参照して表示を更新できます。

公式版PhotoCraft 0.24.6で外部PSDとPSBを直接開いて編集・保存し、Photoshop 28.1.0で親文書を読み直す試験を実施しました。両形式で元のパスとリンク属性、子文書のレイヤー名と不透明度を照合し、親文書の画素が編集後の色に更新されたことを確認しました。

修正版PhotoCraftでは、デスクトップ版の「コンテンツを編集」と「保存」の処理を `photocraft/linked-contents-smoke.rs` から呼び出し、リンク先のPSDが書き換わり、親文書の外部リンクが維持されることを確認しました。この親文書を実機のPhotoshop 28.1.0に戻し、子文書の編集内容と親文書の画素も照合しました。修正版の画面操作は自動化ツールのタイムアウトにより、メニュー処理を直接呼び出す試験に切り替えました。

実機で再現するには、`origin` とPhotoshopの `edit` 段階で作った `ps-edited.pcraft` と `external.psd` を使います。PhotoCraft側で `python3 tests/dual-app.py link-prepare` を実行し、選択されたスマートオブジェクトの「コンテンツを編集」で元の外部PSDを開きます。`python3 tests/dual-app.py link-edit` でレイヤー名と不透明度を変更して色の目印を追加し、PhotoCraftの「ファイル → 保存」を実行します。外部PSDタブを閉じて親文書に戻り、`python3 tests/dual-app.py link-return` を実行します。Photoshopで `tests/dual-app.jsx` を実行し、`python3 tests/dual-app.py link-verify` で元のパス、再編集可能なレイヤー、親文書の表示色、再書き出し後のリンクを検証します。

PSBで再現するには、最初のPhotoshop試験を実行する前にPhotoCraftで素材を `external.psb` として保存し、試験フォルダの `documents/asset.txt` に `external.psb` と記入します。

修正版のメニュー処理だけを再現する場合は、ビルド済みのソースツリーに試験プログラムを置き、未編集の `external.psd` がある試験フォルダを指定します。

```sh
desktop="$PWD/target/photocraft-desktop"
mkdir -p "$desktop/source/apps/photocraft/src/bin"
cp photocraft/linked-contents-smoke.rs "$desktop/source/apps/photocraft/src/bin/"
CARGO_HOME="$PWD/target/cargo" CARGO_TARGET_DIR="$desktop/build" \
  CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_OPT_LEVEL=0 CARGO_INCREMENTAL=0 \
  CRAFT_I18N_DIR="$desktop/craft-i18n" CRAFT_I18N_REQUIRED=1 \
  cargo run --locked --manifest-path "$desktop/source/Cargo.toml" -p photocraft \
  --bin linked-contents-smoke -- "$PWD/target/dual-app/documents"
```

### PhotoCraftで新規配置したPSD／PSBの往復試験

macOS arm64のPhotoCraft 0.24.6とPhotoshop 28.1.0で確認しました。PhotoCraftの「リンクを配置」と同じネイティブコマンドで、空白と `%` を含むPSDと、日本語のファイル名を持つPSBを配置しました。PhotoCraftが保存した絶対パスの文書と、同じレイヤーのリンクを相対パスにした試験文書を、実際にPhotoshopで開きました。

相対パスの試験では、両アプリから元のPSD／PSBを編集・保存しました。Photoshopから書き出した親文書と素材を別フォルダにコピーし、コピー先の素材をPhotoCraftで再編集しました。元のフォルダを残した状態でPhotoshopに読み込み、コピー先のファイルが「コンテンツを編集」で開くこと、レイヤー名・不透明度・親文書での配置と表示色が一致すること、再書き出し後も相対リンクが残ることを確認しました。

再現するには、上記の制御設定でPhotoCraftを起動し、`python3 tests/native-links.py origin` で素材を作成します。前節の `linked-contents-smoke` の最終行を以下に置き換えて実行し、試験用の親文書を作成します。

```sh
  --bin linked-contents-smoke -- "$PWD/target/dual-app/documents/native-links" native-origin
```

`python3 tests/native-links.py edit` でPhotoCraftから編集・保存し、Photoshopの「ファイル → スクリプト → 参照…」で `tests/native-links.jsx` を実行します。`python3 tests/native-links.py return` でフォルダのコピーとPhotoCraft側の再編集を行い、Photoshopで同じスクリプトを実行します。最後に `python3 tests/native-links.py verify` で `PASS VERIFY` と出力文書の相対リンクを確認します。

## ロードマップ

- 🟢 [Done] macOS arm64、RGB 8/16bit、レイヤーとグループ、非表示、不透明度、乗算、ICC、統合コピー、日英中の操作画面
- 🟢 [Done] RGB 8/16bitの外観差検出、複数ファイルの読み込み、原寸プレビューの切り替え、マスクとアルファチャンネルの往復試験
- 🟢 [Done] RGB 32bitの実機往復、16bitとHDRの精度での外観比較、外観差がある場合の書き出し前確認
- 🟢 [Done] 編集可能なテキスト・シェイプ・明るさ／コントラスト・埋め込みスマートオブジェクトの往復
- 🟢 [Done] 両デスクトップ版での再編集・往復試験と、Photoshopで作成されたローカル素材リンクの復元
- 🟢 [Done] 公式版PhotoCraftで編集し直した外部PSD／PSBを、Photoshopに戻した際の表示更新とリンク維持
- 🟢 [Done] 修正版PhotoCraftの「コンテンツを編集」から外部PSDへ保存し、Photoshopで再編集できることを検証
- 🟢 [Done] PhotoCraftで新規配置したPSD／PSBをPhotoshopで外部リンクとして編集し、相対パスでプロジェクトを移動した後も両アプリで編集・保存できることを検証
- 🟢 [Done] PSD／PSBの転送ファイル名を実データに合わせ、PSD保存失敗時にPSBで再試行する処理を追加
- 🟠 [Next] Adobe Photoshop C++ SDKを使うファイル形式プラグイン。形式登録後、標準ダイアログで `.pcraft` が表示されることと、保存時の既定名・拡張子あり・拡張子なしの各入力が `.pcraft` にそろうことを検証する。SDKの取得にはAdobe IDでのログインが必要。[AdobeのSDK取得ガイド](https://medium.com/adobetech/locate-and-download-the-photoshop-c-sdk-4f0e55f091ae)
- 🔴 [Later] 高度な文字組み、調整レイヤーと効果の対応範囲を拡充
- ⭕️ [Pending] 大容量文書を使ったPSB自動切り替えとPhotoshop実機での往復検証
- ⭕️ [Pending] Windows x64とIntel Macの実機検証、Developer ID署名と公証
