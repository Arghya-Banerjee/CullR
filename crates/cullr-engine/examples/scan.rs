//! Headless scanner and watcher timing probe.

#![allow(clippy::print_stdout)] // The example reports timings on stdout.

use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use cullr_core::ThumbBucket;
use cullr_engine::{Command, EngineConfig, Event, start};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let root = args
        .next()
        .map(PathBuf::from)
        .ok_or("usage: scan <folder> [--subfolders] [--watch]")?;
    let (mut recursive, mut watch) = (false, false);
    for arg in args {
        match arg.to_str() {
            Some("--subfolders") => recursive = true,
            Some("--watch") => watch = true,
            _ => return Err("unrecognized option".into()),
        }
    }
    let (engine, events) = start(EngineConfig::default(), Arc::new(|| {}));
    let started = Instant::now();
    let limit = started + Duration::from_secs(120);
    engine.send(Command::OpenFolder {
        path: root,
        include_subfolders: recursive,
        group_raw_jpeg: true,
    });
    let mut ids = Vec::new();
    let mut metadata = 0;
    let (session, total) = loop {
        match events.recv_deadline(limit)? {
            Event::ScanBatch { entries, .. } => {
                if ids.is_empty() {
                    println!(
                        "first batch: {:.1} ms",
                        started.elapsed().as_secs_f64() * 1000.0
                    );
                }
                ids.extend(entries.into_iter().map(|entry| entry.id));
            }
            Event::ScanFinished {
                session,
                total,
                elapsed,
            } => {
                println!(
                    "indexed {total} files in {:.1} ms",
                    elapsed.as_secs_f64() * 1000.0
                );
                if total >= 2000 {
                    let result = if elapsed <= Duration::from_secs(1) {
                        "PASS"
                    } else {
                        "FAIL"
                    };
                    println!("{result}: folder indexing budget 1 s");
                }
                break (session, total);
            }
            Event::MetadataBatch { items, .. } => metadata += items.len(),
            Event::Error { message } => return Err(message.into()),
            _ => {}
        }
    };
    let requested = ids.iter().take(60).copied().collect::<Vec<_>>();
    let mut waiting: std::collections::HashSet<_> = requested.iter().copied().collect();
    let thumbs_started = Instant::now();
    engine.send(Command::VisibleThumbs {
        session,
        visible: requested,
        overscan: Vec::new(),
        bucket: ThumbBucket::M512,
    });
    while !waiting.is_empty() || metadata < total {
        match events.recv_deadline(limit)? {
            Event::Thumb { id, .. } | Event::DecodeFailed { id, .. } => {
                if waiting.remove(&id) && waiting.is_empty() {
                    println!(
                        "first thumbnails completed in {:.1} ms",
                        thumbs_started.elapsed().as_secs_f64() * 1000.0
                    );
                }
            }
            Event::MetadataBatch { items, .. } => {
                metadata += items.len();
                if metadata >= total {
                    println!(
                        "metadata completed in {:.1} ms",
                        started.elapsed().as_secs_f64() * 1000.0
                    );
                }
            }
            _ => {}
        }
    }
    for (index, &id) in ids.iter().take(20).enumerate() {
        let from = Instant::now();
        let neighbors = ids.iter().skip(index + 1).take(3).copied().collect();
        engine.send(Command::Navigate {
            session,
            active: id,
            neighbors,
            display_long_edge: 2560,
            want_full: false,
            compare_candidate: None,
        });
        loop {
            match events.recv_deadline(limit)? {
                Event::Display { id: displayed, .. } if displayed == id => {
                    println!(
                        "display {}: {:.1} ms",
                        index + 1,
                        from.elapsed().as_secs_f64() * 1000.0
                    );
                    break;
                }
                Event::DecodeFailed {
                    id: failed, reason, ..
                } if failed == id => {
                    println!("decode {} failed: {reason}", index + 1);
                    break;
                }
                _ => {}
            }
        }
    }
    if watch {
        loop {
            let event = events.recv()?;
            if matches!(
                event,
                Event::FsChanges { .. }
                    | Event::DriveDisconnected { .. }
                    | Event::DriveReconnected { .. }
            ) {
                println!("{event:?}");
            }
        }
    }
    let _ = engine.shutdown(Duration::from_secs(3));
    Ok(())
}
