//! Managed property parsing and deterministic new XMP.

use cullr_core::{ColorLabel, Label, PickStatus, Rating};
use cullr_xmp::{Error, XmpPatch, parse_xmp, render_new};

#[test]
fn reads_photos_from_multiple_producers_and_preserves_label_spelling() {
    let raw = parse_xmp(include_bytes!("fixtures/lightroom_classic_raw.xmp")).unwrap();
    assert_eq!(raw.rating, Some(4));
    assert_eq!(raw.subject, ["Portrait", "Golden Hour"]);
    assert_eq!(
        raw.hierarchical_subject,
        ["People|Portrait", "Light|Golden Hour"]
    );
    let bridge = parse_xmp(include_bytes!("fixtures/bridge_reject.xmp"))
        .unwrap()
        .to_library_metadata();
    assert_eq!(bridge.pick, PickStatus::Rejected);
    assert_eq!(bridge.rating, Rating::ZERO);
    let child = parse_xmp(include_bytes!("fixtures/element_form.xmp")).unwrap();
    assert_eq!(child.rating, Some(3));
    assert_eq!(child.label.as_deref(), Some("Blue"));
    let custom = parse_xmp(include_bytes!("fixtures/custom_label.xmp"))
        .unwrap()
        .to_library_metadata();
    assert_eq!(custom.label, Label::Custom("Approved".into()));
    let title = parse_xmp(include_bytes!("fixtures/multilang_title.xmp")).unwrap();
    assert_eq!(title.title.x_default(), Some("Old title"));
    assert_eq!(
        title.title.alternatives[1],
        ("de-DE".into(), "Ein Titel".into())
    );
    assert!(matches!(
        parse_xmp(include_bytes!("fixtures/malformed.xmp")),
        Err(Error::Malformed { .. })
    ));
}

#[test]
fn renders_the_spec_example_exactly() {
    let rating = Rating::try_from(4).unwrap();
    let patch = XmpPatch {
        rating: Some(rating),
        label: Some(Label::Color(ColorLabel::Green)),
        pick: Some(PickStatus::Picked),
        title: Some("Golden Hour Portrait".into()),
        subject: Some(vec!["portrait".into(), "golden-hour".into()]),
        ..XmpPatch::default()
    };
    let text = render_new(&patch, "0.1.0");
    assert_eq!(text, include_str!("fixtures/spec_new.xmp"));
    let data = parse_xmp(text.as_bytes()).unwrap().to_library_metadata();
    assert_eq!(data.rating, rating);
    assert_eq!(data.pick, PickStatus::Picked);
    assert_eq!(data.label, Label::Color(ColorLabel::Green));
    assert_eq!(data.title, "Golden Hour Portrait");
    assert_eq!(data.keywords, ["portrait", "golden-hour"]);
}
