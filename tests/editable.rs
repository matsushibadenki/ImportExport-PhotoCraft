use importexport_photocraft_engine::{open, save};
use photocraft_color::{Color, ColorMode, SampleType};
use photocraft_doc::text::{CharStyle, TextRun, TextShape};
use photocraft_doc::{
    Adjustment, Document, Fill, Layer, LayerContent, NamedPath, Path, ShapeLayer, ShapeStroke,
    SmartObject, SmartSource, Subpath, TextLayer,
};
use photocraft_format as native;
use photocraft_geom::{Affine, Size};
use photocraft_raster::Surface;
use std::fs;

fn editable_document() -> Document {
    let mut doc = Document::new(
        "Editable",
        Size::new(256, 128),
        ColorMode::Rgb,
        SampleType::U8,
    );
    let path = Path::new(vec![Subpath::polygon(&[
        (16.0, 16.0),
        (88.0, 16.0),
        (88.0, 104.0),
        (16.0, 104.0),
    ])]);
    doc.paths.push(NamedPath {
        name: "Outline".into(),
        path: path.clone(),
        psd_raw: None,
        symmetry: None,
    });
    let shape = ShapeLayer {
        path,
        fill: Some(Fill::Solid(Color::rgb(0.2, 0.4, 0.8))),
        stroke: Some(ShapeStroke {
            width: 4.0,
            ..Default::default()
        }),
        ..Default::default()
    };
    let style = CharStyle {
        font_family: "Arial".into(),
        size_pt: 18.0,
        ..Default::default()
    };
    let text = TextLayer {
        text: "Old text".into(),
        font_family: style.font_family.clone(),
        size_pt: style.size_pt,
        shape: TextShape::Box {
            x: 0.0,
            y: 0.0,
            width: 130.0,
            height: 64.0,
        },
        transform: Affine::translate(108.0, 26.0),
        ..Default::default()
    };
    let mut text = text;
    let mut engine = photocraft_text::TextEngine::with_system_fonts();
    let (layout, cache) = engine.render(&text, 72.0, doc.pixel_format());
    text.psd_raw = photocraft_text::psd::build_tysh(&text, 72.0, layout.bounds()).map(Into::into);
    assert!(text.psd_raw.is_some());
    text.cache = Some(cache.surface);
    // Simulate a document whose editable data moved ahead of the stored descriptor and bitmap.
    text.text = "Größe!".into();
    text.runs = vec![
        TextRun {
            len: "Gr".len(),
            style: style.clone(),
        },
        TextRun {
            len: "öße!".len(),
            style: CharStyle {
                faux_bold: true,
                underline: true,
                ..style
            },
        },
    ];
    let mut adjustment = Layer::new(
        "Contrast",
        LayerContent::Adjustment(Adjustment::BrightnessContrast {
            brightness: 19.0,
            contrast: 32.0,
            legacy: false,
        }),
    );
    adjustment.clipped = true;
    doc.layers.push(Layer::group(
        "Editable",
        vec![
            Layer::new("Vector", LayerContent::Shape(shape)),
            adjustment,
            Layer::new("Type", LayerContent::Text(text)),
        ],
    ));
    doc
}

