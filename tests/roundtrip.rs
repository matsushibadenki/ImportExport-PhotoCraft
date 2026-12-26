use importexport_photocraft_engine::{ExportOutcome, export, open, save};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use photocraft_color::{BlendMode, ColorMode, PixelFormat, SampleType};
use photocraft_doc::{AlphaChannel, Document, Layer, LayerContent, LayerMask};
use photocraft_format as native;
use photocraft_geom::Size;
use photocraft_raster::Surface;
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

fn fixture(depth: SampleType) -> Document {
    let mut doc = Document::new("Check", Size::new(299, 270), ColorMode::Rgb, depth);
    doc.resolution_dpi = 144.0;
    doc.icc_profile = Some(craft_cms::Builtin::DisplayP3.profile().to_bytes());
    let mut a = Surface::new(doc.pixel_format());
    a.write_pixel(257, 256, &[0.75, 0.5, 0.25, 0.6]);
    let mut b = Surface::new(doc.pixel_format());
    b.write_pixel(2, 5, &[0.2, 0.7, 1.0, 1.0]);
    let mut top = Layer::new("非表示", LayerContent::Raster(b));
    top.visible = false;
    top.opacity = 0.6;
    top.blend = BlendMode::Multiply;
    let mut base = Layer::new("光・光线", LayerContent::Raster(a));
    let mut mask = LayerMask::reveal_all();
    mask.surface.write_pixel(257, 256, &[0.6]);
    mask.density = 0.8;
    mask.linked = false;
    base.mask = Some(mask);
    doc.layers.push(base);
    let mut alpha = Surface::new(PixelFormat::GRAY8);
    alpha.write_pixel(257, 256, &[0.4]);
    doc.channels.push(AlphaChannel::new("Selection", alpha));
    doc.layers.push(Layer::group("Group", vec![top]));
    doc
}

fn check(depth: SampleType) -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let src = dir.path().join("テスト.PCRAFT");
    let psd = dir.path().join("transfer.psd");
    let out = dir.path().join("保存 中文 %.pcraft");
    let doc = fixture(depth);
    fs::write(&src, native::save_to_bytes(&doc, &Default::default())?)?;
    open(&src, &psd, false)?;
    save(&psd, &out, false)?;
    let bytes = fs::read(&out)?;
    let result = native::load_from_bytes(&bytes)?;
    assert_eq!(result.depth, depth);
    assert_eq!(result.icc_profile, doc.icc_profile);
    assert_eq!(result.resolution_dpi, 144.0);
    assert_eq!(result.layers.len(), 2);
    assert_eq!(result.layers[0].name, "光・光线");
    let layer = &result.layers[1].children().unwrap()[0];
    assert_eq!(layer.name, "非表示");
    assert!(!layer.visible);
    assert_eq!(layer.blend, BlendMode::Multiply);
    assert!((layer.opacity - 0.6).abs() < 0.005);
    let before = doc.layers[0].surface().unwrap().pixel(257, 256);
    let after = result.layers[0].surface().unwrap().pixel(257, 256);
    assert!(
        before
            .iter()
            .zip(after.iter())
            .all(|(a, b)| (a - b).abs() < 0.00005),
        "{before:?} vs {after:?}"
    );
    let mask = result.layers[0].mask.as_ref().unwrap();
    assert!(!mask.linked);
    assert!((mask.density - 0.8).abs() < 0.005);
    assert!((mask.surface.pixel(257, 256)[0] - 0.6).abs() < 0.005);
    assert_eq!(result.channels[0].name, "Selection");
    assert!((result.channels[0].surface.pixel(257, 256)[0] - 0.4).abs() < 0.005);
    assert!(native::read_full_composite(&bytes)?.is_some());
    assert!(save(&psd, &out, false).is_err());
    assert_eq!(fs::read(&out)?, bytes);
    save(&psd, &out, true)?;
    Ok(())
}

