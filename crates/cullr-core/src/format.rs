//! Supported photo formats and filter classes.

use std::ffi::OsStr;

/// RAW container types in pairing preference order.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum RawKind {
    /// ARW container.
    Arw,
    /// CR3 container.
    Cr3,
    /// CR2 container.
    Cr2,
    /// NEF container.
    Nef,
    /// NRW container.
    Nrw,
    /// RAF container.
    Raf,
    /// RW2 container.
    Rw2,
    /// ORF container.
    Orf,
    /// DNG container.
    Dng,
    /// PEF container.
    Pef,
    /// SRW container.
    Srw,
}

/// Photo type inferred from its extension.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum FileFormat {
    /// Camera RAW container.
    Raw(RawKind),
    /// HEIC image.
    Heic,
    /// HEIF image.
    Heif,
    /// AVIF image.
    Avif,
    /// JPEG image.
    Jpeg,
    /// PNG image.
    Png,
    /// WEBP image.
    Webp,
    /// TIFF image.
    Tiff,
    /// BMP image.
    Bmp,
}

/// Format groups available in the filter.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FormatClass {
    /// Camera RAW.
    Raw,
    /// HEIF, HEIC and AVIF.
    Heif,
    /// JPEG.
    Jpeg,
    /// Other supported raster formats.
    Other,
}

impl FileFormat {
    /// Recognizes supported extensions without regard to ASCII case.
    pub fn from_extension(extension: &OsStr) -> Option<Self> {
        match extension.to_str()?.to_ascii_lowercase().as_str() {
            "arw" => Some(Self::Raw(RawKind::Arw)),
            "cr3" => Some(Self::Raw(RawKind::Cr3)),
            "cr2" => Some(Self::Raw(RawKind::Cr2)),
            "nef" => Some(Self::Raw(RawKind::Nef)),
            "nrw" => Some(Self::Raw(RawKind::Nrw)),
            "raf" => Some(Self::Raw(RawKind::Raf)),
            "rw2" => Some(Self::Raw(RawKind::Rw2)),
            "orf" => Some(Self::Raw(RawKind::Orf)),
            "dng" => Some(Self::Raw(RawKind::Dng)),
            "pef" => Some(Self::Raw(RawKind::Pef)),
            "srw" => Some(Self::Raw(RawKind::Srw)),
            "heic" => Some(Self::Heic),
            "heif" => Some(Self::Heif),
            "avif" => Some(Self::Avif),
            "jpg" | "jpeg" => Some(Self::Jpeg),
            "png" => Some(Self::Png),
            "webp" => Some(Self::Webp),
            "tif" | "tiff" => Some(Self::Tiff),
            "bmp" => Some(Self::Bmp),
            _ => None,
        }
    }

    /// Whether this file is a camera RAW container.
    pub const fn is_raw(self) -> bool {
        matches!(self, Self::Raw(_))
    }

    /// Returns the format's filter class.
    pub const fn class(self) -> FormatClass {
        match self {
            Self::Raw(_) => FormatClass::Raw,
            Self::Heic | Self::Heif | Self::Avif => FormatClass::Heif,
            Self::Jpeg => FormatClass::Jpeg,
            Self::Png | Self::Webp | Self::Tiff | Self::Bmp => FormatClass::Other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_all_extensions() {
        for extension in "arw cr3 cr2 nef nrw raf rw2 orf dng pef srw heic heif avif jpeg png webp tiff bmp jpg tif".split_whitespace() {
            let lower = FileFormat::from_extension(OsStr::new(extension));
            assert!(lower.is_some(), "{extension}");
            assert_eq!(lower, FileFormat::from_extension(OsStr::new(&extension.to_ascii_uppercase())));
        }
        assert_eq!(FileFormat::Avif.class(), FormatClass::Heif);
        assert_eq!(FileFormat::from_extension(OsStr::new("gif")), None);
    }
}
