//! Filesystem sidecar behavior.

use std::fs;

use cullr_core::Rating;
use cullr_xmp::{Error, XmpPatch, apply_patch, read_sidecar, write_atomic};
use xxhash_rust::xxh3::xxh3_64;

#[test]
fn replaces_existing_content_and_reports_hash() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("shot.xmp");
    fs::write(&path, b"old").unwrap();
    let written = write_atomic(&path, b"new").unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"new");
    assert_eq!(written.hash, xxh3_64(b"new"));
    assert!(!temp.path().join("shot.xmp.tmp").exists());
}

#[test]
fn updates_only_when_needed_and_reports_read_only() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("shot.xmp");
    let patch = XmpPatch {
        rating: Some(Rating::try_from(5).unwrap()),
        ..XmpPatch::default()
    };
    assert!(read_sidecar(&path).unwrap().is_none());
    assert!(apply_patch(&path, &patch, "0.1.0").unwrap().written);
    assert!(!apply_patch(&path, &patch, "0.1.0").unwrap().written);
    let original = fs::metadata(&path).unwrap().permissions();
    let mut read_only = original.clone();
    read_only.set_readonly(true);
    fs::set_permissions(&path, read_only).unwrap();
    let result = write_atomic(&path, b"new");
    fs::set_permissions(&path, original).unwrap();
    assert!(matches!(result, Err(Error::ReadOnly { .. })));
}
