//! The user's local time zone, for what upstream reads from JavaScript's `Date` in local time:
//! snooze presets fall on local calendar days ([`super::snooze`]).
//!
//! A [`LocalZone`] is UTC offsets over time: the historical transitions (from the system's TZif
//! data, which `t3-runtime` reads) and the POSIX TZ rule for instants after them. The default is
//! UTC, which fixtures and snapshots use so they read the same everywhere.

const MS_PER_DAY: i64 = 86_400_000;

/// Days since 1970-01-01 of a proleptic Gregorian date (Howard Hinnant's `days_from_civil`).
pub fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(month);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The date of a day count since 1970-01-01 (`civil_from_days`).
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { yoe + era * 400 + 1 } else { yoe + era * 400 }, month, day)
}

/// A wall-clock time in some zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalDateTime {
    pub year: i64,
    /// 1–12.
    pub month: u32,
    /// 1–31.
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub millisecond: u32,
    /// 0 = Sunday … 6 = Saturday, as `Date.getDay`.
    pub weekday: u32,
}

impl LocalDateTime {
    /// The wall-clock time `ms` after the epoch, read as UTC.
    pub fn from_wall_ms(ms: i64) -> Self {
        let days = ms.div_euclid(MS_PER_DAY);
        let rest = ms.rem_euclid(MS_PER_DAY);
        let (year, month, day) = civil_from_days(days);
        Self {
            year,
            month,
            day,
            hour: (rest / 3_600_000) as u32,
            minute: (rest / 60_000 % 60) as u32,
            second: (rest / 1000 % 60) as u32,
            millisecond: (rest % 1000) as u32,
            weekday: (days + 4).rem_euclid(7) as u32,
        }
    }

    /// This wall-clock time as ms after the epoch, read as UTC.
    pub fn wall_ms(&self) -> i64 {
        days_from_civil(self.year, self.month, self.day) * MS_PER_DAY
            + i64::from(self.hour) * 3_600_000
            + i64::from(self.minute) * 60_000
            + i64::from(self.second) * 1000
            + i64::from(self.millisecond)
    }

    /// Whether both fall on the same calendar day (`toDateString() ===`).
    pub fn same_day(&self, other: &Self) -> bool {
        (self.year, self.month, self.day) == (other.year, other.month, other.day)
    }
}

/// The day a POSIX TZ rule switches on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleDay {
    /// `Mm.w.d`: weekday `d` (0 = Sunday) of week `w` (1–5, 5 = last) of month `m`.
    MonthWeekDay { month: u32, week: u32, weekday: u32 },
    /// `Jn`: day `n` (1–365), never counting February 29.
    Julian1(u32),
    /// `n`: day `n` (0–365), counting February 29.
    Julian0(u32),
}

/// A switch to or from daylight time: its day and the local time (seconds after midnight, may
/// be negative or past 24h) it happens at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleSwitch {
    pub day: RuleDay,
    pub time_s: i32,
}

/// The daylight part of a POSIX TZ rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DstRule {
    pub offset_s: i32,
    pub start: RuleSwitch,
    pub end: RuleSwitch,
}

/// A POSIX TZ rule (`CET-1CEST,M3.5.0,M10.5.0/3`), with offsets east of UTC (the opposite sign
/// of the string's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZoneRule {
    pub std_offset_s: i32,
    pub dst: Option<DstRule>,
}

/// The user's time zone: UTC offsets (seconds east) over time. Default: UTC.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocalZone {
    /// Before the first transition.
    pub initial_offset_s: i32,
    /// `(utc_ms, offset_s)`: the offset from that instant on, ascending.
    pub transitions: Vec<(i64, i32)>,
    /// After the last transition; `None` keeps the last transition's offset.
    pub rule: Option<ZoneRule>,
}

impl LocalZone {
    /// A zone that is always `offset_s` east of UTC.
    pub fn fixed(offset_s: i32) -> Self {
        Self {
            initial_offset_s: offset_s,
            ..Self::default()
        }
    }

    /// The offset (seconds east of UTC) in force at `utc_ms`.
    pub fn offset_at(&self, utc_ms: i64) -> i32 {
        let after = self.transitions.partition_point(|&(at, _)| at <= utc_ms);
        if after < self.transitions.len() || self.rule.is_none() {
            return after
                .checked_sub(1)
                .map_or(self.initial_offset_s, |i| self.transitions[i].1);
        }
        match self.rule {
            Some(rule) => rule_offset_at(&rule, utc_ms),
            None => self.initial_offset_s,
        }
    }

    /// The wall-clock time at `utc_ms` (`new Date(ms)`'s local fields).
    pub fn to_local(&self, utc_ms: i64) -> LocalDateTime {
        LocalDateTime::from_wall_ms(utc_ms + i64::from(self.offset_at(utc_ms)) * 1000)
    }

