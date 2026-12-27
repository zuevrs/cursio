use super::*;

const LAST: Bounds = Bounds { uses: 1, seconds: 180 };

#[test]
fn the_last_use_expires_even_after_a_failed_start_and_a_restart() {
    let rig = Rig::new("last-lapse");
    let door = rig.door("run-a");
    let rule = with_rule(&rig, &door, LAST);
    let next = offered(&rig, &door, "retry");
    assert_eq!(next.by_rule, Some(rule));
    rig.agents.script([Reply::Nothing("busy")]);
    assert!(door.start(&next.operation, &rig.here()).is_err());
    assert_eq!(door.grant_of(&next.operation).unwrap().state, State::Given);

    let clock = rig.world.grants.clone().with_clock(|| 1_000 + LAST.seconds);
    let after = rig.door_on(&clock, "run-b");
    assert!(after.start(&next.operation, &rig.here()).is_err());
    assert_eq!(work(&rig, &next.operation).outcome, Some(Outcome::Withdrawn));
    let fresh = offered(&rig, &after, "fresh");
    assert!(fresh.by_rule.is_none());
    say_yes(&rig, &after, &fresh).unwrap();
    thread_of(after.start(&fresh.operation, &rig.here()));
    assert_eq!(rig.agents.threads(), 1);
}

#[test]
fn closing_the_binding_stops_even_the_last_reserved_start_without_a_refresh() {
    let rig = Rig::new("last-close");
    let door = rig.door("run-a");
    let source = offered(&rig, &door, "reviewed");
    say_yes(&rig, &door, &source).unwrap();
    let rule = door.remember(&source.grant, LAST).unwrap();
    let binding = door.inspect(&rule).unwrap().binding;
    let last = offered(&rig, &door, "last");
    assert_eq!(last.by_rule, Some(rule));
    rig.world.people.close_binding(&rig.world.owner, &binding).unwrap();
    assert!(door.start(&last.operation, &rig.here()).is_err());
    assert_eq!(rig.agents.threads(), 0);
    assert_eq!(work(&rig, &last.operation).outcome, Some(Outcome::Withdrawn));
    thread_of(door.start(&source.operation, &rig.here()));
    assert_eq!(rig.agents.threads(), 1);
}

#[test]
fn a_returned_use_cannot_answer_a_pending_or_declined_preview_on_retry() {
    let rig = Rig::new("retry-pending");
    let door = rig.door("run-a");
    let rule = with_rule(&rig, &door, LAST);
    let last = offered(&rig, &door, "charged");
    let waiting = offered(&rig, &door, "pending");
    assert!(waiting.by_rule.is_none());
    door.take_back(&last.operation).unwrap();
    let again = offered(&rig, &door, "pending");
    assert_eq!(again.grant, waiting.grant);
    assert!(again.by_rule.is_none());
    door.take_back(&waiting.operation).unwrap();
    assert!(Wants::read(&rig, "pending").offer(&rig, &door).is_err());
    assert!(door.start(&waiting.operation, &rig.here()).is_err());
    assert_eq!(offered(&rig, &door, "separate").by_rule, Some(rule));
}

#[test]
fn duplicate_windows_charge_one_use_and_cannot_recreate_a_revoked_rule() {
    let rig = Rig::new("concurrent-repeat");
    let door = rig.door("run-a");
    let source = offered(&rig, &door, "source");
    say_yes(&rig, &door, &source).unwrap();
    let rule = door.remember(&source.grant, MANY).unwrap();
    let barrier = std::sync::Barrier::new(2);
    let press = || {
        barrier.wait();
        offered(&rig, &rig.door("run-a"), "duplicate")
    };
    let (a, b) = std::thread::scope(|scope| {
        let other = scope.spawn(&press);
        (press(), other.join().unwrap())
    });
    assert_eq!(a.operation, b.operation);
    assert_eq!(a.grant, b.grant);
    assert_ne!(a.fresh, b.fresh);
    assert_eq!((a.by_rule, b.by_rule), (Some(rule.clone()), Some(rule.clone())));
    assert_eq!(door.inspect(&rule).unwrap().used, 1);
    door.revoke_rule(&rule).unwrap();
    assert!(door.remember(&source.grant, MANY).is_err());
    assert!(door.start(&a.operation, &rig.here()).is_err());
    assert!(offered(&rig, &door, "new").by_rule.is_none());
    assert_eq!(rig.agents.threads(), 0);
}

#[test]
fn changing_confinement_on_the_same_request_needs_review() {
    let rig = Rig::new("new-hold");
    let door = rig.door("run-a");
    let rule = with_rule(&rig, &door, MANY);
    let before = offered(&rig, &door, "repeat");
    rig.held.can("a different read boundary");
    let after = offered(&rig, &door, "repeat");
    assert_eq!(before.operation, after.operation);
    assert_ne!(before.grant, after.grant);
    assert!(after.by_rule.is_none());
    assert_eq!(door.inspect(&rule).unwrap().used, 1);
    assert!(door.start(&before.operation, &rig.here()).is_err());
    say_yes(&rig, &door, &after).unwrap();
    thread_of(door.start(&after.operation, &rig.here()));
}

