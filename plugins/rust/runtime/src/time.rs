//! 日付と時刻の型（仕様の核の型 `duration`、`date`、`time`、`datetime`）。
//!
//! 暦について持つのは、文字列の形を読み書きするのに要る分だけ（月の日数と、日数と年月日の換算）。足し引き、曜日、
//! 時刻帯の規則は、持たない（決定 RUST_ADR72）。

use std::fmt;

const NANOS_PER_SECOND: i64 = 1_000_000_000;
const SECONDS_PER_DAY: i64 = 86_400;

/// 時間の長さ（仕様の核の型 `duration`）。値は、ナノ秒。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Duration(pub i64);

/// 暦の一日（仕様の核の型 `date`）。時刻帯を持たない。文字列の形は `2026-11-21`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    year: i32,
    month: u8,
    day: u8,
}

impl Date {
    /// 年（0〜9999）・月（1〜12）・日の日付。その日がなければ `None`（2 月 30 日など）。
    pub fn new(year: i32, month: u8, day: u8) -> Option<Date> {
        if !(0..=9999).contains(&year) || !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
            return None;
        }
        Some(Date { year, month, day })
    }

    /// `2026-11-21` の形の文字列を読む。
    pub fn parse(s: &str) -> Option<Date> {
        let b = s.as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return None;
        }
        Date::new(digits(&b[0..4])? as i32, digits(&b[5..7])? as u8, digits(&b[8..10])? as u8)
    }

    /// 年。
    pub fn year(self) -> i32 {
        self.year
    }

    /// 月（1〜12）。
    pub fn month(self) -> u8 {
        self.month
    }

    /// 日（1〜31）。
    pub fn day(self) -> u8 {
        self.day
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// 一日の中の時刻（仕様の核の型 `time`）。時刻帯を持たない。文字列の形は `09:30:00` で、秒より細かい部分は、小数部。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeOfDay {
    // 0 時からのナノ秒
    nanos: i64,
}

impl TimeOfDay {
    /// 時（0〜23）・分（0〜59）・秒（0〜59）・ナノ秒（0〜999999999）の時刻。範囲の外なら `None`。
    pub fn new(hour: u8, minute: u8, second: u8, nanosecond: u32) -> Option<TimeOfDay> {
        if hour > 23 || minute > 59 || second > 59 || i64::from(nanosecond) >= NANOS_PER_SECOND {
            return None;
        }
        let seconds = i64::from(hour) * 3600 + i64::from(minute) * 60 + i64::from(second);
        Some(TimeOfDay {
            nanos: seconds * NANOS_PER_SECOND + i64::from(nanosecond),
        })
    }

    /// `09:30:00` の形の文字列を読む。小数部は、0 桁から 9 桁。
    pub fn parse(s: &str) -> Option<TimeOfDay> {
        let b = s.as_bytes();
        if b.len() < 8 {
            return None;
        }
        let (clock, nanosecond) = (clock(&b[0..8])?, fraction(&b[8..])?);
        TimeOfDay::new(clock.0, clock.1, clock.2, nanosecond)
    }

    /// 時（0〜23）。
    pub fn hour(self) -> u8 {
        (self.nanos / (3600 * NANOS_PER_SECOND)) as u8
    }

    /// 分（0〜59）。
    pub fn minute(self) -> u8 {
        (self.nanos / (60 * NANOS_PER_SECOND) % 60) as u8
    }

    /// 秒（0〜59）。
    pub fn second(self) -> u8 {
        (self.nanos / NANOS_PER_SECOND % 60) as u8
    }

    /// 秒より細かい部分（0〜999999999）。
    pub fn nanosecond(self) -> u32 {
        (self.nanos % NANOS_PER_SECOND) as u32
    }

    /// 0 時からの長さ。
    pub fn since_midnight(self) -> Duration {
        Duration(self.nanos)
    }
}

impl fmt::Display for TimeOfDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}:{:02}", self.hour(), self.minute(), self.second())?;
        write_fraction(f, self.nanosecond())
    }
}

/// 時刻（仕様の核の型 `datetime`）。時の一点と、書くときの時刻帯（UTC からのずれ）。文字列の形は RFC 3339。
///
/// 比べるのは、時の一点と、ずれの両方: 同じ一点でも、ずれが違えば、等しくない（JSON に書いた形が、違う）。
/// 一点だけを比べるなら、[`DateTime::unix_seconds`] と [`DateTime::nanosecond`]。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DateTime {
    // 1970-01-01T00:00:00Z からの秒と、秒より細かい部分
    seconds: i64,
    nanos: u32,
    // UTC からのずれ（分）
    offset: i16,
}

