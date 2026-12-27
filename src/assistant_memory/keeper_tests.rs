//! What a hand-off is told of the decisions: those of the Project's own assistant, said yes to, for all of its work, at most as many and as long as a hand-off takes, rules first, from the file that the
//! decisions are kept in and no other, and read again at every call.

use super::Fault;
use super::fixtures::{memory_at, place as file_of, project, source};
use super::id::DecisionId;
use super::keeper::Decided;
use super::record::Reach as Narrowed;
use super::scope::Anchor;
use super::store::Memory;
use super::words::MOST_TEXT;
use crate::assistants::fixtures::{allowed, of_project, personal, place, store_at};
use crate::assistants::id::{AssistantId, ProjectId};
use crate::assistants::record::Draft;
use crate::assistants::store::Store;
use crate::handoff::recall::{self, Ask, Keeper, Kind, Link, MOST_RECORDS, Record};
use std::collections::BTreeSet;

/// Mira, the assistant of the Project `/work/app`, with the file of her decisions and the keeper that a hand-off asks.
struct World {
    store: Store,
    memory: Memory,
    keeper: Decided,
    mira: AssistantId,
    app: ProjectId,
}

fn world(tag: &str) -> World {
    let store = store_at(&place(&format!("keeper-{tag}")));
    let memory = memory_at(&file_of(&format!("keeper-{tag}")));
    let mira = store.create(of_project("Mira", "/work/app")).unwrap();
    World { keeper: Decided::new(memory.clone(), store.clone()), store, memory, mira, app: project("/work/app") }
}

fn ask_for(project: &ProjectId) -> Ask {
    Ask { project: Some(project.clone()), account: String::new(), ..Ask::default() }
}

impl World {
    fn anchor(&self) -> Anchor {
        Anchor::check(&self.store.read(), &self.mira, &self.app).unwrap()
    }

    /// A decision of Mira's that was said yes to at the moment `at`.
    fn keep(&self, words: &str, at: u64) -> DecisionId {
        self.memory.change(|book, _| book.save(&self.anchor(), words, None, at)).unwrap()
    }

    fn revision(&self, id: &DecisionId) -> u64 {
        self.memory.read().get(id).unwrap().revision
    }

    /// What a hand-off in Mira's Project is told now.
    fn asked(&self) -> Vec<Record> {
        self.keeper.read(&ask_for(&self.app)).unwrap()
    }

    fn mira_revision(&self) -> u64 {
        self.store.read().get(&self.mira).unwrap().revision
    }
}

#[test]
fn a_hand_off_is_told_the_decisions_of_the_assistant_of_its_project_and_of_no_other() {
    let w = world("whose");
    let pavel = w.store.create(of_project("Pavel", "/work/other/app")).unwrap();
    let ola = w.store.create(Draft { allowed: vec![allowed("/work/app"), allowed("/work/other/app")], ..personal("Ola") }).unwrap();
    let other_app = project("/work/other/app");
    let snapshot = w.store.read();
    for (who, place, words) in [(&w.mira, &w.app, "Keep the ZIP"), (&pavel, &other_app, "Use tabs"), (&ola, &w.app, "Ola's note here"), (&ola, &other_app, "Ola's note there")] {
        let at = Anchor::check(&snapshot, who, place).unwrap();
        w.memory.change(|book, now| book.save(&at, words, None, now)).unwrap();
    }
    let told = |place: &ProjectId| -> Vec<String> { w.keeper.read(&ask_for(place)).unwrap().into_iter().map(|record| record.text).collect() };
    assert_eq!(told(&w.app), ["Keep the ZIP"], "the personal assistant is allowed here and is not asked");
    assert_eq!(told(&other_app), ["Use tabs"], "a Project with the same name is another Project");
    assert!(told(&project("/work/elsewhere")).is_empty(), "a Project that has no assistant of its own is told nothing");
    assert!(w.keeper.read(&Ask::default()).unwrap().is_empty(), "a Project that is not known is never guessed");
}