#[test]
fn a_new_model_cannot_use_an_old_approval_even_for_the_same_agent() {
    let rig = Rig::new("working-model");
    let door = rig.door("run-a");
    let rule = with_rule(&rig, &door, MANY);
    let waiting = offered(&rig, &door, "before");
    assert_eq!(waiting.by_rule, Some(rule.clone()));
    let mut seat = rig.assistant().works.unwrap();
    seat.model = None;
    let edit = Edit { role: None, talks: None, works: Some(Some(seat)) };
    rig.world.people.edit(&rig.world.owner, rig.assistant().revision, edit).unwrap();
    assert!(door.start(&waiting.operation, &rig.here()).is_err());
    assert_eq!(work(&rig, &waiting.operation).outcome, Some(Outcome::Withdrawn));
    let fresh = offered(&rig, &door, "after");
    assert!(fresh.by_rule.is_none());
    assert_eq!(door.inspect(&rule).unwrap().used, 1);
    say_yes(&rig, &door, &fresh).unwrap();
    thread_of(door.start(&fresh.operation, &rig.here()));
    assert_eq!(rig.agents.threads(), 1);
}

#[test]
fn an_unapproved_request_on_a_different_account_cannot_replace_the_working_binding() {
    let rig = Rig::new("invalid-bind");
    let door = rig.door("run-a");
    let rule = with_rule(&rig, &door, MANY);
    let waiting = offered(&rig, &door, "reserved");
    let other = Here { account: "separate", ..rig.here() };
    let request = Wants::read(&rig, "other").offer_in(&door, &rig.world.owner, &other).unwrap();
    assert!(request.by_rule.is_none());
    door.decline(&request.operation).unwrap();
    assert!(door.remember(&request.grant, MANY).is_err());
    assert_eq!(door.inspect(&rule).unwrap().state, RuleState::Active);
    thread_of(door.start(&waiting.operation, &rig.here()));
    assert_eq!(rig.agents.threads(), 1);
}

#[test]
fn the_saved_charge_cannot_be_attached_to_a_wider_request_or_another_account() {
    let rig = Rig::new("reservation-scope");
    let door = rig.door("run-a");
    with_rule(&rig, &door, LAST);
    let next = offered(&rig, &door, "reserved");
    let book = rig.world.grants.read();
    let people = rig.world.people.read();
    let grant = book.grant(&next.grant).unwrap();
    let check = |one: &super::super::record::Grant| super::super::rule::reserved(&book, &people, one, rig.world.grants.now());
    assert!(check(grant).is_ok());
    let mut missing = grant.clone();
    missing.by = None;
    assert!(check(&missing).is_err());
    let mut other = grant.clone();
    other.account.push_str("-other");
    assert!(check(&other).is_err());
    let mut moved = grant.clone();
    moved.folder = rig.world.top.to_string_lossy().into_owned();
    assert!(check(&moved).is_err());
    let mut wider = grant.clone();
    wider.actions = super::super::scope::Actions::of(crate::assistant_tasks::record::Access::Edit);
    assert!(check(&wider).is_err());
}

#[test]
fn a_saved_summary_cannot_hide_files_from_a_words_only_rule_after_restart() {
    use super::super::scope::Material;

    let rig = Rig::new("reservation-material");
    let door = rig.door("initial");
    let rule = with_rule(&rig, &door, LAST);
    let mut request = Wants::read(&rig, "review-source");
    request.files.push("src/lib.rs".into());
    let pending = request.offer(&rig, &door).unwrap();
    assert!(pending.by_rule.is_none());

    rig.world.grants.change(|book, _| {
        let row = book.grants.iter_mut().find(|one| one.id == pending.grant).unwrap();
        assert_eq!(row.shown.as_ref().unwrap().material(), Material::Files);
        row.material = Material::Words;
        book.dirty = true;
        Ok(())
    }).unwrap();

    let restarted = rig.door("reopened");
    assert!(rig.world.grants.change(|book, now| book.use_rule(&rule, &pending.operation, now)).is_err());
    assert_eq!(restarted.inspect(&rule).unwrap().used, 0);
    assert_eq!(restarted.grant_of(&pending.operation).unwrap().state, State::Offered);
    assert!(restarted.start(&pending.operation, &rig.here()).is_err());
    assert!(rig.agents.seen().is_empty());

    let fresh = offered(&rig, &restarted, "review-words");
    assert_eq!(fresh.by_rule, Some(rule.clone()));
    restarted.revoke_rule(&rule).unwrap();
    assert!(rig.door("again").start(&fresh.operation, &rig.here()).is_err());
    assert!(rig.agents.seen().is_empty());
}