#[test]
fn psb_compact_export_reports_a_composite_mismatch() -> anyhow::Result<()> {
    let dir = tempfile::Builder::new()
        .prefix("ImportExport-PhotoCraft-")
        .tempdir()?;
    let psb = dir.path().join("transfer.psb");
    let out = dir.path().join("compact.pcraft");
    let mut doc = fixture(SampleType::U8);
    let mut transfer = photocraft_io::document_to_psd(&doc)?;
    doc.layers[0]
        .surface_mut()
        .unwrap()
        .write_pixel(257, 256, &[0.02, 0.1, 0.9, 0.6]);
    transfer.image_data = photocraft_io::document_to_psd(&doc)?.image_data;
    transfer.promote_to_psb()?;
    fs::write(&psb, transfer.to_bytes()?)?;
    let encode = |path: &std::path::Path| {
        utf8_percent_encode(path.to_str().unwrap(), NON_ALPHANUMERIC).to_string()
    };
    let request = format!(
        "save\n{}\n{}\ncompact\npsb",
        encode(&out),
        encode(dir.path())
    );
    let run = |options: &str| -> anyhow::Result<String> {
        let mut engine = Command::new(env!("CARGO_BIN_EXE_importexport-photocraft-engine"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        write!(engine.stdin.take().unwrap(), "{request}{options}")?;
        let result = engine.wait_with_output()?;
        anyhow::ensure!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        Ok(String::from_utf8(result.stdout)?)
    };
    assert_eq!(run("\nreview")?.lines().next(), Some("REVIEW 1"));
    assert!(!out.exists());

    let notes = run("")?;
    assert!(
        notes.lines().any(|note| note == "APPEARANCE_DIFFERENCE 1"),
        "{notes:?}"
    );
    let bytes = fs::read(&out)?;
    let manifest = native::read_manifest(&bytes)?;
    assert!(manifest.thumbnail.is_some());
    assert!(manifest.composite.is_some());
    assert!(native::read_full_composite(&bytes)?.is_none());
    let saved = native::load_from_bytes(&bytes)?;
    assert_eq!(saved.layers.len(), 2);
    assert!(saved.layers[0].surface().unwrap().pixel(257, 256)[0] > 0.7);
    assert_eq!(saved.icc_profile, doc.icc_profile);
    Ok(())
}

#[test]
fn review_detects_sub_8bit_and_hdr_differences_before_publication() -> anyhow::Result<()> {
    for (depth, sample, edited_sample) in
        [(SampleType::U16, 0.5, 0.5005), (SampleType::F32, 3.0, 3.01)]
    {
        let dir = tempfile::tempdir()?;
        let psd = dir.path().join("transfer.psd");
        let path = dir.path().join("export.pcraft");
        let mut doc = Document::new("Review", Size::new(1, 1), ColorMode::Rgb, depth);
        let mut surface = Surface::new(doc.pixel_format());
        surface.write_pixel(0, 0, &[sample, 0.25, 0.0, 1.0]);
        doc.layers
            .push(Layer::new("Sample", LayerContent::Raster(surface)));
        let mut transfer = photocraft_io::document_to_psd(&doc)?;
        fs::write(&psd, transfer.to_bytes()?)?;
        assert!(
            matches!(export(&psd, &path, false, false, true)?, ExportOutcome::Saved(notes) if notes.is_empty())
        );
        let original = fs::read(&path)?;

        let surface = doc.layers[0].surface_mut().unwrap();
        surface.write_pixel(0, 0, &[edited_sample, 0.25, 0.0, 1.0]);
        transfer.image_data = photocraft_io::document_to_psd(&doc)?.image_data;
        fs::write(&psd, transfer.to_bytes()?)?;
        assert!(matches!(
            export(&psd, &path, true, false, true)?,
            ExportOutcome::NeedsReview { pixels: 1, .. }
        ));
        assert_eq!(fs::read(&path)?, original);
        let new_path = dir.path().join("new.pcraft");
        assert!(matches!(
            export(&psd, &new_path, false, false, true)?,
            ExportOutcome::NeedsReview { pixels: 1, .. }
        ));
        assert!(!new_path.exists());

        save(&psd, &path, true)?;
        let saved = native::load_path(&path)?;
        assert_eq!(saved.depth, depth);
        let pixel = saved.layers[0].surface().unwrap().pixel(0, 0);
        assert!((pixel[0] - sample).abs() < 0.00002);
    }
    Ok(())
}

#[test]
fn rgb8() -> anyhow::Result<()> {
    check(SampleType::U8)
}
#[test]
fn rgb16() -> anyhow::Result<()> {
    check(SampleType::U16)
}
#[test]
fn rgb32() -> anyhow::Result<()> {
    check(SampleType::F32)
}

#[test]
fn directory_bundle_merged() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let src = dir.path().join("dir.pcraft");
    let psd = dir.path().join("transfer.psd");
    let out = dir.path().join("flat.pcraft");
    let doc = fixture(SampleType::U8);
    native::PcraftWriter::new().save_dir(&doc, &src, &Default::default())?;
    open(&src, &psd, true)?;
    save(&psd, &out, false)?;
    let result = native::load_path(&out)?;
    assert_eq!(result.layers.len(), 1);
    let pixels = |d: &Document| photocraft_compose::render(d, d.bounds()).to_rgba8().pixels;
    assert_eq!(pixels(&result), pixels(&doc));
    Ok(())
}

#[test]
fn merged_indexed_open_keeps_transparency_in_rgb() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let src = dir.path().join("indexed.pcraft");
    let psd = dir.path().join("transfer.psd");
    let out = dir.path().join("rgb.pcraft");
    let mut doc = Document::new(
        "Indexed",
        Size::new(2, 1),
        ColorMode::Indexed,
        SampleType::U8,
    );
    doc.color_table = Some(photocraft_doc::ColorTable {
        colors: vec![[0, 0, 0], [255, 0, 0]],
        transparent: Some(0),
    });
    let mut pixels = Surface::new(doc.pixel_format());
    pixels.write_pixel(1, 0, &[1.0, 0.0, 0.0, 1.0]);
    doc.layers
        .push(Layer::new("Palette", LayerContent::Raster(pixels)));
    fs::write(&src, native::save_to_bytes(&doc, &Default::default())?)?;
    open(&src, &psd, true)?;
    save(&psd, &out, false)?;
    let result = native::load_path(&out)?;
    assert_eq!(result.mode, ColorMode::Rgb);
    assert_eq!(result.layers.len(), 1);
    assert!(result.color_table.is_none());
    let pixels = result.layers[0].surface().unwrap();
    assert_eq!(pixels.pixel(0, 0)[3], 0.0);
    assert_eq!(pixels.pixel(1, 0), vec![1.0, 0.0, 0.0, 1.0]);
    Ok(())
}

#[test]
fn reject_corruption_and_preserve_existing_file() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let src = dir.path().join("broken.pcraft");
    let psd = dir.path().join("transfer.psd");
    fs::write(&src, b"PK")?;
    assert!(open(&src, &psd, false).is_err());
    assert!(!psd.exists());
    fs::write(&psd, b"8BPS")?;
    assert!(save(&psd, &src, true).is_err());
    assert_eq!(fs::read(&src)?, b"PK");
    Ok(())
}

#[test]
fn reject_oversize_before_render() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let src = dir.path().join("huge.pcraft");
    let doc = Document::new(
        "test",
        Size::new(12000, 12000),
        ColorMode::Rgb,
        SampleType::U8,
    );
    fs::write(&src, native::save_to_bytes(&doc, &Default::default())?)?;
    assert!(open(&src, &dir.path().join("out.psd"), true).is_err());
    Ok(())
}
