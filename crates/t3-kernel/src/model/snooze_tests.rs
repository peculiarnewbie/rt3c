//! Cases from upstream `packages/client-runtime/src/state/threadSnoozed.test.ts`
//! (`resolveSnoozePresets`, `pickSnoozePreset`, `snoozeWakeLabel`). Upstream runs them in the
//! machine's zone; here the zone is explicit (UTC, and Berlin for the DST case).

use super::*;
use crate::model::parse_posix_tz;

const NOW: i64 = 1_775_822_400_000; // 2026-04-10T12:00:00.000Z

fn utc() -> LocalZone {
    LocalZone::default()
}

/// `localDate(year, month, day, hour, minute)` in UTC.
fn local(year: i64, month: u32, day: u32, hour: u32, minute: u32) -> i64 {
    utc().instant(year, month, day, hour, minute)
}

/// The tests' `formatTime`: `H:MM`.
fn hm(t: &LocalDateTime) -> String {
    format!("{}:{:02}", t.hour, t.minute)
}

fn at(day: SnoozeDay, hour: u32, minute: u32) -> SnoozePresetSetting {
    SnoozePresetSetting::At { day, hour, minute }
}

fn after(minutes: u32) -> SnoozePresetSetting {
    SnoozePresetSetting::After { minutes }
}

const MONDAY: SnoozeDay = SnoozeDay::Weekday(1);
const FRIDAY: SnoozeDay = SnoozeDay::Weekday(5);

fn menu(now: i64, presets: &[SnoozePresetSetting]) -> Vec<String> {
    resolve_snooze_presets_with(now, &utc(), presets, &hm)
        .into_iter()
        .filter(|p| p.id != "indefinite")
        .map(|p| format!("{} {}", p.label, p.when_label))
        .collect()
}

#[test]
fn always_ends_with_an_indefinite_snooze_that_never_wakes() {
    let presets = resolve_snooze_presets_with(local(2026, 4, 8, 20, 0), &utc(), &[], &hm);
    assert_eq!(presets, [indefinite_snooze_preset()]);
    assert_eq!(presets[0].label, "Indefinitely");
    assert_eq!(snooze_wake_label(INDEFINITE_SNOOZE_UNTIL_MS, NOW), "∞");
}

#[test]
fn lists_custom_presets_soonest_first_and_names_the_day_when_the_label_does_not() {
    // Wednesday 20:00.
    assert_eq!(
        menu(
            local(2026, 4, 8, 20, 0),
            &[at(MONDAY, 18, 0), at(SnoozeDay::Tomorrow, 21, 0), after(360), after(180)]
        ),
        ["In 3 hours 23:00", "In 6 hours Thu 2:00", "Tomorrow 21:00", "Next week Mon 18:00"]
    );
}

#[test]
fn drops_a_today_preset_once_its_time_passes_and_moves_a_weekday_on_that_day_to_next_week() {
    // Monday 18:30.
    let now = local(2026, 4, 13, 18, 30);
    let presets =
        resolve_snooze_presets_with(now, &utc(), &[at(SnoozeDay::Today, 18, 0), at(MONDAY, 9, 0)], &hm);
    let ids: Vec<&str> = presets.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["at:monday:09:00", "indefinite"]);
    assert_eq!(presets[0].snoozed_until_ms, local(2026, 4, 20, 9, 0));
}

#[test]
fn names_the_real_day_gap() {
    let theo = [at(SnoozeDay::Tomorrow, 21, 0), at(MONDAY, 18, 0), at(FRIDAY, 17, 0)];
    // Sunday 14:00.
    assert_eq!(
        menu(local(2026, 8, 30, 14, 0), &theo),
        ["Tomorrow 18:00", "Tomorrow 21:00", "Friday 17:00"]
    );
    // Friday 10:00: today's 17:00 is a week away.
    assert_eq!(
        menu(local(2026, 9, 4, 10, 0), &theo),
        ["Tomorrow 21:00", "Next week Mon 18:00", "Next Friday 17:00"]
    );
}

#[test]
fn shows_one_row_when_two_presets_wake_at_the_same_time() {
    // Sunday, so Tomorrow 9:00 and Next week 9:00 are the same Monday.
    assert_eq!(
        menu(local(2026, 8, 30, 7, 1), DEFAULT_SNOOZE_PRESETS),
        ["In 1 hour 8:01", "In 3 hours 10:01", "This evening 18:00", "Tomorrow 9:00"]
    );
}

#[test]
fn treats_a_duration_and_a_set_time_in_the_same_minute_as_one_row() {
    let now = local(2026, 4, 8, 15, 0) + 25_000;
    assert_eq!(
        menu(now, &[after(180), at(SnoozeDay::Today, 18, 0)]),
        ["In 3 hours 18:00"]
    );
}