    /// The instant of a wall-clock time, as `Date` resolves it: an ambiguous time (clocks going
    /// back) takes the earlier instant; a skipped time (clocks going forward) moves forward by
    /// the gap.
    pub fn from_local(&self, local: &LocalDateTime) -> i64 {
        let wall = local.wall_ms();
        let before = self.offset_at(wall - MS_PER_DAY);
        let after = self.offset_at(wall + MS_PER_DAY);
        let valid = [before, after]
            .into_iter()
            .map(|offset| wall - i64::from(offset) * 1000)
            .filter(|&utc| i64::from(self.offset_at(utc)) * 1000 == wall - utc)
            .min();
        valid.unwrap_or(wall - i64::from(before) * 1000)
    }

    /// `new Date(year, month - 1, day, hour, minute)` in this zone.
    pub fn instant(&self, year: i64, month: u32, day: u32, hour: u32, minute: u32) -> i64 {
        let wall = days_from_civil(year, month, day) * MS_PER_DAY;
        self.from_local(&LocalDateTime {
            hour,
            minute,
            ..LocalDateTime::from_wall_ms(wall)
        })
    }
}

fn is_leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Days since the epoch of a rule day in `year`.
fn rule_day(year: i64, day: RuleDay) -> i64 {
    match day {
        RuleDay::Julian1(n) => {
            let n = i64::from(n.clamp(1, 365));
            let leap_shift = i64::from(is_leap(year) && n >= 60);
            days_from_civil(year, 1, 1) + n - 1 + leap_shift
        }
        RuleDay::Julian0(n) => days_from_civil(year, 1, 1) + i64::from(n.min(365)),
        RuleDay::MonthWeekDay {
            month,
            week,
            weekday,
        } => {
            let month = month.clamp(1, 12);
            let first = days_from_civil(year, month, 1);
            let first_weekday = (first + 4).rem_euclid(7) as u32;
            let mut day = 1 + (weekday + 7 - first_weekday) % 7 + 7 * (week.clamp(1, 5) - 1);
            while day > days_in_month(year, month) {
                day -= 7;
            }
            first + i64::from(day) - 1
        }
    }
}

fn rule_offset_at(rule: &ZoneRule, utc_ms: i64) -> i32 {
    let Some(dst) = rule.dst else {
        return rule.std_offset_s;
    };
    let year = LocalDateTime::from_wall_ms(utc_ms + i64::from(rule.std_offset_s) * 1000).year;
    let switch_utc = |switch: RuleSwitch, offset_s: i32| {
        rule_day(year, switch.day) * MS_PER_DAY + i64::from(switch.time_s - offset_s) * 1000
    };
    // The switch to daylight time is in standard time; the switch back is in daylight time.
    let start = switch_utc(dst.start, rule.std_offset_s);
    let end = switch_utc(dst.end, dst.offset_s);
    let in_dst = if start < end {
        start <= utc_ms && utc_ms < end
    } else {
        // Southern hemisphere: daylight time spans the new year.
        !(end <= utc_ms && utc_ms < start)
    };
    if in_dst { dst.offset_s } else { rule.std_offset_s }
}

/// Parses a POSIX TZ string such as `CET-1CEST,M3.5.0,M10.5.0/3` or `<+07>-7` (the footer of a
/// TZif v2+ file). `None` when it can't be read.
pub fn parse_posix_tz(tz: &str) -> Option<ZoneRule> {
    let mut p = TzParser { s: tz.as_bytes(), i: 0 };
    p.name()?;
    let std_offset_s = -p.offset()?;
    if p.done() {
        return Some(ZoneRule {
            std_offset_s,
            dst: None,
        });
    }
    p.name()?;
    let dst_offset_s = if p.peek().is_some_and(|c| c != b',') {
        -p.offset()?
    } else {
        std_offset_s + 3600
    };
    // A DST name without rules: the US rules are POSIX's default.
    let (start, end) = if p.done() {
        (
            RuleSwitch {
                day: RuleDay::MonthWeekDay { month: 3, week: 2, weekday: 0 },
                time_s: 7200,
            },
            RuleSwitch {
                day: RuleDay::MonthWeekDay { month: 11, week: 1, weekday: 0 },
                time_s: 7200,
            },
        )
    } else {
        p.expect(b',')?;
        let start = p.switch()?;
        p.expect(b',')?;
        let end = p.switch()?;
        (start, end)
    };
    p.done().then_some(ZoneRule {
        std_offset_s,
        dst: Some(DstRule {
            offset_s: dst_offset_s,
            start,
            end,
        }),
    })
}

struct TzParser<'a> {
    s: &'a [u8],
    i: usize,
}

