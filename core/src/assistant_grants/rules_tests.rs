//! A person's standing rule, as a whole: how it is made, what it covers and what it never does, and everything that ends it. Over the same rig as the door itself.

use super::book::Bounds;
use super::handoffs::Handoffs;
use super::id::RuleId;
use super::record::{By, Event, RuleState, State, Why};
use super::refusal::Refused;
use super::rig::{ACCOUNT, Reply, Rig, Wants, offered, say_yes, thread_of, work};
use crate::assistant_tasks::dispatch::Here;
use crate::assistant_tasks::phase::{Outcome, Phase};
use crate::assistants::lifecycle::Edit;

mod give_back;
mod reservations;

const FEW: Bounds = Bounds { uses: 2, seconds: 3_600 };
const MANY: Bounds = Bounds { uses: 5, seconds: 3_600 };

/// A person's yes to a first handoff, and the rule that they opted in to from it.
fn with_rule(rig: &Rig, door: &Handoffs<'_>, bounds: Bounds) -> RuleId {
    let first = offered(rig, door, "press-first");
    say_yes(rig, door, &first).unwrap();
    door.remember(&first.grant, bounds).unwrap()
}

#[test]
fn a_rule_gives_the_yes_to_the_next_handoff_of_the_same_kind_and_starts_nothing() {
    let rig = Rig::new("rule-gives");
    let door = rig.door("run-a");
    let first = offered(&rig, &door, "press-1");
    assert!(matches!(door.remember(&first.grant, FEW), Err(Refused::Rule(_))), "a rule is made from a yes that was given, not from a preview");
    say_yes(&rig, &door, &first).unwrap();
    let rule = door.remember(&first.grant, FEW).unwrap();
    assert_eq!(door.remember(&first.grant, FEW).unwrap(), rule, "the same rule again is the rule that is there");

    let second = offered(&rig, &door, "press-2");
    assert_eq!(second.by_rule, Some(rule.clone()));
    let grant = door.grant_of(&second.operation).unwrap();
    assert_eq!((grant.state.clone(), grant.by.clone()), (State::Given, Some(By::Rule { rule: rule.clone() })));
    assert_eq!(work(&rig, &second.operation).phase, Phase::Waiting);
    assert_eq!(rig.agents.threads(), 0, "a rule gives a yes and starts nothing");
    assert_eq!(door.grant_of(&first.operation).unwrap().by, Some(By::Person), "the first yes is still a person's");

    thread_of(door.start(&second.operation, &rig.here()));
    assert_eq!(rig.agents.threads(), 1);
    assert_eq!(door.inspect(&rule).unwrap().used, 1);
    assert_eq!(rig.agents.reached(), (0, 0), "no rule ever sends or answers anything to a Thread");
}

#[test]
fn a_rule_is_kept_for_the_next_run_of_cursio() {
    let rig = Rig::new("rule-restart");
    let rule = with_rule(&rig, &rig.door("run-a"), FEW);
    let later = rig.door("run-b");
    assert_eq!(later.rules().len(), 1);
    let next = offered(&rig, &later, "press-2");
    assert_eq!(next.by_rule, Some(rule));
}

#[test]
fn a_handoff_that_asks_for_more_than_the_rule_was_made_for_asks_again() {
    let rig = Rig::new("rule-wider");
    let door = rig.door("run-a");
    let rule = with_rule(&rig, &door, MANY);

    // More material goes along.
    let mut with_files = Wants::read(&rig, "press-files");
    with_files.files = vec!["src/lib.rs".to_string()];
    let files = with_files.offer(&rig, &door).unwrap();
    assert!(files.by_rule.is_none());
    assert_eq!(door.grant_of(&files.operation).unwrap().state, State::Offered);
    assert_eq!(work(&rig, &files.operation).phase, Phase::Proposed);

    // It is another kind of asking: an Automation's run, not a person's press.
    let scheduled = Wants::scheduled(&rig, "nightly", "run-1").offer(&rig, &door).unwrap();
    assert!(scheduled.by_rule.is_none());
    assert_eq!(door.grant_of(&scheduled.operation).unwrap().state, State::Offered);

    // Another account.
    let elsewhere = Here { account: "personal", ..rig.here() };
    let other = Wants::read(&rig, "press-account").offer_in(&door, &rig.world.owner, &elsewhere).unwrap();
    assert!(other.by_rule.is_none());
    assert_eq!(door.grant_of(&other.operation).unwrap().account, "personal");

    assert_eq!(door.inspect(&rule).unwrap().used, 0, "none of them used the rule");
    assert_eq!(rig.agents.threads(), 0);

    // A wider one is said yes to as any other is, by a person.
    say_yes(&rig, &door, &files).unwrap();
    assert_eq!(door.grant_of(&files.operation).unwrap().by, Some(By::Person));
}

