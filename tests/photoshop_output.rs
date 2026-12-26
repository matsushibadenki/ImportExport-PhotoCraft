//! Run after tests/photoshop.jsx in Photoshop.
use photocraft_format::load_path;
use std::path::Path;

#[test]
#[ignore = "requires Photoshop host test output"]
fn compare_photoshop_exports() -> anyhow::Result<()> {
    let status = std::fs::read_to_string("target/photoshop-result.txt")?;
    let (_, rest) = status
        .trim_start_matches('\u{feff}')
        .strip_prefix("PASS ")
        .expect("Host test failed")
        .split_once(' ')
        .unwrap();
    let dir = Path::new(rest.split("  /").next().unwrap().trim());
    let original = load_path(Path::new("samples/Orbit.pcraft"))?;
    let result = load_path(&dir.join("16.pcraft"))?;
    assert_eq!(original.icc_profile, result.icc_profile);
    assert_eq!(original.depth, result.depth);
    assert_eq!(original.size, result.size);
    let render =
        |d: &photocraft_doc::Document| photocraft_compose::render(d, d.bounds()).to_rgba8().pixels;
    let before = render(&original);
    let after = render(&result);
    let compact_bytes = std::fs::read(dir.join("compact.pcraft"))?;
    let compact = photocraft_format::load_from_bytes(&compact_bytes)?;
    let compact_manifest = photocraft_format::read_manifest(&compact_bytes)?;
    assert!(compact_manifest.thumbnail.is_some() && compact_manifest.composite.is_some());
    assert!(photocraft_format::read_full_composite(&compact_bytes)?.is_none());
    assert_eq!(compact.icc_profile, result.icc_profile);
    assert_eq!(compact.depth, result.depth);
    assert_eq!(render(&compact), after);
    let visible = |pixel: &[u8]| -> [u16; 4] {
        let a = u16::from(pixel[3]);
        [
            u16::from(pixel[0]) * a,
            u16::from(pixel[1]) * a,
            u16::from(pixel[2]) * a,
            a * 255,
        ]
    };
    let max_error = before
        .as_chunks::<4>()
        .0
        .iter()
        .zip(after.as_chunks::<4>().0)
        .flat_map(|(a, b)| {
            visible(a)
                .into_iter()
                .zip(visible(b))
                .map(|(x, y)| x.abs_diff(y))
        })
        .max()
        .unwrap();
    println!(
        "16-bit chart: peak visible RGBA8 difference {:.3}",
        f32::from(max_error) / 255.
    );
    assert!(max_error <= 510);
    let rgb8 = load_path(&dir.join("日本語 中文 %.pcraft"))?;
    for name in ["second.pcraft", "flat.pcraft"] {
        let saved = load_path(&dir.join(name))?;
        assert_eq!(rgb8.icc_profile, saved.icc_profile);
        assert_eq!(render(&rgb8), render(&saved));
    }
    let edited = load_path(&dir.join("edited.pcraft"))?;
    let layers = edited.layers[0].children().unwrap();
    let photocraft_doc::LayerContent::Text(text) = &layers[2].content else {
        panic!("Photoshop text was rasterized");
    };
    assert_eq!(text.text, "Edited in Photoshop");
    assert_eq!(
        text.char_runs()[0].style.postscript_name.as_deref(),
        Some("ArialMT")
    );
    let photocraft_doc::LayerContent::Adjustment(photocraft_doc::Adjustment::BrightnessContrast {
        brightness,
        contrast,
        legacy,
    }) = &layers[1].content
    else {
        panic!("Photoshop adjustment was rasterized");
    };
    assert_eq!((*brightness, *contrast, *legacy), (19.0, 32.0, false));
    assert!(layers[1].clipped);
    let photocraft_doc::LayerContent::Shape(shape) = &layers[0].content else {
        panic!("Photoshop shape was rasterized");
    };
    assert_eq!(shape.stroke.as_ref().unwrap().width, 4.0);
    let smart = load_path(&dir.join("smart.pcraft"))?;
    let photocraft_doc::LayerContent::Smart(object) = &smart.layers[0].content else {
        panic!("Photoshop smart object was rasterized");
    };
    assert!(photocraft_io::linked::is_embedded(
        &smart.metadata,
        &object.source
    ));
    Ok(())
}
