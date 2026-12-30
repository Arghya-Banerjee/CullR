//! Synthetic container and thumbnail coverage.

use std::{fs, path::Path};

use cullr_core::{FileFormat, RawKind};
use cullr_decode::{
    DecodeOptions, PixelSource, Target, decode, decode_thumb_jpeg, encode_thumb_jpeg, histogram,
    locate_embedded,
};
use image::{ExtendedColorType, codecs::jpeg::JpegEncoder};

fn jpeg() -> Vec<u8> {
    let mut output = Vec::new();
    let data: Vec<_> = (0..64 * 48)
        .flat_map(|i| [(i % 64) as u8 * 4, (i / 64) as u8 * 5, 100])
        .collect();
    JpegEncoder::new(&mut output)
        .encode(&data, 64, 48, ExtendedColorType::Rgb8)
        .expect("encode the 64 by 48 RGB fixture");
    output
}

fn tiff(jpeg: &[u8], little: bool) -> Vec<u8> {
    let short = |value: u16| {
        if little {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        }
    };
    let long = |value: u32| {
        if little {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        }
    };
    let mut bytes = if little {
        b"II*\0".to_vec()
    } else {
        b"MM\0*".to_vec()
    };
    bytes.extend(long(8));
    bytes.extend(short(3));
    bytes.extend(short(0x0112));
    bytes.extend(short(3));
    bytes.extend(long(1));
    bytes.extend(short(6));
    bytes.extend(short(0));
    let jpeg_len = u32::try_from(jpeg.len()).expect("fixture JPEG length fits in a TIFF LONG");
    for (tag, value) in [(0x0201, 50), (0x0202, jpeg_len)] {
        bytes.extend(short(tag));
        bytes.extend(short(4));
        bytes.extend(long(1));
        bytes.extend(long(value));
    }
    bytes.extend(long(0));
    assert_eq!(bytes.len(), 50);
    bytes.extend(jpeg);
    bytes
}

#[test]
fn probes_both_tiff_byte_orders_and_applies_container_orientation() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("portrait.nef");
    let format = FileFormat::Raw(RawKind::Nef);
    for little in [false, true] {
        fs::write(&path, tiff(&jpeg(), little)).unwrap();
        let previews = locate_embedded(&path, format).unwrap();
        assert_eq!(previews.orientation, Some(6));
        assert_eq!(previews.jpegs.len(), 1);
        assert_eq!(
            (previews.jpegs[0].width, previews.jpegs[0].height),
            (64, 48)
        );
        let result = decode(&path, format, Target::Full, &DecodeOptions::default()).unwrap();
        assert_eq!((result.width, result.height), (48, 64));
        assert_eq!(result.source, PixelSource::EmbeddedPreview);
        assert_eq!(histogram(&result).luma.iter().sum::<u32>(), 48 * 64);
        let compressed = encode_thumb_jpeg(&result, 85).unwrap();
        let thumb = decode_thumb_jpeg(&compressed).unwrap();
        assert_eq!((thumb.width, thumb.height), (48, 64));
    }
}

fn iso_box(name: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut boxed = Vec::new();
    let size =
        u32::try_from(payload.len() + 8).expect("fixture box size fits in its 32-bit header");
    boxed.extend(size.to_be_bytes());
    boxed.extend_from_slice(name);
    boxed.extend_from_slice(payload);
    boxed
}

fn movie(offset: u32, jpeg_len: u32) -> Vec<u8> {
    let sizes = [0, 0, 1, jpeg_len]
        .into_iter()
        .flat_map(u32::to_be_bytes)
        .collect::<Vec<_>>();
    let offsets = [0, 1, offset]
        .into_iter()
        .flat_map(u32::to_be_bytes)
        .collect::<Vec<_>>();
    let table = [iso_box(b"stsz", &sizes), iso_box(b"stco", &offsets)].concat();
    [b"stbl", b"minf", b"mdia", b"trak", b"moov"]
        .into_iter()
        .fold(table, |payload, name| iso_box(name, &payload))
}

#[test]
fn locates_raf_and_cr3_without_decoding_raw_pixels() {
    let jpeg = jpeg();
    let temp = tempfile::tempdir().unwrap();
    let mut raf = vec![0; 92];
    raf[..15].copy_from_slice(b"FUJIFILMCCD-RAW");
    raf[84..88].copy_from_slice(&92u32.to_be_bytes());
    raf[88..92].copy_from_slice(&u32::try_from(jpeg.len()).unwrap().to_be_bytes());
    raf.extend(&jpeg);
    let raf_path = temp.path().join("shot.raf");
    fs::write(&raf_path, raf).unwrap();
    let previews = locate_embedded(&raf_path, FileFormat::Raw(RawKind::Raf)).unwrap();
    assert_eq!(previews.jpegs[0].offset, 92);

    let ftyp = iso_box(b"ftyp", b"crx \0\0\0\0");
    let jpeg_len = u32::try_from(jpeg.len()).unwrap();
    let offset = u32::try_from(ftyp.len() + movie(0, jpeg_len).len() + 8).unwrap();
    let bytes = [ftyp, movie(offset, jpeg_len), iso_box(b"mdat", &jpeg)].concat();
    let path = temp.path().join("shot.cr3");
    fs::write(&path, bytes).unwrap();
    let previews = locate_embedded(&path, FileFormat::Raw(RawKind::Cr3)).unwrap();
    assert_eq!(previews.jpegs[0].offset, u64::from(offset));
}

#[test]
fn rejects_hostile_directory_offsets_without_panic() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("bad.dng");
    let format = FileFormat::Raw(RawKind::Dng);
    let mut huge = tiff(&jpeg(), true);
    huge[8..10].copy_from_slice(&u16::MAX.to_le_bytes());
    let mut looped = tiff(&jpeg(), true);
    looped[46..50].copy_from_slice(&8u32.to_le_bytes());
    for bytes in [
        b"II*\0".to_vec(),
        b"II*\0\xff\xff\xff\xff".to_vec(),
        huge,
        looped,
    ] {
        fs::write(&path, bytes).unwrap();
        assert!(locate_embedded(&path, format).is_err());
    }
}

#[test]
#[ignore = "requires a folder of real camera files"]
fn decodes_camera_samples() {
    let Some(sample_dir) = std::env::var_os("CULLR_SAMPLES") else {
        return;
    };
    for entry in fs::read_dir(Path::new(&sample_dir)).unwrap() {
        let path = entry.unwrap().path();
        if let Some(format) = path.extension().and_then(FileFormat::from_extension) {
            let result = decode(
                &path,
                format,
                Target::LongEdge(2560),
                &DecodeOptions::default(),
            )
            .unwrap();
            assert!(result.width > 0 && result.height > 0, "{}", path.display());
            if format.is_raw() {
                assert!(
                    result.width.max(result.height) >= 1000,
                    "{}",
                    path.display()
                );
            }
        }
    }
}
