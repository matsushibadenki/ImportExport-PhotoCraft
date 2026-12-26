//! Compare saved layers against Photoshop's merged RGB planes at their stored depth.
use anyhow::{Result, ensure};
use craft_psd::{PsdFile, Source};
use photocraft_color::{ColorMode, SampleType};
use photocraft_doc::Document;

const MAX_CHECK_PIXELS: u64 = 8_000_000;
const MAX_REFERENCE_BYTES: u64 = 128 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    Match,
    Different(usize),
    Unavailable,
    OutsideScope,
}

pub fn check(source: Source, doc: &Document) -> Appearance {
    if doc.mode != ColorMode::Rgb || doc.size.area() > MAX_CHECK_PIXELS {
        return Appearance::OutsideScope;
    }
    match compare(source, doc) {
        Ok(0) => Appearance::Match,
        Ok(count) => Appearance::Different(count),
        Err(_) => Appearance::Unavailable,
    }
}

fn compare(source: Source, doc: &Document) -> Result<usize> {
    let psd = PsdFile::from_source(source)?;
    let header = &psd.header;
    ensure!(
        header.color_mode == craft_psd::ColorMode::Rgb
            && (header.width, header.height) == (doc.size.width, doc.size.height)
            && psd.has_real_merged_data() != Some(false),
        "Missing RGB composite"
    );
    let sample_bytes = doc.depth.bytes();
    ensure!(
        usize::from(header.depth) == sample_bytes * 8,
        "Depth mismatch"
    );
    let plane_bytes = doc.size.area() as usize * sample_bytes;
    let decoded_bytes = plane_bytes * usize::from(header.channels);
    let has_alpha = psd.merged_has_alpha();
    ensure!(
        header.channels >= 3 + u16::from(has_alpha)
            && decoded_bytes as u64 <= MAX_REFERENCE_BYTES
            && psd.image_data.encoded_len() <= MAX_REFERENCE_BYTES,
        "Composite channel count or size"
    );
    let reference = psd.decode_merged()?;
    ensure!(reference.len() == decoded_bytes, "Composite dimensions");
    let (color, extras) = reference.split_at(3 * plane_bytes);
    let alpha = has_alpha.then(|| &extras[..plane_bytes]);

    let row_width = doc.size.width as usize;
    let mut count = 0;
    let scratch = photocraft_raster::spill::read_error_generation();
    photocraft_compose::try_render_bands(doc, doc.bounds(), 0, |band| {
        let start = band.rect.y0 as usize * row_width;
        for (index, pixel) in band.px.iter().enumerate() {
            let offset = (start + index) * sample_bytes;
            let reference_alpha = alpha.map_or(1.0, |plane| sample(plane, offset, doc.depth));
            let reference_white = std::array::from_fn(|channel| {
                sample(color, channel * plane_bytes + offset, doc.depth)
            });
            if differs(pixel, reference_white, reference_alpha, doc.depth) {
                count += 1;
            }
        }
        Ok::<(), std::convert::Infallible>(())
    })
    .map_err(|error| anyhow::anyhow!("Cannot render the saved layers: {error:?}"))?;
    photocraft_raster::spill::check_since(scratch).map_err(anyhow::Error::msg)?;
    Ok(count)
}

fn sample(plane: &[u8], offset: usize, depth: SampleType) -> f32 {
    match depth {
        SampleType::U8 => f32::from(plane[offset]) / 255.0,
        SampleType::U16 => {
            f32::from(u16::from_be_bytes([plane[offset], plane[offset + 1]])) / 65535.0
        }
        SampleType::F32 => {
            f32::from_be_bytes(plane[offset..offset + 4].try_into().expect("32-bit sample"))
        }
    }
}

fn differs(pixel: &[f32; 4], white: [f32; 3], alpha: f32, depth: SampleType) -> bool {
    let actual_alpha = pixel[3];
    let actual_clear = 1.0 - actual_alpha;
    let reference_clear = 1.0 - alpha;
    // Photoshop stores the RGB planes composited over white. Comparing those
    // samples directly avoids amplifying rounding noise by dividing by alpha.
    (0..3).any(|channel| {
        let actual_black = if actual_alpha == 0.0 {
            0.0
        } else {
            pixel[channel] * actual_alpha
        };
        let reference_black = white[channel] - reference_clear;
        different_sample(actual_black + actual_clear, white[channel], depth)
            || different_sample(actual_black, reference_black, depth)
    })
}

fn different_sample(a: f32, b: f32, depth: SampleType) -> bool {
    let tolerance = match depth {
        SampleType::U8 => 2.0 / 255.0,
        // Photoshop's internal 16-bit RGB levels are scaled to the PSD range.
        SampleType::U16 => 8.0 / 65535.0,
        SampleType::F32 => 0.0001 * a.abs().max(b.abs()).max(1.0),
    };
    !a.is_finite() || !b.is_finite() || (a - b).abs() > tolerance + f32::EPSILON
}
