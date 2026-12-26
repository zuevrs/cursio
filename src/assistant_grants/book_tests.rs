//! The rules of every change to the yes's and the rules, on data alone: no disk, no assistant, no agent.

use super::book::{Book, Bounds, Finished, MOST_GRANTS, Offering};
use super::file::{Doc, Loaded};
use super::fixtures::{Setup, words_only};
use super::id::{GrantId, RuleId};
use super::packet::Preview;
use super::record::{By, Event, GRANT_LIFE, RuleState, State, Why};
use super::refusal::Refused;
use super::scope::Class;
use crate::assistant_tasks::file::Found;
use crate::assistant_tasks::id::OperationId;
use crate::assistant_tasks::record::Access;
use crate::assistants::id::BindingId;

mod give_back;

/// What the assistant is, as far as these tests go.
const STANDING: &str = "v1|who:0000000000000000|allowed:1111111111111111";

fn book() -> Book {
    Book::from_loaded(Loaded { doc: Doc::empty(), found: Found::Nothing })
}

fn task() -> OperationId {
    OperationId::fresh(|_| false).unwrap()
}

fn offering(setup: &Setup, operation: &OperationId, preview: Preview) -> Offering {
    Offering {
        operation: operation.clone(),
        owner: setup.owner.clone(),
        project: setup.project.clone(),
        host: String::new(),
        account: "work".into(),
        executor: setup.executor.clone(),
        access: preview.access(),
        class: Class::Asked,
        task: format!("digest-of-{}", operation.as_str()),
        standing: STANDING.into(),
        preview,
    }
}

/// A task offered, said yes to by a person, as of the moment 100.
fn given(book: &mut Book, setup: &Setup, operation: &OperationId) -> GrantId {
    let preview = setup.preview();
    let seen = preview.digest().to_string();
    let offered = book.offer(offering(setup, operation, preview), &[], 100).unwrap();
    book.approve(operation, &seen, By::Person, STANDING, 100).unwrap();
    offered.id
}

fn binding() -> BindingId {
    BindingId::fresh(|_| false).unwrap()
}

const BOUNDS: Bounds = Bounds { uses: 2, seconds: 3_600 };
const BOUNDS_MANY: Bounds = Bounds { uses: 5, seconds: 3_600 };

#[test]
fn a_yes_is_for_one_task_and_is_used_once() {
    let setup = Setup::new("once");
    let mut book = book();
    let op = task();
    let preview = setup.preview();
    let seen = preview.digest().to_string();
    let offered = book.offer(offering(&setup, &op, preview), &[], 100).unwrap();
    assert!(offered.fresh);
    assert_eq!(book.begin(&op, "k1", "run-a", 101), Err(Refused::NotYet), "a preview that nobody said yes to starts nothing");
    let approved = book.approve(&op, &seen, By::Person, STANDING, 102).unwrap();
    assert_eq!(approved.id, offered.id);
    assert!(book.begin(&op, "k1", "run-a", 103).is_ok());
    assert_eq!(book.begin(&op, "k2", "run-a", 104), Err(Refused::Starting), "the second start at one moment does not have it");
    book.finish(&op, "k1", Finished::Started { native: "thread-1".into() }, 105);
    assert_eq!(book.begin(&op, "k3", "run-a", 106), Err(Refused::Used), "a yes is for one Thread");
    assert!(book.grant(&offered.id).unwrap().shown.is_none(), "once the Thread is there the words of the preview are let go of");
}

#[test]
fn a_yes_to_another_preview_is_refused() {
    let setup = Setup::new("other-preview");
    let mut book = book();
    let op = task();
    book.offer(offering(&setup, &op, setup.preview()), &[], 100).unwrap();
    assert_eq!(book.approve(&op, "not-the-digest", By::Person, STANDING, 101), Err(Refused::Changed("what you were shown")));
    assert_eq!(book.grant_for(&op).unwrap().state, State::Offered, "nothing was said yes to");
}

