//! Compatibility and byte-preservation tests for XMP edits.

use cullr_core::{Label, PickStatus, Rating};
use cullr_xmp::{XmpPatch, merge_into, parse_xmp};

const FIXTURES: &[&[u8]] = &[
    include_bytes!("fixtures/lightroom_classic_raw.xmp"),
    include_bytes!("fixtures/bridge_reject.xmp"),
    include_bytes!("fixtures/element_form.xmp"),
    include_bytes!("fixtures/rebound_prefix.xmp"),
    include_bytes!("fixtures/multi_description.xmp"),
    include_bytes!("fixtures/self_closing.xmp"),
    include_bytes!("fixtures/xpacket_wrapped.xmp"),
    include_bytes!("fixtures/custom_label.xmp"),
    include_bytes!("fixtures/multilang_title.xmp"),
];

#[test]
fn applies_the_patch_matrix_and_preserves_third_party_lines() {
    let rating = Rating::try_from(5).unwrap();
    let patches = [
        XmpPatch { rating: Some(rating), ..XmpPatch::default() },
        XmpPatch {
            rating: Some(rating),
            label: Some(Label::Custom("O'Connor & \"Partners\"".into())),
            pick: Some(PickStatus::Rejected),
            title: Some("Birds < & >".into()),
            subject: Some(vec!["Portrait".into()]),
            ..XmpPatch::default()
        },
        XmpPatch {
            label: Some(Label::None),
            title: Some(String::new()),
            subject: Some(Vec::new()),
            ..XmpPatch::default()
        },
    ];
    for fixture in FIXTURES {
        for patch in &patches {
            let output = merge_into(fixture, patch, "0.1.0").unwrap();
            let actual = parse_xmp(&output.bytes).unwrap().to_library_metadata();
            if let Some(expected) = patch.rating {
                assert_eq!(actual.rating, expected);
            }
            if let Some(expected) = &patch.label {
                assert_eq!(&actual.label, expected);
            }
            if let Some(expected) = patch.pick {
                assert_eq!(actual.pick, expected);
            }
            if let Some(expected) = &patch.title {
                assert_eq!(&actual.title, expected);
            }
            if let Some(expected) = &patch.subject {
                assert_eq!(&actual.keywords, expected);
            }
            let original = std::str::from_utf8(fixture).unwrap();
            let output = std::str::from_utf8(&output.bytes).unwrap();
            for line in original.lines().filter(|line| line.contains("crs:")) {
                assert!(output.lines().any(|candidate| candidate == line), "{line}");
            }
        }
    }
}

#[test]
fn retains_other_languages_and_resolves_conflicting_prefixes() {
    let title = XmpPatch { title: Some("Updated".into()), ..XmpPatch::default() };
    let original = include_bytes!("fixtures/multilang_title.xmp");
    let merged = merge_into(original, &title, "0.1.0").unwrap();
    let text = std::str::from_utf8(&merged.bytes).unwrap();
    assert!(text.contains(r#"<rdf:li xml:lang="de-DE">Ein Titel</rdf:li>"#));
    assert_eq!(parse_xmp(&merged.bytes).unwrap().title.x_default(), Some("Updated"));

    let flag = XmpPatch { pick: Some(PickStatus::Picked), ..XmpPatch::default() };
    let original = include_bytes!("fixtures/rebound_prefix.xmp");
    let merged = merge_into(original, &flag, "0.1.0").unwrap();
    let text = std::str::from_utf8(&merged.bytes).unwrap();
    assert!(text.contains(r#"cullr:PickStatus="Unrelated""#));
    assert!(text.contains(r#"cullr1:PickStatus="Pick""#));
}

#[test]
fn prunes_removed_keywords_and_skips_empty_or_repeated_patches() {
    let fixture = include_bytes!("fixtures/lightroom_classic_raw.xmp");
    let no_op = merge_into(fixture, &XmpPatch::default(), "0.1.0").unwrap();
    assert!(!no_op.changed);
    assert_eq!(no_op.bytes.as_slice(), fixture);
    let patch = XmpPatch { subject: Some(vec!["Portrait".into()]), ..XmpPatch::default() };
    let output = merge_into(fixture, &patch, "0.1.0").unwrap();
    assert_eq!(parse_xmp(&output.bytes).unwrap().hierarchical_subject, ["People|Portrait"]);
    assert!(!merge_into(&output.bytes, &patch, "0.1.0").unwrap().changed);
}