// MENDED to the new fact: a hand-off that does not say which of two assistants it is for used to be told nothing, and a rule that one of them had written down went untold without a word. It is stopped
// now, with the reason, where one of them kept anything, and the words of neither are told in its place. One that says which (`recipient_tests`) is told that one's own.
#[test]
fn two_assistants_of_one_project_are_not_told_in_each_others_place_and_a_hand_off_that_does_not_say_which_it_is_for_is_stopped() {
    let w = world("two");
    w.keep("Keep the ZIP", 1);
    assert_eq!(w.asked().len(), 1);
    w.store.create(of_project("Nika", "/work/app")).unwrap();
    let unread = w.keeper.read(&ask_for(&w.app)).expect_err("it is not known which of the two the work is for, and one of them kept something");
    assert!(unread.why.contains("2 assistants") && unread.why.contains("not known which of them"), "{}", unread.why);
}

#[test]
fn only_what_a_person_said_yes_to_and_is_for_all_of_the_work_is_told() {
    let w = world("which");
    let said = w.keep("Keep the ZIP", 1);
    let proposed = w.memory.change(|book, now| book.put_forward(&w.anchor(), "Maybe tabs", None, now)).unwrap();
    let narrowed = w.keep("Only codex does this", 2);
    let seen = w.revision(&narrowed);
    w.memory.change(|book, now| book.narrow(&w.anchor(), &narrowed, seen, Narrowed::Agent { agent: "codex".into() }, now)).unwrap();
    let ids: Vec<String> = w.asked().into_iter().map(|record| record.id).collect();
    assert_eq!(ids, [said.as_str().to_string()], "a proposal is inert, and a decision for one agent is not told where the agent is not said");

    let seen = w.revision(&proposed);
    w.memory.change(|book, now| book.accept(&w.anchor(), &proposed, seen, now)).unwrap();
    assert_eq!(w.asked().len(), 2, "said yes to, it is told from then on");
}

#[test]
fn at_most_as_many_records_as_a_hand_off_takes_rules_first_and_all_of_them_pass_its_own_checks() {
    let w = world("many");
    let ids: Vec<DecisionId> = (0..12u64).map(|n| w.keep(&format!("decision {n:02}"), 10 + n)).collect();
    for id in [&ids[0], &ids[1]] {
        let seen = w.revision(id);
        w.memory.change(|book, now| book.require(&w.anchor(), id, seen, true, now)).unwrap();
    }
    let told = w.asked();
    assert_eq!(told.len(), MOST_RECORDS);
    let rules: Vec<&str> = told.iter().filter(|record| record.kind == Kind::Constraint).map(|record| record.text.as_str()).collect();
    assert_eq!(rules.len(), 2, "the two rules are told though they are the oldest: {rules:?}");
    let texts: BTreeSet<&str> = told.iter().map(|record| record.text.as_str()).collect();
    for kept in ["decision 00", "decision 01", "decision 11", "decision 06"] {
        assert!(texts.contains(kept), "{kept} is told: {texts:?}");
    }
    assert!(!texts.contains("decision 05"), "the oldest notes are the ones that are left out: {texts:?}");
    let names: BTreeSet<&str> = told.iter().map(|record| record.id.as_str()).collect();
    assert_eq!(names.len(), told.len(), "every record has a name of its own");

    // What is told is what the hand-off itself takes: a keeper that said too much would stop every hand-off.
    let picked = recall::pick(Ok(told.clone()), &ask_for(&w.app), &BTreeSet::new());
    assert!(picked.unread().is_none(), "{:?}", picked.unread());
    assert_eq!(picked.rows().len(), MOST_RECORDS);
    let section = picked.section().expect("something goes along");
    assert!(section.starts_with("Rules that must be kept:"), "the rules come apart from the notes: {section}");
}