#[test]
fn a_yes_for_an_assistant_that_was_changed_is_refused() {
    let setup = Setup::new("standing");
    let mut book = book();
    let op = task();
    let preview = setup.preview();
    let seen = preview.digest().to_string();
    book.offer(offering(&setup, &op, preview), &[], 100).unwrap();
    assert_eq!(book.approve(&op, &seen, By::Person, "v1|who:ffffffffffffffff|allowed:1111111111111111", 101), Err(Refused::Standing));
}

#[test]
fn the_same_yes_twice_changes_nothing() {
    let setup = Setup::new("twice");
    let mut book = book();
    let op = task();
    let preview = setup.preview();
    let seen = preview.digest().to_string();
    book.offer(offering(&setup, &op, preview), &[], 100).unwrap();
    assert!(book.approve(&op, &seen, By::Person, STANDING, 101).unwrap().fresh);
    let again = book.approve(&op, &seen, By::Person, STANDING, 102).unwrap();
    assert!(!again.fresh);
    assert_eq!(book.log().iter().filter(|line| line.event == Event::Approved).count(), 1);
    let offered_again = book.offer(offering(&setup, &op, setup.preview()), &[], 103).unwrap();
    assert!(!offered_again.fresh, "the same preview offered again is the same yes");
    assert_eq!(book.grants().len(), 1);
}

#[test]
fn a_yes_that_ran_out_is_never_used() {
    let setup = Setup::new("lapse");
    let mut book = book();
    let op = task();
    let preview = setup.preview();
    let seen = preview.digest().to_string();
    book.offer(offering(&setup, &op, preview), &[], 100).unwrap();
    assert_eq!(book.approve(&op, &seen, By::Person, STANDING, 100 + GRANT_LIFE), Err(Refused::Lapsed), "a preview that waited too long is not said yes to");
    book.approve(&op, &seen, By::Person, STANDING, 200).unwrap();
    assert_eq!(book.begin(&op, "k1", "run-a", 200 + GRANT_LIFE), Err(Refused::Lapsed));
    book.sweep(200 + GRANT_LIFE);
    assert!(matches!(book.grants()[0].state, State::Lapsed { .. }));
    assert_eq!(book.approve(&op, &seen, By::Person, STANDING, 200 + GRANT_LIFE + 1), Err(Refused::Lapsed));
}

#[test]
fn a_newer_preview_takes_the_place_of_the_yes_to_the_one_before() {
    let setup = Setup::new("replace");
    let mut book = book();
    let op = task();
    let first = setup.preview();
    let first_digest = first.digest().to_string();
    let old = book.offer(offering(&setup, &op, first), &[], 100).unwrap();
    book.approve(&op, &first_digest, By::Person, STANDING, 101).unwrap();
    let second = Preview::build(&setup.basics(Access::Read), &words_only("Check the parser", "Read src/parser and list what is missing.")).unwrap();
    let second_digest = second.digest().to_string();
    let new = book.offer(offering(&setup, &op, second), &[], 102).unwrap();
    assert!(new.fresh);
    assert_ne!(new.id, old.id);
    assert_eq!(book.grant(&old.id).unwrap().state, State::Revoked { at: 102, why: Why::Replaced });
    assert_eq!(book.begin(&op, "k1", "run-a", 103), Err(Refused::NotYet), "the yes to the old preview starts nothing");
    assert_eq!(book.approve(&op, &first_digest, By::Person, STANDING, 104), Err(Refused::Changed("what you were shown")));
    assert!(book.approve(&op, &second_digest, By::Person, STANDING, 105).is_ok());
}

#[test]
fn a_start_that_came_to_nothing_leaves_the_yes_for_another_try() {
    let setup = Setup::new("nothing");
    let mut book = book();
    let op = task();
    let id = given(&mut book, &setup, &op);
    book.begin(&op, "k1", "run-a", 101).unwrap();
    book.finish(&op, "k1", Finished::Nothing, 102);
    assert_eq!(book.grant(&id).unwrap().state, State::Given);
    assert_eq!(book.grant(&id).unwrap().tries, 1);
    assert!(book.begin(&op, "k2", "run-a", 103).is_ok(), "nothing was started for certain, so a person's new try is the yes's second");
}

