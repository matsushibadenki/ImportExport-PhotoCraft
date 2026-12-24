use super::*;
use image::Rgba;
use tempfile::tempdir;

#[test]
fn layered_file_with_unicode_names_and_tile_boundaries() -> Result<()> {
    let dir = tempdir()?;
    let file = dir.path().join("夜 空 100% #.pcraft");
    let mut bottom = RgbaImage::new(259, 257);
    bottom.put_pixel(256, 256, Rgba([30, 60, 90, 128]));
    let top = RgbaImage::from_pixel(259, 257, Rgba([210, 38, 35, 255]));
    let profile = craft_cms::Builtin::DisplayP3.profile().to_bytes();
    color::write(&image_path(dir.path(), 0), &bottom, &profile)?;
    bottom.save(dir.path().join("reference.png"))?;
    top.save(image_path(dir.path(), 1))?;
    let req = format!(
        "save\n{}\n{}\n1\t{}\n0\t{}",
        encoded(file.to_str().unwrap()),
        encoded(dir.path().to_str().unwrap()),
        encoded("雪\t空\n%"),
        encoded("隐藏")
    );
    dispatch(&req)?;
    let bytes = std::fs::read(&file)?;
    let doc = format::load_from_bytes(&bytes)?;
    assert_eq!(doc.size, Size::new(259, 257));
    assert_eq!(doc.layers.len(), 2);
    assert_eq!(doc.icc_profile.as_ref(), Some(&profile));
    for data in [
        format::read_thumbnail(&bytes)?.unwrap(),
        format::read_full_composite(&bytes)?.unwrap(),
    ] {
        let mut decoder = image::codecs::png::PngDecoder::new(Cursor::new(data))?;
        assert_eq!(
            image::ImageDecoder::icc_profile(&mut decoder)?.unwrap(),
            *profile
        );
    }
    assert_eq!(doc.layers[0].name, "雪\t空\n%");
    assert!(!doc.layers[1].visible);
    assert!(format::read_thumbnail(&bytes)?.is_some());
    assert!(format::read_full_composite(&bytes)?.is_some());
    let out = tempdir()?;
    import(&file, out.path(), false)?;
    assert_eq!(image::open(image_path(out.path(), 0))?.into_rgba8(), bottom);
    assert_eq!(color::export_profile(out.path())?, profile);
    let meta = import(&file, out.path(), true)?;
    assert!(meta.starts_with("259\t257\tlayers\t0\n1\t"));
    assert_eq!(image::open(image_path(out.path(), 1))?.into_rgba8(), top);
    assert!(dispatch(&req).is_err());
    assert_eq!(std::fs::read(&file)?, bytes);
    Ok(())
}

#[test]
fn native_document_without_previews_and_group() -> Result<()> {
    let dir = tempdir()?;
    let mut doc = Document::new(
        "Example",
        Size::new(11, 14),
        ColorMode::Rgb,
        SampleType::U16,
    );
    let mut layer = Layer::raster("Red", doc.pixel_format());
    layer
        .surface_mut()
        .unwrap()
        .write_pixel(2, 3, &[1., 0., 0., 1.]);
    layer.opacity = 0.5;
    doc.layers.push(Layer::group("Group", vec![layer]));
    let zip = dir.path().join("group.pcraft");
    let folder = dir.path().join("bundle.pcraft");
    std::fs::write(&zip, format::save_to_bytes(&doc, &Default::default())?)?;
    format::PcraftWriter::new().save_dir(&doc, &folder, &Default::default())?;
    for file in [zip, folder] {
        let meta = import(&file, dir.path(), true)?;
        assert!(meta.starts_with("11\t14\tlayers"));
        let img = image::open(image_path(dir.path(), 0))?.into_rgba8();
        assert_eq!(img.get_pixel(2, 3).0, [255, 0, 0, 128]);
        assert_eq!(img.get_pixel(0, 0)[3], 0);
    }
    Ok(())
}

#[test]
fn invalid_inputs_never_create_a_document() -> Result<()> {
    let dir = tempdir()?;
    let file = dir.path().join("file.pcraft");
    assert!(check_size(Size::new(16384, 1), 1).is_err());
    assert!(check_size(Size::new(8192, 8192), 3).is_err());
    assert!(dispatch("save\nfile\n.\n").is_err());
    assert!(export(&file, dir.path(), &[]).is_err());
    RgbaImage::new(10, 10).save(image_path(dir.path(), 0))?;
    RgbaImage::new(10, 11).save(image_path(dir.path(), 1))?;
    assert!(export(&file, dir.path(), &[(true, "A".into()), (true, "B".into())]).is_err());
    assert!(!file.exists());
    std::fs::write(&file, b"PK\x03\x04")?;
    assert!(import(&file, dir.path(), false).is_err());
    Ok(())
}

#[test]
fn untagged_export_is_blocked_and_mismatch_keeps_original_layers() -> Result<()> {
    let dir = tempdir()?;
    let file = dir.path().join("mismatch.pcraft");
    let first = image_path(dir.path(), 0);
    let pixels = RgbaImage::from_pixel(100, 80, Rgba([35, 23, 80, 255]));
    pixels.save(&first)?;
    let layers = [(true, "A".into()), (true, "B".into())];
    pixels.save(image_path(dir.path(), 1))?;
    RgbaImage::new(100, 80).save(dir.path().join("reference.png"))?;
    assert_eq!(
        export(&file, dir.path(), &layers).unwrap_err().to_string(),
        "ICC_MISSING"
    );
    color::write(&first, &pixels, &craft_cms::builtin::srgb_v2())?;
    assert_eq!(export(&file, dir.path(), &layers)?, "proof");
    let doc = format::load_path(&file)?;
    assert!(!doc.layers[0].visible);
    assert_eq!(doc.layers[0].children().unwrap().len(), 2);
    assert_eq!(composite(&doc)?, RgbaImage::new(100, 80));
    let out = tempdir()?;
    assert!(import(&file, out.path(), true)?.starts_with("100\t80\tlayers\t2\n"));
    assert_eq!(image::open(image_path(out.path(), 0))?.into_rgba8(), pixels);
    Ok(())
}

