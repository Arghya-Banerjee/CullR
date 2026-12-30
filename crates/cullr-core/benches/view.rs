//! Catalog view benchmark on a synthetic folder.

use std::{hint::black_box, path::PathBuf, time::SystemTime};

use criterion::{Criterion, criterion_group, criterion_main};
use cullr_core::{Catalog, FileFormat, NewEntry, SortKey, ViewQuery, build_view};

fn views(criterion: &mut Criterion) {
    let mut catalog = Catalog::default();
    for index in 0..10_000 {
        let path = PathBuf::from(format!("shoot/day-{:02}/DSC{index}.jpg", index % 10));
        let sidecar_path = path.with_extension("xmp");
        catalog
            .insert(NewEntry {
                path,
                format: FileFormat::Jpeg,
                size: index * 1_024,
                modified: SystemTime::UNIX_EPOCH,
                sidecar_path,
            })
            .expect("synthetic catalog fits in the ID range");
    }
    let mut group = criterion.benchmark_group("catalog-10000");
    for sort in [
        SortKey::CaptureTime,
        SortKey::FileName,
        SortKey::Rating,
        SortKey::FileSize,
        SortKey::Modified,
    ] {
        let query = ViewQuery {
            sort,
            ..ViewQuery::default()
        };
        group.bench_function(format!("{sort:?}"), |bench| {
            bench.iter(|| build_view(black_box(&catalog), black_box(&query)));
        });
    }
    let query = ViewQuery {
        search: "DSC1 JPG".into(),
        ..ViewQuery::default()
    };
    group.bench_function("search-two-tokens", |bench| {
        bench.iter(|| build_view(black_box(&catalog), black_box(&query)));
    });
    group.finish();
}

criterion_group!(benches, views);
criterion_main!(benches);
