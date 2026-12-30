//! Synthetic JPEG full and reduced-size decode benchmarks.

use std::{fs, hint::black_box};

use criterion::{Criterion, criterion_group, criterion_main};
use cullr_core::FileFormat;
use cullr_decode::{DecodeOptions, Target, decode};
use image::{ExtendedColorType, codecs::jpeg::JpegEncoder};

fn products(criterion: &mut Criterion) {
    let temp = tempfile::tempdir().expect("temporary benchmark folder");
    let path = temp.path().join("shoot.jpg");
    let mut jpeg = Vec::new();
    let pixels = vec![140; 6000 * 4000 * 3];
    JpegEncoder::new(&mut jpeg)
        .encode(&pixels, 6000, 4000, ExtendedColorType::Rgb8)
        .expect("synthetic jpeg");
    fs::write(&path, &jpeg).expect("write benchmark input");
    let options = DecodeOptions::default();
    for (name, target) in [
        ("full", Target::Full),
        ("thumb-512", Target::LongEdge(512)),
        ("display-2560", Target::LongEdge(2560)),
    ] {
        criterion.bench_function(name, |bench| {
            bench.iter(|| {
                decode(black_box(&path), FileFormat::Jpeg, target, &options)
                    .expect("decode synthetic jpeg")
            });
        });
    }
}

criterion_group!(benches, products);
criterion_main!(benches);