#[test]
fn a_start_that_cannot_be_told_is_never_tried_again() {
    let setup = Setup::new("unknown");
    let mut book = book();
    let op = task();
    given(&mut book, &setup, &op);
    book.begin(&op, "k1", "run-a", 101).unwrap();
    book.finish(&op, "k1", Finished::Unknown, 102);
    assert_eq!(book.begin(&op, "k2", "run-a", 103), Err(Refused::Uncertain));
    let seen = setup.preview().digest().to_string();
    assert_eq!(book.approve(&op, &seen, By::Person, STANDING, 104), Err(Refused::Uncertain));
}

#[test]
fn a_start_that_a_restart_cut_short_is_settled_from_the_thread() {
    let setup = Setup::new("settle");
    let mut book = book();
    let (found, lost, mine) = (task(), task(), task());
    for op in [&found, &lost, &mine] {
        given(&mut book, &setup, op);
        book.begin(op, "k1", "run-a", 101).unwrap();
    }
    book.settle(&found, Some("thread-9"), "run-b", 200);
    book.settle(&lost, None, "run-b", 200);
    book.settle(&mine, None, "run-a", 200);
    assert!(matches!(book.grant_for(&found).unwrap().state, State::Started { .. }), "the Thread is there, so the start was made");
    assert!(matches!(book.grant_for(&lost).unwrap().state, State::Uncertain { .. }), "no Thread: it cannot be told");
    assert!(matches!(book.grant_for(&mine).unwrap().state, State::Starting { .. }), "a start that this run is making is left alone");
}

#[test]
fn two_tasks_with_the_same_words_have_a_yes_each() {
    let setup = Setup::new("twins");
    let mut book = book();
    let (one, two) = (task(), task());
    let preview = setup.preview();
    let seen = preview.digest().to_string();
    book.offer(offering(&setup, &one, preview.clone()), &[], 100).unwrap();
    book.offer(offering(&setup, &two, preview), &[], 100).unwrap();
    assert_eq!(book.grants().len(), 2);
    book.approve(&one, &seen, By::Person, STANDING, 101).unwrap();
    assert_eq!(book.begin(&two, "k1", "run-a", 102), Err(Refused::NotYet), "a yes to one of two identical tasks is no yes to the other");
    assert!(book.begin(&one, "k1", "run-a", 102).is_ok());
    assert_eq!(book.begin(&two, "k2", "run-a", 103), Err(Refused::NotYet), "and starting the one does not use up the other");
}

#[test]
fn a_yes_that_was_taken_back_or_declined_starts_nothing() {
    let setup = Setup::new("revoke");
    let mut book = book();
    let (taken, declined) = (task(), task());
    let id = given(&mut book, &setup, &taken);
    book.revoke(&id, Why::Person, 101).unwrap();
    assert_eq!(book.begin(&taken, "k1", "run-a", 102), Err(Refused::Ended(Why::Person)));
    assert!(book.grant(&id).unwrap().shown.is_none(), "what was shown is let go of with the yes");
    book.offer(offering(&setup, &declined, setup.preview()), &[], 100).unwrap();
    book.decline(&declined, 101).unwrap();
    assert_eq!(book.begin(&declined, "k1", "run-a", 102), Err(Refused::Declined));
    assert_eq!(book.revoke(&id, Why::Person, 103), Ok(()), "taking back what was taken back changes nothing");
}

