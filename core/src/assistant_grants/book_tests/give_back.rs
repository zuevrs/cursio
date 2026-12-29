//! A yes that a standing rule gave and that nothing was started under is taken back with the one use that it took: once, to the rule that gave it and to no other, and never more than was taken.

use super::*;

/// A rule that a person made from a first yes of theirs, for `bounds`, as of the moment 101.
fn rule_of(book: &mut Book, setup: &Setup, bounds: Bounds) -> RuleId {
    let from = given(book, setup, &task());
    book.make_rule(&from, bounds, binding(), 101).unwrap()
}

/// A task that the rule `rule` gave its yes to, as of the moment `now`.
fn by_rule(book: &mut Book, setup: &Setup, rule: &RuleId, now: u64) -> OperationId {
    let operation = task();
    book.offer(offering(setup, &operation, setup.preview()), &[], now).unwrap();
    book.use_rule(rule, &operation, now).unwrap();
    operation
}

fn used(book: &Book, rule: &RuleId) -> u32 {
    book.rule(rule).unwrap().used
}

#[test]
fn revoking_a_rule_after_its_last_preview_prevents_an_edit_from_restoring_it() {
    let setup = Setup::new("give-back-revoked");
    let mut book = book();
    let rule = rule_of(&mut book, &setup, BOUNDS);
    let first = by_rule(&mut book, &setup, &rule, 110);
    book.begin(&first, "k1", "run-a", 111).unwrap();
    book.finish(&first, "k1", Finished::Started { native: "thread-1".into() }, 112);
    let pending = by_rule(&mut book, &setup, &rule, 113);
    assert!(matches!(book.rule(&rule).unwrap().state, RuleState::Spent { .. }));
    book.revoke_rule(&rule, 114).unwrap();
    assert_eq!(book.give_back(&pending, 115), Err(Refused::Ended(Why::Rule)));
    assert_eq!(book.begin(&pending, "k2", "run-a", 116), Err(Refused::Ended(Why::Rule)));
    assert_eq!(book.rule(&rule).unwrap().state, RuleState::Revoked { at: 114 });
    assert!(matches!(book.grant_for(&first).unwrap().state, State::Started { .. }));
}

#[test]
fn a_yes_that_a_rule_gave_is_taken_back_with_the_use_it_took_and_only_once() {
    let setup = Setup::new("give-back-once");
    let mut book = book();
    let rule = rule_of(&mut book, &setup, BOUNDS_MANY);
    let one = by_rule(&mut book, &setup, &rule, 110);
    let grant = book.grant_for(&one).unwrap().id.clone();
    assert_eq!(used(&book, &rule), 1);

    book.give_back(&one, 120).unwrap();
    assert_eq!(used(&book, &rule), 0, "the use that the yes took is given back");
    assert!(book.rule(&rule).unwrap().is_active());
    assert!(matches!(book.grant(&grant).unwrap().state, State::Revoked { why: Why::Person, .. }));
    assert!(book.grant(&grant).unwrap().shown.is_none(), "what was shown is let go of");
    let written = book.log().iter().any(|line| line.event == Event::RuleGivenBack && line.rule.as_ref() == Some(&rule) && line.grant.as_ref() == Some(&grant));
    assert!(written, "the log says which rule was given the use, and for which yes");

    assert!(matches!(book.give_back(&one, 121), Err(Refused::Ended(Why::Person))), "a second call finds no yes to take back");
    assert_eq!(used(&book, &rule), 0, "and gives nothing back");
}

#[test]
fn a_request_made_again_many_times_before_one_handoff_costs_the_rule_one_use() {
    let setup = Setup::new("give-back-again");
    let mut book = book();
    let rule = rule_of(&mut book, &setup, BOUNDS_MANY);
    let mut now = 110;
    let mut current = by_rule(&mut book, &setup, &rule, now);
    let mut taken = Vec::new();
    for _ in 0..7 {
        now += 1;
        book.give_back(&current, now).unwrap();
        taken.push(current);
        current = task();
        book.offer(offering(&setup, &current, setup.preview()), &[], now).unwrap();
        assert_eq!(book.rule_for(&current, now), Some(rule.clone()), "the rule still covers it: what was made again used nothing up");
        book.use_rule(&rule, &current, now).unwrap();
        assert_eq!(used(&book, &rule), 1, "one request, one use, however often it was made again");
    }
    book.begin(&current, "k1", "run-a", 130).unwrap();
    book.finish(&current, "k1", Finished::Started { native: "thread-1".into() }, 131);
    let kept = book.rule(&rule).unwrap();
    assert_eq!((kept.used, kept.uses, kept.until, kept.is_active()), (1, 5, 101 + 3_600, true), "one handoff took one use, and nothing was reset");
    for operation in &taken {
        assert!(matches!(book.grant_for(operation), Err(Refused::Ended(Why::Person))), "what was made again is taken back for good");
    }
}

