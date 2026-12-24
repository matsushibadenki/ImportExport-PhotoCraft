//! Illustrator's PNG24 export can omit iCCP. Ask the same document for its
//! RGB export profile via tagged TIFF or an exact installed profile match.
use super::*;
use craft_cms::{Builtin, ColorSpace, Profile};
use image::{
    ImageDecoder, ImageEncoder,
    codecs::png::{PngDecoder, PngEncoder},
};
use std::{fs::File, io::BufWriter, sync::Arc};

fn checked(bytes: &[u8], space: ColorSpace) -> Result<Profile> {
    ensure!(bytes.len() <= 16 << 20, "ICC_INVALID");
    let profile = Profile::parse(bytes).context("ICC_INVALID")?;
    ensure!(profile.color_space == space, "ICC_INVALID");
    Ok(profile)
}

pub fn rgb(bytes: Vec<u8>) -> Result<Arc<Vec<u8>>> {
    checked(&bytes, ColorSpace::Rgb)?;
    Ok(Arc::new(bytes))
}

fn installed(name: &str) -> Option<Arc<Vec<u8>>> {
    if name.is_empty() {
        return None;
    }
    #[cfg(target_os = "macos")]
    let dirs = [
        PathBuf::from("/Library/Application Support/Adobe/Color/Profiles/Recommended"),
        PathBuf::from("/Library/Application Support/Adobe/Color/Profiles"),
        PathBuf::from("/System/Library/ColorSync/Profiles"),
        PathBuf::from("/Library/ColorSync/Profiles"),
        PathBuf::from(std::env::var_os("HOME")?).join("Library/ColorSync/Profiles"),
    ];
    #[cfg(windows)]
    let dirs = [
        PathBuf::from(std::env::var_os("SystemRoot")?).join("System32/spool/drivers/color"),
        PathBuf::from(std::env::var_os("CommonProgramFiles")?)
            .join("Adobe/Color/Profiles/Recommended"),
    ];
    #[cfg(not(any(target_os = "macos", windows)))]
    let dirs: [PathBuf; 0] = [];
    for dir in dirs {
        for file in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = file.path();
            if !path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("icc") || e.eq_ignore_ascii_case("icm"))
            {
                continue;
            }
            let Ok(data) = format::read_file_limited(&path, 16 << 20) else {
                continue;
            };
            let Ok(p) = checked(&data, ColorSpace::Rgb) else {
                continue;
            };
            if p.description.trim().eq_ignore_ascii_case(name) {
                return Some(Arc::new(data));
            }
        }
    }
    // Standard IEC sRGB, explicitly identified by the host.
    if matches!(name, "sRGB IEC61966-2.1" | "sRGB") {
        return Some(Arc::new(craft_cms::builtin::srgb_v2()));
    }
    None
}

pub fn export_profile(dir: &Path) -> Result<Arc<Vec<u8>>> {
    let mut png = PngDecoder::new(BufReader::new(File::open(image_path(dir, 0))?))?;
    if let Some(data) = png.icc_profile()? {
        return rgb(data);
    }
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("tif") || e.eq_ignore_ascii_case("tiff"))
        {
            let mut tiff = tiff::decoder::Decoder::new(BufReader::new(File::open(path)?))?;
            if let Ok(bytes) = tiff.get_tag_u8_vec(tiff::tags::Tag::IccProfile) {
                return rgb(bytes);
            }
        }
    }
    let name = std::fs::read_to_string(dir.join("profile.txt")).unwrap_or_default();
    installed(name.trim_start_matches('\u{feff}').trim()).context("ICC_MISSING")
}

pub fn render_profile(doc: &Document) -> Result<Arc<Vec<u8>>> {
    // PhotoCraft's compositor emits document RGB, neutral RGB for gray and
    // sRGB for CMYK and Lab. A CMYK tag is never attached to RGB samples.
    if let Some(data) = &doc.icc_profile {
        match doc.mode {
            ColorMode::Rgb | ColorMode::Indexed => {
                checked(data, ColorSpace::Rgb)?;
                return Ok(data.clone());
            }
            ColorMode::Grayscale | ColorMode::Bitmap | ColorMode::Duotone => {
                let profile = checked(data, ColorSpace::Gray)?;
                let mut rgb = profile.gray_as_rgb().context("ICC_INVALID")?;
                // Preserve the D50 neutral axis with a non-singular matrix.
                let mut matrix = Builtin::Srgb.profile().matrix.context("ICC_INVALID")?;
                for (row, white) in matrix.iter_mut().zip(craft_cms::math::D50) {
                    let scale = white / row.iter().sum::<f64>();
                    for value in row {
                        *value *= scale;
                    }
                }
                rgb.matrix = Some(matrix);
                return Ok(rgb.with_encoded_bytes().to_bytes());
            }
            ColorMode::Cmyk => {
                checked(data, ColorSpace::Cmyk)?;
            }
            _ => {}
        }
    }
    Ok(Arc::new(craft_cms::builtin::srgb_v2()))
}

pub fn write(path: &Path, pixels: &RgbaImage, profile: &[u8]) -> Result<()> {
    let mut file = BufWriter::new(File::create(path)?);
    let mut encoder = PngEncoder::new(&mut file);
    encoder.set_icc_profile(profile.to_vec())?;
    encoder.write_image(
        pixels.as_raw(),
        pixels.width(),
        pixels.height(),
        image::ExtendedColorType::Rgba8,
    )?;
    std::io::Write::flush(&mut file)?;
    Ok(())
}
