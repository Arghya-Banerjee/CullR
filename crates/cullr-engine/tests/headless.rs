//! End-to-end scan, folder listing, thumbnail, sidecar write and safe-move coverage.

use std::{
    collections::HashSet,
    fs,
    sync::Arc,
    time::{Duration, Instant},
};

use cullr_core::{Rating, ThumbBucket};
use cullr_engine::{Command, DeleteMode, EngineConfig, Event, start};
use cullr_xmp::XmpPatch;
use image::{ExtendedColorType, codecs::jpeg::JpegEncoder};

#[test]
fn folder_listing_refresh_updates_child_counts() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().to_owned();
    let child = root.join("shoot");
    fs::create_dir(&child).unwrap();
    let (engine, events) = start(EngineConfig::default(), Arc::new(|| {}));
    let list = || {
        engine.send(Command::ListSubfolders { path: root.clone() });
        let timeout = Instant::now() + Duration::from_secs(10);
        loop {
            if let Event::Subfolders { path, children } = events.recv_deadline(timeout).unwrap() {
                assert_eq!(path, root);
                break children;
            }
        }
    };

    let folders = list();
    assert_eq!(folders.len(), 1);
    assert_eq!(folders[0].image_count, 0);

    // Updating the child does not change the directory entries in the parent.
    fs::write(child.join("shot.jpg"), b"").unwrap();
    let folders = list();
    assert_eq!(folders.len(), 1);
    assert_eq!(folders[0].image_count, 1);

    fs::remove_file(child.join("shot.jpg")).unwrap();
    fs::remove_dir(child).unwrap();
    assert!(list().is_empty());
    assert!(engine.shutdown(Duration::from_secs(3)).unwritten.is_empty());
}

#[test]
fn delivers_thumbnails_after_switching_folders_and_scan_scope() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("shoot");
    let nested = root.join("day-two");
    fs::create_dir_all(&nested).unwrap();
    let mut jpeg = Vec::new();
    JpegEncoder::new(&mut jpeg)
        .encode(&[180; 8 * 8 * 3], 8, 8, ExtendedColorType::Rgb8)
        .unwrap();
    for path in [root.join("first.jpg"), nested.join("second.jpg")] {
        fs::write(path, &jpeg).unwrap();
    }

    let config = EngineConfig {
        disk_cache: Some(temp.path().join("thumbs.sqlite3")),
        workers: Some(2),
        ..EngineConfig::default()
    };
    let (engine, events) = start(config, Arc::new(|| {}));
    for (folder, recursive, expected) in [
        (&root, false, 1),
        (&root, true, 2),
        (&nested, false, 1),
        (&root, true, 2),
        (&root, false, 1),
    ] {
        engine.send(Command::OpenFolder {
            path: folder.to_path_buf(),
            include_subfolders: recursive,
            group_raw_jpeg: true,
        });
        let timeout = Instant::now() + Duration::from_secs(10);
        let session = loop {
            if let Event::FolderOpened { session, root } = events.recv_deadline(timeout).unwrap() {
                assert_eq!(&root, folder);
                break session;
            }
        };
        let mut missing = HashSet::new();
        loop {
            match events.recv_deadline(timeout).unwrap() {
                Event::ScanBatch { entries, .. } => {
                    missing.extend(entries.into_iter().map(|entry| entry.id));
                }
                Event::ScanFinished { total, .. } => {
                    assert_eq!(total, expected);
                    break;
                }
                _ => {}
            }
        }
        assert_eq!(missing.len(), expected);
        engine.send(Command::VisibleThumbs {
            session,
            visible: missing.iter().copied().collect(),
            overscan: Vec::new(),
            bucket: ThumbBucket::M512,
        });
        while !missing.is_empty() {
            if let Event::Thumb {
                session: delivered,
                id,
                ..
            } = events.recv_deadline(timeout).unwrap()
                && delivered == session
            {
                missing.remove(&id);
            }
        }
    }
    assert!(engine.shutdown(Duration::from_secs(3)).unwritten.is_empty());
}

#[test]
fn survey_and_filmstrip_receive_independent_thumbnail_sizes() {
    let temp = tempfile::tempdir().unwrap();
    let mut jpeg = Vec::new();
    JpegEncoder::new(&mut jpeg)
        .encode(&[180; 8 * 8 * 3], 8, 8, ExtendedColorType::Rgb8)
        .unwrap();
    fs::write(temp.path().join("shot.jpg"), jpeg).unwrap();

    let config = EngineConfig {
        workers: Some(1),
        ..EngineConfig::default()
    };
    let (engine, events) = start(config, Arc::new(|| {}));
    engine.send(Command::OpenFolder {
        path: temp.path().to_owned(),
        include_subfolders: false,
        group_raw_jpeg: true,
    });
    let timeout = Instant::now() + Duration::from_secs(10);
    let (session, id) = loop {
        if let Event::ScanBatch { session, entries } = events.recv_deadline(timeout).unwrap() {
            break (session, entries[0].id);
        }
    };
    let mut missing = HashSet::from([ThumbBucket::S256, ThumbBucket::L1024]);
    engine.send(Command::VisibleThumbs {
        session,
        visible: vec![id],
        overscan: Vec::new(),
        bucket: ThumbBucket::S256,
    });
    engine.send(Command::SurveyThumbs {
        session,
        photos: vec![id],
        focused: Some(id),
        bucket: Some(ThumbBucket::L1024),
    });
    while !missing.is_empty() {
        if let Event::Thumb {
            session: delivered,
            id: image,
            bucket,
            ..
        } = events.recv_deadline(timeout).unwrap()
            && delivered == session
            && image == id
        {
            missing.remove(&bucket);
        }
    }
    assert!(engine.shutdown(Duration::from_secs(3)).unwritten.is_empty());
}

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
