# ImportExport-PhotoCraft

Open and export PhotoCraft (`.pcraft`) documents in Adobe Photoshop. The plug-in runs locally without an internet connection or a separate PhotoCraft installation.

## Quick start

1. Extract the ZIP archive and keep all files in the extracted folder together.
2. In Photoshop, choose **File → Scripts → Browse…** and run `ImportExport-PhotoCraft.jsx`.
3. Click **Open…** and select the included `Orbit.pcraft` sample or your own `.pcraft` file. If your document is a `.pcraft` folder, select the `manifest.json` file inside it.
4. Edit the document in Photoshop. It opens as a new, unsaved copy.
5. Run the script again, click **Export…**, and choose a destination. The plug-in saves a single `.pcraft` file and adds the extension automatically if needed.

To add **ImportExport-PhotoCraft** to the **File → Scripts** menu, copy the entire extracted folder into Photoshop’s `Presets/Scripts/` directory and restart Photoshop. You may need administrator privileges. The plug-in does not add `.pcraft` to Photoshop’s standard **Open** or **Save As** dialogs.

## Working with layers

**Keep layers** is enabled by default. Leave it on to edit individual layers and groups. Clear it to work with a merged copy.

- **Open…** renders the PhotoCraft document as a single layer.
- **Export…** merges the visible Photoshop layers in a copy, leaving the original document intact.

Text, smart objects, adjustment layers, effects, and PhotoCraft-specific features may change during conversion. For important work, keep the original and export under a new name. The conversion library reports detailed warnings in English.

## Compatibility and limits

The plug-in was tested on an Apple Silicon Mac running the Japanese edition of Photoshop 2027 (28.1.0).

- **Color depth** — We tested 8-bit and 16-bit RGB documents in Photoshop. Only the Rust conversion engine was tested with 32-bit RGB. Rounding can cause small color differences, especially along translucent edges.
- **Canvas size** — Each side can be up to 30,000 pixels, with a maximum of 100 million pixels per document.
- **File size** — Each input or output archive is limited to 2 GiB. The combined size of decompressed tiles and binary data is also limited to 2 GiB. PSD format limits and available memory may prevent conversion of smaller documents.
- **Temporary files** — Photoshop may pause while the plug-in converts a document using a local temporary PSD. The plug-in normally removes the PSD when conversion finishes. A crash or forced quit may leave it in the temporary folder.
- **macOS signing** — The Mac build uses an ad hoc signature. It has no Developer ID signature and has not been notarized.
