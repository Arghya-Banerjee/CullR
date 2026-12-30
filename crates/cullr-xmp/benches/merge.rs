//! XMP merge benchmark using the Lightroom fixture.

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use cullr_core::Rating;
use cullr_xmp::{XmpPatch, merge_into};

fn merge(criterion: &mut Criterion) {
    let fixture = include_bytes!("../tests/fixtures/lightroom_classic_raw.xmp");
    let patch = XmpPatch {
        rating: Some(Rating::try_from(5).expect("five stars is valid")),
        ..XmpPatch::default()
    };
    criterion.bench_function("merge Lightroom XMP", |bench| {
        bench.iter(|| merge_into(black_box(fixture), black_box(&patch), "0.1.0"));
    });
}

criterion_group!(benches, merge);
criterion_main!(benches);
