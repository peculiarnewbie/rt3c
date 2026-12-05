use super::*;
use crate::fixture;

fn id(s: &str) -> ThreadId {
    ThreadId(s.into())
}

fn model() -> Model {
    fixture::sample_model()
}

#[test]
fn pin_takes_the_top_of_the_pinned_run_wakes_and_unsettles() {
    let mut m = model();
    m.threads[2].pin_order_key = Some("m".into()); // t-3, pinned
    let out = apply_thread_action(
        &mut m,
        Intent::PinThread {
            thread: id("t-5"),
            order_key: None,
        },
    );
    let t5 = m.thread(&id("t-5")).expect("t-5").clone();
    let key = t5.pin_order_key.clone().expect("key");
    assert!(key.as_str() < "m");
    assert_eq!(
        out,
        ThreadActionOutcome::Send(Intent::PinThread {
            thread: id("t-5"),
            order_key: Some(key),
        })
    );
    assert_eq!(t5.pinned_at_ms, Some(m.now_ms));
    assert!(!t5.settled);
    assert_eq!(t5.unsettled_at_ms, Some(m.now_ms));

    // Pinning a snoozed thread wakes it.
    apply_thread_action(
        &mut m,
        Intent::PinThread {
            thread: id("t-6"),
            order_key: Some("c".into()),
        },
    );
    let t6 = m.thread(&id("t-6")).expect("t-6");
    assert_eq!(t6.snoozed_until_ms, None);
    assert_eq!(t6.pin_order_key.as_deref(), Some("c"));
}

#[test]
fn unpin_clears_the_pin_and_its_key() {
    let mut m = model();
    m.threads[2].pin_order_key = Some("m".into());
    let out = apply_thread_action(&mut m, Intent::UnpinThread(id("t-3")));
    assert_eq!(out, ThreadActionOutcome::Send(Intent::UnpinThread(id("t-3"))));
    let t3 = m.thread(&id("t-3")).expect("t-3");
    assert_eq!((t3.pinned_at_ms, t3.pin_order_key.as_deref()), (None, None));
}

#[test]
fn settle_shows_at_once_unless_the_thread_is_busy() {
    let mut m = model();
    let out = apply_thread_action(&mut m, Intent::SettleThread(id("t-3")));
    assert_eq!(out, ThreadActionOutcome::Send(Intent::SettleThread(id("t-3"))));
    let t3 = m.thread(&id("t-3")).expect("t-3");
    assert!(t3.settled && t3.pinned_at_ms.is_none());
    assert_eq!(t3.settled_at_ms, Some(m.now_ms));

    // t-1 runs: still sent, but shown settled only once the server accepts.
    let out = apply_thread_action(&mut m, Intent::SettleThread(id("t-1")));
    assert_eq!(out, ThreadActionOutcome::Send(Intent::SettleThread(id("t-1"))));
    assert!(!m.thread(&id("t-1")).expect("t-1").settled);

    apply_thread_action(&mut m, Intent::UnsettleThread(id("t-3")));
    let t3 = m.thread(&id("t-3")).expect("t-3");
    assert!(!t3.settled);
    assert_eq!(t3.unsettled_at_ms, Some(m.now_ms));
}

#[test]
fn snooze_needs_a_future_time_and_a_thread_that_can_snooze() {
    let mut m = model();
    let until = m.now_ms + 3_600_000;
    let out = apply_thread_action(&mut m, Intent::SnoozeThread { thread: id("t-2"), until_ms: until });
    assert!(matches!(out, ThreadActionOutcome::Send(_)));
    let t2 = m.thread(&id("t-2")).expect("t-2");
    assert_eq!((t2.snoozed_until_ms, t2.snoozed_at_ms), (Some(until), Some(m.now_ms)));

    m.threads[3].status = ThreadStatus::Approval;
    let out = apply_thread_action(&mut m, Intent::SnoozeThread { thread: id("t-4"), until_ms: until });
    assert_eq!(out, ThreadActionOutcome::Ignored);

    apply_thread_action(&mut m, Intent::UnsnoozeThread(id("t-2")));
    assert_eq!(m.thread(&id("t-2")).expect("t-2").snoozed_until_ms, None);
}

#[test]
fn rename_trims_and_skips_empty_or_unchanged_titles() {
    let mut m = model();
    let rename = |title: &str| Intent::RenameThread {
        thread: id("t-2"),
        title: title.into(),
    };
    assert_eq!(apply_thread_action(&mut m, rename("   ")), ThreadActionOutcome::Ignored);
    assert_eq!(
        apply_thread_action(&mut m, rename("Dark mode for settings ")),
        ThreadActionOutcome::Ignored
    );
    assert_eq!(
        apply_thread_action(&mut m, rename("  Dark mode everywhere ")),
        ThreadActionOutcome::Send(rename("Dark mode everywhere"))
    );
}

#[test]
fn mark_unread_and_archive_wait_for_the_run_to_end() {
    let mut m = model();
    assert_eq!(
        apply_thread_action(&mut m, Intent::MarkThreadUnread(id("t-1"))),
        ThreadActionOutcome::Ignored
    );
    assert_eq!(
        apply_thread_action(&mut m, Intent::ArchiveThread(id("t-1"))),
        ThreadActionOutcome::Ignored
    );
    let out = apply_thread_action(&mut m, Intent::MarkThreadUnread(id("t-2")));
    assert!(matches!(out, ThreadActionOutcome::Send(_)));
    let t2 = m.thread(&id("t-2")).expect("t-2");
    assert!(t2.last_visited_at_ms < t2.completed_at_ms);
    m.threads[1].latest_run_stopped = true;
    assert_eq!(
        apply_thread_action(&mut m, Intent::MarkThreadUnread(id("t-2"))),
        ThreadActionOutcome::Ignored
    );
}

#[test]
fn reorders_write_the_key() {
    let mut m = model();
    apply_thread_action(
        &mut m,
        Intent::ReorderActiveThread {
            thread: id("t-2"),
            order_key: "q".into(),
        },
    );
    assert_eq!(m.thread(&id("t-2")).expect("t-2").active_order_key.as_deref(), Some("q"));
}

#[test]
fn copies_path_branch_link_and_id() {
    let mut m = model();
    m.threads[1].environment_id = "env.1".into();
    let copy = |m: &mut Model, intent| apply_thread_action(m, intent);
    assert_eq!(
        copy(&mut m, Intent::CopyThreadPath(id("t-2"))),
        ThreadActionOutcome::Copy("~/code/acme-web".into())
    );
    assert_eq!(
        copy(&mut m, Intent::CopyThreadBranch(id("t-2"))),
        ThreadActionOutcome::Copy("t3/t-2".into())
    );
    assert_eq!(
        copy(&mut m, Intent::CopyThreadReference(id("t-2"))),
        ThreadActionOutcome::Copy("https://app.t3.codes/threads/env%2E1/t-2".into())
    );
    assert_eq!(
        copy(&mut m, Intent::CopyThreadId(id("t-2"))),
        ThreadActionOutcome::Copy("t-2".into())
    );
    assert_eq!(copy(&mut m, Intent::CopyThreadId(id("nope"))), ThreadActionOutcome::Ignored);
}
