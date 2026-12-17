//! Making, changing and switching on a trigger, and the file that keeps them: what is refused and writes nothing, what a change takes back, and that the file survives a newer build, a bad file and
//! workers that change it at the same time.

use super::book::Book;
use super::driver::Woke;
use super::file::{self, Found};
use super::fixtures::{How, Reply, Rig, T0, bare_trigger, parent, someone};
use super::make::{Edit, Make};
use super::record::{Cause, Quota, Stage, State, TriggerId};
use super::store::Triggers;
use super::{Fault, MOST_BRIEF, MOST_PER_ASSISTANT};
use crate::assistant_tasks::record::Access;
use crate::assistants::id::AssistantId;
use serde_json::json;

const HOUR: i64 = 3_600;

/// Makes a trigger of the rig's assistant in its project, from what `change` says of the usual one.
fn ask(rig: &Rig, change: impl FnOnce(&mut Make)) -> Result<TriggerId, Fault> {
    let mut ask = Make {
        assistant: rig.world.owner.clone(),
        folder: rig.world.root.clone(),
        name: "Watch the build".into(),
        when: "every 1h".into(),
        tz: Some("+03:00".into()),
        brief: "Look at what changed and say whether it needs a person.".into(),
        access: Access::Read,
        source: parent("parent-1"),
        quota: Quota::default(),
    };
    change(&mut ask);
    rig.world.triggers.make(&rig.world.people, &rig.world.tasks, ask, T0)
}

fn seen(rig: &Rig, id: &TriggerId) -> u64 {
    rig.book().get(id).unwrap().revision
}

fn edited(rig: &Rig, id: &TriggerId, edit: Edit, now: i64) -> Result<(), Fault> {
    let revision = seen(rig, id);
    rig.world.triggers.change(|book| book.edit(id, revision, edit, now))
}

/// A trigger tried by hand and switched on at `T0`.
fn armed(rig: &Rig, when: &str) -> TriggerId {
    let id = rig.trigger(when);
    rig.run(|process| rig.arm(process, &id, T0));
    id
}

#[test]
fn a_new_trigger_is_switched_off_and_nothing_is_armed_looked_at_or_asked() {
    let rig = Rig::new("create-off");
    let id = ask(&rig, |_| {}).unwrap();
    let book = rig.book();
    let one = book.get(&id).unwrap();
    assert_eq!(one.state, State::Disabled);
    assert!(one.approved.is_none() && one.trial.is_none());
    assert_eq!(one.cursor, Default::default());
    assert!(book.receipts().is_empty());
    assert!(rig.world.tasks.read().all().is_empty(), "no task was made for it");
    assert_eq!((rig.agents.asked(), rig.grants.checks(), rig.sight.looks()), (0, 0, 0), "no agent, no grant and no disk was asked");
    assert_eq!(file::load(&rig.world.triggers_file).doc.revision, 1, "one write, for the trigger");
}

