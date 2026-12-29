use super::*;
use crate::assistant_triggers::fixtures::{Rig, T0, How, time_want};
use crate::assistant_triggers::make::Edit;
use serde_json::json;

const DUE: i64 = T0 + 3600;

fn report(rig: &Rig, count: usize) {
    let head = "b".repeat(40);
    let threads: Vec<_> = (0..count).map(|id| json!({"id":format!("thread{id}"),"isResolved":false,"isOutdated":false})).collect();
    let value = json!({"number":42, "headRefOid":head, "state":"OPEN", "reviewThreads":{"nodes":threads},
        "commits":{"nodes":[{"commit":{"oid":head, "statusCheckRollup":{"state":"SUCCESS"}}}]}});
    crate::atomic_file::write(&rig.world.root.join("fake-gh.json"), &serde_json::to_vec(&value).unwrap(), crate::atomic_file::PRIVATE).unwrap();
}

fn armed(tag: &str) -> (Rig, TriggerId, std::path::PathBuf) {
    let rig = Rig::new(tag);
    let id = rig.trigger("every 1h");
    rig.world.triggers.change(|book| {
        let revision = book.get(&id).unwrap().revision;
        let brief = Watch::encode("patrol", "pr-reactions 42", "Inspect findings").unwrap();
        book.edit(&id, revision, Edit { brief: Some(brief), ..Edit::default() }, T0)
    }).unwrap();
    rig.run(|p| rig.arm(p, &id, T0));
    let file = Watch::file(rig.book().get(&id).unwrap());
    (rig, id, file)
}

fn step(rig: &Rig, now: i64, cap: u32) -> Stepped {
    rig.run(|p| {
        let d = &p.driver;
        Driver::new(d.triggers, d.tasks, d.door, d.eyes, d.meter, Caps { person_at_once: cap, ..d.caps }).step(now)
    })
}

#[test]
fn quota_recovery_rechecks_each_discussion_and_two_windows_share_the_receipt() {
    let (rig, id, file) = armed("patrol-quota");
    report(&rig, 2);
    assert!(matches!(step(&rig, DUE, 0).woke.as_slice(), [(_, Woke::Held(_))]));
    let held = rig.last(&id).n;
    let queue: Queue = gate::load(&file).unwrap();
    assert_eq!(queue.pending.len(), 2);
    assert_ne!(queue.pending[0].identity, queue.pending[1].identity);
    assert!(!std::fs::read_to_string(&file).unwrap().contains("thread0"));
    assert_eq!(rig.agents.asked(), 1);
    report(&rig, 1);
    std::thread::scope(|scope| {
        let other = scope.spawn(|| step(&rig, DUE + 60, 6));
        step(&rig, DUE + 60, 6);
        other.join().unwrap();
    });
    let queue: Queue = gate::load(&file).unwrap();
    assert_eq!(queue.pending.len(), 1);
    assert_eq!(queue.delivered.unwrap().task, rig.last(&id).task.unwrap());
    assert_eq!(rig.last(&id).n, held);
    assert_eq!(rig.agents.asked(), 2);
    assert_eq!(rig.book().receipts_of(&id).count(), 2);
}

#[test]
fn crash_before_task_write_releases_only_the_unlinked_claim() {
    let (rig, id, file) = armed("patrol-before");
    report(&rig, 1);
    step(&rig, DUE, 0);
    let mut queue: Queue = gate::load(&file).unwrap();
    let mut want = time_want(&rig.book(), &id, DUE);
    want.key = "watch:crash".into();
    want.advance = Advance::Nothing;
    let run = rig.last(&id).n;
    queue.attempt = Some(Attempt { run, key: want.key.clone(), transitions: vec![queue.pending[0].transition.clone()], baseline: None, day: 0 });
    gate::save(&file, &queue).unwrap();
    assert!(matches!(rig.world.triggers.change(|b| b.decide(&want, &Caps::default(), DUE)).unwrap(), Decision::Go(_)));
    step(&rig, DUE + 60, 6);
    assert_eq!(rig.agents.asked(), 2);
    assert!(gate::load::<Queue>(&file).unwrap().pending.is_empty());
    assert!(rig.last(&id).task.is_some());
}