#[test]
fn a_rule_is_used_as_often_as_it_says_and_then_asks_again() {
    let rig = Rig::new("rule-uses");
    let door = rig.door("run-a");
    let rule = with_rule(&rig, &door, FEW);
    for press in ["press-2", "press-3"] {
        assert_eq!(offered(&rig, &door, press).by_rule, Some(rule.clone()));
    }
    assert_eq!(door.inspect(&rule).unwrap().state.code(), "spent");
    let third = offered(&rig, &door, "press-4");
    assert!(third.by_rule.is_none(), "a rule with no use left asks again");
    assert_eq!(door.grant_of(&third.operation).unwrap().state, State::Offered);
}

#[test]
fn a_rule_that_ran_out_of_time_asks_again() {
    let rig = Rig::new("rule-time");
    let door = rig.door("run-a");
    let rule = with_rule(&rig, &door, FEW);
    let later = rig.world.grants.clone().with_clock(|| 1_000 + 3_601);
    let late = rig.door_on(&later, "run-a");
    let next = offered(&rig, &late, "press-2");
    assert!(next.by_rule.is_none());
    assert_eq!(late.inspect(&rule).unwrap().state.code(), "lapsed");
}

#[test]
fn a_rule_is_never_made_from_a_yes_that_a_rule_gave() {
    let rig = Rig::new("rule-chain");
    let door = rig.door("run-a");
    with_rule(&rig, &door, MANY);
    let second = offered(&rig, &door, "press-2");
    assert!(second.by_rule.is_some());
    assert!(matches!(door.remember(&second.grant, MANY), Err(Refused::Rule(_))));
    assert_eq!(door.rules().len(), 1);
}

#[test]
fn a_rule_is_good_for_a_few_uses_and_a_few_days_and_no_more() {
    let rig = Rig::new("rule-bounds");
    let door = rig.door("run-a");
    let first = offered(&rig, &door, "press-1");
    say_yes(&rig, &door, &first).unwrap();
    for bounds in [Bounds { uses: 0, seconds: 3_600 }, Bounds { uses: 1_000, seconds: 3_600 }, Bounds { uses: 2, seconds: 10 }, Bounds { uses: 2, seconds: 365 * 24 * 3_600 }] {
        assert!(matches!(door.remember(&first.grant, bounds), Err(Refused::Rule(_))), "{bounds:?}");
    }
    assert!(door.rules().is_empty(), "a rule that was refused is not made");
    assert!(door.remember(&first.grant, FEW).is_ok());
}

#[test]
fn a_rule_ends_when_the_assistant_is_changed() {
    let rig = Rig::new("rule-owner");
    let door = rig.door("run-a");
    let rule = with_rule(&rig, &door, MANY);
    let edit = Edit { role: Some("reviews and rewrites diffs".into()), talks: None, works: None };
    rig.world.people.edit(&rig.world.owner, rig.assistant().revision, edit).unwrap();
    assert!(matches!(door.inspect(&rule).unwrap().state, RuleState::Invalid { why: Why::Owner, .. }));
    assert!(offered(&rig, &door, "press-2").by_rule.is_none(), "it is asked again");
}

#[test]
fn a_rule_ends_when_the_places_the_assistant_may_work_in_are_widened() {
    let rig = Rig::new("rule-scope");
    let door = rig.door("run-a");
    let rule = with_rule(&rig, &door, MANY);
    let second = rig.world.top.join("second");
    std::fs::create_dir_all(&second).unwrap();
    rig.world.people.allow_folder(&rig.world.owner, rig.assistant().revision, &second).unwrap();
    assert!(matches!(door.inspect(&rule).unwrap().state, RuleState::Invalid { why: Why::Scope, .. }));
    assert!(offered(&rig, &door, "press-2").by_rule.is_none());
}

#[test]
fn a_rule_ends_when_the_project_is_taken_from_the_assistant() {
    let rig = Rig::new("rule-project");
    let door = rig.door("run-a");
    let rule = with_rule(&rig, &door, MANY);
    let project = rig.assistant().allowed[0].project.clone();
    rig.world.people.revoke_project(&rig.world.owner, rig.assistant().revision, &project).unwrap();
    assert!(matches!(door.inspect(&rule).unwrap().state, RuleState::Invalid { why: Why::Project, .. }));
    assert!(Wants::read(&rig, "press-2").offer(&rig, &door).is_err(), "and nothing is offered in a project that is not the assistant's");
}

#[test]
fn a_rule_ends_when_the_tie_that_it_is_kept_under_is_closed() {
    let rig = Rig::new("rule-binding");
    let door = rig.door("run-a");
    let rule = with_rule(&rig, &door, MANY);
    let binding = door.inspect(&rule).unwrap().binding;
    rig.world.people.close_binding(&rig.world.owner, &binding).unwrap();
    assert!(matches!(door.inspect(&rule).unwrap().state, RuleState::Invalid { why: Why::Binding, .. }));
    assert!(offered(&rig, &door, "press-2").by_rule.is_none());
}

