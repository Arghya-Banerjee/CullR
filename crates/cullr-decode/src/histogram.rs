//! Histograms using encoded Rec. 709 luma.

use crate::DecodedImage;

/// per-channel histogram bins.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Histogram {
    /// Red histogram.
    pub red: [u32; 256],
    /// Green histogram.
    pub green: [u32; 256],
    /// Blue histogram.
    pub blue: [u32; 256],
    /// Encoded luma histogram.
    pub luma: [u32; 256],
}

impl Default for Histogram {
    fn default() -> Self {
        Self {
            red: [0; 256],
            green: [0; 256],
            blue: [0; 256],
            luma: [0; 256],
        }
    }
}

/// Computes RGB and luma histograms from display pixels.
pub fn histogram(image: &DecodedImage) -> Histogram {
    let mut result = Histogram::default();
    for pixel in image.pixels.as_chunks::<4>().0 {
        let [r, g, b, _] = [pixel[0], pixel[1], pixel[2], pixel[3]].map(usize::from);
        let y = (2126 * r + 7152 * g + 722 * b + 5000) / 10_000;
        result.red[r] += 1;
        result.green[g] += 1;
        result.blue[b] += 1;
        result.luma[y] += 1;
    }
    result
}
