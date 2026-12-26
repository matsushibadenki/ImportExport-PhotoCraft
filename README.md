# ImportExport-PhotoCraft

Open and export PhotoCraft (`.pcraft`) documents in Adobe Photoshop. The plug-in runs locally without an internet connection or a separate PhotoCraft installation.

## Quick start

1. Extract the ZIP archive and keep all files in the extracted folder together.
2. In Photoshop, choose **File → Scripts → Browse…** and run `ImportExport-PhotoCraft.jsx`.
3. Click **Open…** and select the included `Orbit.pcraft` sample or one or more of your own `.pcraft` files. If your document is a `.pcraft` folder, select the `manifest.json` file inside it. If one file fails to open, the plug-in continues with the rest and reports the error.
4. Edit the document in Photoshop. It opens as a new, unsaved copy.
5. Run the script again, click **Export…**, and choose a destination. The plug-in saves a single `.pcraft` file and adds the extension automatically if needed.

To add **ImportExport-PhotoCraft** to the **File → Scripts** menu, copy the entire extracted folder into Photoshop’s `Presets/Scripts/` directory and restart Photoshop. You may need administrator privileges. The plug-in does not add `.pcraft` to Photoshop’s standard **Open** or **Save As** dialogs.

## Working with layers

**Keep layers** is enabled by default. Leave it on to edit individual layers and groups. Clear it to work with a merged copy.

- **Open…** renders the PhotoCraft document as a single layer.
- **Export…** merges the visible Photoshop layers in a copy, leaving the original document intact.

For 8-bit, 16-bit, and 32-bit RGB exports up to 8 megapixels, the plug-in compares the PhotoCraft render with Photoshop’s composite at the document’s color depth. If a layered export shows a difference beyond the comparison tolerance, Photoshop asks whether to keep layers, save a merged copy, or cancel before writing the file.

Clear **Full-size export preview** to reduce file size. The thumbnail and smaller preview are still included.

**Keep layers** preserves editable text, vector shapes, and adjustments that both applications can represent. Tested examples include text with mixed styles, filled and stroked vector shapes, clipped Brightness/Contrast adjustments, pixel masks, and embedded smart objects. Text uses the installed font when an exact face is available. Install the same fonts on both systems for consistent typography.

### Editing a linked PSD or PSB

Local PSD and PSB Smart Objects created in either app stay externally linked in Photoshop. Relative paths resolve from the folder containing the selected `.pcraft`. On export, linked assets inside the destination folder tree are stored as relative paths, so you can move that project folder with its assets. Assets elsewhere keep absolute paths. PhotoCraft sources such as linked `.pcraft` documents are embedded when they can be read.

Open the parent `.pcraft` in PhotoCraft, open the linked PSD or PSB, and save your edits to that file. Use **Layer → Smart Objects → Update Modified Content** to refresh the parent in PhotoCraft, then save the parent `.pcraft`. When the plug-in opens that parent in Photoshop, it restores the external link and asks Photoshop to refresh modified sources.

In the standard PhotoCraft build, open the source using **File → Open…**. The separate **PhotoCraft Linked Contents** build opens the original file directly from **Layer → Smart Objects → Edit Contents**. Use **File → Save** in the source tab, then return to the parent. The source repository includes the PhotoCraft patch and the macOS build script, `scripts/build-photocraft-mac.sh`.

Application-specific features and unsupported settings may change during conversion. The conversion library reports detailed warnings in English.

## Compatibility and limits

The plug-in was tested on an Apple Silicon Mac running the Japanese edition of Photoshop 2027 (28.1.0).

- **Color depth** — We tested 8-bit, 16-bit, and 32-bit RGB documents in Photoshop. Rounding can cause small color differences, especially along translucent edges. Embedded previews use 8-bit RGB.
- **Canvas size** — Each side can be up to 30,000 pixels, with a maximum of 100 million pixels per document.
- **File size** — Each input or output archive is limited to 2 GiB. The combined size of decompressed tiles and binary data is also limited to 2 GiB. PSD format limits and available memory may prevent conversion of smaller documents.
- **Temporary files** — Photoshop may pause while the plug-in converts a document using a local temporary PSD or PSB. Export retries with PSB if Photoshop cannot save the temporary PSD. The plug-in removes the transfer files when conversion finishes. A crash or forced quit may leave files in the temporary folder.
- **macOS signing** — The Mac build uses an ad hoc signature. It has no Developer ID signature and has not been notarized.