#[test]
fn crash_after_task_write_recovers_by_scheduled_press_without_another_start() {
    let (rig, id, file) = armed("patrol-after");
    report(&rig, 1);
    step(&rig, DUE, 0);
    let mut pending: Queue = gate::load(&file).unwrap();
    step(&rig, DUE + 60, 6);
    let sent = gate::load::<Queue>(&file).unwrap().delivered.unwrap();
    let run = sent.batch.run;
    pending.attempt = Some(sent.batch);
    gate::save(&file, &pending).unwrap();
    rig.world.triggers.change(|book| {
        let slot = book.receipt_slot(&id, run).unwrap();
        let line = book.receipt_mut(slot);
        line.stage = Stage::Claimed;
        line.task = None;
        line.native = None;
        let at = book.slot(&id)?;
        book.trigger_mut(at).cursor.handled = Some(T0);
        Ok(())
    }).unwrap();
    step(&rig, DUE + 61, 6);
    assert_eq!(rig.last(&id).task, Some(sent.task));
    assert!(gate::load::<Queue>(&file).unwrap().pending.is_empty());
    assert_eq!(rig.agents.asked(), 2);
}

#[test]
fn tail_is_delivered_after_the_first_twelve_and_recurrence_has_a_new_key() {
    let (rig, id, file) = armed("patrol-tail");
    report(&rig, 13);
    step(&rig, DUE, 6);
    let first = rig.last(&id);
    let queue: Queue = gate::load(&file).unwrap();
    assert_eq!(queue.pending.len(), 1);
    assert_eq!(queue.delivered.unwrap().batch.transitions.len(), 12);
    rig.end(&first.task.unwrap(), How::Done("done"));
    step(&rig, DUE + 60, 6);
    let queue: Queue = gate::load(&file).unwrap();
    assert!(queue.pending.is_empty());
    assert_eq!(queue.delivered.unwrap().batch.transitions.len(), 1);
    rig.end(&rig.last(&id).task.unwrap(), How::Done("done"));
    report(&rig, 0);
    step(&rig, DUE + 3600, 6);
    report(&rig, 13);
    step(&rig, DUE + 7200, 6);
    assert_ne!(first.key, rig.last(&id).key);
    assert_eq!(rig.agents.asked(), 4);
}

#[test]
fn probe_failure_recovers_and_revoking_access_keeps_the_queue_closed() {
    let (rig, id, file) = armed("patrol-scope");
    assert!(!step(&rig, DUE, 6).trouble.is_empty());
    assert!(Observation::load(rig.book().get(&id).unwrap()).unwrap().digest.is_none());
    report(&rig, 1);
    step(&rig, DUE + 59, 6);
    assert_eq!(rig.agents.asked(), 1);
    step(&rig, DUE + 60, 0);
    assert_eq!(rig.book().receipts_of(&id).count(), 2);
    let owner = &rig.world.owner;
    let seen = rig.world.people.read().get(owner).unwrap().revision;
    rig.world.people.revoke_project(owner, seen, &rig.book().get(&id).unwrap().project).unwrap();
    step(&rig, DUE + 120, 6);
    assert_eq!(gate::load::<Queue>(&file).unwrap().pending.len(), 1);
    assert!(!rig.book().get(&id).unwrap().is_enabled());
    assert_eq!(rig.agents.asked(), 1);
}

#[test]
fn provider_deadlines_are_fixed_to_the_failed_run_and_isolated_by_login() {
    for (tag, words, seconds) in [("known", "rate_limit_error: try again in 2h", 7200), ("unknown", "HTTP 429: rate_limit_error", 3600)] {
        let (rig, id, _) = armed(tag);
        report(&rig, 1);
        step(&rig, DUE, 6);
        rig.end(&rig.last(&id).task.unwrap(), How::Failed(words));
        rig.run(|p| p.driver.settle(DUE + 1));
        let book = rig.book();
        let mut stand = book.get(&id).unwrap().approved.clone().unwrap();
        let until = crate::assistant_triggers::provider::until;
        assert_eq!(until(&stand, &book, DUE + 2), Some(DUE + 1 + seconds));
        assert_eq!(until(&stand, &book, DUE + 1 + seconds), None);
        stand.account = "other".into();
        assert_eq!(until(&stand, &book, DUE + 2), None);
        report(&rig, 2);
        step(&rig, DUE + 3600, 6);
        assert_eq!(rig.agents.asked(), 2);
        let last = Observation::load(rig.book().get(&id).unwrap()).unwrap();
        assert_eq!(last.until, Some(DUE + 1 + seconds));
        assert_eq!(last.queued, 1);
        step(&rig, DUE + seconds, 6);
        assert_eq!(rig.agents.asked(), 2);
        step(&rig, DUE + 1 + seconds, 6);
        assert_eq!(rig.agents.asked(), 3);
    }
}

