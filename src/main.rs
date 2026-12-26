use anyhow::{Context, Result, bail, ensure};
use importexport_photocraft_engine::ExportOutcome;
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
    let (mut full_preview, mut review) = (true, false);
    let mut version = craft_psd::Version::Psd;
    for option in fields {
        ensure!(matches!(op, "save" | "replace"), "Invalid transfer option");
        match option {
            "compact" if full_preview => full_preview = false,
            "review" if !review => review = true,
            "psb" if !version.is_psb() => version = craft_psd::Version::Psb,
            _ => bail!("Invalid transfer option"),
        }
    }
    let warnings = match op {
        "open" | "merged" => {
            importexport_photocraft_engine::open_transfer(&file, &dir, op == "merged")?
        }
        "save" | "replace" => {
            let psd = dir.join(importexport_photocraft_engine::transfer_name(version));
            let outcome = importexport_photocraft_engine::export(
                &psd,
                &file,
                op == "replace",
                full_preview,
                review,
            )?;
            match outcome {
                ExportOutcome::Saved(notes) => {
                    if review {
                        println!("SAVED");
                    }
                    notes
                }
                ExportOutcome::NeedsReview { pixels, notes } => {
                    println!("REVIEW {pixels}");
                    notes
                }
            }
        }
        _ => bail!("Invalid operation"),
    };
    print!(
        "{}",
        warnings.join("\n").chars().take(2048).collect::<String>()
    );
    Ok(())
}
