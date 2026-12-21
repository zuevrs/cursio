//! What a standing rule is debited for a request that is made again with a part left out, or let go of: one use for one handoff, measured on the door as a whole over the stand-in agents. The rule is
//! never reset, no yes is given that a person was asked for, and a use goes back only to the rule that gave the yes that was taken back.

use super::*;
use crate::assistants::id::AssistantId;
use crate::assistants::record::{Draft, Scope, Seat};

/// The uses that the rule has taken, as it stands now.
fn taken(door: &Handoffs<'_>, rule: &RuleId) -> u32 {
    door.inspect(rule).expect("the rule is there").used
}

/// A second assistant of the same Project, `Writer`, that works with the same agent.
fn writer(rig: &Rig) -> AssistantId {
    let allowed = crate::assistants::boundary::grant("", &rig.world.root, 1).unwrap();
    let draft = Draft {
        name: "Writer".into(),
        role: "writes release notes".into(),
        scope: Scope::Personal,
        host: String::new(),
        talks: Seat { agent: "claude".into(), model: None },
        works: Some(Seat { agent: "codex".into(), model: Some("gpt-test".into()) }),
        allowed: vec![allowed],
    };
    rig.world.people.create(draft).unwrap()
}

#[test]
fn a_request_made_again_before_one_handoff_costs_the_rule_one_use_however_often() {
    let rig = Rig::new("again-uses");
    let door = rig.door("run-a");
    let rule = with_rule(&rig, &door, MANY);
    assert_eq!(taken(&door, &rule), 0, "the rule was made from a yes of a person: no use was taken yet");

    let mut asked = offered(&rig, &door, "press-2");
    assert_eq!((asked.by_rule.as_ref(), taken(&door, &rule)), (Some(&rule), 1));
    let mut gone = Vec::new();
    for again in 1..=6 {
        door.take_back(&asked.operation).expect("a request that nothing was started under is taken back");
        assert_eq!(taken(&door, &rule), 0, "round {again}: the use that it took is given back");
        gone.push(asked.operation.clone());
        asked = offered(&rig, &door, &format!("press-2~{again}"));
        assert_eq!(asked.by_rule.as_ref(), Some(&rule), "round {again}: the rule covers it again");
        assert_eq!(taken(&door, &rule), 1, "round {again}: one request, one use");
    }
    thread_of(door.start(&asked.operation, &rig.here()));
    let kept = door.inspect(&rule).unwrap();
    assert_eq!((kept.used, kept.uses, kept.is_active()), (1, 5, true), "one handoff took one use; the rule was not reset and is not used up");
    assert_eq!(rig.agents.threads(), 1, "one Thread was begun, for the request that was left");
    for operation in &gone {
        let task = work(&rig, operation);
        assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)), "what was made again is taken back");
        assert!(door.start(operation, &rig.here()).is_err(), "nothing starts under a yes that was taken back");
    }
}

#[test]
fn a_request_that_is_let_go_of_gives_its_use_back_once_and_leaves_the_other_request_alone() {
    let rig = Rig::new("again-cancel");
    let door = rig.door("run-a");
    let rule = with_rule(&rig, &door, MANY);
    let a = offered(&rig, &door, "press-2");
    let b = offered(&rig, &door, "press-3");
    assert_eq!(taken(&door, &rule), 2);

    door.take_back(&a.operation).unwrap();
    assert_eq!(taken(&door, &rule), 1, "the use of the one that was let go of is given back, and not the other's");
    assert!(matches!(door.grant_of(&a.operation).unwrap().state, State::Revoked { why: Why::Person, .. }));
    assert_eq!(work(&rig, &a.operation).outcome, Some(Outcome::Withdrawn));
    assert_eq!(door.grant_of(&b.operation).unwrap().state, State::Given, "the other request keeps its yes");

    // A second press, from this window or from another, finds nothing to take back and gives nothing.
    assert!(matches!(door.take_back(&a.operation), Err(Refused::Ended(Why::Person))));
    let other_window = rig.door("run-b");
    assert!(matches!(other_window.take_back(&a.operation), Err(Refused::Ended(Why::Person))));
    assert_eq!(taken(&door, &rule), 1);

    // What a Thread was begun for keeps its use and is not taken back.
    thread_of(door.start(&b.operation, &rig.here()));
    assert!(matches!(door.take_back(&b.operation), Err(Refused::Used)));
    assert_eq!((rig.agents.threads(), taken(&door, &rule)), (1, 1));
}