impl TzParser<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }

    fn done(&self) -> bool {
        self.i >= self.s.len()
    }

    fn expect(&mut self, c: u8) -> Option<()> {
        (self.peek() == Some(c)).then(|| self.i += 1)
    }

    fn name(&mut self) -> Option<()> {
        if self.peek() == Some(b'<') {
            let end = self.s[self.i..].iter().position(|&c| c == b'>')?;
            self.i += end + 1;
            return Some(());
        }
        let start = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.i += 1;
        }
        (self.i - start >= 3).then_some(())
    }

    fn number(&mut self) -> Option<i32> {
        let start = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.i += 1;
        }
        std::str::from_utf8(&self.s[start..self.i]).ok()?.parse().ok()
    }

    /// `[+-]hh[:mm[:ss]]`, in seconds, as written (west positive).
    fn offset(&mut self) -> Option<i32> {
        let sign = match self.peek() {
            Some(b'-') => {
                self.i += 1;
                -1
            }
            Some(b'+') => {
                self.i += 1;
                1
            }
            _ => 1,
        };
        let mut seconds = self.number()? * 3600;
        if self.peek() == Some(b':') {
            self.i += 1;
            seconds += self.number()? * 60;
            if self.peek() == Some(b':') {
                self.i += 1;
                seconds += self.number()?;
            }
        }
        Some(sign * seconds)
    }

    fn switch(&mut self) -> Option<RuleSwitch> {
        let day = match self.peek()? {
            b'M' => {
                self.i += 1;
                let month = self.number()? as u32;
                self.expect(b'.')?;
                let week = self.number()? as u32;
                self.expect(b'.')?;
                let weekday = self.number()? as u32;
                RuleDay::MonthWeekDay { month, week, weekday }
            }
            b'J' => {
                self.i += 1;
                RuleDay::Julian1(self.number()? as u32)
            }
            _ => RuleDay::Julian0(self.number()? as u32),
        };
        let time_s = if self.peek() == Some(b'/') {
            self.i += 1;
            self.offset()?
        } else {
            7200
        };
        Some(RuleSwitch { day, time_s })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 3_600_000;

    #[test]
    fn civil_dates_round_trip() {
        for days in [-1_000_000, -1, 0, 1, 19_000, 20_552, 2_932_896] {
            let (y, m, d) = civil_from_days(days);
            assert_eq!(days_from_civil(y, m, d), days);
        }
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        // 2026-04-10 is a Friday.
        let friday = LocalDateTime::from_wall_ms(1_775_822_400_000);
        assert_eq!((friday.year, friday.month, friday.day, friday.hour), (2026, 4, 10, 12));
        assert_eq!(friday.weekday, 5);
    }

    #[test]
    fn reads_fixed_and_rule_based_zones() {
        assert_eq!(parse_posix_tz("WIB-7"), Some(ZoneRule { std_offset_s: 7 * 3600, dst: None }));
        assert_eq!(
            parse_posix_tz("<+0530>-5:30"),
            Some(ZoneRule { std_offset_s: 5 * 3600 + 1800, dst: None })
        );
        let berlin = LocalZone {
            initial_offset_s: 3600,
            transitions: vec![],
            rule: parse_posix_tz("CET-1CEST,M3.5.0,M10.5.0/3"),
        };
        // 2026: daylight time from 29 March 01:00 UTC to 25 October 01:00 UTC.
        let march_29 = days_from_civil(2026, 3, 29) * MS_PER_DAY;
        assert_eq!(berlin.offset_at(march_29 + HOUR - 1), 3600);
        assert_eq!(berlin.offset_at(march_29 + HOUR), 7200);
        let october_25 = days_from_civil(2026, 10, 25) * MS_PER_DAY;
        assert_eq!(berlin.offset_at(october_25 + HOUR - 1), 7200);
        assert_eq!(berlin.offset_at(october_25 + HOUR), 3600);
        let sydney = LocalZone {
            rule: parse_posix_tz("AEST-10AEDT,M10.1.0,M4.1.0/3"),
            ..LocalZone::default()
        };
        assert_eq!(sydney.offset_at(days_from_civil(2026, 1, 15) * MS_PER_DAY), 11 * 3600);
        assert_eq!(sydney.offset_at(days_from_civil(2026, 7, 15) * MS_PER_DAY), 10 * 3600);
    }

    #[test]
    fn resolves_skipped_and_repeated_wall_times_as_date_does() {
        let berlin = LocalZone {
            initial_offset_s: 3600,
            transitions: vec![],
            rule: parse_posix_tz("CET-1CEST,M3.5.0,M10.5.0/3"),
        };
        let march_29 = days_from_civil(2026, 3, 29) * MS_PER_DAY;
        // 02:30 doesn't exist that night; Date moves it to 03:30 CEST (01:30 UTC).
        assert_eq!(berlin.instant(2026, 3, 29, 2, 30), march_29 + HOUR + HOUR / 2);
        // 02:30 happens twice on 25 October; Date takes the first (00:30 UTC).
        let october_25 = days_from_civil(2026, 10, 25) * MS_PER_DAY;
        assert_eq!(berlin.instant(2026, 10, 25, 2, 30), october_25 + HOUR / 2);
        assert_eq!(berlin.to_local(october_25 + HOUR / 2).hour, 2);
    }

    #[test]
    fn transitions_win_before_the_rule() {
        let zone = LocalZone {
            initial_offset_s: 0,
            transitions: vec![(1000, 3600), (5000, 7200)],
            rule: Some(ZoneRule { std_offset_s: -3600, dst: None }),
        };
        assert_eq!(zone.offset_at(999), 0);
        assert_eq!(zone.offset_at(1000), 3600);
        assert_eq!(zone.offset_at(4999), 3600);
        assert_eq!(zone.offset_at(5000), -3600);
    }
}
