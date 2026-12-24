# ImportExport-PhotoCraft for Adobe Illustrator

Version 0.1.0 opens PhotoCraft `.pcraft` files in Illustrator and exports the active artboard as a new `.pcraft` file. It runs locally on Apple Silicon Macs without PhotoCraft or Photoshop.

**Keep your original artwork.** The extension renders paths, text frames, vertical type, masks, and effects into pixels. You can move and edit the resulting images in Illustrator. To change the original type, paths, or effect settings, reopen the source document.

## Quick start

1. Extract the macOS ZIP and keep the entire `ImportExport-PhotoCraft` folder together.
2. In Illustrator, choose **File → Scripts → Other Script…** and select `ImportExport-PhotoCraft.jsx` in the extracted folder.
3. Choose **Open…** to create a new RGB document from a `.pcraft` file, or **Export…** to save the active artboard. Choose a new filename each time. The extension never overwrites existing files.

For regular use, copy the extracted `ImportExport-PhotoCraft` folder into the **Scripts** folder under Illustrator’s language-specific presets and restart Illustrator. Launch **ImportExport-PhotoCraft** from **File → Scripts**. This release does not register a file type in Illustrator’s standard **Open** or **Save As** dialogs.

## Working with layers

The default mode combines visible artwork into one image. Enable **Separate layers** before opening or exporting a document to work with individual top-level layers.

**Separate layers includes hidden artwork in the exported file.** Use the default mode when sharing only the visible result. During layered export, the extension temporarily changes layer visibility and restores it afterward. These changes may appear in Illustrator’s undo history.

| Mode | What to expect |
| --- | --- |
| Merged | One image with transparency. On import, the extension uses the full-size composite when available. Otherwise, it renders the document with PhotoCraft’s compositor. |
| Separate layers | Each supported top-level layer becomes a raster image with its name, stacking order, and visibility. Nested groups are rendered as single images. |
| Appearance fallback | If the layers cannot reproduce the original appearance, the extension uses a merged image. On export, it also keeps the individual images in a hidden group. |

During layered export, the extension compares the recomposed layers with Illustrator’s rendering. If alpha or any premultiplied color channel differs by more than one 8-bit level, it displays **Illustrator · Composite** and stores the individual images in **Illustrator · Layers**. Hide the composite and show the group to work with those images. Exporting the group again flattens its contents.

On import, adjustments, clipping, and some blend modes can require a merged image. If a visible text layer or smart object has no stored rendering, save the file in PhotoCraft with **Save Full-Size Composite** enabled and try again.

## Color and file limits

Exports use 8-bit RGB at 72 ppi, with one pixel per Illustrator point. The extension embeds the RGB ICC profile in the document, thumbnail, preview, and full-size composite. If it cannot identify the RGB profile, it stops the export. Check the document’s color settings and use a tagged RGB document.

CMYK separations, spot colors, HDR values, and 16-bit or 32-bit precision are not preserved.

| Limit | Maximum |
| --- | --- |
| Canvas width or height | 16,383 px |
| Canvas area | 67,108,864 pixels |
| Separate layers | 128 layers and 134,217,728 total pixels |
| Input ZIP archive | 1 GiB |
| Decoded tiles and assets combined | 1 GiB |

## Sample files

Open these files with **Separate layers** enabled.

- [Layers.pcraft](samples/Layers.pcraft) — Show the hidden top layer to reveal a red shape.
- [Typography.pcraft](samples/Typography.pcraft) — Inspect vertical and horizontal Japanese text, blur, and the hidden group of source images.
- [Display-P3.pcraft](samples/Display-P3.pcraft) — Check how Illustrator converts a tagged Display P3 color into the document’s working space.

## Compatibility

The Apple Silicon build was tested with Illustrator 2027 (31.0.1) in Japanese. The interface supports English, Japanese, and Simplified Chinese. The macOS package is locally signed and has not been notarized by Apple. Windows and Intel Mac builds remain unverified.

## Building from source

On macOS, install Xcode Command Line Tools, Rust 1.95 or later, Python 3, curl, and tar. Run the build script from the source root.

```sh
./scripts/build-mac.sh
```

The first build downloads pinned dependencies into `.vendor/` and the local Cargo cache. Run `dist/ImportExport-PhotoCraft/ImportExport-PhotoCraft.jsx` from Illustrator after the build. The source tree includes `DEVELOPMENT.md` with test instructions, Windows build notes, and the roadmap.
