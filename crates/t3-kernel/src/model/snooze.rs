//! Snoozing a thread: the menu's choices and when each wakes, the wake label, custom times and
//! whether a thread can snooze now. Upstream:
//! `packages/client-runtime/src/state/threadSettled.ts` (`resolveSnoozePresets`,
//! `pickSnoozePreset`, `snoozeWakeLabel`, `resolveCustomSnooze`, `canSnooze`) with
//! `DEFAULT_SNOOZE_PRESETS` from `packages/contracts/src/settings.ts`; the web app formats times
//! with `formatShortTimestamp` under the default `"locale"` format ([`format_short_time`], en-US).
//!
//! Times fall on the user's local calendar ([`LocalZone`], `Model::local_zone`).

use super::{LocalDateTime, LocalZone, Thread, ThreadStatus};

/// `INDEFINITE_SNOOZE_UNTIL` (9999-12-31T23:59:59.000Z): snoozed until woken by hand.
pub const INDEFINITE_SNOOZE_UNTIL_MS: i64 = 253_402_300_799_000;

/// `isIndefiniteSnooze`.
pub fn is_indefinite_snooze(snoozed_until_ms: i64) -> bool {
    snoozed_until_ms >= INDEFINITE_SNOOZE_UNTIL_MS
}

/// The day of an `at` preset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnoozeDay {
    Today,
    Tomorrow,
    /// 0 = Sunday … 6 = Saturday.
    Weekday(u32),
}

/// `SnoozePresetSetting`: a snooze choice in settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnoozePresetSetting {
    /// Wake `minutes` after now.
    After { minutes: u32 },
    /// Wake at `hour:minute` local time on `day`.
    At { day: SnoozeDay, hour: u32, minute: u32 },
}

/// `DEFAULT_SNOOZE_PRESETS`: in an hour, in three hours, this evening, tomorrow morning, next
/// Monday morning.
pub const DEFAULT_SNOOZE_PRESETS: &[SnoozePresetSetting] = &[
    SnoozePresetSetting::After { minutes: 60 },
    SnoozePresetSetting::After { minutes: 180 },
    SnoozePresetSetting::At { day: SnoozeDay::Today, hour: 18, minute: 0 },
    SnoozePresetSetting::At { day: SnoozeDay::Tomorrow, hour: 9, minute: 0 },
    SnoozePresetSetting::At { day: SnoozeDay::Weekday(1), hour: 9, minute: 0 },
];

/// One row of the snooze menu (`SnoozePreset`): `label` on the left ("Tomorrow"),
/// `when_label` on the right ("9:00 AM"); send `Intent::SnoozeThread` with `snoozed_until_ms`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnoozePreset {
    /// `after:60`, `at:tomorrow:09:00` or `indefinite`; the menu item id is `snooze:<id>`.
    pub id: String,
    pub label: String,
    pub when_label: String,
    pub snoozed_until_ms: i64,
}

const WEEKDAYS: [&str; 7] = [
    "sunday",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
];
const WEEKDAY_LABELS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const WEEKDAY_SHORT: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// `snoozePresetId`.
pub fn snooze_preset_id(setting: &SnoozePresetSetting) -> String {
    match *setting {
        SnoozePresetSetting::After { minutes } => format!("after:{minutes}"),
        SnoozePresetSetting::At { day, hour, minute } => {
            let day = match day {
                SnoozeDay::Today => "today",
                SnoozeDay::Tomorrow => "tomorrow",
                SnoozeDay::Weekday(d) => WEEKDAYS[(d % 7) as usize],
            };
            format!("at:{day}:{hour:02}:{minute:02}")
        }
    }
}

/// `formatShortTimestamp` under the default `"locale"` format for en-US: `6:00 PM`.
pub fn format_short_time(t: &LocalDateTime) -> String {
    let hour = match t.hour % 12 {
        0 => 12,
        h => h,
    };
    let half = if t.hour < 12 { "AM" } else { "PM" };
    format!("{hour}:{:02} {half}", t.minute)
}

fn plural(count: u32, unit: &str) -> String {
    if count == 1 {
        format!("In 1 {unit}")
    } else {
        format!("In {count} {unit}s")
    }
}

/// `snoozeDurationLabel`: "In 3 hours", "In 90 minutes", "In 2 days": the largest unit that
/// divides evenly.
fn duration_label(minutes: u32) -> String {
    if minutes % (24 * 60) == 0 {
        plural(minutes / (24 * 60), "day")
    } else if minutes % 60 == 0 {
        plural(minutes / 60, "hour")
    } else {
        plural(minutes, "minute")
    }
}

/// `snoozePresetDaysAhead`.
fn days_ahead(day: SnoozeDay, now: &LocalDateTime) -> u32 {
    match day {
        SnoozeDay::Today => 0,
        SnoozeDay::Tomorrow => 1,
        SnoozeDay::Weekday(d) => match (d % 7 + 7 - now.weekday) % 7 {
            0 => 7,
            n => n,
        },
    }
}