#[test]
fn a_rule_is_as_narrow_as_the_yes_it_was_made_from() {
    let setup = Setup::new("rule-narrow");
    let mut book = book();
    let (first, wider_files, wider_edit, automation) = (task(), task(), task(), task());
    let from = given(&mut book, &setup, &first);
    let rule = book.make_rule(&from, BOUNDS, binding(), 101).unwrap();
    assert_eq!(book.make_rule(&from, BOUNDS, book.rule(&rule).unwrap().binding.clone(), 102), Ok(rule.clone()), "the same rule again is the one that is there");

    // The same kind of task is covered.
    let same = task();
    book.offer(offering(&setup, &same, setup.preview()), &[], 110).unwrap();
    assert_eq!(book.rule_for(&same, 110), Some(rule.clone()));

    let mut another = book.grant_for(&same).unwrap().clone();
    another.owner = crate::assistants::id::AssistantId::parse(&format!("asst-{:032x}", 2)).unwrap();
    assert!(Book::fits(book.rule(&rule).unwrap(), &another, 110).is_err());

    let mut moved = setup.basics(Access::Read);
    let sibling = setup.folder.join("src");
    moved.folder = &sibling;
    let other = task();
    let preview = Preview::build(&moved, &words_only("Read", "Check the parser in this folder.")).unwrap();
    book.offer(offering(&setup, &other, preview), &[], 110).unwrap();
    assert_eq!(book.rule_for(&other, 110), None);

    // More material than the rule was made for asks again.
    setup.make("src/other.rs", "pub fn other() {}\n");
    let with_files = Preview::build(&setup.basics(Access::Read), &super::fixtures::with("Read src/parser and say whether the error handling is complete.", &[], &["src/other.rs"])).unwrap();
    book.offer(offering(&setup, &wider_files, with_files), &[], 110).unwrap();
    assert_eq!(book.rule_for(&wider_files, 110), None, "files that go along are more than the rule allows");

    // More that the task may do asks again.
    let edits = Preview::build(&setup.basics(Access::Edit), &words_only("Fix the parser", "Fix the error handling in src/parser.")).unwrap();
    book.offer(offering(&setup, &wider_edit, edits), &[], 110).unwrap();
    assert_eq!(book.rule_for(&wider_edit, 110), None, "changing files is more than the rule allows");
    assert!(matches!(Book::fits(book.rule(&rule).unwrap(), book.live_of(&wider_edit).unwrap(), 110), Err(Refused::Rule(_))));

    // Another kind of asking, another project, another account or another agent ask again.
    let mut elsewhere = offering(&setup, &automation, setup.preview());
    elsewhere.class = Class::Automation { automation: "nightly".into() };
    book.offer(elsewhere, &[], 110).unwrap();
    assert_eq!(book.rule_for(&automation, 110), None);
    let (other_project, other_account, other_agent) = (task(), task(), task());
    let mut changed = offering(&setup, &other_project, setup.preview());
    changed.project = crate::assistants::id::ProjectId::of("", std::path::Path::new("/another-project"));
    book.offer(changed, &[], 110).unwrap();
    assert_eq!(book.rule_for(&other_project, 110), None);
    let mut changed = offering(&setup, &other_account, setup.preview());
    changed.account = "personal".into();
    book.offer(changed, &[], 110).unwrap();
    assert_eq!(book.rule_for(&other_account, 110), None);
    let mut changed = offering(&setup, &other_agent, setup.preview());
    changed.executor.agent = "claude".into();
    book.offer(changed, &[], 110).unwrap();
    assert_eq!(book.rule_for(&other_agent, 110), None);
}

#[test]
fn a_rule_gives_a_yes_that_says_so_and_runs_out_with_its_uses() {
    let setup = Setup::new("rule-uses");
    let mut book = book();
    let first = task();
    let from = given(&mut book, &setup, &first);
    let rule = book.make_rule(&from, BOUNDS, binding(), 101).unwrap();
    let (one, two, three) = (task(), task(), task());
    for (at, op) in [&one, &two].into_iter().enumerate() {
        book.offer(offering(&setup, op, setup.preview()), &[], 110).unwrap();
        let used = book.use_rule(&rule, op, 111 + at as u64).unwrap();
        assert!(used.fresh);
        assert_eq!(book.grant(&used.id).unwrap().by, Some(By::Rule { rule: rule.clone() }), "the yes says which rule gave it");
    }
    assert_eq!(book.rule(&rule).unwrap().used, 2);
    assert!(matches!(book.rule(&rule).unwrap().state, RuleState::Spent { .. }));
    book.offer(offering(&setup, &three, setup.preview()), &[], 120).unwrap();
    assert_eq!(book.rule_for(&three, 120), None, "a rule that was used as many times as it allowed asks again");
    assert!(matches!(book.use_rule(&rule, &three, 121), Err(Refused::Rule(_))));
    assert_eq!(book.grant_for(&three).unwrap().state, State::Offered);
}