impl DateTime {
    /// 1970-01-01T00:00:00Z からの秒・ナノ秒（0〜999999999）と、UTC からのずれ（分。-1439〜1439）の時刻。
    /// 範囲の外か、その時刻帯での年が 0〜9999 でなければ `None`。
    pub fn from_unix(seconds: i64, nanosecond: u32, offset_minutes: i16) -> Option<DateTime> {
        if i64::from(nanosecond) >= NANOS_PER_SECOND || !(-1439..=1439).contains(&offset_minutes) {
            return None;
        }
        let local = seconds.checked_add(i64::from(offset_minutes) * 60)?;
        let (year, _, _) = civil_from_days(local.div_euclid(SECONDS_PER_DAY));
        if !(0..=9999).contains(&year) {
            return None;
        }
        Some(DateTime {
            seconds,
            nanos: nanosecond,
            offset: offset_minutes,
        })
    }

    /// 今の時刻（UTC）。
    pub fn now() -> DateTime {
        let since = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or(std::time::Duration::ZERO);
        DateTime {
            seconds: since.as_secs() as i64,
            nanos: since.subsec_nanos(),
            offset: 0,
        }
    }

    /// RFC 3339 の文字列（`2026-11-21T09:30:00Z`、`2026-11-21T18:30:00.5+09:00`）を読む。小数部は、0 桁から 9 桁。
    /// 時刻帯は、`Z` か `±hh:mm` だけ（小文字の `t`、`z`、秒の `60` は、読まない）。
    pub fn parse(s: &str) -> Option<DateTime> {
        let b = s.as_bytes();
        if b.len() < 20 || b[10] != b'T' {
            return None;
        }
        let date = Date::parse(s.get(0..10)?)?;
        let clock = clock(&b[11..19])?;
        if clock.0 > 23 || clock.1 > 59 || clock.2 > 59 {
            return None;
        }
        let rest = &b[19..];
        let zone = rest.iter().position(|c| matches!(c, b'Z' | b'+' | b'-'))?;
        let nanosecond = fraction(&rest[..zone])?;
        let offset = match &rest[zone..] {
            [b'Z'] => 0,
            [sign, h1, h2, b':', m1, m2] => {
                let (hours, minutes) = (digits(&[*h1, *h2])?, digits(&[*m1, *m2])?);
                if hours > 23 || minutes > 59 {
                    return None;
                }
                let total = (hours * 60 + minutes) as i16;
                if *sign == b'-' {
                    -total
                } else {
                    total
                }
            }
            _ => return None,
        };
        let days = days_from_civil(i64::from(date.year), i64::from(date.month), i64::from(date.day));
        let local = days * SECONDS_PER_DAY + i64::from(clock.0) * 3600 + i64::from(clock.1) * 60 + i64::from(clock.2);
        Some(DateTime {
            seconds: local - i64::from(offset) * 60,
            nanos: nanosecond,
            offset,
        })
    }

    /// 1970-01-01T00:00:00Z からの秒。
    pub fn unix_seconds(self) -> i64 {
        self.seconds
    }

    /// 秒より細かい部分（0〜999999999）。
    pub fn nanosecond(self) -> u32 {
        self.nanos
    }

    /// UTC からのずれ（分）。
    pub fn offset_minutes(self) -> i16 {
        self.offset
    }

    /// その時刻帯での日付。
    pub fn date(self) -> Date {
        let (year, month, day) = civil_from_days(self.local().div_euclid(SECONDS_PER_DAY));
        Date {
            year: year as i32,
            month: month as u8,
            day: day as u8,
        }
    }

    /// その時刻帯での、一日の中の時刻。
    pub fn time_of_day(self) -> TimeOfDay {
        TimeOfDay {
            nanos: self.local().rem_euclid(SECONDS_PER_DAY) * NANOS_PER_SECOND + i64::from(self.nanos),
        }
    }

    fn local(self) -> i64 {
        self.seconds + i64::from(self.offset) * 60
    }
}

impl fmt::Display for DateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}T{}", self.date(), self.time_of_day())?;
        if self.offset == 0 {
            return f.write_str("Z");
        }
        let (sign, minutes) = if self.offset < 0 { ('-', -self.offset) } else { ('+', self.offset) };
        write!(f, "{}{:02}:{:02}", sign, minutes / 60, minutes % 60)
    }
}

// 数字だけの並びを、数として読む。
fn digits(b: &[u8]) -> Option<u32> {
    if b.is_empty() || !b.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some(b.iter().fold(0, |n, c| n * 10 + u32::from(c - b'0')))
}

// `hh:mm:ss` を読む（範囲は、見ない）。
fn clock(b: &[u8]) -> Option<(u8, u8, u8)> {
    if b.len() != 8 || b[2] != b':' || b[5] != b':' {
        return None;
    }
    Some((digits(&b[0..2])? as u8, digits(&b[3..5])? as u8, digits(&b[6..8])? as u8))
}

// 小数部（空か、`.` と 1〜9 桁の数字）を、ナノ秒として読む。
fn fraction(b: &[u8]) -> Option<u32> {
    match b {
        [] => Some(0),
        [b'.', rest @ ..] if rest.len() <= 9 => Some(digits(rest)? * 10u32.pow(9 - rest.len() as u32)),
        _ => None,
    }
}