#[test]
fn editable_vector_adjustment_and_current_text_survive_both_directions() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let src = dir.path().join("editable.pcraft");
    let transfer = dir.path().join("transfer.psd");
    let out = dir.path().join("roundtrip.pcraft");
    let doc = editable_document();
    let bytes = native::save_to_bytes(&doc, &Default::default())?;
    fs::write(&src, &bytes)?;
    let notes = open(&src, &transfer, false)?;
    assert!(
        !notes.iter().any(|note| note.contains("written as pixels")),
        "{notes:?}"
    );
    save(&transfer, &out, false)?;
    let saved = native::load_path(&out)?;
    let layers = saved.layers[0].children().unwrap();
    let LayerContent::Shape(shape) = &layers[0].content else {
        panic!("Shape was not editable")
    };
    let LayerContent::Adjustment(Adjustment::BrightnessContrast {
        brightness,
        contrast,
        legacy,
    }) = &layers[1].content
    else {
        panic!("Brightness/Contrast was not editable");
    };
    let LayerContent::Text(text) = &layers[2].content else {
        panic!("Text was not editable")
    };
    assert_eq!(shape.path, doc.paths[0].path);
    assert_eq!(shape.stroke.as_ref().unwrap().width, 4.0);
    assert!(
        shape
            .cache
            .as_ref()
            .is_some_and(|c| c.pixel(47, 48)[3] > 0.9)
    );
    assert_eq!((*brightness, *contrast, *legacy), (19.0, 32.0, false));
    assert!(layers[1].clipped);
    assert_eq!(text.text, "Größe!");
    assert_eq!(text.char_runs().len(), 2);
    if photocraft_text::fonts::installed_catalog()
        .by_postscript_name("ArialMT")
        .is_some()
    {
        assert_eq!(
            text.char_runs()[0].style.postscript_name.as_deref(),
            Some("ArialMT")
        );
    }
    assert!(text.char_runs()[1].style.faux_bold && text.char_runs()[1].style.underline);
    assert!(
        text.cache
            .as_ref()
            .is_some_and(|c| !c.content_bounds().is_empty())
    );
    assert_eq!(saved.paths[0].path, doc.paths[0].path);
    assert_eq!(fs::read(&src)?, bytes);
    if std::env::var_os("PHOTOCRAFT_HOST_FIXTURE").is_some() {
        fs::create_dir_all("target/host-fixtures")?;
        fs::copy(&src, "target/host-fixtures/editable.pcraft")?;
    }
    Ok(())
}

#[test]
fn relative_smart_object_remains_editable_as_embedded_content() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let src = dir.path().join("project.pcraft");
    let contents = dir.path().join("asset.pcraft");
    let scratch = tempfile::tempdir()?;
    let transfer = scratch.path().join("transfer.psd");
    let out = scratch.path().join("project.pcraft");

    let mut asset = Document::new("Source", Size::new(8, 8), ColorMode::Rgb, SampleType::U8);
    let mut surface = Surface::new(asset.pixel_format());
    surface.fill_rect(asset.bounds(), &[0.25, 0.4, 0.7, 1.0]);
    asset.layers.push(Layer::new(
        "Original pixels",
        LayerContent::Raster(surface.clone()),
    ));
    fs::write(
        &contents,
        native::save_to_bytes(&asset, &Default::default())?,
    )?;
    let mut project = Document::new("Project", Size::new(16, 16), ColorMode::Rgb, SampleType::U8);
    let smart = SmartObject::new(
        SmartSource::Linked {
            path: "asset.pcraft".into(),
        },
        Affine::IDENTITY,
        Some(surface),
    );
    project
        .layers
        .push(Layer::new("Smart", LayerContent::Smart(smart)));
    fs::write(&src, native::save_to_bytes(&project, &Default::default())?)?;
    let notes = open(&src, &transfer, false)?;
    assert!(
        notes.iter().any(|note| note.contains("was embedded")),
        "{notes:?}"
    );
    save(&transfer, &out, false)?;
    let back = native::load_path(&out)?;
    let LayerContent::Smart(smart) = &back.layers[0].content else {
        panic!("Smart object was not editable")
    };
    assert!(photocraft_io::linked::is_embedded(
        &back.metadata,
        &smart.source
    ));
    let SmartSource::Linked { path } = &smart.source else {
        panic!("Expected PSD's source reference")
    };
    let (_, embedded) = photocraft_io::linked::embedded_payload(&back.metadata, path).unwrap();
    assert_eq!(
        photocraft_io::import("embedded.psb", embedded)?
            .document
            .layers[0]
            .name,
        "Original pixels"
    );
    if std::env::var_os("PHOTOCRAFT_HOST_FIXTURE").is_some() {
        fs::create_dir_all("target/host-fixtures")?;
        fs::copy(&src, "target/host-fixtures/linked.pcraft")?;
        fs::copy(&contents, "target/host-fixtures/asset.pcraft")?;
    }
    Ok(())
}
