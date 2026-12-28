//! The two clocks a line carries: the one every process shares, and the wall's.

use std::fmt;
use std::sync::OnceLock;
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::Storage::FileSystem::FileTimeToLocalFileTime;
use windows_sys::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows_sys::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;

const DAY: i64 = 86_400_000;

/// Microseconds on the clock that is the same in every process on this machine.
pub fn now() -> i64 {
    static FREQUENCY: OnceLock<i64> = OnceLock::new();
    let frequency = *FREQUENCY.get_or_init(|| {
        let mut frequency = 0;
        // SAFETY: writes one number.
        unsafe { QueryPerformanceFrequency(&mut frequency) };
        frequency.max(1)
    });
    let mut ticks = 0;
    // SAFETY: writes one number.
    unsafe { QueryPerformanceCounter(&mut ticks) };
    ticks / frequency * 1_000_000 + ticks % frequency * 1_000_000 / frequency
}

/// A time of day here, in milliseconds since 1970 began here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Local(pub i64);

impl Local {
    /// GetLocalTime would be simpler, and up to 16 ms behind.
    pub fn now() -> Self {
        let (mut time, mut here) = (FILETIME::default(), FILETIME::default());
        // SAFETY: each writes one struct.
        unsafe {
            GetSystemTimePreciseAsFileTime(&mut time);
            FileTimeToLocalFileTime(&time, &mut here);
        }
        // Tenths of a microsecond since 1601.
        let ticks = i64::from(here.dwHighDateTime) << 32 | i64::from(here.dwLowDateTime);
        Self(ticks / 10_000 - 11_644_473_600_000)
    }

    pub fn day(self) -> Day {
        Day(self.0.div_euclid(DAY))
    }
}

impl fmt::Display for Local {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let ms = self.0.rem_euclid(DAY);
        let (hour, minute, second) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60);
        let (day, ms) = (self.day(), ms % 1000);
        write!(f, "{day}T{hour:02}:{minute:02}:{second:02}.{ms:03}")
    }
}

/// A date, in days since 1970 began.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day(pub i64);

impl Day {
    /// Counts from March, so that the leap day comes last in its year.
    pub fn new(year: i64, month: i64, day: i64) -> Self {
        let year = if month <= 2 { year - 1 } else { year };
        let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
        let leap_days = year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
        Self(year * 365 + leap_days + of_year - 719_468)
    }

    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('-').map(|part| part.parse().ok());
        let day = Self::new(parts.next()??, parts.next()??, parts.next()??);
        (day.to_string() == text).then_some(day)
    }
}

impl fmt::Display for Day {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let days = self.0 + 719_468;
        let era = days.div_euclid(146_097);
        let of_era = days.rem_euclid(146_097);
        let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year + year / 4 - year / 100);
        let month = (5 * of_year + 2) / 153;
        let day = of_year - (153 * month + 2) / 5 + 1;
        let month = if month < 10 { month + 3 } else { month - 9 };
        let year = era * 400 + year + i64::from(month <= 2);
        write!(f, "{year:04}-{month:02}-{day:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_the_calendars() {
        // From "date -u -d <date> +%s", divided by 86400.
        for (text, days) in [
            ("1970-01-01", 0),
            ("2000-02-29", 11016),
            ("2024-12-31", 20088),
            ("2025-01-01", 20089),
            ("2026-12-22", 20809),
            ("2028-03-01", 21244),
        ] {
            assert_eq!(Day::parse(text), Some(Day(days)), "{text}");
            assert_eq!(Day(days).to_string(), text);
        }
        assert_eq!(Day::parse("2026-02-30"), None);
        assert_eq!(
            Local(20809 * DAY + 63_601_123).to_string(),
            "2026-12-22T17:40:01.123"
        );
    }
}
