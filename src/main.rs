//! One request per process. Only paths, names and small scalar values travel
//! over stdin/stdout. PNGs are exchanged inside a per-operation directory.
mod color;
use anyhow::{Context, Result, bail, ensure};
use image::{ImageFormat, ImageReader, RgbaImage, imageops};
use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use photocraft_color::{BlendMode, ColorMode, SampleType};
use photocraft_doc::{Document, Layer, LayerContent};
use photocraft_format as format;
use photocraft_geom::Size;
use photocraft_raster::{Rgba8Image, Surface};
use std::fmt::Write as _;
use std::io::{self, BufReader, Cursor, Read, Seek};
use std::path::{Path, PathBuf};

const SOURCES: &str = "Illustrator · Layers";
const APPEARANCE: &str = "Illustrator · Composite";
const MAX_SIDE: u32 = 16383;
const MAX_PIXELS: u64 = 1 << 26;
const MAX_STACK: u64 = 1 << 27;
const MAX_LAYERS: usize = 128;
const MAX_REQUEST: u64 = 1 << 20;

fn main() -> Result<()> {
    let mut input = String::new();
    io::stdin()
        .take(MAX_REQUEST + 1)
        .read_to_string(&mut input)?;
    ensure!(input.len() as u64 <= MAX_REQUEST, "Request too large");
    print!("{}", dispatch(&input)?);
    Ok(())
}

fn decoded(value: &str) -> Result<String> {
    Ok(percent_decode_str(value).decode_utf8()?.into_owned())
}

fn encoded(value: &str) -> String {
    utf8_percent_encode(value, NON_ALPHANUMERIC).to_string()
}

fn dispatch(input: &str) -> Result<String> {
    if input == "temp" {
        let dir = tempfile::Builder::new().prefix("PhotoCraft-").tempdir()?;
        let path = encoded(dir.path().to_str().context("Invalid temporary path")?);
        let _ = dir.keep();
        return Ok(path);
    }
    let mut fields = input.lines();
    let op = fields.next().context("Missing operation")?;
    let path = PathBuf::from(decoded(fields.next().context("Missing path")?)?);
    let dir = PathBuf::from(decoded(
        fields.next().context("Missing temporary directory")?,
    )?);
    ensure!(
        dir.is_dir() && dir.is_absolute() && path.is_absolute(),
        "Invalid path"
    );
    match op {
        "open" | "layers" => import(&path, &dir, op == "layers"),
        "save" => {
            let layers = fields
                .map(|line| {
                    let (visible, name) = line.split_once('\t').context("Missing layer name")?;
                    ensure!(matches!(visible, "0" | "1"), "Invalid visibility");
                    Ok((visible == "1", decoded(name)?))
                })
                .collect::<Result<Vec<_>>>()?;
            export(&path, &dir, &layers)
        }
        _ => bail!("Unknown operation"),
    }
}

fn check_size(size: Size, count: usize) -> Result<()> {
    ensure!(
        !size.is_empty()
            && size.width <= MAX_SIDE
            && size.height <= MAX_SIDE
            && size.area() <= MAX_PIXELS,
        "CANVAS_LIMIT"
    );
    ensure!(
        (1..=MAX_LAYERS).contains(&count) && size.area() * count as u64 <= MAX_STACK,
        "LAYER_LIMIT"
    );
    Ok(())
}

fn png(reader: impl io::BufRead + Seek, count: usize) -> Result<RgbaImage> {
    let reader = ImageReader::with_format(reader, ImageFormat::Png);
    let decoder = reader.into_decoder()?;
    let (w, h) = image::ImageDecoder::dimensions(&decoder);
    check_size(Size::new(w, h), count)?;
    Ok(image::DynamicImage::from_decoder(decoder)?.into_rgba8())
}

fn image_path(dir: &Path, index: usize) -> PathBuf {
    dir.join(format!("layer-{index}.png"))
}

fn preview(pixels: &RgbaImage, limit: u32) -> Rgba8Image {
    let (w, h) = pixels.dimensions();
    let size = w.max(h);
    let image = if size <= limit {
        pixels.clone()
    } else {
        let scale = |d: u32| ((d * limit + size / 2) / size).max(1);
        imageops::thumbnail(pixels, scale(w), scale(h))
    };
    Rgba8Image {
        width: image.width(),
        height: image.height(),
        pixels: image.into_raw(),
    }
}