/// `snoozePresetLabel`: labels follow the actual day gap, so a Monday option on a Sunday reads
/// "Tomorrow".
fn preset_label(setting: &SnoozePresetSetting, ahead: u32) -> String {
    match *setting {
        SnoozePresetSetting::After { minutes } => duration_label(minutes),
        SnoozePresetSetting::At { day, hour, .. } => match (ahead, day) {
            (0, _) if hour < 12 => "This morning".into(),
            (0, _) if hour < 17 => "This afternoon".into(),
            (0, _) => "This evening".into(),
            (1, _) => "Tomorrow".into(),
            (_, SnoozeDay::Weekday(1)) => "Next week".into(),
            (_, SnoozeDay::Weekday(d)) if ahead == 7 => format!("Next {}", WEEKDAY_LABELS[d as usize % 7]),
            (_, SnoozeDay::Weekday(d)) => WEEKDAY_LABELS[d as usize % 7].into(),
            _ => String::new(),
        },
    }
}

/// `resolveSnoozePreset`: one setting's menu row at `now_ms`, or `None` for a today time that
/// has passed.
pub fn resolve_snooze_preset(
    setting: &SnoozePresetSetting,
    now_ms: i64,
    zone: &LocalZone,
    format_time: &dyn Fn(&LocalDateTime) -> String,
) -> Option<SnoozePreset> {
    let now = zone.to_local(now_ms);
    let (wake_ms, ahead) = match *setting {
        SnoozePresetSetting::After { minutes } => (now_ms + i64::from(minutes) * 60_000, 0),
        SnoozePresetSetting::At { day, hour, minute } => {
            let ahead = days_ahead(day, &now);
            // A calendar-day advance, not 24h steps, so DST days land on the right date.
            let date = LocalDateTime::from_wall_ms(
                LocalDateTime { hour: 0, minute: 0, second: 0, millisecond: 0, ..now }.wall_ms()
                    + i64::from(ahead) * 86_400_000,
            );
            let wake = zone.instant(date.year, date.month, date.day, hour, minute);
            // A today option whose time has passed is left out until tomorrow.
            if wake <= now_ms {
                return None;
            }
            (wake, ahead)
        }
    };
    let wake = zone.to_local(wake_ms);
    // Durations and "Next week" don't name the wake day, so a wake on another day shows it.
    let label_names_day = match *setting {
        SnoozePresetSetting::At { day, .. } => !(ahead > 1 && day == SnoozeDay::Weekday(1)),
        SnoozePresetSetting::After { .. } => false,
    };
    let time = format_time(&wake);
    let when_label = if label_names_day || wake.same_day(&now) {
        time
    } else {
        format!("{} {time}", WEEKDAY_SHORT[wake.weekday as usize % 7])
    };
    Some(SnoozePreset {
        id: snooze_preset_id(setting),
        label: preset_label(setting, ahead),
        when_label,
        snoozed_until_ms: wake_ms,
    })
}

/// The last row of every snooze menu.
pub fn indefinite_snooze_preset() -> SnoozePreset {
    SnoozePreset {
        id: "indefinite".into(),
        label: "Indefinitely".into(),
        when_label: String::new(),
        snoozed_until_ms: INDEFINITE_SNOOZE_UNTIL_MS,
    }
}

/// `resolveSnoozePresets` with a time format (tests and callers with another format).
pub fn resolve_snooze_presets_with(
    now_ms: i64,
    zone: &LocalZone,
    presets: &[SnoozePresetSetting],
    format_time: &dyn Fn(&LocalDateTime) -> String,
) -> Vec<SnoozePreset> {
    // By minute, so a duration (which keeps the clock's seconds) and a set time in the same
    // minute tie, and the stable sort keeps whichever comes first in settings.
    let wake_minute = |p: &SnoozePreset| p.snoozed_until_ms.div_euclid(60_000);
    let mut rows: Vec<SnoozePreset> = presets
        .iter()
        .filter_map(|setting| resolve_snooze_preset(setting, now_ms, zone, format_time))
        .collect();
    rows.sort_by_key(wake_minute);
    rows.dedup_by_key(|p| wake_minute(p));
    rows.push(indefinite_snooze_preset());
    rows
}

/// The snooze menu at `now_ms` (`resolveSnoozePresets`): the default presets, soonest first,
/// one row per wake minute, then "Indefinitely". List these rows as they come.
pub fn resolve_snooze_presets(now_ms: i64, zone: &LocalZone) -> Vec<SnoozePreset> {
    resolve_snooze_presets_with(now_ms, zone, DEFAULT_SNOOZE_PRESETS, &format_short_time)
}

