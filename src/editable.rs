//! Prepare editable layer data for the PSD bridge and validate native serialization.
use photocraft_color::PixelFormat;
use photocraft_doc::{Document, Layer, LayerContent, text::CharStyle};
use photocraft_geom::{Rect, TILE_SIZE};
use photocraft_text::{TextEngine, psd, render};
use std::sync::Arc;

// Match the native importer’s per-layer text ceiling. Bound the total by
// whole tiles, since even a small, widely spaced glyph can occupy a tile.
const MAX_TYPE_PIXELS: u64 = 64 * 1024 * 1024;
const MAX_CACHE_BYTES: u64 = 256 * 1024 * 1024;

pub fn prepare(doc: &mut Document) -> Vec<String> {
    let mut warnings = Vec::new();
    let mut engine = None;
    let mut cache_budget = MAX_CACHE_BYTES;
    let format = doc.pixel_format();
    prepare_layers(
        &mut doc.layers,
        doc.resolution_dpi,
        format,
        &mut engine,
        &mut cache_budget,
        &mut warnings,
    );
    let canvas = doc.bounds();
    let color_space = photocraft_compose::cmyk_space(doc);
    let shapes = photocraft_compose::shape_paint::ShapePaints::new(doc);
    let mut previews = Vec::new();
    for (path, _, layer) in doc.walk() {
        let LayerContent::Shape(shape) = &layer.content else {
            continue;
        };
        if shape.cache.is_some() {
            continue;
        }
        let compiled = shapes.compile(shape, photocraft_vector::DEFAULT_TOLERANCE, canvas);
        let bounds = compiled
            .bounds()
            .map_or(Rect::default(), |b| b.intersect(&canvas));
        let cost = cache_bytes(bounds, format);
        if let Some(remaining) = cache_budget.checked_sub(cost) {
            cache_budget = remaining;
            let surface = photocraft_color::convert::with_cmyk_space(color_space.as_ref(), || {
                compiled.render(format, canvas)
            });
            previews.push((path, surface));
        } else {
            warnings.push(format!(
                "Layer {:?} keeps its editable path. The shape preview exceeds the render limit.",
                layer.name
            ));
        }
    }
    for (path, surface) in previews {
        if let Some(layer) = doc.layer_at_mut(&path)
            && let LayerContent::Shape(shape) = &mut layer.content
        {
            shape.cache = Some(surface);
        }
    }
    warnings
}

fn cache_bytes(rect: Rect, format: PixelFormat) -> u64 {
    rect.tile_count()
        .saturating_mul((TILE_SIZE as u64).pow(2) * format.bytes_per_pixel() as u64)
}

fn installed_postscript(style: &CharStyle) -> Option<String> {
    photocraft_text::fonts::installed_catalog()
        .styles(&style.font_family)
        .into_iter()
        .filter(|face| {
            face.postscript_name.is_some()
                && face.italic == style.italic
                && face.weight.round() as u16 == style.weight
        })
        .min_by(|a, b| {
            let rank = |face_style: &str, legacy_family: Option<&str>| {
                let matching_style = !style.font_style.is_empty()
                    && face_style.eq_ignore_ascii_case(&style.font_style);
                let matching_family = legacy_family
                    .is_none_or(|family| family.eq_ignore_ascii_case(&style.font_family));
                (!matching_style, !matching_family)
            };
            // Typography catalogs may group regular and narrow faces in
            // one family. An explicit style or legacy family takes priority.
            rank(&a.style, a.legacy_family.as_deref())
                .cmp(&rank(&b.style, b.legacy_family.as_deref()))
                .then_with(|| (a.width - 100.0).abs().total_cmp(&(b.width - 100.0).abs()))
        })
        .and_then(|face| face.postscript_name)
}

fn prepare_layers(
    layers: &mut [Layer],
    dpi: f32,
    format: PixelFormat,
    engine: &mut Option<TextEngine>,
    cache_budget: &mut u64,
    warnings: &mut Vec<String>,
) {
    for layer in layers {
        if let Some(children) = layer.children_mut() {
            prepare_layers(children, dpi, format, engine, cache_budget, warnings);
            continue;
        }
        let LayerContent::Text(text) = &mut layer.content else {
            continue;
        };
        let stale = text.psd_raw.as_ref().is_some_and(|record| {
            psd::text_layer_from_tysh(record, dpi)
                .is_none_or(|old| old.text != text.text.replace("\r\n", "\n").replace('\r', "\n"))
        });
        let mut runs = text.char_runs();
        let mut resolved_font = false;
        for run in &mut runs {
            let style = &mut run.style;
            if style.postscript_name.is_some() || style.font_family.is_empty() {
                continue;
            }
            style.postscript_name = installed_postscript(style);
            resolved_font |= style.postscript_name.is_some();
        }
        if resolved_font {
            text.runs = runs;
        }
        // Keep both the original renderer's pixels and the opaque type
        // descriptor for an unchanged Photoshop layer.
        if text.cache.is_some() && !stale && !resolved_font && text.psd_raw.is_some() {
            continue;
        }
        let engine = engine.get_or_insert_with(TextEngine::with_system_fonts);
        let layout = engine.layout(text, dpi);
        if stale || resolved_font || text.psd_raw.is_none() {
            text.psd_raw = psd::build_tysh(text, dpi, layout.bounds()).map(Arc::new);
        }
        if text.cache.is_some() && !stale {
            continue;
        }
        let warp = render::layout_deform(&layout, text);
        let bounds = render::ink_rect_warped(&layout, &text.transform, warp.as_ref());
        let cost = cache_bytes(bounds, format);
        if u64::from(bounds.width()) * u64::from(bounds.height()) <= MAX_TYPE_PIXELS
            && cost <= *cache_budget
        {
            *cache_budget -= cost;
            let rendered = render::rasterize_warped(
                &layout,
                &text.transform,
                format,
                text.antialias,
                warp.as_ref(),
            );
            text.cache = Some(rendered.surface);
            text.cache_from_file = Some(false);
        } else {
            text.cache = None;
            warnings.push(format!(
                "Layer {:?} keeps its editable text. The text preview exceeds the render limit.",
                layer.name
            ));
        }
    }
}

pub fn same_layer_data(source: &Document, saved: &Document) -> bool {
    source.layers == saved.layers
        && source.channels == saved.channels
        && source.paths == saved.paths
        && source.work_path == saved.work_path
        && source.clipping_path == saved.clipping_path
        && source.layer_comps == saved.layer_comps
        && source.metadata.psd_global_blocks == saved.metadata.psd_global_blocks
}