fn export(path: &Path, dir: &Path, layers: &[(bool, String)]) -> Result<String> {
    ensure!(
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("pcraft")),
        "Expected .pcraft"
    );
    ensure!(!path.try_exists()?, "FILE_EXISTS");
    ensure!((1..=MAX_LAYERS).contains(&layers.len()), "LAYER_LIMIT");
    let mut doc = None;
    for (index, (visible, name)) in layers.iter().enumerate() {
        let file = std::fs::File::open(image_path(dir, index))?;
        let pixels = png(BufReader::new(file), layers.len())?;
        let size = Size::new(pixels.width(), pixels.height());
        let doc = doc.get_or_insert_with(|| {
            Document::new(
                path.file_stem().unwrap_or_default().to_string_lossy(),
                size,
                ColorMode::Rgb,
                SampleType::U8,
            )
        });
        ensure!(doc.size == size, "Inconsistent layer sizes");
        let mut surface = Surface::new(doc.pixel_format());
        surface.try_write_interleaved(doc.bounds(), pixels.as_raw())?;
        surface.prune();
        let mut layer = Layer::new(name, LayerContent::Raster(surface));
        layer.visible = *visible;
        doc.layers.push(layer);
    }
    let mut doc = doc.context("No layers")?;
    let profile = color::export_profile(dir)?;
    doc.icc_profile = Some(profile.clone());
    let mut full = composite(&doc)?;
    let mut status = String::new();
    if layers.len() > 1 || !layers[0].0 || dir.join("reference.png").exists() {
        let reference = png(
            BufReader::new(std::fs::File::open(dir.join("reference.png"))?),
            1,
        )?;
        ensure!(
            reference.dimensions() == full.dimensions(),
            "Inconsistent artboard sizes"
        );
        if !same_appearance(&full, &reference) {
            // Subpixel coverage at intersecting edges can change when Illustrator
            // rasterizes layers independently. Do not change original layer pixels.
            let mut group = Layer::group(SOURCES, doc.layers.drain(..).collect());
            group.visible = false;
            doc.layers.push(group);
            let mut surface = Surface::new(doc.pixel_format());
            surface.try_write_interleaved(doc.bounds(), reference.as_raw())?;
            surface.prune();
            doc.layers
                .push(Layer::new(APPEARANCE, LayerContent::Raster(surface)));
            full = composite(&doc)?;
            ensure!(same_appearance(&full, &reference), "LAYER_MISMATCH");
            status = "proof".into();
        }
    }
    let opts = format::SaveOptions {
        thumbnail: Some(preview(&full, 256)),
        composite: Some(preview(&full, 1024)),
        full_composite: Some(Rgba8Image {
            width: full.width(),
            height: full.height(),
            pixels: full.into_raw(),
        }),
        preview_icc: Some(profile.clone()),
        full_composite_icc: Some(profile.as_ref().clone()),
    };
    let bytes = format::save_to_bytes(&doc, &opts)?;
    format::write_export_noreplace(path, &bytes)?;
    Ok(status)
}

fn composite(doc: &Document) -> Result<RgbaImage> {
    let mut pixels = Vec::with_capacity(doc.size.area() as usize * 4);
    photocraft_compose::try_render_bands(doc, doc.bounds(), 256, |band| {
        pixels.extend_from_slice(&band.to_rgba8().pixels);
        Ok::<_, ()>(())
    })
    .map_err(|e| anyhow::anyhow!("Render failed {e:?}"))?;
    RgbaImage::from_raw(doc.size.width, doc.size.height, pixels)
        .context("Invalid render dimensions")
}

fn missing_pixels(layer: &Layer) -> bool {
    layer.visible
        && (matches!(
            layer.content,
            LayerContent::Text(_) | LayerContent::Smart(_)
        ) && layer.surface().is_none()
            || layer
                .children()
                .is_some_and(|children| children.iter().any(missing_pixels)))
}

// Compare visible colors (premultiplied) and coverage. Ignore RGB beneath
// fully transparent pixels. One 8-bit rounding step is allowed per channel.
fn same_appearance(a: &RgbaImage, b: &RgbaImage) -> bool {
    a.dimensions() == b.dimensions()
        && a.pixels().zip(b.pixels()).all(|(x, y)| {
            x[3].abs_diff(y[3]) <= 1
                && (0..3).all(|i| {
                    let premul = |p: &image::Rgba<u8>| u16::from(p[i]) * u16::from(p[3]);
                    premul(x).abs_diff(premul(y)) <= 255
                })
        })
}

