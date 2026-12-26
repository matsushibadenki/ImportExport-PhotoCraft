//! Map external source paths to Photoshop linked-layer records and back.
use craft_psd::TaggedBlock;
use craft_psd::descriptor::{Descriptor, UnicodeString, Value, VersionedDescriptor};
use craft_psd::smart::{
    SmartObject as PsdSmartObject, encode_embedded_file, is_linked_layer_key, iter_linked_records,
};
use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
use photocraft_doc::{Document, Layer, LayerContent, SmartContentsId, SmartObject, SmartSource};
use photocraft_io::smart_map::{PlacedSpec, plld_bytes, sold_bytes, uuid_from};
use std::{
    collections::{BTreeMap, HashMap, HashSet, hash_map::Entry},
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};

pub fn for_photocraft(doc: &mut Document, destination: &Path) {
    let paths = paths_by_id(doc);
    visit_smart(&mut doc.layers, &mut |_, smart| {
        if let SmartSource::Linked { path } = &mut smart.source
            && let Some(local) = paths.get(path.as_str())
        {
            *path = project_path(local, destination);
        }
    });
}

fn project_path(local: &str, destination: &Path) -> String {
    let source = Path::new(local);
    // Save a portable path for assets shipped alongside the project. The
    // transfer PSD's temporary location is never a base for a .pcraft link.
    if layered_extension(source).is_some()
        && let Ok(destination) = std::path::absolute(destination)
        && let Some(relative) = destination
            .parent()
            .and_then(|base| source.strip_prefix(base).ok())
        && let Some(relative) = relative.to_str()
        && photocraft_io::doc_path::resolve(relative, Some(&destination)).as_deref() == Ok(source)
    {
        return relative.to_owned();
    }
    local.to_owned()
}

#[derive(Default)]
pub struct TransferLinks {
    // The encoder needs a source to reconstruct editable smart filter masks.
    // Only those records use temporary embedded data, replaced before writing.
    cached: HashSet<String>,
    external: Vec<u8>,
}

impl TransferLinks {
    pub fn finish(self, psd: &mut craft_psd::PsdFile) {
        if self.cached.is_empty() {
            return;
        }
        psd.global_blocks.retain_mut(|block| {
            if !is_linked_layer_key(&block.key)
                || !iter_linked_records(&block.data)
                    .any(|record| record.uuid_str().is_some_and(|id| self.cached.contains(id)))
            {
                return true;
            }
            block.data = iter_linked_records(&block.data)
                .filter(|record| record.uuid_str().is_none_or(|id| !self.cached.contains(id)))
                .flat_map(|record| record.raw.iter().copied())
                .collect();
            block.padding = None;
            !block.data.is_empty()
        });
        if let Some(block) = psd
            .global_blocks
            .iter_mut()
            .find(|block| &block.key == b"lnkE" && complete_block(&block.data))
        {
            block.data.extend(self.external);
            block.padding = None;
        } else {
            let mut block = TaggedBlock::new(*b"lnkE", self.external);
            if psd.written_version().is_psb() {
                block.signature = *b"8B64";
            }
            psd.global_blocks.push(block);
        }
    }
}