#[test]
fn a_task_cannot_take_a_subset_of_the_required_rules_when_the_last_slot_is_full() {
    let w = world("rules-overflow");
    let ask = ask_for(&w.app);
    let mut ids = Vec::new();
    for n in 0..=MOST_RECORDS {
        let id = w.keep(&format!("Keep rule {n}"), 10 + n as u64);
        let seen = w.revision(&id);
        w.memory.change(|book, now| book.require(&w.anchor(), &id, seen, true, now)).unwrap();
        ids.push(id);
    }
    assert!(w.keeper.read(&ask).is_err());
    assert!(w.keeper.read_of(&w.mira, &ask).is_err());
    let seen = w.revision(&ids[0]);
    w.memory.change(|book, now| book.require(&w.anchor(), &ids[0], seen, false, now)).unwrap();
    let kept = w.keeper.read_of(&w.mira, &ask).unwrap();
    assert_eq!(kept.len(), MOST_RECORDS);
    assert!(kept.iter().all(|one| one.kind == Kind::Constraint && one.id != ids[0].as_str()));
}

#[test]
fn a_decision_of_the_most_letters_is_told_whole_and_is_what_a_hand_off_takes() {
    let w = world("longest");
    w.keep(&"x ".repeat(MOST_TEXT / 2), 1);
    let told = w.asked();
    assert_eq!(told.len(), 1);
    assert!(told[0].text.chars().count() <= recall::MOST_LETTERS, "no decision is longer than a record may be");
    let picked = recall::pick(Ok(told), &ask_for(&w.app), &BTreeSet::new());
    assert!(picked.unread().is_none(), "{:?}", picked.unread());
}

#[test]
fn a_change_is_another_revision_and_what_was_taken_back_or_removed_is_not_told_by_the_next_read() {
    let w = world("changes");
    let id = w.keep("Keep the ZIP", 1);
    let first = w.asked();
    assert_eq!((first.len(), first[0].revision, first[0].kind), (1, 1, Kind::Memory));

    w.memory.change(|book, now| book.edit(&w.anchor(), &id, 1, "Keep the ZIP and the notes", now)).unwrap();
    let second = w.asked();
    assert_eq!((second[0].text.as_str(), second[0].revision), ("Keep the ZIP and the notes", 2));

    // Taken back, the words are the first again and the revision is still another one: what was made from the second is not what is told.
    w.memory.change(|book, now| book.undo(&w.anchor(), &id, 2, now)).unwrap();
    let third = w.asked();
    assert_eq!((third[0].text.as_str(), third[0].revision), ("Keep the ZIP", 3));

    // A rule: another revision, the same words. Said again as it is, nothing changes; made a note again, it is another revision.
    w.memory.change(|book, now| book.require(&w.anchor(), &id, 3, true, now)).unwrap();
    let rule = w.asked();
    assert_eq!((rule[0].kind, rule[0].revision, rule[0].text.as_str()), (Kind::Constraint, 4, "Keep the ZIP"));
    w.memory.change(|book, now| book.require(&w.anchor(), &id, 4, true, now)).unwrap();
    assert_eq!(w.asked()[0].revision, 4);
    w.memory.change(|book, now| book.require(&w.anchor(), &id, 4, false, now)).unwrap();
    let note = w.asked();
    assert_eq!((note[0].kind, note[0].revision), (Kind::Memory, 5));

    w.memory.change(|book, _| book.remove(&id, 5).map(|_| ())).unwrap();
    assert!(w.asked().is_empty(), "removed, it is gone at the next read");
}

#[test]
fn a_rule_is_marked_from_a_view_of_the_decision_and_only_by_the_assistant_it_is_for() {
    let w = world("rule-faults");
    let id = w.keep("Keep the ZIP", 1);
    let stale = w.memory.change(|book, now| book.require(&w.anchor(), &id, 7, true, now));
    assert_eq!(stale, Err(Fault::Stale { revision: 1 }), "made from an older view of it");

    let pavel = w.store.create(of_project("Pavel", "/work/other/app")).unwrap();
    let theirs = Anchor::check(&w.store.read(), &pavel, &project("/work/other/app")).unwrap();
    let wrong = w.memory.change(|book, now| book.require(&theirs, &id, 1, true, now));
    assert!(matches!(wrong, Err(Fault::Scope(_))), "{wrong:?}");
    assert!(!w.memory.read().get(&id).unwrap().required, "nothing was marked");
    assert!(w.asked().iter().all(|record| record.kind == Kind::Memory));
}

