# ImportExport-PhotoCraft

Photoshop用のPhotoCraft（`.pcraft`）読み込み・書き出し拡張です。動作確認環境はApple Silicon搭載MacとPhotoshop 2027（28.1.0、日本語版）です。PhotoCraft本体のインストールやネット接続は不要です。

## 日本語

1. ZIPを展開し、フォルダの中身は一緒に保管してください。
2. Photoshopで **ファイル → スクリプト → 参照…** を選び、`ImportExport-PhotoCraft.jsx` を実行します。
3. **開く…** で同梱の `Orbit.pcraft` を開けます。フォルダ形式の作品は、その中の `manifest.json` を選びます。読み込んだ作品は未保存の新規文書になります。
4. Photoshopで編集し、もう一度スクリプトを実行して **書き出す…** を選びます。拡張子は自動で付きます。書き出し先は単一の `.pcraft` ファイルです。

**レイヤーを保持** は初期設定でオンです。オフにすると、読み込み時はPhotoCraftの合成結果を、書き出し時はPhotoshopで表示中のレイヤーを統合したコピーを使います。元の文書は統合されません。

毎回メニューから呼び出す場合は、展開したフォルダ一式をPhotoshopの `Presets/Scripts/` に置いてPhotoshopを再起動します。管理者権限が必要な場合があります。通常の「開く」「別名で保存」の形式一覧には追加されません。

### 制限

- RGB 8bitと16bitで実機確認済み。色や半透明の境界に丸め差が出る場合があります。32bitはRustの変換試験のみです。
- テキスト、スマートオブジェクト、調整レイヤー、効果やPhotoCraft固有の機能は完全な再現を保証できません。重要な作品は元ファイルを残し、別名で書き出してください。変換ライブラリの詳細な警告は英語です。
- 一辺30,000 px、総画素数1億、単一ファイル形式の入力・出力と展開後のタイル・バイナリ総量はそれぞれ2 GiBまでです。転送用PSDの制約や利用可能なメモリにより、これ以下でも変換できない場合があります。
- 処理中はPhotoshopの操作が一時的に止まります。ローカルの一時PSDは通常、処理終了時に削除します。強制終了後は一時フォルダに残る場合があります。
- このMac用ビルドはアドホック署名です。Developer IDによる署名と公証は行っていません。

## English

Keep the extracted folder intact. In Photoshop choose **File → Scripts → Browse…** and run `ImportExport-PhotoCraft.jsx`. Choose **Open…** to try `Orbit.pcraft`, or select the inner `manifest.json` for a directory bundle. The document opens as an unsaved copy. Run the script again and choose **Export…** to create a single `.pcraft` file. Clear **Keep layers** for a merged copy. For a permanent Scripts menu entry, copy the folder into Photoshop’s `Presets/Scripts/` and restart Photoshop.

Tested on Apple Silicon with Photoshop 28.1.0 in RGB 8/16-bit. This extension uses a temporary local PSD. It does not register a file type in Open or Save As. Keep the original for complex text, effects, adjustments and smart objects. Maximum 30,000 px per side, 100 MP and 2 GiB per archive or decoded payload. PSD and memory limits also apply. The Mac build is ad hoc signed and has not been notarized.

## 简体中文

解压后请将文件保存在同一文件夹。在 Photoshop 中选择 **文件 → 脚本 → 浏览…**，运行 `ImportExport-PhotoCraft.jsx`。点击 **打开…** 可试用附带的 `Orbit.pcraft`。如需打开文件夹格式的文档，请选择其中的 `manifest.json`。导入后会创建未保存的副本。再次运行脚本，点击 **导出…** 保存为单个 `.pcraft` 文件。取消勾选 **保留图层** 可合并副本。若要常驻脚本菜单，请将整个文件夹复制到 Photoshop 的 `Presets/Scripts/` 后重启。

已在 Apple Silicon 和 Photoshop 28.1.0 上验证 RGB 8/16 位。扩展使用本地临时 PSD，不会在“打开”或“另存为”中注册格式。文字、效果、调整图层和智能对象可能存在差异，请保留原件。单边上限为 30,000 像素，总计一亿像素。压缩包与解码后的数据各限 2 GiB，同时受 PSD 和内存限制。Mac 版本采用临时签名，未经公证。