#[test]
fn starts_a_duration_when_it_is_picked_even_when_the_menu_merged_it_with_a_set_time() {
    let presets = [at(SnoozeDay::Today, 18, 30), after(180)];
    // At 15:00 the two differ; at 15:30 "In 3 hours" lands on 18:30 and the menu shows one row.
    let shown = resolve_snooze_presets_with(local(2026, 4, 8, 15, 0), &utc(), &presets, &hm);
    let picked =
        pick_snooze_preset_with(&shown, "after:180", local(2026, 4, 8, 15, 30), &utc(), &presets, &hm);
    assert_eq!(picked.map(|p| p.snoozed_until_ms), Some(local(2026, 4, 8, 18, 30)));
}

#[test]
fn keeps_a_set_times_shown_wake_when_the_day_changes_while_the_menu_is_open() {
    // Sunday 23:59: "Tomorrow" means Monday 9:00, even if the pick lands after midnight.
    let shown = resolve_snooze_presets(local(2026, 8, 30, 23, 59), &utc());
    let picked = pick_snooze_preset(&shown, "at:tomorrow:09:00", local(2026, 8, 31, 0, 1), &utc());
    assert_eq!(picked.map(|p| p.snoozed_until_ms), Some(local(2026, 8, 31, 9, 0)));
}

#[test]
fn reads_a_one_hour_snooze_as_1h_on_minute_and_live_clocks() {
    let wake = NOW + 3_600_000 + 30_000; // 13:00:30
    assert_eq!(snooze_wake_label(wake, NOW), "1h");
    assert_eq!(snooze_wake_label(wake, NOW + 40_000), "1h");
    assert_eq!(snooze_wake_label(NOW + 3 * 3_600_000 + 30_000, NOW), "3h");
    assert_eq!(snooze_wake_label(wake, NOW + 60_000), "59m");
    assert_eq!(snooze_wake_label(wake, NOW + 3_600_000 + 10_000), "1m");
    assert_eq!(snooze_wake_label(wake, wake), "now");
}

#[test]
fn the_default_menu_reads_in_en_us_time() {
    let rows = resolve_snooze_presets(local(2026, 4, 8, 15, 0), &utc());
    let labels: Vec<String> = rows.iter().map(|p| format!("{} {}", p.label, p.when_label)).collect();
    assert_eq!(
        labels,
        [
            "In 1 hour 4:00 PM",
            "In 3 hours 6:00 PM",
            "Tomorrow 9:00 AM",
            "Next week Mon 9:00 AM",
            "Indefinitely ",
        ]
    );
}

#[test]
fn set_times_fall_on_local_days_across_a_dst_change() {
    let berlin = LocalZone {
        initial_offset_s: 3600,
        transitions: vec![],
        rule: parse_posix_tz("CET-1CEST,M3.5.0,M10.5.0/3"),
    };
    // Saturday 28 March 2026, 20:00 CET; clocks go forward that night.
    let now = berlin.instant(2026, 3, 28, 20, 0);
    let rows = resolve_snooze_presets_with(now, &berlin, &[at(SnoozeDay::Tomorrow, 9, 0)], &hm);
    assert_eq!(rows[0].when_label, "9:00");
    assert_eq!(rows[0].snoozed_until_ms, berlin.instant(2026, 3, 29, 9, 0));
    assert_eq!(rows[0].snoozed_until_ms - now, 12 * 3_600_000);
}

#[test]
fn resolves_custom_snoozes() {
    let now = local(2026, 4, 8, 15, 0);
    let duration = |amount: &str, unit| CustomSnooze::Duration { amount: amount.into(), unit };
    assert_eq!(
        resolve_custom_snooze(&duration("90", SnoozeUnit::Minutes), now, &utc()),
        Some(now + 90 * 60_000)
    );
    assert_eq!(resolve_custom_snooze(&duration("0", SnoozeUnit::Hours), now, &utc()), None);
    assert_eq!(resolve_custom_snooze(&duration("x", SnoozeUnit::Days), now, &utc()), None);
    let date = |d: &str, t: &str| CustomSnooze::Date { date: d.into(), time: t.into() };
    assert_eq!(
        resolve_custom_snooze(&date("2026-04-09", "08:30"), now, &utc()),
        Some(local(2026, 4, 9, 8, 30))
    );
    assert_eq!(resolve_custom_snooze(&date("2026-02-30", "08:30"), now, &utc()), None);
    assert_eq!(resolve_custom_snooze(&date("2026-04-08", "14:59"), now, &utc()), None);
    assert_eq!(resolve_custom_snooze(&date("2026-4-9", "08:30"), now, &utc()), None);
}

#[test]
fn snoozing_waits_for_approvals_and_guests() {
    let with = |status| Thread {
        status,
        ..Thread::default()
    };
    assert!(can_snooze(&with(ThreadStatus::Idle)));
    assert!(can_snooze(&with(ThreadStatus::NeedsInput)));
    assert!(can_snooze(&with(ThreadStatus::Running)));
    assert!(!can_snooze(&with(ThreadStatus::Approval)));
    assert!(!can_snooze(&with(ThreadStatus::Request)));
}
