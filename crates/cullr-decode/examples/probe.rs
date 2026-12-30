//! Decode sample files and print per-stage timings.

#![allow(clippy::print_stdout)] // The probe's output is intended for the terminal.

use std::{fs, path::PathBuf, time::Instant};

use cullr_core::FileFormat;
use cullr_decode::{DecodeOptions, Target, decode, locate_embedded, read_exif};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let folder = args
        .next()
        .map(PathBuf::from)
        .ok_or("usage: probe <folder> [--long-edge 2560]")?;
    let edge = if let Some(flag) = args.next() {
        if flag != "--long-edge" {
            return Err("expected --long-edge".into());
        }
        args.next()
            .and_then(|value| value.into_string().ok())
            .ok_or("missing long edge")?
            .parse::<u32>()?
    } else {
        2560
    };
    let options = DecodeOptions::default();
    let mut averages = std::collections::BTreeMap::<String, (usize, f64)>::new();
    let mut raw_count = 0;
    let mut raw_total = 0.0;
    println!(
        "{:<32} {:<12} {:>8} {:>8} {:>8} {:>8} result",
        "file", "format", "loc ms", "512 ms", "view ms", "EXIF ms"
    );
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        let Some(format) = path.extension().and_then(FileFormat::from_extension) else {
            continue;
        };
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let started = Instant::now();
        let located = if format.is_raw() {
            locate_embedded(&path, format).ok()
        } else {
            None
        };
        let locate_ms = started.elapsed().as_secs_f64() * 1000.0;
        let started = Instant::now();
        let thumb = decode(&path, format, Target::LongEdge(512), &options);
        let thumb_ms = started.elapsed().as_secs_f64() * 1000.0;
        let started = Instant::now();
        let view = decode(&path, format, Target::LongEdge(edge), &options);
        let view_ms = started.elapsed().as_secs_f64() * 1000.0;
        let started = Instant::now();
        let exif = read_exif(&path, format);
        let exif_ms = started.elapsed().as_secs_f64() * 1000.0;
        let label = format!("{format:?}");
        let entry = averages.entry(label.clone()).or_default();
        entry.0 += 1;
        entry.1 += view_ms;
        if located
            .as_ref()
            .is_some_and(|previews| !previews.jpegs.is_empty())
        {
            raw_count += 1;
            raw_total += locate_ms;
        }
        let result = match view {
            Ok(image) => format!(
                "{:?} {}×{}{}",
                image.source,
                image.width,
                image.height,
                if thumb.is_err() || exif.is_err() {
                    " (thumbnail or EXIF error)"
                } else {
                    ""
                }
            ),
            Err(error) => error.to_string(),
        };
        println!(
            "{name:<32} {label:<12} {locate_ms:8.2} {thumb_ms:8.2} {view_ms:8.2} {exif_ms:8.2} {result}"
        );
    }
    for (format, (count, total)) in averages {
        println!(
            "{format}: average display decode {:.2} ms ({count} files)",
            total / count as f64
        );
    }
    if raw_count != 0 {
        let average = raw_total / f64::from(raw_count);
        let budget = if average <= 50.0 { "PASS" } else { "FAIL" };
        println!("{budget}: embedded RAW locator average {average:.2} ms, budget 50 ms");
    } else {
        println!("No embedded RAW previews measured.");
    }
    Ok(())
}
