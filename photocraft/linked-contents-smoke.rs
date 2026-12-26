//! Exercises PhotoCraft's desktop menu handlers on the dual-app fixtures.
use std::{env, fs, path::Path};

use photocraft_doc::{LayerContent, SmartSource};
use photocraft_engine::Session;
use photocraft_ui_egui::{PhotocraftApp, Services, menus};
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = env::args_os()
        .nth(1)
        .ok_or("pass the dual-app fixture directory")?;
    let root = Path::new(&root).canonicalize()?;
    let source = root.join("external.psd");
    let source_path = source.to_str().ok_or("invalid fixture path")?;
    let output = root.join("linked-return.pcraft");
    let before = fs::read(&source)?;
    let writable = [source.clone(), output.clone()];
    let services = Services {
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
    };
    let mut app = PhotocraftApp::new(Session::new(), services);
    let ctx = app.ctx().clone();
    let parent = root.join("ps-edited.pcraft");
    app.open_path(parent.to_str().ok_or("invalid parent path")?)?;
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
    assert_eq!(
        smart.source,
        SmartSource::Linked {
            path: source_path.into()
        }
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