#[test]
fn vertical_text_box_uses_stored_glyphs_and_renders_effects() -> Result<()> {
    use photocraft_doc::{
        Effect, TextLayer,
        text::{Orientation, TextShape},
    };
    let dir = tempdir()?;
    let path = dir.path().join("type.pcraft");
    let mut doc = Document::new("文字", Size::new(90, 100), ColorMode::Rgb, SampleType::U8);
    let mut surface = Surface::new(doc.pixel_format());
    for y in [20, 40] {
        surface.fill_rect(
            photocraft_geom::Rect::new(30, y, 42, y + 12),
            &[1., 0., 0., 1.],
        );
    }
    let text = TextLayer {
        text: "縦書".into(),
        orientation: Orientation::Vertical,
        shape: TextShape::Box {
            x: 20.,
            y: 10.,
            width: 40.,
            height: 80.,
        },
        cache: Some(surface),
        cache_from_file: Some(true),
        ..Default::default()
    };
    let mut layer = Layer::new("Type", LayerContent::Text(text));
    layer.effects.items.push(Effect::default_drop_shadow());
    doc.layers.push(layer);
    std::fs::write(&path, format::save_to_bytes(&doc, &Default::default())?)?;
    let meta = import(&path, dir.path(), true)?;
    assert!(meta.contains("layers"));
    let pixels = image::open(image_path(dir.path(), 0))?.into_rgba8();
    assert_eq!(pixels.get_pixel(32, 42).0, [255, 0, 0, 255]);
    assert!(pixels.get_pixel(44, 52)[3] > 0, "shadow missing");
    if let LayerContent::Text(text) = &mut doc.layers[0].content {
        text.cache = None;
    }
    std::fs::write(&path, format::save_to_bytes(&doc, &Default::default())?)?;
    assert_eq!(
        import(&path, dir.path(), false).unwrap_err().to_string(),
        "MISSING_PIXELS"
    );
    Ok(())
}

#[test]
fn wide_gamut_reference() -> Result<()> {
    use craft_cms::{Builtin, Intent, Transform};
    let dir = tempdir()?;
    let icc = Builtin::DisplayP3.profile().to_bytes();
    let rgba = [120, 175, 70, 255];
    let pixels = RgbaImage::from_pixel(80, 60, Rgba(rgba));
    color::write(&image_path(dir.path(), 0), &pixels, &icc)?;
    let path = dir.path().join("P3.pcraft");
    export(&path, dir.path(), &[(true, "P3".into())])?;
    let doc = format::load_path(&path)?;
    assert_eq!(doc.icc_profile.unwrap(), icc);
    let t = Transform::new(
        Builtin::DisplayP3.profile(),
        Builtin::Srgb.profile(),
        Intent::RelativeColorimetric,
        true,
    )?;
    let mut target = [0u8; 4];
    t.convert_u8(&rgba, 4, &mut target, 4, true)?;
    let output = Path::new("target");
    std::fs::create_dir_all(output)?;
    std::fs::copy(&path, output.join("P3.pcraft"))?;
    std::fs::write(output.join("P3-expected.txt"), format!("{target:?}"))?;
    Ok(())
}

#[test]
fn masks_blending_and_invalid_profile_are_handled() -> Result<()> {
    use photocraft_doc::LayerMask;
    let dir = tempdir()?;
    let path = dir.path().join("mask.pcraft");
    let mut doc = Document::new("Mask", Size::new(10, 10), ColorMode::Rgb, SampleType::U8);
    let mut base = Layer::raster("Base", doc.pixel_format());
    base.surface_mut()
        .unwrap()
        .fill_rect(doc.bounds(), &[1., 0., 0., 1.]);
    let mut top = Layer::raster("Masked", doc.pixel_format());
    top.surface_mut()
        .unwrap()
        .fill_rect(doc.bounds(), &[0., 1., 0., 1.]);
    top.blend = BlendMode::Multiply;
    let mut mask = LayerMask::hide_all();
    mask.surface.write_pixel(4, 6, &[1.]);
    top.mask = Some(mask);
    doc.layers.push(base);
    doc.layers.push(top);
    std::fs::write(&path, format::save_to_bytes(&doc, &Default::default())?)?;
    assert!(import(&path, dir.path(), true)?.contains("flat"));
    let image = image::open(image_path(dir.path(), 0))?.into_rgba8();
    assert_eq!(image.get_pixel(4, 6).0, [0, 0, 0, 255]);
    assert_eq!(image.get_pixel(4, 7).0, [255, 0, 0, 255]);
    doc.icc_profile = Some(craft_cms::Builtin::GrayGamma22.profile().to_bytes());
    assert!(color::render_profile(&doc).is_err());
    doc.mode = ColorMode::Grayscale;
    let rgb = color::render_profile(&doc)?;
    assert_eq!(
        craft_cms::Profile::parse(&rgb)?.color_space,
        craft_cms::ColorSpace::Rgb
    );
    Ok(())
}