// 小数部を、末尾の 0 を除いて書く。0 なら、書かない。
fn write_fraction(f: &mut fmt::Formatter<'_>, nanosecond: u32) -> fmt::Result {
    if nanosecond == 0 {
        return Ok(());
    }
    let text = format!("{nanosecond:09}");
    write!(f, ".{}", text.trim_end_matches('0'))
}

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        _ => 31,
    }
}

// 1970-01-01 からの日数（グレゴリオ暦を、過去にも延ばしたもの）。
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let day_of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

// days_from_civil の逆。
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
    let year = year_of_era + era * 400;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_reads_and_writes() {
        let d = Date::parse("2026-11-21").unwrap();
        assert_eq!((d.year(), d.month(), d.day()), (2026, 11, 21));
        assert_eq!(d.to_string(), "2026-11-21");
        assert_eq!(Date::new(2024, 2, 29).map(|d| d.to_string()).as_deref(), Some("2024-02-29"));
        for bad in [
            "2026-02-29",
            "2026-13-01",
            "2026-1-01",
            "2026-11-21T",
            "20261121",
            "2026-00-10",
            "2026-01-00",
        ] {
            assert_eq!(Date::parse(bad), None, "{bad}");
        }
        assert!(Date::parse("2026-11-20").unwrap() < d);
    }

    #[test]
    fn time_of_day_reads_and_writes() {
        let t = TimeOfDay::parse("09:30:00").unwrap();
        assert_eq!((t.hour(), t.minute(), t.second(), t.nanosecond()), (9, 30, 0, 0));
        assert_eq!(t.to_string(), "09:30:00");
        assert_eq!(TimeOfDay::parse("09:30:00.500").unwrap().to_string(), "09:30:00.5");
        assert_eq!(TimeOfDay::parse("23:59:59.123456789").unwrap().nanosecond(), 123_456_789);
        assert_eq!(t.since_midnight(), Duration(34_200 * 1_000_000_000));
        for bad in [
            "24:00:00",
            "09:60:00",
            "09:30:60",
            "9:30:00",
            "09:30",
            "09:30:00.",
            "09:30:00.1234567890",
            "09:30:00Z",
        ] {
            assert_eq!(TimeOfDay::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn datetime_reads_and_writes() {
        let t = DateTime::parse("2026-11-21T09:30:00Z").unwrap();
        assert_eq!(t.unix_seconds(), 1_795_253_400);
        assert_eq!(t.to_string(), "2026-11-21T09:30:00Z");
        let local = DateTime::parse("2026-11-21T18:30:00.250+09:00").unwrap();
        assert_eq!(local.unix_seconds(), t.unix_seconds());
        assert_eq!((local.nanosecond(), local.offset_minutes()), (250_000_000, 540));
        assert_eq!(local.to_string(), "2026-11-21T18:30:00.25+09:00");
        assert_eq!(local.date().to_string(), "2026-11-21");
        assert_eq!(local.time_of_day().to_string(), "18:30:00.25");
        assert_ne!(DateTime::from_unix(t.unix_seconds(), 0, 540), Some(t));
        assert_eq!(DateTime::parse("1969-12-31T23:59:59-00:30").unwrap().unix_seconds(), 1799);
        assert_eq!(DateTime::from_unix(-1, 0, 0).unwrap().to_string(), "1969-12-31T23:59:59Z");
        assert_eq!(DateTime::parse("0000-01-01T00:00:00Z").unwrap().to_string(), "0000-01-01T00:00:00Z");
        assert_eq!(
            DateTime::parse("9999-12-31T23:59:59.999999999Z").unwrap().to_string(),
            "9999-12-31T23:59:59.999999999Z"
        );
    }

    #[test]
    fn datetime_rejects_other_forms() {
        for bad in [
            "2026-11-21",
            "2026-11-21T09:30:00",
            "2026-11-21 09:30:00Z",
            "2026-11-21t09:30:00z",
            "2026-11-21T24:00:00Z",
            "2026-11-21T09:30:60Z",
            "2026-11-21T09:30:00.Z",
            "2026-11-21T09:30:00+0900",
            "2026-11-21T09:30:00+24:00",
            "2026-02-30T09:30:00Z",
        ] {
            assert_eq!(DateTime::parse(bad), None, "{bad}");
        }
        assert_eq!(DateTime::from_unix(0, 1_000_000_000, 0), None);
        assert_eq!(DateTime::from_unix(0, 0, 1440), None);
        assert_eq!(DateTime::from_unix(i64::MAX, 0, 0), None);
    }

    #[test]
    fn days_round_trip() {
        for days in [-719_468, -1, 0, 1, 59, 60, 365, 20_000, 2_932_896] {
            let (y, m, d) = civil_from_days(days);
            assert_eq!(days_from_civil(y, m, d), days);
        }
        assert_eq!(civil_from_days(0), (1970, 1, 1));
    }
}