#[test]
fn the_use_goes_back_to_the_rule_of_the_assistant_that_asked_and_a_changed_assistant_gets_none() {
    let rig = Rig::new("again-recipient");
    let door = rig.door("run-a");
    let reviewer = rig.world.owner.clone();
    let writer = writer(&rig);
    let mine = with_rule(&rig, &door, MANY);
    let first = Wants::read(&rig, "w-first").offer_in(&door, &writer, &rig.here()).unwrap();
    say_yes(&rig, &door, &first).unwrap();
    let theirs = door.remember(&first.grant, MANY).unwrap();
    assert_ne!(mine, theirs, "each assistant has a rule of its own");

    let a = offered(&rig, &door, "press-2");
    let b = Wants::read(&rig, "w-2").offer_in(&door, &writer, &rig.here()).unwrap();
    assert_eq!((a.by_rule.as_ref(), b.by_rule.as_ref()), (Some(&mine), Some(&theirs)), "each rule gave the yes of its own assistant");
    assert_eq!((taken(&door, &mine), taken(&door, &theirs)), (1, 1));

    door.take_back(&a.operation).unwrap();
    assert_eq!((taken(&door, &mine), taken(&door, &theirs)), (0, 1), "the use went back to the rule of the assistant that asked");
    let c = Wants::read(&rig, "w-3").offer_in(&door, &writer, &rig.here()).unwrap();
    assert_eq!(c.by_rule.as_ref(), Some(&theirs), "a request for the other assistant is not given its yes by the rule of the first");
    assert_eq!((taken(&door, &mine), taken(&door, &theirs)), (0, 2));

    // The assistant that asked is changed while a request of it waits: its rule is over, so no use goes back to it.
    let d = offered(&rig, &door, "press-4");
    assert_eq!((d.by_rule.as_ref(), taken(&door, &mine)), (Some(&mine), 1));
    let edit = Edit { role: Some("reviews and rewrites diffs".into()), talks: None, works: None };
    rig.world.people.edit(&reviewer, rig.assistant().revision, edit).unwrap();
    assert!(matches!(door.inspect(&mine).unwrap().state, RuleState::Invalid { why: Why::Owner, .. }));
    assert!(matches!(door.take_back(&d.operation), Err(Refused::Ended(_))), "the yes ended with the rule");
    let ended = door.inspect(&mine).unwrap();
    assert_eq!((ended.used, ended.is_active()), (1, false), "a rule that ended is left as it was: nothing is given back to it");
    assert_eq!(taken(&door, &theirs), 2, "and the rule of the other assistant is not touched");
}

#[test]
fn two_requests_at_once_take_two_uses_and_one_made_again_gives_its_yes_to_no_other() {
    let rig = Rig::new("again-two");
    let door = rig.door("run-a");
    let rule = with_rule(&rig, &door, FEW);
    let a = offered(&rig, &door, "press-2");
    let b = offered(&rig, &door, "press-3");
    let c = offered(&rig, &door, "press-4");
    assert_eq!((a.by_rule.as_ref(), b.by_rule.as_ref(), c.by_rule.as_ref()), (Some(&rule), Some(&rule), None), "the rule has two uses: the third request asks a person");
    assert!(matches!(door.inspect(&rule).unwrap().state, RuleState::Spent { .. }));

    // The first is made again: its use goes back, and what a person was asked for already is not given a yes by the rule that has a use again.
    door.take_back(&a.operation).unwrap();
    assert_eq!(taken(&door, &rule), 1);
    assert!(door.inspect(&rule).unwrap().is_active());
    assert_eq!(door.grant_of(&c.operation).unwrap().state, State::Offered, "a request that waits for a person is not given a yes by a rule afterwards");
    let again = offered(&rig, &door, "press-2~1");
    assert_eq!(again.by_rule.as_ref(), Some(&rule), "the one that was made again is given its yes by the rule once more");
    assert_eq!(taken(&door, &rule), 2);

    // Each has a yes of its own: the two that the rule covered start under it, the third under a person's.
    thread_of(door.start(&b.operation, &rig.here()));
    thread_of(door.start(&again.operation, &rig.here()));
    assert_eq!(taken(&door, &rule), 2, "two handoffs, two uses");
    say_yes(&rig, &door, &c).unwrap();
    assert_eq!(door.grant_of(&c.operation).unwrap().by, Some(By::Person));
    thread_of(door.start(&c.operation, &rig.here()));
    assert_eq!((rig.agents.threads(), taken(&door, &rule)), (3, 2));
}