#[test]
fn dismiss_covers_only_the_batch_seen_by_the_user() {
    let (rig, id, file) = armed("patrol-dismiss");
    report(&rig, 1);
    step(&rig, DUE, 0);
    let rule = rig.book().get(&id).unwrap().clone();
    let seen = Observation::load(&rule).unwrap();
    report(&rig, 2);
    step(&rig, DUE + 60, 0);
    assert!(rig.world.triggers.dismiss_patrol(&rule, &seen.token, DUE + 61).is_err());
    let latest = Observation::load(&rule).unwrap();
    rig.world.triggers.dismiss_patrol(&rule, &latest.token, DUE + 62).unwrap();
    assert!(gate::load::<Queue>(&file).unwrap().pending.is_empty());
    step(&rig, DUE + 63, 6);
    assert_eq!(rig.agents.asked(), 1);
}

#[test]
fn failed_checks_have_independent_ids_and_keep_the_same_key_across_reordering() {
    let head = "c".repeat(40);
    let checks = |names: [&str; 2]| names.map(|id| json!({"id":id, "conclusion":"FAILURE"}));
    let values = |names| {
        let value = json!({"number":42, "headRefOid":head, "state":"OPEN", "reviewThreads":{"nodes":[]},
            "commits":{"nodes":[{"commit":{"oid":head, "statusCheckRollup":{"state":"FAILURE","contexts":{"nodes":checks(names)}}}}]}});
        crate::assistant_triggers::patrol::classify(42, &value).unwrap().into_iter()
            .map(|row| row.source_id.unwrap()).collect::<HashSet<_>>()
    };
    let ids = values(["a", "b"]);
    assert_eq!(ids.len(), 2);
    assert_eq!(ids, values(["b", "a"]));
}

#[test]
fn full_queue_keeps_old_items_and_does_not_consume_the_overflow() {
    let mut queue = Queue::default();
    let watch = Watch::Patrol(PatrolPolicy::TrackedFiles);
    let items = || (0..=CAPACITY).map(|id| (id.to_string(), id.to_string())).collect();
    let first = queue.observe(&watch, "scope", 1, items()).unwrap();
    assert_eq!(queue.overflow, 1);
    assert_eq!(queue.pending.len(), CAPACITY);
    assert_eq!(first.remaining, CAPACITY + 1 - BATCH);
    queue.attempt = Some(Attempt { run: 1, key: "key".into(), transitions: first.transitions, baseline: None, day: 0 });
    queue.acknowledge(OperationId::fresh(|_| false).unwrap());
    queue.observe(&watch, "scope", 1, items()).unwrap();
    assert_eq!(queue.overflow, 0);
    assert_eq!(queue.pending.len(), CAPACITY + 1 - BATCH);
}

#[test]
fn gate_wake_budget_and_baseline_move_only_after_delivery() {
    let mut queue = Queue::default();
    let gate = Watch::File("file".into());
    let sample = |value: &str| vec![(value.to_owned(), value.to_owned())];
    assert!(queue.observe(&gate, "scope", 1, sample("before")).is_none());
    let first = queue.observe(&gate, "scope", 1, sample("after")).unwrap();
    assert!(queue.observe(&gate, "scope", 1, sample("before")).is_none());
    let second = queue.observe(&gate, "scope", 1, sample("after")).unwrap();
    assert_eq!(first.transitions, second.transitions);
    assert_eq!(queue.gate.remaining(22), DAILY_LIMIT);
    queue.attempt = Some(Attempt { run: 1, key: "key".into(), transitions: first.transitions, baseline: first.baseline, day: 22 });
    queue.acknowledge(OperationId::fresh(|_| false).unwrap());
    assert_eq!(queue.gate.remaining(22), DAILY_LIMIT - 1);
    assert!(queue.observe(&gate, "scope", 1, sample("after")).is_none());
}
