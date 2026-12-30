//! Worker pool for decoding, EXIF and disk-cache lookups.

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
    thread::{self, JoinHandle},
};

use crossbeam_channel::{Receiver, Sender};
use cullr_core::{Product, ThumbBucket};
use cullr_decode::{
    DecodeError, DecodeOptions, Target, decode, decode_thumb_jpeg_at, develop_raw,
    encode_thumb_jpeg, histogram, read_exif,
};

use crate::{
    FolderInfo, MetadataItem,
    cache::Pixels,
    diskcache,
    iogate::IoGate,
    scan,
    scheduler::{Job, Kind},
};

pub(crate) enum Work {
    Photo(Job, Arc<IoGate>),
    Folders(std::path::PathBuf),
}

pub(crate) enum Finished {
    Photo(Job, Outcome),
    Folders(std::path::PathBuf, std::io::Result<Vec<FolderInfo>>),
}

pub(crate) enum Outcome {
    Pixels(Product, Pixels),
    Metadata(Box<MetadataItem>),
    Cancelled,
    Error(DecodeError),
}

pub(crate) fn spawn(
    number: usize,
    input: Receiver<Work>,
    output: Sender<Finished>,
    disk: Option<diskcache::Client>,
) -> std::io::Result<JoinHandle<()>> {
    thread::Builder::new()
        .name(format!("cullr-worker-{number}"))
        .spawn(move || {
            while let Ok(work) = input.recv() {
                let finished = match work {
                    Work::Photo(job, gate) => {
                        let result = catch_unwind(AssertUnwindSafe(|| {
                            run(&job, &gate, disk.as_ref())
                        }))
                        .unwrap_or_else(|_| {
                            tracing::warn!(path = %job.entry.file.path.display(), "decoder panic");
                            Outcome::Error(DecodeError::Corrupt("decoder panic".into()))
                        });
                        Finished::Photo(job, result)
                    }
                    Work::Folders(path) => {
                        let children = scan::subfolders(&path);
                        Finished::Folders(path, children)
                    }
                };
                if output.send(finished).is_err() {
                    break;
                }
            }
        })
}

fn run(job: &Job, gate: &IoGate, disk: Option<&diskcache::Client>) -> Outcome {
    if job.cancelled() {
        return Outcome::Cancelled;
    }
    let entry = &job.entry.file;
    if job.key.kind == Kind::Metadata {
        let permit = gate.enter();
        let exif = read_exif(&entry.path, entry.format).ok().flatten();
        let xmp = cullr_xmp::read_sidecar(&entry.sidecar_path).unwrap_or_else(|error| {
            tracing::debug!(path = %entry.sidecar_path.display(), %error, "sidecar read failed");
            None
        });
        drop(permit);
        return Outcome::Metadata(Box::new((job.key.id, exif, xmp)));
    }

    let (product, develop) = match job.key.kind {
        Kind::Pixels(product) => (product, false),
        Kind::Develop(edge) => (Product::Display(edge), true),
        Kind::Metadata => return Outcome::Cancelled,
    };
    let target = match product {
        Product::Thumb(bucket) => Target::LongEdge(bucket.long_edge()),
        Product::Display(edge) => Target::LongEdge(edge),
        Product::Full => Target::Full,
    };
    let cached = match product {
        Product::Thumb(ThumbBucket::S256 | ThumbBucket::M512) => disk
            .and_then(|cache| cache.get(&job.entry))
            .and_then(|bytes| decode_thumb_jpeg_at(&bytes, target).ok()),
        _ => None,
    };
    let cache_hit = cached.is_some();
    let result = cached.map_or_else(
        || {
            let _permit = gate.enter();
            if job.cancelled() {
                return None;
            }
            let result = if develop || product == Product::Full && entry.format.is_raw() {
                develop_raw(&entry.path, entry.format, target).or_else(|error| {
                    if develop {
                        Err(error)
                    } else {
                        decode(&entry.path, entry.format, target, &DecodeOptions::default())
                    }
                })
            } else {
                decode(&entry.path, entry.format, target, &DecodeOptions::default())
            };
            Some(result)
        },
        |image| Some(Ok(image)),
    );
    let Some(result) = result else {
        return Outcome::Cancelled;
    };
    if job.cancelled() {
        return Outcome::Cancelled;
    }
    let image = match result {
        Ok(image) => image,
        Err(error) => return Outcome::Error(error),
    };
    if !cache_hit
        && product == Product::Thumb(ThumbBucket::M512)
        && let Some(cache) = disk
        && let Ok(bytes) = encode_thumb_jpeg(&image, 85)
    {
        cache.put(&job.entry, image.width, image.height, bytes);
    }
    let histogram = matches!(product, Product::Display(_)).then(|| Arc::new(histogram(&image)));
    Outcome::Pixels(
        product,
        Pixels {
            image: Arc::new(image),
            histogram,
        },
    )
}