pub fn for_photoshop(
    doc: &mut Document,
    document_path: &Path,
    warnings: &mut Vec<String>,
) -> TransferLinks {
    let paths = paths_by_id(doc);
    let mut used: HashSet<_> = doc
        .metadata
        .psd_global_blocks
        .iter()
        .filter(|(_, key, _)| is_linked_layer_key(key))
        .flat_map(|(_, _, data)| {
            iter_linked_records(data).filter_map(|record| record.uuid_str().map(str::to_owned))
        })
        .collect();
    let mut native_sources = BTreeMap::<(SmartContentsId, PathBuf), NativeLink>::new();
    let mut external = Vec::new();
    let mut filter_sources = Vec::new();
    let mut remaining_cache_bytes = 256 << 20;
    let dpi = f64::from(doc.resolution_dpi);

    visit_smart(&mut doc.layers, &mut |layer, smart| {
        let SmartSource::Linked { path } = &smart.source else {
            return;
        };
        // Restore original records when their stored and current paths match.
        let resolved = photocraft_io::doc_path::resolve(path, Some(document_path)).ok();
        if let Some(placement) = smart.psd_raw.as_ref().and_then(|raw| {
            PsdSmartObject::from_placed_layer_data(raw)
                .or_else(|_| PsdSmartObject::from_placed_layer(raw))
                .ok()
        }) && paths
            .get(placement.uuid.as_str())
            .is_some_and(|saved| saved == path || resolved.as_deref() == Some(Path::new(saved)))
        {
            smart.source = SmartSource::Linked {
                path: placement.uuid,
            };
            return;
        }
        // Some embedded PSD sources use a UUID-shaped Linked value internally.
        if used.contains(path) {
            return;
        }
        let Some(resolved) = resolved.filter(|p| p.to_str().is_some_and(craft_docpath::is_local))
        else {
            return;
        };
        let Some(version) = layered_extension(&resolved) else {
            return;
        };
        let link = native_sources
            .entry((smart.contents_id, resolved.clone()))
            .or_insert_with(|| {
                let mut suffix = 0;
                let uuid = loop {
                    let candidate = uuid_from(
                        format!(
                            "ImportExport-PhotoCraft:{}:{}:{suffix}",
                            smart.contents_id.0,
                            resolved.display()
                        )
                        .as_bytes(),
                    );
                    if used.insert(candidate.clone()) {
                        break candidate;
                    }
                    suffix += 1;
                };
                NativeLink::read(resolved, uuid, version)
            });
        if !link.cache_attempted && smart.filter_mask.is_some() && !smart.smart_filters.is_empty() {
            link.cache_attempted = true;
            if let Ok(bytes) =
                photocraft_format::read_file_limited(&link.path, remaining_cache_bytes)
            {
                remaining_cache_bytes -= bytes.len() as u64;
                filter_sources.extend(encode_embedded_file(&link.uuid, link.name(), &bytes));
                link.cached = true;
            }
        }
        let placed = uuid_from(format!("{}:{}", link.uuid, layer.id.0).as_bytes());
        // Use the PhotoCraft placement's source frame, even when the linked
        // file on disk is newer or missing.
        let size = smart
            .source_size
            .map(|size| (f64::from(size.width), f64::from(size.height)))
            .filter(|(w, h)| *w > 0.0 && *h > 0.0)
            .unwrap_or(link.size);
        let spec = PlacedSpec {
            idnt: &link.uuid,
            placed: &placed,
            transform: smart.transform,
            perspective: smart.perspective,
            size,
            dpi,
            warp: smart.warp.as_ref(),
            filter_fx: None,
        };
        let mut notes = Vec::new();
        smart.psd_raw = Some(Arc::new(sold_bytes(None, &spec, &mut notes)));
        layer
            .blocks
            .retain(|(key, _)| !matches!(key, b"PlLd" | b"SoLd" | b"SoLE"));
        layer
            .blocks
            .push((*b"PlLd", Arc::new(plld_bytes(&spec, &mut notes))));
        notes.dedup();
        warnings.extend(
            notes
                .into_iter()
                .map(|note| format!("{}: {note}", layer.name)),
        );
        smart.source = SmartSource::Linked {
            path: link.uuid.clone(),
        };
    });

    let mut result = TransferLinks::default();
    for link in native_sources.into_values() {
        if link.cached {
            result.external.extend(link.record());
            result.cached.insert(link.uuid);
        } else {
            external.extend(link.record());
        }
    }
    if !external.is_empty() {
        if let Some((_, _, data)) = doc
            .metadata
            .psd_global_blocks
            .iter_mut()
            .find(|(_, key, data)| key == b"lnkE" && complete_block(data))
        {
            Arc::make_mut(data).extend(external);
        } else {
            doc.metadata
                .psd_global_blocks
                .push((*b"8BIM", *b"lnkE", Arc::new(external)));
        }
    }
    if !filter_sources.is_empty() {
        doc.metadata
            .psd_global_blocks
            .push((*b"8BIM", *b"lnk2", Arc::new(filter_sources)));
    }
    result
}

fn complete_block(data: &[u8]) -> bool {
    iter_linked_records(data).all(|record| record.item().is_some())
}

struct PlacementLayer<'a> {
    id: photocraft_doc::LayerId,
    name: &'a str,
    blocks: &'a mut Vec<([u8; 4], Arc<Vec<u8>>)>,
}