#[test]
fn a_rule_is_made_only_from_a_yes_that_a_person_gave() {
    let setup = Setup::new("rule-person");
    let mut book = book();
    let first = task();
    let from = given(&mut book, &setup, &first);
    let rule = book.make_rule(&from, BOUNDS, binding(), 101).unwrap();
    let second = task();
    book.offer(offering(&setup, &second, setup.preview()), &[], 110).unwrap();
    let by_rule = book.use_rule(&rule, &second, 111).unwrap().id;
    assert!(matches!(book.make_rule(&by_rule, BOUNDS, binding(), 112), Err(Refused::Rule(_))), "a rule does not make rules");
    let offered_only = task();
    let waiting = book.offer(offering(&setup, &offered_only, setup.preview()), &[], 113).unwrap().id;
    assert!(matches!(book.make_rule(&waiting, BOUNDS, binding(), 114), Err(Refused::Rule(_))), "nothing was said yes to");
    assert!(matches!(book.make_rule(&from, Bounds { uses: 0, seconds: 3_600 }, binding(), 115), Err(Refused::Rule(_))));
    assert!(matches!(book.make_rule(&from, Bounds { uses: 99, seconds: 3_600 }, binding(), 115), Err(Refused::Rule(_))));
    assert!(matches!(book.make_rule(&from, Bounds { uses: 1, seconds: 365 * 24 * 3_600 }, binding(), 115), Err(Refused::Rule(_))), "a rule does not last for ever");
}

#[test]
fn a_rule_that_ran_out_of_time_is_not_used_and_is_let_go_of() {
    let setup = Setup::new("rule-time");
    let mut book = book();
    let first = task();
    let from = given(&mut book, &setup, &first);
    let rule = book.make_rule(&from, BOUNDS, binding(), 101).unwrap();
    let later = task();
    book.offer(offering(&setup, &later, setup.preview()), &[], 101 + 3_600).unwrap();
    assert_eq!(book.rule_for(&later, 101 + 3_600), None);
    book.sweep(101 + 3_600);
    assert!(matches!(book.rule(&rule).unwrap().state, RuleState::Lapsed { .. }));
}

#[test]
fn a_rule_that_is_taken_back_or_no_longer_holds_takes_its_yeses_with_it() {
    let setup = Setup::new("rule-ends");
    let mut book = book();
    let first = task();
    let from = given(&mut book, &setup, &first);
    let rule = book.make_rule(&from, BOUNDS_MANY, binding(), 101).unwrap();
    let (waiting, started) = (task(), task());
    for op in [&waiting, &started] {
        book.offer(offering(&setup, op, setup.preview()), &[], 110).unwrap();
        book.use_rule(&rule, op, 111).unwrap();
    }
    book.begin(&started, "k1", "run-a", 112).unwrap();
    book.finish(&started, "k1", Finished::Started { native: "thread-1".into() }, 113);
    book.revoke_rule(&rule, 120).unwrap();
    assert_eq!(book.rule(&rule).unwrap().state, RuleState::Revoked { at: 120 });
    assert_eq!(book.begin(&waiting, "k2", "run-a", 121), Err(Refused::Ended(Why::Rule)), "what the rule gave and nothing was started under goes with it");
    assert!(matches!(book.grant_for(&started).unwrap().state, State::Started { .. }), "work that runs is not reached into");

    let second = task();
    let from = given(&mut book, &setup, &second);
    let other = book.make_rule(&from, BOUNDS, binding(), 130).unwrap();
    book.invalidate_rule(&other, Why::Owner, 131);
    assert_eq!(book.rule(&other).unwrap().state, RuleState::Invalid { at: 131, why: Why::Owner });
    let again = task();
    book.offer(offering(&setup, &again, setup.preview()), &[], 132).unwrap();
    assert_eq!(book.rule_for(&again, 132), None, "a rule that no longer holds is never used");
}