/// `pickSnoozePreset`: the row `id` as picked at `now_ms` from the menu `shown` (resolved when
/// it opened). A duration starts at the pick; a set time keeps the wake it showed. `None` when
/// a set time passed while the menu was open (upstream toasts "That snooze time has passed").
pub fn pick_snooze_preset(
    shown: &[SnoozePreset],
    id: &str,
    now_ms: i64,
    zone: &LocalZone,
) -> Option<SnoozePreset> {
    pick_snooze_preset_with(shown, id, now_ms, zone, DEFAULT_SNOOZE_PRESETS, &format_short_time)
}

/// [`pick_snooze_preset`] with other presets and time format.
pub fn pick_snooze_preset_with(
    shown: &[SnoozePreset],
    id: &str,
    now_ms: i64,
    zone: &LocalZone,
    presets: &[SnoozePresetSetting],
    format_time: &dyn Fn(&LocalDateTime) -> String,
) -> Option<SnoozePreset> {
    let ahead = shown
        .iter()
        .find(|p| p.id == id)
        .filter(|p| p.snoozed_until_ms > now_ms)
        .cloned();
    presets
        .iter()
        .find(|s| matches!(s, SnoozePresetSetting::After { .. }) && snooze_preset_id(s) == id)
        .and_then(|s| resolve_snooze_preset(s, now_ms, zone, format_time))
        .or(ahead)
}

/// `snoozeWakeLabel`: how long until a snoozed thread wakes: `∞`, `now`, `45m`, `3h`, `2d`.
pub fn snooze_wake_label(snoozed_until_ms: i64, now_ms: i64) -> String {
    if is_indefinite_snooze(snoozed_until_ms) {
        return "∞".into();
    }
    if snoozed_until_ms <= now_ms {
        return "now".into();
    }
    // Count clock minutes: callers pass a minute-floored or live `now`, and durations keep
    // seconds.
    let minutes = (snoozed_until_ms.div_euclid(60_000) - now_ms.div_euclid(60_000)).max(1);
    if minutes < 60 {
        format!("{minutes}m")
    } else if minutes < 24 * 60 {
        format!("{}h", (minutes + 59) / 60)
    } else {
        format!("{}d", (minutes + 24 * 60 - 1) / (24 * 60))
    }
}

/// The unit of a custom snooze duration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnoozeUnit {
    Minutes,
    Hours,
    Days,
}

/// `CustomSnoozeInput`: the custom snooze dialog's fields, as typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CustomSnooze {
    /// `date` as `YYYY-MM-DD`, `time` as `HH:MM`, local.
    Date { date: String, time: String },
    Duration { amount: String, unit: SnoozeUnit },
}

/// `resolveCustomSnooze`: the wake instant, or `None` for a bad or past time.
pub fn resolve_custom_snooze(input: &CustomSnooze, now_ms: i64, zone: &LocalZone) -> Option<i64> {
    let wake = match input {
        CustomSnooze::Duration { amount, unit } => {
            let amount: f64 = amount.trim().parse().ok()?;
            if !amount.is_finite() || amount <= 0.0 {
                return None;
            }
            let unit_ms = match unit {
                SnoozeUnit::Minutes => 60_000.0,
                SnoozeUnit::Hours => 3_600_000.0,
                SnoozeUnit::Days => 86_400_000.0,
            };
            now_ms + (amount * unit_ms) as i64
        }
        CustomSnooze::Date { date, time } => {
            let digits = |s: &str| s.bytes().all(|c| c.is_ascii_digit());
            let (y, rest) = date.split_once('-')?;
            let (m, d) = rest.split_once('-')?;
            let (hh, mm) = time.split_once(':')?;
            if y.len() != 4 || m.len() != 2 || d.len() != 2 || hh.len() != 2 || mm.len() != 2 {
                return None;
            }
            if ![y, m, d, hh, mm].iter().all(|s| digits(s)) {
                return None;
            }
            let (y, m, d, hh, mm): (i64, u32, u32, u32, u32) =
                (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?, hh.parse().ok()?, mm.parse().ok()?);
            if !(1..=12).contains(&m) || hh > 23 || mm > 59 {
                return None;
            }
            let wake = zone.instant(y, m, d, hh, mm);
            // Reject rolled-over dates and nonexistent local times during DST changes.
            let local = zone.to_local(wake);
            if (local.year, local.month, local.day, local.hour, local.minute) != (y, m, d, hh, mm) {
                return None;
            }
            wake
        }
    };
    (wake > now_ms).then_some(wake)
}

/// `canSnooze`: nothing waits on the user that snoozing would hide (an approval, a guest's
/// message) and no turn is about to start. A question may be snoozed ("ask me later").
/// Upstream also refuses while a turn start is queued (`hasQueuedTurnStart`); the model folds
/// queued and starting into Running, so only Preparing stands in for it here.
pub fn can_snooze(thread: &Thread) -> bool {
    !matches!(
        thread.status,
        ThreadStatus::Approval | ThreadStatus::Request | ThreadStatus::Preparing
    )
}

#[cfg(test)]
#[path = "snooze_tests.rs"]
mod tests;