#[test]
fn what_cannot_be_kept_or_may_not_be_made_is_refused_and_nothing_is_written() {
    let rig = Rig::new("create-refused");
    let elsewhere = rig.world.top.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let stranger = AssistantId::parse(&format!("asst-{:032x}", 7)).unwrap();
    let words = |made: Result<TriggerId, Fault>| matches!(made, Err(Fault::Text(_)));
    assert!(words(ask(&rig, |make| make.brief = "  ".into())), "no brief");
    assert!(words(ask(&rig, |make| make.brief = "x".repeat(MOST_BRIEF + 1))), "a brief that is too long is refused and never cut");
    assert!(words(ask(&rig, |make| make.brief = "ring\u{7}the bell".into())), "a control character");
    assert!(words(ask(&rig, |make| make.name = String::new())), "no name");
    assert!(words(ask(&rig, |make| make.quota = Quota { per_day: 0, at_once: 1, minutes: 30 })), "a limit of nothing");
    assert!(words(ask(&rig, |make| make.quota = Quota { per_day: 4, at_once: 1, minutes: 24 * 60 })), "a limit past the most");
    assert!(words(ask(&rig, |make| make.when = r#"on file_changed "src/**/*.rs" debounce 30s"#.into())), "a time zone is for a time");
    assert!(words(ask(&rig, |make| make.when = "at 2020-01-01 09:00".into())), "a moment that has gone by");
    assert!(words(ask(&rig, |make| make.tz = Some("Mars/Olympus".into()))), "a zone that is not one");
    assert!(words(ask(&rig, |make| make.source.host = "build-box".into())), "a Thread on another Computer");
    assert!(matches!(ask(&rig, |make| make.when = r#"on agent_done "review/builder""#.into()), Err(Fault::Unsupported(_))), "another agent's end would chain runs");
    assert!(matches!(ask(&rig, |make| make.folder = elsewhere.clone()), Err(Fault::Scope(_))), "a folder that the assistant is not allowed in");
    assert!(matches!(ask(&rig, |make| make.assistant = stranger), Err(Fault::Scope(_))), "an assistant that is not there");
    assert!(rig.book().all().is_empty());
    assert_eq!(rig.book().revision(), 0, "not a byte was written");
}

#[test]
fn an_assistant_that_lost_its_folder_makes_no_trigger_in_it() {
    let rig = Rig::new("create-revoked");
    let owner = rig.world.owner.clone();
    let revision = rig.world.people.read().get(&owner).unwrap().revision;
    let project = rig.world.people.read().get(&owner).unwrap().allowed[0].project.clone();
    rig.world.people.revoke_project(&owner, revision, &project).unwrap();
    assert!(matches!(ask(&rig, |_| {}), Err(Fault::Scope(_))));
    assert!(rig.book().all().is_empty());
}

#[test]
fn an_assistant_has_twelve_triggers_at_the_most() {
    let rig = Rig::new("create-most");
    for _ in 0..MOST_PER_ASSISTANT {
        ask(&rig, |_| {}).unwrap();
    }
    assert_eq!(ask(&rig, |_| {}), Err(Fault::Full { what: "triggers for one assistant", most: MOST_PER_ASSISTANT }));
    assert_eq!(rig.book().all().len(), MOST_PER_ASSISTANT);
}

#[test]
fn changing_what_a_trigger_does_switches_it_off_and_it_has_to_be_tried_again() {
    let rig = Rig::new("create-edit");
    let id = armed(&rig, "every 1h");
    assert!(rig.book().get(&id).unwrap().is_enabled());
    let before = seen(&rig, &id);
    edited(&rig, &id, Edit { brief: Some("Look at the tests too.".into()), ..Edit::default() }, T0 + 10).unwrap();
    let one = rig.book().get(&id).unwrap().clone();
    assert_eq!(one.state, State::Disabled);
    assert!(one.approved.is_none(), "what it was switched on for is forgotten");
    assert!(!one.trial_current(), "and what it showed was of the trigger as it was");
    assert_eq!(one.revision, before + 1);
    assert_eq!(rig.run(|process| process.driver.enable(&id, T0 + 20)), Err(Fault::NotTrialled));
    rig.run(|process| rig.arm(process, &id, T0 + 30));
    assert!(rig.book().get(&id).unwrap().is_enabled(), "tried again, it can be switched on again");
}

#[test]
fn changing_only_the_limits_leaves_it_on_as_it_was() {
    let rig = Rig::new("create-limits");
    let id = armed(&rig, "every 1h");
    let one = rig.book().get(&id).unwrap().clone();
    let more = Quota { per_day: 8, at_once: 2, minutes: 45 };
    edited(&rig, &id, Edit { quota: Some(more), ..Edit::default() }, T0 + 10).unwrap();
    let after = rig.book().get(&id).unwrap().clone();
    assert_eq!((after.quota, after.state.clone(), after.approved.clone()), (more, one.state, one.approved));
    assert!(after.trial_current());
    assert_eq!(after.cursor, one.cursor, "and where it stands in time is not moved");
    assert_eq!(after.revision, one.revision + 1);
}

#[test]
fn a_form_that_was_opened_before_the_trigger_changed_is_refused() {
    let rig = Rig::new("create-stale");
    let id = rig.trigger("every 1h");
    let old = seen(&rig, &id);
    edited(&rig, &id, Edit { name: Some("Another name".into()), ..Edit::default() }, T0 + 10).unwrap();
    let late = rig.world.triggers.change(|book| book.edit(&id, old, Edit { name: Some("A third".into()), ..Edit::default() }, T0 + 20));
    assert_eq!(late, Err(Fault::Stale { revision: old + 1 }));
    let late = rig.world.triggers.change(|book| book.delete(&id, old));
    assert_eq!(late, Err(Fault::Stale { revision: old + 1 }));
    assert_eq!(rig.book().get(&id).unwrap().name, "Another name");
}

#[test]
fn a_trigger_with_a_run_going_is_not_changed_or_deleted_but_its_limits_may_be() {
    let rig = Rig::new("create-busy");
    let id = armed(&rig, "every 1h");
    let woke = rig.run(|process| process.driver.run_now(&id, Cause::Manual, T0 + 20).unwrap());
    assert_eq!(woke, Woke::Started { n: 2 });
    let brief = Edit { brief: Some("Do something else.".into()), ..Edit::default() };
    assert_eq!(edited(&rig, &id, brief.clone(), T0 + 30), Err(Fault::Busy), "the run is of the trigger as it is");
    assert_eq!(rig.world.triggers.change(|book| book.delete(&id, seen(&rig, &id))), Err(Fault::Busy));
    edited(&rig, &id, Edit { quota: Some(Quota { per_day: 6, at_once: 1, minutes: 30 }), ..Edit::default() }, T0 + 40).unwrap();
    rig.end(&rig.task_of(&id, 2), How::Done("fine"));
    rig.run(|process| process.driver.settle(T0 + 50));
    edited(&rig, &id, brief, T0 + 60).unwrap();
    let receipts = rig.book().receipts().len();
    rig.world.triggers.change(|book| book.delete(&id, seen(&rig, &id))).unwrap();
    assert!(rig.book().get(&id).is_none());
    assert_eq!(rig.book().receipts().len(), receipts, "what it ran stays in the history and in the day's count");
    assert!(matches!(rig.run(|process| process.driver.run_now(&id, Cause::Manual, T0 + 70)), Err(Fault::Unknown(_))));
}

#[test]
fn a_trigger_that_is_done_is_not_changed_or_switched_on_again() {
    let rig = Rig::new("create-done");
    let id = armed(&rig, "at 2027-01-15 12:00");
    rig.run(|process| process.driver.step(T0 + HOUR));
    assert!(matches!(rig.book().get(&id).unwrap().state, State::Done { .. }));
    assert!(matches!(edited(&rig, &id, Edit { name: Some("Again".into()), ..Edit::default() }, T0 + 2 * HOUR), Err(Fault::State { .. })));
    assert!(matches!(rig.run(|process| process.driver.enable(&id, T0 + 2 * HOUR)), Err(Fault::State { .. })));
}

#[test]
fn a_one_time_moment_that_has_gone_by_cannot_be_switched_on() {
    let rig = Rig::new("create-gone");
    let id = rig.trigger("at 2027-01-15 12:00");
    rig.run(|process| {
        process.driver.run_now(&id, Cause::Trial, T0).unwrap();
        rig.end(&rig.task_of(&id, 1), How::Done("fine"));
        process.driver.settle(T0 + 5);
        let late = process.driver.enable(&id, T0 + 2 * HOUR);
        assert!(matches!(late, Err(Fault::Text(_))), "{late:?}");
        process.driver.enable(&id, T0 + 10).unwrap();
    });
}

#[test]
fn a_paused_trigger_is_put_back_by_a_resume_and_never_by_a_switch_on() {
    let rig = Rig::new("create-resume");
    let id = armed(&rig, "every 1h");
    rig.run(|process| {
        process.driver.pause(&id, T0 + 10).unwrap();
        let enabled = process.driver.enable(&id, T0 + 20);
        assert!(matches!(enabled, Err(Fault::State { .. })), "{enabled:?}");
        assert!(matches!(rig.book().get(&id).unwrap().state, State::Paused { .. }));
        process.driver.resume(&id, T0 + 30).unwrap();
    });
    assert!(rig.book().get(&id).unwrap().is_enabled());
}

#[test]
fn a_trial_whose_thread_never_started_shows_nothing_and_does_not_count() {
    let rig = Rig::new("create-trial-refused");
    let id = rig.trigger("every 1h");
    rig.agents.script([Reply::Nothing("the agent said no")]);
    let woke = rig.run(|process| process.driver.run_now(&id, Cause::Trial, T0).unwrap());
    assert!(matches!(woke, Woke::Refused { n: Some(1), .. }), "{woke:?}");
    assert_eq!(rig.receipt(&id, 1).stage, Stage::Failed);
    assert_eq!(rig.run(|process| process.driver.enable(&id, T0 + 1)), Err(Fault::NotTrialled));
    rig.run(|process| rig.arm(process, &id, T0 + 10));
    assert!(rig.book().get(&id).unwrap().is_enabled(), "a second try that did show it can be switched on");
}

/// A file of triggers of its own, away from the rest of the rig.
fn file_of(tag: &str) -> (Triggers, std::path::PathBuf) {
    let top = crate::testkit::scratch::fresh(&format!("assistant-triggers-file-{tag}"));
    let file = file::place_in(&top);
    (Triggers::at(file.clone()), file)
}

/// Makes one trigger in the file.
fn one_in(triggers: &Triggers) -> TriggerId {
    triggers.change(|book| Ok(bare_trigger(book, &someone(), "every 1h", Quota::default()))).unwrap()
}

#[test]
fn what_is_written_is_what_is_read_back_and_a_change_that_changes_nothing_writes_nothing() {
    let (triggers, file) = file_of("round");
    let id = one_in(&triggers);
    assert_eq!(file::load(&file).doc.revision, 1);
    assert_eq!(triggers.read().get(&id).unwrap().when, "every 1h");
    let bytes = std::fs::read(&file).unwrap();
    assert_eq!(triggers.change(|book| Ok(book.all().len())), Ok(1));
    assert_eq!(std::fs::read(&file).unwrap(), bytes, "a look at the triggers is not a write");
    one_in(&triggers);
    assert_eq!(file::load(&file).doc.revision, 2, "it only goes up");
}

#[test]
fn a_change_that_a_rule_refuses_leaves_the_file_as_it_was() {
    let (triggers, file) = file_of("refused");
    let id = one_in(&triggers);
    let bytes = std::fs::read(&file).unwrap();
    let refused = triggers.change(|book| {
        let at = book.slot(&id)?;
        book.trigger_mut(at).name = "Half a change".into();
        Err::<(), _>(Fault::Busy)
    });
    assert_eq!(refused, Err(Fault::Busy));
    assert_eq!(std::fs::read(&file).unwrap(), bytes);
    assert_eq!(triggers.read().get(&id).unwrap().name, "Watch the build");
}

#[test]
fn keys_this_build_does_not_know_are_written_back_as_they_were() {
    let (triggers, file) = file_of("keys");
    let id = one_in(&triggers);
    let mut doc = file::load(&file).doc;
    doc.other.insert("later_key".to_string(), json!({ "a": [1, 2] }));
    doc.triggers[0]["later_row_key"] = json!("kept");
    file::save(&file, &doc).unwrap();
    triggers
        .change(|book| {
            let at = book.slot(&id)?;
            book.trigger_mut(at).name = "Renamed".into();
            Ok(())
        })
        .unwrap();
    let again = file::load(&file).doc;
    assert_eq!(again.other.get("later_key"), Some(&json!({ "a": [1, 2] })));
    assert_eq!(again.triggers[0]["later_row_key"], json!("kept"));
    assert_eq!(again.triggers[0]["name"], json!("Renamed"));
}

#[test]
fn a_row_that_cannot_be_read_is_kept_and_does_not_take_the_others_with_it() {
    let (triggers, file) = file_of("row");
    let id = one_in(&triggers);
    let mut doc = file::load(&file).doc;
    doc.triggers.push(json!({ "nonsense": true }));
    file::save(&file, &doc).unwrap();
    let book: Book = triggers.read();
    assert_eq!(book.all().len(), 1, "the good row is read");
    assert_eq!(book.unread().len(), 1);
    one_in(&triggers);
    let again = file::load(&file).doc;
    assert!(again.unread.contains(&json!({ "nonsense": true })), "{:?}", again.unread);
    assert_eq!(triggers.read().all().len(), 2);
    assert!(triggers.read().get(&id).is_some());
}

#[test]
fn a_file_of_a_newer_build_is_left_exactly_as_it_is() {
    let (triggers, file) = file_of("newer");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let theirs = br#"{ "version": 9, "triggers": [ { "id": "later" } ] }"#;
    std::fs::write(&file, theirs).unwrap();
    let book = triggers.read();
    assert_eq!(book.found(), &Found::Newer(9));
    assert!(book.all().is_empty());
    let made = triggers.change(|book| Ok(bare_trigger(book, &someone(), "every 1h", Quota::default())));
    assert_eq!(made, Err(Fault::Newer(9)));
    assert_eq!(std::fs::read(&file).unwrap(), theirs.to_vec());
}

#[test]
fn a_file_that_is_no_file_of_triggers_is_kept_beside_itself_and_the_book_starts_empty() {
    let (triggers, file) = file_of("bad");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, b"this is not json").unwrap();
    let Found::SetAside(kept) = triggers.read().found().clone() else { panic!("not set aside") };
    assert_eq!(std::fs::read(&kept).unwrap(), b"this is not json".to_vec(), "what was there is kept");
    let id = one_in(&triggers);
    assert!(triggers.read().get(&id).is_some());
    assert_eq!(std::fs::read(&kept).unwrap(), b"this is not json".to_vec(), "and a write after it does not touch it");
}

#[test]
fn a_file_that_is_too_big_is_set_aside_and_a_write_that_would_be_too_big_is_refused() {
    let (triggers, file) = file_of("big");
    one_in(&triggers);
    let doc = file::load(&file).doc;
    let size = std::fs::metadata(&file).unwrap().len();
    assert!(matches!(file::load_with(&file, size - 1).found, Found::SetAside(_)), "more than is read is not read");
    file::save(&file, &doc).unwrap();
    let bytes = std::fs::read(&file).unwrap();
    assert_eq!(file::save_with(&file, &doc, 16), Err(Fault::TooBig));
    assert_eq!(std::fs::read(&file).unwrap(), bytes, "and the file is as it was");
}

#[test]
fn workers_that_change_the_file_at_the_same_moment_lose_none_of_their_changes() {
    let (triggers, file) = file_of("workers");
    let made: Vec<TriggerId> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..8).map(|_| scope.spawn(|| one_in(&triggers))).collect();
        workers.into_iter().map(|worker| worker.join().unwrap()).collect()
    });
    let book = triggers.read();
    assert_eq!(book.all().len(), 8);
    assert!(made.iter().all(|id| book.get(id).is_some()), "every one of them is there");
    assert_eq!(file::load(&file).doc.revision, 8, "each was written once, one after the other");
}