#[test]
fn a_rule_of_one_binding_is_not_the_rule_of_another() {
    let setup = Setup::new("rule-binding");
    let mut book = book();
    let first = task();
    let from = given(&mut book, &setup, &first);
    let one = book.make_rule(&from, BOUNDS, binding(), 101).unwrap();
    let two = book.make_rule(&from, BOUNDS, binding(), 102).unwrap();
    assert_ne!(one, two, "another tie is another identity, and has a rule of its own");
    assert_eq!(book.rules().iter().filter(|rule| rule.is_active()).count(), 2);
}

#[test]
fn the_log_holds_ids_and_codes_and_never_a_word_of_a_task() {
    let setup = Setup::new("log");
    let mut book = book();
    let first = task();
    let from = given(&mut book, &setup, &first);
    let rule = book.make_rule(&from, BOUNDS, binding(), 101).unwrap();
    let second = task();
    book.offer(offering(&setup, &second, setup.preview()), &[], 110).unwrap();
    book.use_rule(&rule, &second, 111).unwrap();
    book.begin(&second, "k1", "run-a", 112).unwrap();
    book.finish(&second, "k1", Finished::Nothing, 113);
    book.revoke_rule(&rule, 120).unwrap();
    book.note_refusal(Some(&second), None, &Refused::Changed("the folder"), 121);
    let log = serde_json::to_string(book.log()).unwrap();
    for event in [Event::Offered, Event::Approved, Event::RuleMade, Event::ApprovedByRule, Event::RuleUsed, Event::StartRefused, Event::RuleRevoked, Event::Refused] {
        assert!(book.log().iter().any(|line| line.event == event), "{event:?} is written down");
    }
    for word in ["Check the parser", "Read src/parser", "error handling", "Reviewer"] {
        assert!(!log.contains(word), "the log holds no word of the task: {word}");
    }
    assert!(log.contains("grant-") && log.contains("rule-"), "it holds the ids that say what came from what");
}

#[test]
fn a_full_book_lets_go_of_what_ended_and_not_of_what_lives() {
    let setup = Setup::new("full");
    let mut book = book();
    let mut live = Vec::new();
    for _ in 0..MOST_GRANTS {
        let op = task();
        book.offer(offering(&setup, &op, setup.preview()), &[], 100).unwrap();
        live.push(op);
    }
    let one_more = task();
    assert!(matches!(book.offer(offering(&setup, &one_more, setup.preview()), &[], 101), Err(Refused::Full { .. })), "every yes is waiting: none can be let go of");
    book.decline(&live[0], 102).unwrap();
    assert!(book.offer(offering(&setup, &one_more, setup.preview()), &[], 103).is_ok());
    assert_eq!(book.grants().len(), MOST_GRANTS);
    assert!(book.grant_for(&live[0]).is_err(), "the declined one was let go of");
}

#[test]
fn an_id_that_is_not_one_is_not_read() {
    assert!(GrantId::parse("grant-xyz").is_none());
    assert!(RuleId::parse(&format!("grant-{:032x}", 1)).is_none(), "a yes is not a rule");
    assert!(GrantId::parse(&format!("grant-{:032x}", 1)).is_some());
}

#[test]
fn a_failed_start_cannot_restore_a_grant_after_its_rule_was_revoked() {
    let setup = Setup::new("withdraw-during-start");
    let mut book = book();
    let from = given(&mut book, &setup, &task());
    let rule = book.make_rule(&from, BOUNDS, binding(), 101).unwrap();
    let op = task();
    book.offer(offering(&setup, &op, setup.preview()), &[], 110).unwrap();
    let used = book.use_rule(&rule, &op, 111).unwrap();
    book.begin(&op, "first", "run", 112).unwrap();
    book.revoke_rule(&rule, 113).unwrap();
    book.finish(&op, "first", Finished::Nothing, 114);
    assert!(matches!(book.grant(&used.id).unwrap().state, State::Revoked { why: Why::Rule, .. }));
    assert!(book.begin(&op, "retry", "run", 115).is_err());
    assert_eq!(book.grant(&from).unwrap().state, State::Given);
}
