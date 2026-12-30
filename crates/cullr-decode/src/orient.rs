//! EXIF orientation transforms applied to resized pixel buffers.

use crate::{DecodeError, Result, rgba_len};

pub(crate) fn dimensions((width, height): (u32, u32), orientation: u16) -> (u32, u32) {
    if (5..=8).contains(&orientation) {
        (height, width)
    } else {
        (width, height)
    }
}

pub(crate) fn apply(
    pixels: Vec<u8>,
    (width, height): (u32, u32),
    orientation: u16,
) -> Result<Vec<u8>> {
    let len = rgba_len(width, height)?;
    if pixels.len() != len {
        return Err(DecodeError::Corrupt("incorrect pixel buffer length".into()));
    }
    if !(2..=8).contains(&orientation) {
        return Ok(pixels);
    }
    let out_width = dimensions((width, height), orientation).0 as usize;
    let (width, height) = (width as usize, height as usize);
    let mut output = vec![0; len];
    for y in 0..height {
        for x in 0..width {
            let (dx, dy) = match orientation {
                2 => (width - 1 - x, y),
                3 => (width - 1 - x, height - 1 - y),
                4 => (x, height - 1 - y),
                5 => (y, x),
                6 => (height - 1 - y, x),
                7 => (height - 1 - y, width - 1 - x),
                8 => (y, width - 1 - x),
                _ => (x, y),
            };
            let source = (y * width + x) * 4;
            let target = (dy * out_width + dx) * 4;
            output[target..target + 4].copy_from_slice(&pixels[source..source + 4]);
        }
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_orientations() {
        let rows = [
            [0, 1, 2, 3, 4, 5],
            [1, 0, 3, 2, 5, 4],
            [5, 4, 3, 2, 1, 0],
            [4, 5, 2, 3, 0, 1],
            [0, 2, 4, 1, 3, 5],
            [4, 2, 0, 5, 3, 1],
            [5, 3, 1, 4, 2, 0],
            [1, 3, 5, 0, 2, 4],
        ];
        let pixels: Vec<_> = (0..6u8).flat_map(|value| [value, 0, 0, 255]).collect();
        for (orientation, expected) in (1..=8).zip(rows) {
            let actual = apply(pixels.clone(), (2, 3), orientation).unwrap();
            assert_eq!(
                actual
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|pixel| pixel[0])
                    .collect::<Vec<_>>(),
                expected
            );
        }
    }
}