#[test]
fn the_last_use_given_back_puts_the_rule_in_use_again_only_while_its_time_is_not_out() {
    let setup = Setup::new("give-back-last");
    let mut book = book();
    let rule = rule_of(&mut book, &setup, BOUNDS);
    let one = by_rule(&mut book, &setup, &rule, 110);
    let two = by_rule(&mut book, &setup, &rule, 111);
    assert!(matches!(book.rule(&rule).unwrap().state, RuleState::Spent { .. }), "both uses are taken");

    book.give_back(&two, 120).unwrap();
    assert_eq!((used(&book, &rule), book.rule(&rule).unwrap().is_active()), (1, true), "the use that was given back is there to be used");
    assert_eq!(book.grant_for(&one).unwrap().state, State::Given, "the other yes of the rule is not reached");
    let three = by_rule(&mut book, &setup, &rule, 121);
    assert_eq!(used(&book, &rule), 2, "and no more than the rule allows is ever taken");
    assert!(matches!(book.rule(&rule).unwrap().state, RuleState::Spent { .. }));

    // Its time is out: the use goes back, and the rule does not come back with it.
    book.give_back(&three, 5_000).unwrap();
    let late = book.rule(&rule).unwrap();
    assert_eq!(late.used, 1);
    assert!(matches!(late.state, RuleState::Spent { .. }) && !late.is_active(), "a use given back does not bring a rule back after its time");
}

#[test]
fn a_rule_that_ended_for_another_reason_is_left_as_it_was() {
    let setup = Setup::new("give-back-ended");
    let mut book = book();
    let rule = rule_of(&mut book, &setup, BOUNDS);
    let one = by_rule(&mut book, &setup, &rule, 110);
    book.sweep(3_800);
    assert!(matches!(book.rule(&rule).unwrap().state, RuleState::Lapsed { .. }), "its time ran out");

    book.give_back(&one, 3_801).unwrap();
    let kept = book.rule(&rule).unwrap();
    assert_eq!(kept.used, 1, "nothing is given back to a rule that ended");
    assert!(matches!(kept.state, RuleState::Lapsed { .. }), "and it is not brought back");
    assert!(matches!(book.grant_for(&one), Err(Refused::Ended(Why::Person))), "the yes is taken back all the same");
}

#[test]
fn the_use_goes_back_to_the_rule_that_gave_the_yes_and_to_no_other() {
    let setup = Setup::new("give-back-which");
    let mut book = book();
    let first = rule_of(&mut book, &setup, BOUNDS);
    let second = rule_of(&mut book, &setup, BOUNDS_MANY);
    assert_ne!(first, second);
    let a = by_rule(&mut book, &setup, &first, 110);
    let b = by_rule(&mut book, &setup, &first, 111);
    let c = task();
    book.offer(offering(&setup, &c, setup.preview()), &[], 112).unwrap();
    assert_eq!(book.rule_for(&c, 112), Some(second.clone()), "the first rule has no use left: the second one covers it");
    book.use_rule(&second, &c, 112).unwrap();
    assert_eq!((used(&book, &first), used(&book, &second)), (2, 1));

    book.give_back(&c, 120).unwrap();
    assert_eq!((used(&book, &first), used(&book, &second)), (2, 0), "it went back to the rule that gave it");
    assert!(matches!(book.rule(&first).unwrap().state, RuleState::Spent { .. }), "the other rule is not brought back by it");

    book.give_back(&a, 121).unwrap();
    assert_eq!((used(&book, &first), used(&book, &second)), (1, 0));
    assert!(book.rule(&first).unwrap().is_active());
    assert_eq!(book.grant_for(&b).unwrap().state, State::Given, "the other yes of the first rule is not reached");
}

#[test]
fn a_yes_that_a_person_gave_one_that_was_started_and_one_not_given_are_not_given_back() {
    let setup = Setup::new("give-back-refused");
    let mut book = book();
    let rule = rule_of(&mut book, &setup, BOUNDS_MANY);

    let person = task();
    given(&mut book, &setup, &person);
    assert!(matches!(book.give_back(&person, 110), Err(Refused::Changed(_))));
    assert_eq!(book.grant_for(&person).unwrap().state, State::Given, "a person's yes is left as it is");

    let waiting = task();
    book.offer(offering(&setup, &waiting, setup.preview()), &[], 111).unwrap();
    assert!(matches!(book.give_back(&waiting, 111), Err(Refused::NotYet)));
    assert_eq!(book.grant_for(&waiting).unwrap().state, State::Offered, "what waits for a yes is said no to, not given back");

    let working = by_rule(&mut book, &setup, &rule, 112);
    book.begin(&working, "k1", "run-a", 113).unwrap();
    assert!(matches!(book.give_back(&working, 114), Err(Refused::Used)));
    book.finish(&working, "k1", Finished::Started { native: "thread-1".into() }, 115);
    assert!(matches!(book.give_back(&working, 116), Err(Refused::Used)));
    assert_eq!(used(&book, &rule), 1, "a yes that a Thread was started under keeps its use");

    assert!(matches!(book.give_back(&task(), 117), Err(Refused::NoGrant)), "a task that nothing was offered for has none to give back");
}