#[test]
fn nothing_is_told_while_the_assistant_is_put_away_and_the_decisions_wait_for_it() {
    let w = world("standing");
    w.keep("Keep the ZIP", 1);
    assert_eq!(w.asked().len(), 1);
    w.store.archive(&w.mira, w.mira_revision()).unwrap();
    assert!(w.asked().is_empty(), "put away: what it remembers is told to nothing");
    assert_eq!(w.memory.read().all().len(), 1, "and nothing of it is removed");
    w.store.restore(&w.mira, w.mira_revision(), None).unwrap();
    assert_eq!(w.asked().len(), 1, "back: the decisions were waiting");
}

#[test]
fn the_place_a_decision_came_from_is_told_and_its_link_is_never_offered_from_a_hand_off() {
    let w = world("origin");
    w.memory.change(|book, now| book.save(&w.anchor(), "Keep the ZIP", Some(source("conv-a")), now)).unwrap();
    w.keep("Typed here", 2);
    let told = w.asked();
    let from = told.iter().find(|record| record.text == "Keep the ZIP").and_then(|record| record.origin.as_ref()).expect("its place is told");
    assert_eq!((from.agent.as_str(), from.session.as_str(), from.link), ("claude", "conv-a", Link::Stale));
    assert!(told.iter().find(|record| record.text == "Typed here").is_some_and(|record| record.origin.is_none()), "written for it: no place");
}

#[test]
fn leaving_out_a_note_once_cannot_hide_a_later_rule_or_restore_a_narrowed_decision() {
    let w = world("left-once");
    let id = w.memory.change(|book, now| book.save(&w.anchor(), "Keep the ZIP", Some(source("conv-a")), now)).unwrap();
    let ask = ask_for(&w.app);
    let left = BTreeSet::from([id.as_str().to_string()]);
    let read = |except: &BTreeSet<String>| recall::pick_from(&w.keeper, &ask, except);
    assert!(!read(&left).rows()[0].carried);
    assert!(read(&BTreeSet::new()).rows()[0].carried);
    w.memory.change(|book, now| book.edit(&w.anchor(), &id, 1, "Keep the manifest", now)).unwrap();
    w.memory.change(|book, now| book.require(&w.anchor(), &id, 2, true, now)).unwrap();
    let current = read(&left);
    let row = &current.rows()[0];
    assert!(row.carried && row.record.origin.as_ref().is_some_and(|origin| origin.session == "conv-a"));
    assert_eq!((row.record.revision, row.record.kind), (3, Kind::Constraint));
    w.memory.change(|book, now| book.narrow(&w.anchor(), &id, 3, Narrowed::Agent { agent: "claude".into() }, now)).unwrap();
    assert!(read(&BTreeSet::new()).rows().is_empty());
    w.memory.change(|book, now| book.remove(&id, 4)).unwrap();
    assert!(read(&left).rows().is_empty());
}

#[test]
fn legacy_credentials_are_never_offered_and_a_required_one_blocks_handoff() {
    let w = world("legacy-credentials");
    let id = w.keep("Compile offline", 1);
    w.memory.change(|book, now| book.edit(&w.anchor(), &id, 1, "Compile locally", now)).unwrap();
    let ask = ask_for(&w.app);
    // Simulate a row written before validation at the point of capture.
    w.memory.change(|book, _| {
        let row = book.decisions.iter_mut().find(|one| one.id == id).unwrap();
        row.text = "password=synthetic_sample".into();
        row.source = Some(source("password=synthetic_sample"));
        book.dirty = true;
        Ok(())
    }).unwrap();
    assert!(w.asked().is_empty());
    assert!(w.keeper.read_of(&w.mira, &ask).unwrap().is_empty());
    w.memory.change(|book, now| book.require(&w.anchor(), &id, 2, true, now)).unwrap();
    assert!(w.keeper.read(&ask).is_err());
    assert!(w.keeper.read_of(&w.mira, &ask).is_err());
    w.memory.change(|book, now| book.edit(&w.anchor(), &id, 3, "Use offline builds", now)).unwrap();
    assert_eq!(w.asked()[0].kind, Kind::Constraint);
    assert!(w.asked()[0].origin.is_none());
    let saved = w.memory.read();
    let history = &saved.get(&id).unwrap().before;
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].text, "Compile offline");
}