fn separable(layer: &Layer) -> bool {
    !layer.clipped
        && !matches!(
            layer.content,
            LayerContent::Adjustment(_) | LayerContent::Filter(_)
        )
        && matches!(layer.blend, BlendMode::Normal | BlendMode::PassThrough)
        && !matches!(&layer.content,LayerContent::Text(t) if t.cache.is_none())
        && !matches!(&layer.content,LayerContent::Smart(s) if s.cache.is_none())
}

fn split(doc: &Document, dir: &Path, full: &RgbaImage, profile: &[u8]) -> Result<Option<String>> {
    let sources = doc.layers.first().and_then(|bottom| {
        if doc.layers.len() == 2
            && !bottom.visible
            && bottom.name == SOURCES
            && doc.layers[1].name == APPEARANCE
            && doc.layers[1].visible
        {
            bottom.children()
        } else {
            None
        }
    });
    let mut stack: Vec<&Layer> = doc.layers.iter().collect();
    let mut hidden = 0;
    if let Some(children) = sources {
        stack = children.iter().collect();
        hidden = stack.len();
        stack.push(&doc.layers[1]);
    }
    if !stack.iter().all(|l| separable(l)) || check_size(doc.size, stack.len()).is_err() {
        return Ok(None);
    }
    let mut isolated = doc.clone();
    isolated.layers.clear();
    let mut proof = Document::new("Proof", doc.size, ColorMode::Rgb, SampleType::U8);
    let mut response = format!("\tlayers\t{hidden}");
    for (index, original) in stack.into_iter().enumerate() {
        let mut layer = original.clone();
        layer.visible = true;
        if missing_pixels(&layer) {
            return Ok(None);
        }
        isolated.layers.push(layer);
        let pixels = composite(&isolated)?;
        isolated.layers.pop();
        color::write(&image_path(dir, index), &pixels, profile)?;
        if original.visible && index >= hidden {
            let mut surface = Surface::new(proof.pixel_format());
            surface.try_write_interleaved(proof.bounds(), pixels.as_raw())?;
            surface.prune();
            proof
                .layers
                .push(Layer::new("", LayerContent::Raster(surface)));
        }
        write!(
            response,
            "\n{}\t{}",
            u8::from(original.visible),
            encoded(&original.name)
        )?;
    }
    Ok(same_appearance(&composite(&proof)?, full).then_some(response))
}

fn import(path: &Path, dir: &Path, separate: bool) -> Result<String> {
    let options = format::LoadOptions {
        max_canvas_pixels: MAX_PIXELS,
        max_canvas_side: MAX_SIDE,
        max_manifest_bytes: 32 << 20,
        max_total_bytes: 1 << 30,
        max_blob_bytes: 256 << 20,
        ..Default::default()
    };
    let bytes = if path.is_dir() {
        None
    } else {
        Some(format::read_file_limited(path, 1 << 30)?)
    };
    let doc = match &bytes {
        Some(bytes) => format::load_from_bytes_with(bytes, &options)?,
        None => format::load_path_with(path, &options)?,
    };
    let size = doc.size;
    check_size(size, 1)?;
    let mut response = format!("{}\t{}", size.width, size.height);
    let full = bytes
        .as_deref()
        .map(format::read_full_composite)
        .transpose()?
        .flatten();
    let (pixels, profile) = if let Some(data) = full {
        let mut decoder = image::codecs::png::PngDecoder::new(Cursor::new(&data))?;
        let icc = image::ImageDecoder::icc_profile(&mut decoder)?;
        let profile = match icc {
            Some(data) => color::rgb(data)?,
            None => color::render_profile(&doc)?,
        };
        ensure!(
            image::ImageDecoder::dimensions(&decoder) == (size.width, size.height),
            "Composite size mismatch"
        );
        (
            image::DynamicImage::from_decoder(decoder)?.into_rgba8(),
            profile,
        )
    } else {
        ensure!(!doc.layers.iter().any(missing_pixels), "MISSING_PIXELS");
        (composite(&doc)?, color::render_profile(&doc)?)
    };
    if separate && let Some(layers) = split(&doc, dir, &pixels, &profile)? {
        response.push_str(&layers);
    } else {
        color::write(&image_path(dir, 0), &pixels, &profile)?;
        write!(response, "\tflat\n1\t{}", encoded(&doc.name))?;
    }
    Ok(response)
}

#[cfg(test)]
mod tests;
