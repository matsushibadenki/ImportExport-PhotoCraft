//! Exercises PhotoCraft's desktop menu handlers on the dual-app fixtures.
use std::{
    env, fs,
    path::{Path, PathBuf},
};

use photocraft_doc::{LayerContent, SmartSource};
use photocraft_engine::Session;
use photocraft_ui_egui::{PhotocraftApp, Services, menus};
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let root = args.next().ok_or("pass the dual-app fixture directory")?;
    let root = Path::new(&root).canonicalize()?;
    if args.next().as_deref() == Some("native-origin".as_ref()) {
        return native_origin(&root);
    }
    edit_original(&root)
}

fn app(writable: [PathBuf; 2]) -> Box<PhotocraftApp> {
    PhotocraftApp::new(
        Session::new(),
        Services {
            import: Some(Box::new(|name, bytes, options| {
                photocraft_io::import_with_options(name, bytes, options)
                    .map(|result| (result.document, result.warnings))
                    .map_err(|error| error.to_string())
            })),
            export: Some(Box::new(|doc, path, settings| {
                photocraft_io::export(doc, path, &settings.io_options())
                    .map(|result| (result.bytes, result.warnings))
                    .map_err(|error| error.to_string())
            })),
            write: Some(Box::new(move |path, bytes| {
                let path = Path::new(path);
                if !writable.iter().any(|destination| destination == path) {
                    return Err("not a linked-contents test output".into());
                }
                photocraft_format::atomic_write(path, bytes).map_err(|error| error.to_string())
            })),
            ..Services::default()
        },
    )
}

fn native_origin(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let absolute = root.join("absolute.pcraft");
    let relative = root.join("relative.pcraft");
    let mut app = app([absolute.clone(), relative.clone()]);
    let ctx = app.ctx().clone();
    app.run(
        "file.new",
        json!({"width": 256, "height": 128, "name": "Native links"}),
    )?;
    let mut links = Vec::new();
    for (asset, name, center) in [
        ("assets/Logo 100%.psd", "Native PSD", [52, 50]),
        ("assets/素材.psb", "Native PSB", [157, 82]),
    ] {
        let path = root.join(asset);
        let placed = app.run(
            "file.placeLinked",
            json!({"path": path, "center": center, "scale": 100}),
        )?;
        let id = placed["layer"]
            .as_u64()
            .ok_or("PhotoCraft did not place the link")?;
        app.run("layer.setProps", json!({"layer": id, "name": name}))?;
        links.push((photocraft_doc::LayerId(id), asset, path));
    }
    menus::invoke(&mut app, &ctx, "file.saveAs", json!({"path": absolute}))?;

    // Place Linked creates absolute paths. Use the same placements and assets
    // to make a second fixture with the portable paths accepted by .pcraft.
    let mut doc = app
        .session
        .active()
        .ok_or("missing parent")?
        .doc
        .as_ref()
        .clone();
    for (id, asset, path) in links {
        let layer = doc.layer_mut(id).ok_or("missing placed layer")?;
        let LayerContent::Smart(smart) = &mut layer.content else {
            return Err("expected a smart object".into());
        };
        assert_eq!(
            smart.source,
            SmartSource::Linked {
                path: path.to_str().ok_or("invalid asset path")?.into()
            }
        );
        assert!(
            smart.psd_raw.is_none(),
            "the fixture must be native PhotoCraft placement"
        );
        smart.source = SmartSource::Linked { path: asset.into() };
    }
    // Use a separate native save because replacing the fixture's stored paths
    // directly does not increment the editor's revision or preview cache.
    fs::write(
        &relative,
        photocraft_format::save_to_bytes(&doc, &Default::default())?,
    )?;
    println!("PhotoCraft placed both source files as external Smart Objects.");
    Ok(())
}

fn edit_original(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let source = root.join("external.psd");
    let source_path = source.to_str().ok_or("invalid fixture path")?;
    let output = root.join("linked-return.pcraft");
    let before = fs::read(&source)?;
    let mut app = app([source.clone(), output.clone()]);
    let ctx = app.ctx().clone();
    let parent_path = root.join("ps-edited.pcraft");
    app.open_path(parent_path.to_str().ok_or("invalid parent path")?)?;
    let id = app
        .session
        .active()
        .ok_or("parent did not open")?
        .doc
        .walk()
        .into_iter()
        .find(|(_, _, layer)| layer.name == "External asset")
        .ok_or("missing linked layer")?
        .2
        .id;
    app.run("layer.select", json!({"layer": id.0}))?;
    menus::invoke(&mut app, &ctx, "layer.smartObjects.editContents", json!({}))?;
    let child = app.session.active().ok_or("no contents document")?;
    assert_eq!(child.path.as_deref(), Some(source_path));
    let original = child.doc.top_layer().ok_or("no source layer")?;
    assert_eq!(
        child
            .doc
            .layer(original)
            .ok_or("source layer missing")?
            .name,
        "Original pixels"
    );
    app.run(
        "layer.setProps",
        json!({"layer": original.0, "name": "PhotoCraft linked child", "opacity": 0.62}),
    )?;
    app.run("layer.new.layer", json!({"name": "PhotoCraft cyan marker"}))?;
    app.run(
        "edit.fill",
        json!({"contents": "color", "color": "#17cbf2"}),
    )?;
    menus::invoke(&mut app, &ctx, "file.save", json!({}))?;

    let after = fs::read(&source)?;
    assert_ne!(
        before, after,
        "native Save must update the original external file"
    );
    let saved = photocraft_io::import("external.psd", &after)?.document;
    let edited = saved
        .layers
        .iter()
        .find(|layer| layer.name == "PhotoCraft linked child")
        .ok_or("missing saved child")?;
    assert!((edited.opacity - 0.62).abs() < 0.005);
    assert!(
        saved
            .layers
            .iter()
            .any(|layer| layer.name == "PhotoCraft cyan marker")
    );

    assert!(app.session.set_active(0));
    let parent = app.session.active().ok_or("missing parent")?;
    let layer = parent.doc.layer(id).ok_or("missing parent link")?;
    let LayerContent::Smart(smart) = &layer.content else {
        return Err("expected a smart object".into());
    };
    let SmartSource::Linked { path } = &smart.source else {
        return Err("expected the smart object to remain linked".into());
    };
    assert_eq!(
        photocraft_io::doc_path::resolve(path, Some(&parent_path))?,
        source
    );
    menus::invoke(
        &mut app,
        &ctx,
        "file.saveAs",
        json!({"path": output.to_str().ok_or("invalid output path")?}),
    )?;
    fs::write(root.join("phase.txt"), "link-verify\n")?;
    println!("PhotoCraft Edit Contents and Save kept the external PSD and its editable layers.");
    Ok(())
}
