//! A 16-bit Display P3 test chart with subpixel edges and a hidden layer.
use photocraft_color::{ColorMode, SampleType};
use photocraft_doc::{Document, Layer, LayerContent};
use photocraft_geom::Size;
use photocraft_raster::Surface;

fn main() -> anyhow::Result<()> {
    let mut doc = Document::new(
        "Orbit",
        Size::new(768, 512),
        ColorMode::Rgb,
        SampleType::U16,
    );
    doc.icc_profile = Some(craft_cms::Builtin::DisplayP3.profile().to_bytes());
    doc.resolution_dpi = 144.;
    let chart = |name: &str, f: &dyn Fn(f32, f32) -> [f32; 4]| {
        let mut surface = Surface::new(doc.pixel_format());
        for y in 0..512 {
            for x in 0..768 {
                let color = f(x as f32 - 384., y as f32 - 256.);
                if color[3] > 0. {
                    surface.write_pixel(x, y, &color);
                }
            }
        }
        Layer::new(name, LayerContent::Raster(surface))
    };
    let mut bg = chart("Midnight", &|_, y| {
        [0.03, 0.07, (y + 256.) / 4600. + 0.16, 1.]
    });
    bg.visible = false;
    let circle = chart("日輪", &|x, y| {
        let t = (y + 138.) / 276.;
        [
            1.,
            0.76 - t * 0.52,
            0.26 + t * 0.11,
            (138.5 - x.hypot(y)).clamp(0., 1.),
        ]
    });
    let orbit = |x: f32, y: f32| {
        let (u, v) = ((x * 0.94 - y * 0.34) / 280., (y * 0.94 + x * 0.34) / 78.);
        [
            0.04,
            0.72,
            0.76,
            ((0.12 - (u.hypot(v) - 1.).abs()) * 70.).clamp(0., 1.),
        ]
    };
    let far = chart("Far", &|x, y| {
        if y * 0.94 + x * 0.34 < 0. {
            orbit(x, y)
        } else {
            [0.; 4]
        }
    });
    let near = chart("Near", &|x, y| {
        if y * 0.94 + x * 0.34 >= 0. {
            orbit(x, y)
        } else {
            [0.; 4]
        }
    });
    let moon = chart("卫星", &|x, y| {
        [
            0.61,
            0.49,
            1.,
            (27.5 - (x - 204.).hypot(y + 126.)).clamp(0., 1.),
        ]
    });
    doc.layers.push(bg);
    doc.layers
        .push(Layer::group("Orbit", vec![far, circle, near, moon]));
    let data = photocraft_io::export(
        &doc,
        "Orbit.pcraft",
        &photocraft_io::ExportOptions {
            pcraft_full_composite: true,
            ..Default::default()
        },
    )?;
    std::fs::create_dir_all("samples")?;
    std::fs::write("samples/Orbit.pcraft", data.bytes)?;
    Ok(())
}
