//! Run after tests/photoshop.jsx in Photoshop.
use photocraft_format::load_path;
use std::path::Path;

#[test]
#[ignore = "requires Photoshop host test output"]
fn compare_photoshop_exports() -> anyhow::Result<()> {
    let status = std::fs::read_to_string("target/photoshop-result.txt")?;
    let (_, rest) = status
        .trim_start_matches('\u{feff}')
        .strip_prefix("PASS ")
        .expect("Host test failed")
        .split_once(' ')
        .unwrap();
    let dir = Path::new(rest.split("  /").next().unwrap().trim());
    let original = load_path(Path::new("samples/Orbit.pcraft"))?;
    let result = load_path(&dir.join("16.pcraft"))?;
    assert_eq!(original.icc_profile, result.icc_profile);
    assert_eq!(original.depth, result.depth);
    assert_eq!(original.size, result.size);
    let render =
        |d: &photocraft_doc::Document| photocraft_compose::render(d, d.bounds()).to_rgba8().pixels;
    let before = render(&original);
    let after = render(&result);
    let visible = |pixel: &[u8]| -> [u16; 4] {
        let a = u16::from(pixel[3]);
        [
            u16::from(pixel[0]) * a,
            u16::from(pixel[1]) * a,
            u16::from(pixel[2]) * a,
            a * 255,
        ]
    };
    let max_error = before
        .as_chunks::<4>()
        .0
        .iter()
        .zip(after.as_chunks::<4>().0)
        .flat_map(|(a, b)| {
            visible(a)
                .into_iter()
                .zip(visible(b))
                .map(|(x, y)| x.abs_diff(y))
        })
        .max()
        .unwrap();
    println!(
        "16-bit chart: peak visible RGBA8 difference {:.3}",
        f32::from(max_error) / 255.
    );
    assert!(max_error <= 510);
    let rgb8 = load_path(&dir.join("日本語 中文 %.pcraft"))?;
    for name in ["second.pcraft", "flat.pcraft"] {
        let saved = load_path(&dir.join(name))?;
        assert_eq!(rgb8.icc_profile, saved.icc_profile);
        assert_eq!(render(&rgb8), render(&saved));
    }
    Ok(())
}
