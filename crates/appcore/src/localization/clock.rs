//! Civil time for the three system clock choices in Settings.
//! Display only. Never use a local day or clock reading as a timestamp.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TimeZone {
    #[default]
    Tokyo,
    Utc,
    LosAngeles,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LocalDateTime {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    /// Sunday is zero.
    pub weekday: usize,
    pub hour: i64,
    pub minute: i64,
    pub abbreviation: &'static str,
}

impl TimeZone {
    pub fn from_preference(value: &str) -> Self {
        match value.trim() {
            "Asia/Tokyo" => Self::Tokyo,
            "America/Los_Angeles" => Self::LosAngeles,
            _ => Self::Utc,
        }
    }

    /// System wall clock, from the Unix epoch onward.
    pub fn at(self, seconds: u64) -> Option<LocalDateTime> {
        let seconds = i64::try_from(seconds).ok()?;
        let (offset, abbreviation) = match self {
            Self::Tokyo => (9, "JST"),
            Self::Utc => (0, "UTC"),
            Self::LosAngeles if pacific_daylight(seconds) => (-7, "PDT"),
            Self::LosAngeles => (-8, "PST"),
        };
        let local = seconds.checked_add(offset * 3600)?;
        let days = local.div_euclid(86400);
        let (year, month, day) = civil_date(days)?;
        Some(LocalDateTime {
            year,
            month,
            day,
            weekday: (days + 4).rem_euclid(7) as usize,
            hour: local.rem_euclid(86400) / 3600,
            minute: local.rem_euclid(3600) / 60,
            abbreviation,
        })
    }
}

// America/Los_Angeles, IANA tzdata 2026f, US rules since 1970.
// Spring starts at 02:00 PST (10 UTC), fall ends at 02:00 PDT (09 UTC).
fn pacific_daylight(seconds: i64) -> bool {
    let days = seconds / 86400;
    let Some((year, month, day)) = civil_date(days) else {
        return false;
    };
    let first = days - day + 1;
    let sunday = |start: i64| start + (-(first + start - 1 + 4)).rem_euclid(7);
    let (spring, start) = match year {
        1974 => (1, 6),
        1975 => (2, 23),
        ..=1986 => (4, sunday(24)),
        1987..=2006 => (4, sunday(1)),
        _ => (3, sunday(8)),
    };
    let (fall, end) = if year < 2007 {
        (10, sunday(25))
    } else {
        (11, sunday(1))
    };
    let now = (month, day, seconds % 86400);
    now >= (spring, start, 10 * 3600) && now < (fall, end, 9 * 3600)
}

pub fn civil_date(days: i64) -> Option<(i64, i64, i64)> {
    let shifted = days.checked_add(719_468)?;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_phase = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_phase + 2) / 5 + 1;
    let month = month_phase + if month_phase < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    Some((year, month, day))
}
