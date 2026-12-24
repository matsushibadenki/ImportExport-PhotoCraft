use anyhow::{Context, Result, bail, ensure};
use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use std::{
    io::{self, Read},
    path::PathBuf,
};

fn main() -> Result<()> {
    let mut request = String::new();
    io::stdin().take(65537).read_to_string(&mut request)?;
    ensure!(request.len() <= 65536, "Request too large");
    if request == "temp" {
        let dir = tempfile::Builder::new()
            .prefix("ImportExport-PhotoCraft-")
            .tempdir()?;
        let path = dir.path().to_str().context("Invalid temporary path")?;
        print!("{}", utf8_percent_encode(path, NON_ALPHANUMERIC));
        let _ = dir.keep();
        return Ok(());
    }
    let mut fields = request.lines();
    let op = fields.next().context("Missing operation")?;
    let mut path = || -> Result<PathBuf> {
        let raw = fields.next().context("Missing path")?;
        let path = PathBuf::from(percent_decode_str(raw).decode_utf8()?.as_ref());
        ensure!(path.is_absolute(), "Absolute paths required");
        Ok(path)
    };
    let file = path()?;
    let dir = path()?;
    ensure!(
        dir.file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with("ImportExport-PhotoCraft-"))
            && dir.symlink_metadata()?.is_dir(),
        "Invalid transfer folder"
    );
    let psd = dir.join("transfer.psd");
    let warnings = match op {
        "open" | "merged" => importexport_photocraft_engine::open(&file, &psd, op == "merged")?,
        "save" | "replace" => importexport_photocraft_engine::save(&psd, &file, op == "replace")?,
        _ => bail!("Invalid operation"),
    };
    print!(
        "{}",
        warnings.join("\n").chars().take(2048).collect::<String>()
    );
    Ok(())
}
