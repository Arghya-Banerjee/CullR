//! Thread-local qcms transforms to sRGB.

use std::{
    cell::RefCell,
    collections::VecDeque,
    hash::{DefaultHasher, Hash, Hasher},
};

use qcms::{CIE_xyY, CIE_xyYTRIPLE, DataType, Intent, Profile, Transform};

struct Cached {
    key: u64,
    icc: Option<Vec<u8>>,
    transform: Option<Transform>,
}

thread_local! {
    static TRANSFORMS: RefCell<VecDeque<Cached>> = const { RefCell::new(VecDeque::new()) };
}

pub(crate) fn to_srgb(pixels: &mut [u8], icc: Option<&[u8]>, adobe_rgb: bool) {
    if icc.is_none() && !adobe_rgb {
        return;
    }
    let mut hasher = DefaultHasher::new();
    icc.hash(&mut hasher);
    let key = hasher.finish();

    TRANSFORMS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(index) = cache
            .iter()
            .position(|entry| entry.key == key && entry.icc.as_deref() == icc)
            && let Some(entry) = cache.remove(index)
        {
            if let Some(transform) = &entry.transform {
                transform.apply(pixels);
            }
            cache.push_front(entry);
            return;
        }
        let transform = match icc {
            Some(icc) => Profile::new_from_slice(icc, false),
            None => adobe_profile(),
        }
        .filter(|profile| !profile.is_sRGB())
        .and_then(|input| {
            let mut output = Profile::new_sRGB();
            output.precache_output_transform();
            Transform::new(&input, &output, DataType::RGBA8, Intent::Perceptual)
        });
        if let Some(transform) = &transform {
            transform.apply(pixels);
        }
        if icc.is_none_or(|bytes| bytes.len() <= 1024 * 1024) {
            cache.push_front(Cached {
                key,
                icc: icc.map(<[u8]>::to_vec),
                transform,
            });
            cache.truncate(4);
        }
    });
}

fn adobe_profile() -> Option<Box<Profile>> {
    let xyz = |x, y| CIE_xyY { x, y, Y: 1.0 };
    let white = xyz(0.3127, 0.3290);
    let primaries = CIE_xyYTRIPLE {
        red: xyz(0.64, 0.33),
        green: xyz(0.21, 0.71),
        blue: xyz(0.15, 0.06),
    };
    Profile::new_rgb_with_gamma_set(white, primaries, 2.199_218_8, 2.199_218_8, 2.199_218_8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qcms_recognizes_its_srgb_profile() {
        assert!(Profile::new_sRGB().is_sRGB());
        assert!(!adobe_profile().unwrap().is_sRGB());
    }
}