#[test]
fn a_rule_ends_when_the_agent_of_the_assistant_works_with_is_another() {
    let rig = Rig::new("rule-agent");
    let door = rig.door("run-a");
    let rule = with_rule(&rig, &door, MANY);
    let seat = crate::assistants::record::Seat { agent: "claude".into(), model: None };
    let edit = Edit { role: None, talks: None, works: Some(Some(seat)) };
    rig.world.people.edit(&rig.world.owner, rig.assistant().revision, edit).unwrap();
    assert!(matches!(door.inspect(&rule).unwrap().state, RuleState::Invalid { .. }));
}

#[test]
fn taking_a_rule_back_takes_back_what_it_gave_and_nothing_that_works() {
    let rig = Rig::new("rule-revoke");
    let door = rig.door("run-a");
    let rule = with_rule(&rig, &door, MANY);
    let working = offered(&rig, &door, "press-2");
    thread_of(door.start(&working.operation, &rig.here()));
    let waiting = offered(&rig, &door, "press-3");
    assert_eq!((waiting.by_rule.as_ref(), work(&rig, &waiting.operation).phase), (Some(&rule), Phase::Waiting));

    door.revoke_rule(&rule).unwrap();
    assert_eq!(door.inspect(&rule).unwrap().state.code(), "revoked");
    assert!(matches!(door.grant_of(&waiting.operation).unwrap().state, State::Revoked { why: Why::Rule, .. }));
    let task = work(&rig, &waiting.operation);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)), "what waited under the rule does not stay looking ready");
    assert!(door.start(&waiting.operation, &rig.here()).is_err());
    assert_eq!(rig.agents.threads(), 1);
    assert_eq!(work(&rig, &working.operation).phase, Phase::Running, "a Thread that works is left alone");

    assert!(offered(&rig, &door, "press-4").by_rule.is_none(), "a person is asked again");
    door.revoke_rule(&rule).unwrap();
}

#[test]
fn rules_are_listed_inspected_and_taken_back_by_their_id() {
    let rig = Rig::new("rule-list");
    let door = rig.door("run-a");
    assert!(door.rules().is_empty());
    let rule = with_rule(&rig, &door, MANY);
    let listed = door.rules();
    assert_eq!(listed.len(), 1);
    assert_eq!((&listed[0].id, listed[0].is_active(), listed[0].uses, listed[0].used), (&rule, true, 5, 0));
    assert_eq!(listed[0].account, ACCOUNT);
    assert!(!listed[0].class.words().is_empty() && !listed[0].actions.words().is_empty(), "what a rule is for can be told to a person");
    let unknown = RuleId::fresh(|_| false).unwrap();
    assert!(door.inspect(&unknown).is_none());
    assert_eq!(door.revoke_rule(&unknown), Err(Refused::NoRule));
    door.revoke_rule(&rule).unwrap();
    assert_eq!(door.rules()[0].state.code(), "revoked");
}

#[test]
fn the_log_names_a_rule_and_the_yes_it_gave_and_holds_no_words_of_any_task() {
    let rig = Rig::new("rule-log");
    let door = rig.door("run-a");
    let mut first = Wants::read(&rig, "press-1");
    first.statement = "Look at the zebra-crossing handling".to_string();
    let first = first.offer(&rig, &door).unwrap();
    say_yes(&rig, &door, &first).unwrap();
    let rule = door.remember(&first.grant, MANY).unwrap();
    let mut second = Wants::read(&rig, "press-2");
    second.statement = "Look at the zebra-crossing handling".to_string();
    let second = second.offer(&rig, &door).unwrap();
    assert_eq!(second.by_rule, Some(rule.clone()));
    door.revoke_rule(&rule).unwrap();

    let book = rig.world.grants.read();
    let has = |event: Event| book.log().iter().any(|entry| entry.event == event && (entry.rule.as_ref() == Some(&rule) || entry.grant.is_some()));
    assert!(has(Event::RuleMade) && has(Event::ApprovedByRule) && has(Event::RuleUsed) && has(Event::RuleRevoked));
    let text = serde_json::to_string(book.log()).unwrap();
    let root = rig.world.root.to_string_lossy().into_owned();
    assert!(!text.contains("zebra") && !text.contains("Reviewer") && !text.contains(&root), "ids and codes only");
}

#[test]
fn a_task_that_failed_to_start_is_not_left_marked_as_used_by_its_rule() {
    let rig = Rig::new("rule-refused");
    rig.agents.script([Reply::Nothing("the agent is busy")]);
    let door = rig.door("run-a");
    let rule = with_rule(&rig, &door, FEW);
    let second = offered(&rig, &door, "press-2");
    assert_eq!(second.by_rule, Some(rule.clone()));
    assert!(door.start(&second.operation, &rig.here()).is_err());
    assert_eq!(door.grant_of(&second.operation).unwrap().state, State::Given, "the yes the rule gave is still good for the next try");
    thread_of(door.start(&second.operation, &rig.here()));
    assert_eq!(door.inspect(&rule).unwrap().used, 1, "one yes, one use, whatever the number of tries");
}
