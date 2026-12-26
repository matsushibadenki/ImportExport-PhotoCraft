//! File exchange for the Photoshop commands. PSD is transient, always local,
//! and lets the host serialize its own editable layer tree.
mod appearance;
mod editable;
mod external_links;

use anyhow::{Context, Result, ensure};
use craft_psd::{FileSource, Source, Version};
use photocraft_color::ColorMode;
use photocraft_doc::{Document, Layer, LayerContent};
use photocraft_format as native;
use photocraft_io as codec;
use photocraft_raster::Interrupt;
use std::path::{Path, PathBuf};

pub enum ExportOutcome {
    Saved(Vec<String>),
    NeedsReview { pixels: usize, notes: Vec<String> },
}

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

fn merge_layers(doc: &mut Document) {
    // Palette indices and multichannel plates describe the original pixels.
    // Render their appearance into an ordinary RGB layer.
    let mode = match doc.mode {
        ColorMode::Indexed | ColorMode::Multichannel => ColorMode::Rgb,
        mode => mode,
    };
    let format = Document::pixel_format_for(mode, doc.depth);
    let surface = photocraft_compose::composite_to_surface(doc, doc.bounds(), format, None);
    if mode != doc.mode {
        doc.icc_profile = Some(codec::pcraft_full_composite_icc(doc).into());
        if doc.mode == ColorMode::Multichannel {
            doc.channels.clear();
        }
        doc.color_table = None;
        doc.color_indices = None;
        doc.mode = mode;
    }
    doc.layers.clear();
    doc.layers
        .push(Layer::new("PhotoCraft", LayerContent::Raster(surface)));
    doc.layer_comps.clear();
    doc.last_applied_comp = None;
    doc.last_document_state = None;
    doc.timeline = None;
    doc.metadata.psd_merged = None;
}

pub fn open(path: &Path, psd: &Path, merged: bool) -> Result<Vec<String>> {
    write_transfer(path, merged, |_| psd.to_owned())
}

pub fn open_transfer(path: &Path, dir: &Path, merged: bool) -> Result<Vec<String>> {
    write_transfer(path, merged, |version| dir.join(transfer_name(version)))
}

pub fn transfer_name(version: Version) -> &'static str {
    if version.is_psb() {
        "transfer.psb"
    } else {
        "transfer.psd"
    }
}

fn write_transfer(
    path: &Path,
    merged: bool,
    output: impl FnOnce(Version) -> PathBuf,
) -> Result<Vec<String>> {
    check_extension(path)?;
    let mut doc = if path.is_dir() {
        native::load_path_with(path, &limits())?
    } else {
        let bytes = native::read_file_limited(path, MAX_BYTES)?;
        native::load_from_bytes_with(&bytes, &limits())?
    };
    check(&doc)?;
    let mut warnings = codec::open_warnings(&doc);
    warnings.extend(editable::prepare(&mut doc));
    let links = if merged {
        let scratch = photocraft_raster::spill::read_error_generation();
        merge_layers(&mut doc);
        photocraft_raster::spill::check_since(scratch).map_err(anyhow::Error::msg)?;
        external_links::TransferLinks::default()
    } else {
        external_links::for_photoshop(&mut doc, path, &mut warnings)
    };
    let options = codec::ExportOptions {
        document_path: Some(path.to_owned()),
        ..Default::default()
    };
    let result = codec::encode_with(&doc, "psd", &options, &Interrupt::NONE)?;
    let codec::Encoded::Psd(mut psd) = result.encoded else {
        anyhow::bail!("Expected a PSD or PSB transfer");
    };
    links.finish(&mut psd);
    warnings.extend(result.warnings);
    let mut file = std::fs::File::create_new(output(psd.written_version()))?;
    psd.write_to(&mut file)?;
    file.sync_all()?;
    Ok(warnings)
}

pub fn save(psd: &Path, path: &Path, replace: bool) -> Result<Vec<String>> {
    save_with_preview(psd, path, replace, true)
}

pub fn save_with_preview(
    psd: &Path,
    path: &Path,
    replace: bool,
    full_preview: bool,
) -> Result<Vec<String>> {
    match export(psd, path, replace, full_preview, false)? {
        ExportOutcome::Saved(notes) => Ok(notes),
        ExportOutcome::NeedsReview { .. } => unreachable!("review disabled"),
    }
}

pub fn export(
    psd: &Path,
    path: &Path,
    replace: bool,
    full_preview: bool,
    review: bool,
) -> Result<ExportOutcome> {
    check_extension(path)?;
    if let Ok(info) = path.symlink_metadata() {
        ensure!(replace && info.is_file(), "FILE_EXISTS");
    }
    let source = Source::new(FileSource::open(psd)?);
    let mut header = [0; 26];
    source.get().read_at(0, &mut header)?;
    let transfer_name = match &header[..6] {
        b"8BPS\x00\x01" => transfer_name(Version::Psd),
        b"8BPS\x00\x02" => transfer_name(Version::Psb),
        _ => anyhow::bail!("Expected PSD or PSB"),
    };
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
    let (mut import, damaged) =
        codec::import_source_with_options(transfer_name, source.clone(), &Interrupt::NONE, &opts)?;
    ensure!(
        !damaged && !import.preview_only,
        "Incomplete Photoshop data"
    );
    check(&import.document)?;
    external_links::for_photocraft(&mut import.document, path);
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .context("Invalid file name")?;
    let options = codec::ExportOptions {
        pcraft_full_composite: full_preview,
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
            && verified.mode == import.document.mode
            && verified.icc_profile == import.document.icc_profile
            && editable::same_layer_data(&import.document, &verified),
        "EDITABLE_DATA_MISMATCH"
    );
    drop(import.document);
    if full_preview
        && native::zip::ZipReader::new(&result.bytes)?
            .find("composite/full.png")
            .is_none()
    {
        warnings.insert(0, "FULL_PREVIEW_OMITTED".into());
    }
    match appearance::check(source, &verified) {
        appearance::Appearance::Different(pixels) if review => {
            return Ok(ExportOutcome::NeedsReview {
                pixels,
                notes: warnings,
            });
        }
        appearance::Appearance::Different(pixels) => {
            warnings.insert(0, format!("APPEARANCE_DIFFERENCE {pixels}"));
        }
        appearance::Appearance::Unavailable => warnings.insert(0, "APPEARANCE_UNAVAILABLE".into()),
        appearance::Appearance::Match | appearance::Appearance::OutsideScope => {}
    }
    if replace {
        native::atomic_write_no_follow(path, &result.bytes)?;
    } else {
        native::write_export_noreplace(path, &result.bytes)?;
    }
    Ok(ExportOutcome::Saved(warnings))
}
