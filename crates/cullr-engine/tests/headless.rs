//! End-to-end scan, thumbnail, sidecar write and safe-move coverage.

use std::{
    fs,
    sync::Arc,
    time::{Duration, Instant},
};

use cullr_core::{Rating, ThumbBucket};
use cullr_engine::{Command, DeleteMode, EngineConfig, Event, start};
use cullr_xmp::XmpPatch;
use image::{ExtendedColorType, codecs::jpeg::JpegEncoder};

#[test]
fn scans_decodes_writes_and_moves_with_a_collision() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("shot.jpg");
    let sidecar = path.with_extension("xmp");
    let mut jpeg = Vec::new();
    JpegEncoder::new(&mut jpeg)
        .encode(&[180; 8 * 8 * 3], 8, 8, ExtendedColorType::Rgb8)
        .unwrap();
    fs::write(&path, jpeg).unwrap();
    let rejected = temp.path().join("_Rejected");
    fs::create_dir(&rejected).unwrap();
    fs::write(rejected.join("shot.jpg"), b"existing").unwrap();

    let config = EngineConfig {
        workers: Some(2),
        ..EngineConfig::default()
    };
    let (engine, events) = start(config, Arc::new(|| {}));
    engine.send(Command::OpenFolder {
        path: temp.path().to_owned(),
        include_subfolders: true,
        group_raw_jpeg: true,
    });
    let timeout = Instant::now() + Duration::from_secs(10);
    let (session, id) = loop {
        if let Event::ScanBatch { session, entries } = events.recv_deadline(timeout).unwrap() {
            break (session, entries[0].id);
        }
    };
    engine.send(Command::VisibleThumbs {
        session,
        visible: vec![id],
        overscan: Vec::new(),
        bucket: ThumbBucket::M512,
    });
    loop {
        if let Event::Thumb { image, .. } = events.recv_deadline(timeout).unwrap() {
            assert_eq!((image.width, image.height), (8, 8));
            break;
        }
    }
    let rating = Rating::try_from(4).unwrap();
    engine.send(Command::WriteXmp {
        session,
        sidecar: sidecar.clone(),
        patch: XmpPatch {
            rating: Some(rating),
            ..XmpPatch::default()
        },
    });
    loop {
        if let Event::XmpStatus { pending: 0, .. } = events.recv_deadline(timeout).unwrap() {
            break;
        }
    }
    assert_eq!(
        cullr_xmp::read_sidecar(&sidecar).unwrap().unwrap().rating,
        Some(4)
    );
    engine.send(Command::Delete {
        session,
        items: vec![id],
        mode: DeleteMode::MoveToRejected,
    });
    loop {
        if let Event::DeleteFinished {
            removed, failed, ..
        } = events.recv_deadline(timeout).unwrap()
        {
            assert_eq!(removed, [id]);
            assert!(failed.is_empty());
            break;
        }
    }
    assert!(rejected.join("shot (1).jpg").is_file());
    assert!(rejected.join("shot (1).xmp").is_file());
    assert_eq!(fs::read(rejected.join("shot.jpg")).unwrap(), b"existing");
    assert!(engine.shutdown(Duration::from_secs(3)).unwritten.is_empty());
}
