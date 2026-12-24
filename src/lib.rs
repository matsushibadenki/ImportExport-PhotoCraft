//! File exchange for the Photoshop commands. PSD is transient, always local,
//! and lets the host serialize its own editable layer tree.
use anyhow::{Context, Result, ensure};
use photocraft_doc::Document;
use photocraft_format as native;
use photocraft_io as codec;
use photocraft_raster::Interrupt;
use std::io::Read;
use std::path::Path;

pub const MAX_PIXELS: u64 = 100_000_000;
pub const MAX_SIDE: u32 = 30_000;
const MAX_BYTES: u64 = 2 << 30;

fn limits() -> native::LoadOptions {
    native::LoadOptions {
        max_canvas_side: MAX_SIDE,
        max_canvas_pixels: MAX_PIXELS,
        max_manifest_bytes: 32 << 20,
        max_blob_bytes: 256 << 20,
        max_total_bytes: MAX_BYTES,
        ..Default::default()
    }
}

fn check(doc: &Document) -> Result<()> {
    ensure!(
        !doc.size.is_empty()
            && doc.size.area() <= MAX_PIXELS
            && doc.size.width.max(doc.size.height) <= MAX_SIDE,
        "CANVAS_LIMIT"
    );
    Ok(())
}

fn check_extension(path: &Path) -> Result<()> {
    ensure!(
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("pcraft")),
        "Expected .pcraft"
    );
    Ok(())
}

pub fn open(path: &Path, psd: &Path, merged: bool) -> Result<Vec<String>> {
    check_extension(path)?;
    let mut doc = if path.is_dir() {
        native::load_path_with(path, &limits())?
    } else {
        let bytes = native::read_file_limited(path, MAX_BYTES)?;
        native::load_from_bytes_with(&bytes, &limits())?
    };
    check(&doc)?;
    let mut warnings = codec::open_warnings(&doc);
    if merged {
        use photocraft_doc::{Layer, LayerContent};
        let surface =
            photocraft_compose::composite_to_surface(&doc, doc.bounds(), doc.pixel_format(), None);
        doc.layers.clear();
        doc.layers
            .push(Layer::new("PhotoCraft", LayerContent::Raster(surface)));
        doc.metadata.psd_merged = None;
    }
    let result = codec::encode_with(&doc, "transfer.psd", &Default::default(), &Interrupt::NONE)?;
    warnings.extend(result.warnings);
    let mut file = std::fs::File::create_new(psd)?;
    result.encoded.write_to(&mut file)?;
    file.sync_all()?;
    Ok(warnings)
}

pub fn save(psd: &Path, path: &Path, replace: bool) -> Result<Vec<String>> {
    check_extension(path)?;
    if let Ok(info) = path.symlink_metadata() {
        ensure!(replace && info.is_file(), "FILE_EXISTS");
    }
    // Reject renamed files before the multi-format importer can dispatch them.
    let mut header = [0; 26];
    std::fs::File::open(psd)?.read_exact(&mut header)?;
    ensure!(&header[..6] == b"8BPS\x00\x01", "Expected PSD");
    let height = u32::from_be_bytes(header[14..18].try_into()?);
    let width = u32::from_be_bytes(header[18..22].try_into()?);
    ensure!(
        width.max(height) <= MAX_SIDE && u64::from(width) * u64::from(height) <= MAX_PIXELS,
        "CANVAS_LIMIT"
    );
    let opts = codec::ImportOptions {
        psd_max_pixel_bytes: MAX_BYTES,
        ..Default::default()
    };
    let (import, damaged) =
        codec::import_file_for_open_with("transfer.psd", psd, &opts, &Interrupt::NONE)?;
    ensure!(
        !damaged && !import.preview_only,
        "Incomplete Photoshop data"
    );
    check(&import.document)?;
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .context("Invalid file name")?;
    let options = codec::ExportOptions {
        pcraft_full_composite: true,
        ..Default::default()
    };
    let mut warnings = import.warnings;
    let result = codec::export(&import.document, name, &options)?;
    warnings.extend(result.warnings);
    ensure!(result.bytes.len() as u64 <= MAX_BYTES, "FILE_LIMIT");
    // Refuse to publish a file this build cannot reopen.
    let verified = native::load_from_bytes_with(&result.bytes, &limits())?;
    ensure!(
        verified.size == import.document.size
            && verified.depth == import.document.depth
            && verified.layers.len() == import.document.layers.len(),
        "Verification failed"
    );
    if replace {
        native::atomic_write_no_follow(path, &result.bytes)?;
    } else {
        native::write_export_noreplace(path, &result.bytes)?;
    }
    Ok(warnings)
}
