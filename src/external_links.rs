//! Preserve Photoshop's original external-link records while exposing an
//! editable filesystem path in PhotoCraft's document model.
use craft_psd::descriptor::Descriptor;
use craft_psd::smart::{SmartObject as PsdSmartObject, is_linked_layer_key, iter_linked_records};
use photocraft_doc::{Document, Layer, LayerContent, SmartObject, SmartSource};
use std::collections::{HashMap, hash_map::Entry};

pub fn for_photocraft(doc: &mut Document) {
    let paths = paths_by_id(doc);
    visit_smart(&mut doc.layers, &mut |smart| {
        if let SmartSource::Linked { path } = &mut smart.source
            && let Some(local) = paths.get(path.as_str())
        {
            path.clone_from(local);
        }
    });
}

pub fn for_photoshop(doc: &mut Document) {
    let paths = paths_by_id(doc);
    visit_smart(&mut doc.layers, &mut |smart| {
        let SmartSource::Linked { path } = &mut smart.source else {
            return;
        };
        let Some(placement) = smart.psd_raw.as_ref().and_then(|raw| {
            PsdSmartObject::from_placed_layer_data(raw)
                .or_else(|_| PsdSmartObject::from_placed_layer(raw))
                .ok()
        }) else {
            return;
        };
        // A relinked or embedded source uses the current source. Only restore
        // the matching original record, including its cached data and ID.
        if paths.get(placement.uuid.as_str()) == Some(path) {
            *path = placement.uuid;
        }
    });
}

fn visit_smart(layers: &mut [Layer], edit: &mut impl FnMut(&mut SmartObject)) {
    for layer in layers {
        if let LayerContent::Smart(smart) = &mut layer.content {
            edit(smart);
        }
        if let Some(children) = layer.children_mut() {
            visit_smart(children, edit);
        }
    }
}

fn paths_by_id(doc: &Document) -> HashMap<String, String> {
    let mut paths = HashMap::<String, Option<String>>::new();
    for (_, key, data) in &doc.metadata.psd_global_blocks {
        if !is_linked_layer_key(key) {
            continue;
        }
        for record in iter_linked_records(data) {
            let Some((id, item)) = record.uuid_str().zip(record.item()) else {
                continue;
            };
            let local = local_path(item);
            match paths.entry(id.to_owned()) {
                Entry::Vacant(entry) => {
                    entry.insert(local);
                }
                Entry::Occupied(mut entry) if entry.get() != &local => {
                    entry.insert(None);
                }
                _ => {}
            }
        }
    }
    paths
        .into_iter()
        .filter_map(|(id, path)| Some((id, path?)))
        .collect()
}

fn local_path(item: &[u8]) -> Option<String> {
    if !item.starts_with(b"liFE") {
        return None;
    }
    let id_len = usize::from(*item.get(8)?);
    let name = 9 + id_len;
    let name_units = u32::from_be_bytes(*item.get(name..)?.first_chunk::<4>()?) as usize;
    // Filename length and UTF-16, file type, creator, and embedded-data length.
    let flag = (name + 4 + 4 + 4 + 8).checked_add(name_units.checked_mul(2)?)?;
    let mut descriptor = item.get(flag + 1..)?;
    if *item.get(flag)? != 0 {
        let (_, used) = Descriptor::parse_prefix(descriptor.get(4..)?).ok()?;
        descriptor = descriptor.get(4 + used..)?;
    }
    let (link, _) = Descriptor::parse_prefix(descriptor.get(4..)?).ok()?;
    if link.get("elementReference").is_some() {
        return None;
    }
    // The transfer PSD is temporary and cannot serve as a relative base.
    // No file access is needed to carry over an absolute local reference.
    ["fullPath", "originalPath"].into_iter().find_map(|key| {
        let raw = link.get_text(key)?;
        craft_docpath::resolve_absolute(raw.trim_end_matches('\0'), None)
            .ok()?
            .to_str()
            .map(str::to_owned)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft_psd::descriptor::{UnicodeString, Value};
    use photocraft_color::{ColorMode, SampleType};
    use photocraft_geom::{Affine, Size};
    use std::sync::Arc;

    fn record(id: &str, descriptor: Descriptor) -> Vec<u8> {
        let mut item = b"liFE".to_vec();
        item.extend(8u32.to_be_bytes());
        item.push(id.len() as u8);
        item.extend(id.as_bytes());
        item.extend(1u32.to_be_bytes());
        item.extend(0u16.to_be_bytes());
        item.extend(b"8BPS    ");
        item.extend(0u64.to_be_bytes());
        item.push(0);
        item.extend(16u32.to_be_bytes());
        item.extend(descriptor.to_bytes());
        let mut framed = (item.len() as u64).to_be_bytes().to_vec();
        framed.extend(item);
        framed.resize(framed.len().next_multiple_of(4), 0);
        framed
    }

    fn path_value(path: &str) -> Value {
        Value::Text(UnicodeString::new_nul(path))
    }

    #[test]
    fn real_path_and_original_psd_link_are_kept_without_loading_the_asset() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("素材 A.psd");
        let local = path.to_str().unwrap();
        let mut doc = Document::new(
            "External asset",
            Size::new(8, 8),
            ColorMode::Rgb,
            SampleType::U8,
        );
        let raw = Arc::new(record(
            "source-id",
            Descriptor::new("ExternalFileLink")
                .with("fullPath", path_value("file://remote-host/a.psd"))
                .with("originalPath", path_value(local)),
        ));
        doc.metadata
            .psd_global_blocks
            .push((*b"8BIM", *b"lnkE", raw.clone()));
        let mut smart = SmartObject::new(
            SmartSource::Linked {
                path: "source-id".into(),
            },
            Affine::IDENTITY,
            None,
        );
        let mut placed = b"soLD".to_vec();
        placed.extend(4u32.to_be_bytes());
        placed.extend(16u32.to_be_bytes());
        placed.extend(
            Descriptor::new("null")
                .with("Idnt", path_value("source-id"))
                .to_bytes(),
        );
        smart.psd_raw = Some(placed.into());
        doc.layers
            .push(Layer::new("External", LayerContent::Smart(smart)));
        for_photocraft(&mut doc);
        let source = |doc: &Document| match &doc.layers[0].content {
            LayerContent::Smart(smart) => smart.source.clone(),
            _ => unreachable!(),
        };
        assert_eq!(source(&doc), SmartSource::Linked { path: local.into() });
        for_photoshop(&mut doc);
        assert_eq!(
            source(&doc),
            SmartSource::Linked {
                path: "source-id".into()
            }
        );
        assert_eq!(doc.metadata.psd_global_blocks[0].2, raw);
        for_photocraft(&mut doc);
        let LayerContent::Smart(smart) = &mut doc.layers[0].content else {
            unreachable!()
        };
        smart.source = SmartSource::Linked {
            path: "different.psd".into(),
        };
        for_photoshop(&mut doc);
        assert_eq!(
            source(&doc),
            SmartSource::Linked {
                path: "different.psd".into()
            }
        );
    }
}
