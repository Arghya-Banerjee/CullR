//! Camera metadata and local capture timestamps.

use std::fmt;

/// Exposure duration as stored in EXIF.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExposureTime {
    /// Numerator in seconds.
    pub num: u32,
    /// Denominator.
    pub den: u32,
}

impl fmt::Display for ExposureTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { num, den } = *self;
        if den == 0 {
            return f.write_str("—");
        }
        if num > 0 && num < den && den.is_multiple_of(num) {
            write!(f, "1/{} s", den / num)
        } else {
            write!(f, "{} s", f64::from(num) / f64::from(den))
        }
    }
}

/// A local EXIF timestamp, compared by whole seconds and then nanoseconds.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct CaptureTime {
    seconds: i64,
    nanos: u32,
    date: [u16; 3],
    clock: [u16; 3],
}

impl CaptureTime {
    /// Parses EXIF local time and optional decimal fractional digits.
    pub fn parse(datetime: &str, subsecond: Option<&str>) -> Option<Self> {
        let bytes = datetime.trim_matches('\0').as_bytes();
        let [
            y0,
            y1,
            y2,
            y3,
            b':',
            m0,
            m1,
            b':',
            d0,
            d1,
            b' ',
            h0,
            h1,
            b':',
            i0,
            i1,
            b':',
            s0,
            s1,
        ] = *bytes
        else {
            return None;
        };
        let year = digits([y0, y1, y2, y3])?;
        let month = digits([m0, m1])?;
        let day = digits([d0, d1])?;
        let hour = digits([h0, h1])?;
        let minute = digits([i0, i1])?;
        let second = digits([s0, s1])?;
        let leap =
            year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
        let days = match month {
            2 => 28 + u16::from(leap),
            4 | 6 | 9 | 11 => 30,
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            _ => return None,
        };
        if year == 0 || day == 0 || day > days || hour > 23 || minute > 59 || second > 59 {
            return None;
        }
        let fraction = subsecond.unwrap_or_default().trim_matches('\0').trim();
        if !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let nanos = fraction
            .bytes()
            .take(9)
            .chain(std::iter::repeat(b'0'))
            .take(9)
            .fold(0, |value, digit| value * 10 + u32::from(digit - b'0'));
        let march_year = i64::from(year) - i64::from(month < 3);
        let march_month = (i64::from(month) + 9) % 12;
        let day_index = 365 * march_year + march_year / 4 - march_year / 100
            + march_year / 400
            + (153 * march_month + 2) / 5
            + i64::from(day)
            - 1;
        let seconds = day_index * 86_400
            + i64::from(hour) * 3600
            + i64::from(minute) * 60
            + i64::from(second);
        Some(Self {
            seconds,
            nanos,
            date: [year, month, day],
            clock: [hour, minute, second],
        })
    }

    /// Returns seconds since 0000-03-01 without a time zone.
    pub const fn seconds(self) -> i64 {
        self.seconds
    }

    /// Returns the fractional second in nanoseconds.
    pub const fn nanoseconds(self) -> u32 {
        self.nanos
    }
}

fn digits<const N: usize>(bytes: [u8; N]) -> Option<u16> {
    bytes.into_iter().try_fold(0, |number, byte| {
        byte.is_ascii_digit()
            .then(|| number * 10 + u16::from(byte - b'0'))
    })
}

impl fmt::Display for CaptureTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [year, month, day] = self.date;
        let [hour, minute, second] = self.clock;
        write!(
            f,
            "{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}"
        )
    }
}

/// Read-only camera metadata.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExifSummary {
    /// Image width and height in pixels.
    pub dimensions: (u32, u32),
    /// Camera manufacturer.
    pub make: Option<String>,
    /// Camera model.
    pub model: Option<String>,
    /// Lens model.
    pub lens: Option<String>,
    /// Focal length in millimeters.
    pub focal_length_mm: Option<f32>,
    /// Lens f-number.
    pub aperture: Option<f32>,
    /// Exposure duration.
    pub exposure: Option<ExposureTime>,
    /// ISO sensitivity.
    pub iso: Option<u32>,
    /// Local camera timestamp.
    pub capture_time: Option<CaptureTime>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_dates_and_orders_fractions() {
        let time = "2024:02:29 18:04:31";
        let early = CaptureTime::parse(time, Some("031")).unwrap();
        let late = CaptureTime::parse(time, Some("32")).unwrap();
        assert!(early < late);
        assert_eq!(early.nanoseconds(), 31_000_000);
        assert_eq!(early.to_string(), "2024-02-29 18:04:31");
        for date in [
            "2023:02:29 00:00:00",
            "2023:13:01 00:00:00",
            "2024:04:31 00:00:00",
        ] {
            assert!(CaptureTime::parse(date, None).is_none());
        }
    }
}