fn visit_smart(layers: &mut [Layer], edit: &mut impl FnMut(PlacementLayer<'_>, &mut SmartObject)) {
    for layer in layers {
        if let LayerContent::Smart(smart) = &mut layer.content {
            edit(
                PlacementLayer {
                    id: layer.id,
                    name: &layer.name,
                    blocks: &mut layer.psd_blocks,
                },
                smart,
            );
        }
        if let Some(children) = layer.children_mut() {
            visit_smart(children, edit);
        }
    }
}

fn layered_extension(path: &Path) -> Option<[u8; 4]> {
    let ext = path.extension()?;
    if ext.eq_ignore_ascii_case("psd") {
        Some(*b"8BPS")
    } else if ext.eq_ignore_ascii_case("psb") {
        Some(*b"8BPB")
    } else {
        None
    }
}

struct NativeLink {
    path: PathBuf,
    uuid: String,
    file_type: [u8; 4],
    file_size: u64,
    size: (f64, f64),
    cache_attempted: bool,
    cached: bool,
}

impl NativeLink {
    fn read(path: PathBuf, uuid: String, file_type: [u8; 4]) -> Self {
        let mut link = Self {
            path,
            uuid,
            file_type,
            file_size: 0,
            size: (1.0, 1.0),
            cache_attempted: false,
            cached: false,
        };
        if let Ok((mut file, len)) = photocraft_format::read::open_regular_file(&link.path) {
            let mut header = [0; 26];
            if file.read_exact(&mut header).is_ok()
                && matches!(&header[..6], b"8BPS\x00\x01" | b"8BPS\x00\x02")
            {
                let width = u32::from_be_bytes(header[18..22].try_into().unwrap());
                let height = u32::from_be_bytes(header[14..18].try_into().unwrap());
                link.size = (f64::from(width.max(1)), f64::from(height.max(1)));
                link.file_size = len;
                link.file_type = craft_psd::smart::file_type(&header);
            }
        }
        link
    }

    fn name(&self) -> &str {
        self.path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
    }

    fn record(&self) -> Vec<u8> {
        const URL_PATH: &AsciiSet = &CONTROLS.add(b' ').add(b'%').add(b'#').add(b'?');
        let local = self.path.to_str().unwrap_or_default();
        let posix = local.replace(std::path::MAIN_SEPARATOR, "/");
        // Photoshop's local link descriptor prefixes the native POSIX path
        // with file:/// (including the path's own leading slash on macOS).
        let url = format!("file:///{}", utf8_percent_encode(&posix, URL_PATH));
        let descriptor = Descriptor::new("ExternalFileLink")
            .with("descVersion", Value::Integer(2))
            .with("Nm  ", path_value(self.name()))
            .with("fullPath", path_value(&url))
            .with("originalPath", path_value(local))
            .with("relPath", path_value(&url));
        let mut item = b"liFE".to_vec();
        item.extend(7u32.to_be_bytes());
        item.push(self.uuid.len() as u8);
        item.extend(self.uuid.as_bytes());
        let name = UnicodeString::new_nul(self.name());
        item.extend((name.0.len() as u32).to_be_bytes());
        item.extend(name.0.iter().flat_map(|unit| unit.to_be_bytes()));
        item.extend(self.file_type);
        item.extend([0; 4]); // File creator.
        item.extend(0u64.to_be_bytes()); // No embedded source payload.
        item.push(0); // No file-open descriptor.
        item.extend(VersionedDescriptor::new(descriptor).to_bytes());
        // Use an old timestamp so Photoshop refreshes the layer from the
        // original file, including when the .pcraft preview was stale.
        item.extend(1970u32.to_be_bytes());
        item.extend([1, 1, 0, 0]);
        item.extend(0f64.to_be_bytes());
        item.extend(self.file_size.to_be_bytes());
        item.extend(0u32.to_be_bytes()); // Empty child document ID.
        item.extend(0f64.to_be_bytes()); // Asset modification time.
        item.push(0); // Asset lock.
        let mut framed = (item.len() as u64).to_be_bytes().to_vec();
        framed.extend(item);
        framed.resize(framed.len().next_multiple_of(4), 0);
        framed
    }
}

fn path_value(path: &str) -> Value {
    Value::Text(UnicodeString::new_nul(path))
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
        let project = folder.path().join("project").join("document.pcraft");
        for_photocraft(&mut doc, &project);
        let source = |doc: &Document| match &doc.layers[0].content {
            LayerContent::Smart(smart) => smart.source.clone(),
            _ => unreachable!(),
        };
        assert_eq!(source(&doc), SmartSource::Linked { path: local.into() });
        for_photoshop(&mut doc, &project, &mut Vec::new());
        assert_eq!(
            source(&doc),
            SmartSource::Linked {
                path: "source-id".into()
            }
        );
        assert_eq!(doc.metadata.psd_global_blocks[0].2, raw);
        for_photocraft(&mut doc, &project);
        let LayerContent::Smart(smart) = &mut doc.layers[0].content else {
            unreachable!()
        };
        smart.source = SmartSource::Linked {
            path: "different.png".into(),
        };
        for_photoshop(&mut doc, &project, &mut Vec::new());
        assert_eq!(
            source(&doc),
            SmartSource::Linked {
                path: "different.png".into()
            }
        );
    }
}
