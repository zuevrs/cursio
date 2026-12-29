//! What is kept in the file over the whole life of a task: that every step leaves a row that reads back as the very task, that the names of its keys are what other builds and other owners read,
//! that the file keeps nothing it has no use for, and that a row of an older shape and a row that cannot be read are neither lost nor taken for another task.

use super::Fault;
use super::answer::Reply as Say;
use super::deliver::Ending;
use super::dispatch::Dispatched;
use super::fakes::Rig;
use super::file::{self, VERSION};
use super::fixtures::{Case, case, child};
use super::hand::Go;
use super::id::OperationId;
use super::phase::Phase;
use super::record::{AskKind, Delivery, Operation, Origin};
use super::refusal::Refused;
use super::report::{End, Sweep, Told};
use super::restore::Restored;
use super::steer::{Actor, FollowUp, Followed};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// The rows of the file, as the JSON they are.
fn rows(rig: &Rig) -> Vec<Value> {
    file::load(&rig.world.tasks_file).doc.operations
}

/// The row of the task `id`, as the file holds it.
fn row_of(rig: &Rig, id: &OperationId) -> Value {
    rows(rig).into_iter().find(|row| row["id"] == id.as_str()).expect("the task is in the file")
}

/// The task as the doors answer with it, after a look at the file: the row that is there reads back as that very task, and the task writes that very row.
fn kept(rig: &Rig, id: &OperationId) -> Operation {
    let row = row_of(rig, id);
    let task = rig.op(id);
    assert_eq!(serde_json::from_value::<Operation>(row.clone()).unwrap(), task, "the row reads back as the task");
    assert_eq!(serde_json::to_value(&task).unwrap(), row, "the task writes the row that is there");
    task
}

fn keys(value: &Value) -> BTreeSet<&str> {
    value.as_object().expect("an object").keys().map(String::as_str).collect()
}

fn set<const N: usize>(words: [&'static str; N]) -> BTreeSet<&'static str> {
    words.into_iter().collect()
}

/// What a task has been through when it has been asked for, said yes to, started, asked about, answered, followed up, stopped, gone on with, ended and told, taken up again, and ended once more.
struct Lived {
    id: OperationId,
    native: String,
    /// The question's number, as it was shown.
    asked: u32,
    /// Where the task stood after each step, with the row looked at each time.
    places: Vec<Phase>,
}

fn long_life(rig: &Rig) -> Lived {
    let door = rig.dispatcher("run-a");
    let mut places = Vec::new();
    let id = rig.proposed("press-1");
    places.push(kept(rig, &id).phase);
    door.approve(&id, &rig.here()).unwrap();
    places.push(kept(rig, &id).phase);
    let Dispatched::Started { native, .. } = door.dispatch(&id, &rig.here()).unwrap() else { panic!("a task that waits is started now") };
    places.push(kept(rig, &id).phase);
    let route = rig.asking(&native, "req-1", AskKind::Question);
    places.push(kept(rig, &id).phase);
    let reply = Say { id: &id, by: Actor::Person, request: "req-1", seq: route.seq, text: "the one in src/parser" };
    door.answer(&reply, &rig.here()).unwrap();
    places.push(kept(rig, &id).phase);
    let end = End { how: Ending::Done, words: "all of it is checked" };
    for (press, ends) in [("f-1", false), ("f-2", true), ("f-3", true)] {
        if press == "f-2" {
            door.stop(&id, Actor::Person).unwrap();
            places.push(kept(rig, &id).phase);
        }
        let more = FollowUp { id: &id, by: Actor::Person, press, text: "also check the lexer" };
        assert!(matches!(door.follow_up(&more, &rig.here()).unwrap(), Followed::Sent { .. }));
        places.push(kept(rig, &id).phase);
        if ends {
            door.finished(&child(&native), &end).unwrap();
            places.push(kept(rig, &id).phase);
        }
    }
    Lived { id, native, asked: route.seq, places }
}

#[test]
fn every_step_of_a_long_life_leaves_a_row_that_reads_back_as_the_very_task() {
    let rig = Rig::new("state-life");
    let lived = long_life(&rig);
    use Phase::*;
    assert_eq!(lived.places, [Proposed, Waiting, Running, NeedsAnswer, Running, Running, Interrupted, Running, Ended, Running, Ended]);
    let task = kept(&rig, &lived.id);
    assert_eq!((task.round, task.stops, task.follows.len(), task.asks.len()), (1, 1, 3, 1));
    assert!(matches!(task.delivery, Delivery::Delivered { .. }), "{:?}", task.delivery);

    // The same news again, from the same run or another, changes nothing and writes nothing: the file is as it was, byte for byte.
    let before = (rig.book().revision(), std::fs::read(&rig.world.tasks_file).unwrap());
    let door = rig.dispatcher("run-b");
    let again = door.finished(&child(&lived.native), &End { how: Ending::Done, words: "all of it is checked" }).unwrap();
    assert!(!again.fresh && matches!(again.told, Told::Already { .. }), "{again:?}");
    let more = FollowUp { id: &lived.id, by: Actor::Person, press: "f-3", text: "also check the lexer" };
    assert_eq!(door.follow_up(&more, &rig.here()).unwrap(), Followed::Already { seq: 3 });
    let asked = case(&rig.world, "press-1");
    let handed = door.hand_out(&asked.proposal(&rig.world), &rig.here(), Go::IfCovered).unwrap();
    assert_eq!((handed.id.clone(), handed.fresh, handed.phase, handed.held.clone()), (lived.id.clone(), false, Ended, None));
    assert!(matches!(door.deliver(&lived.id).unwrap(), Told::Already { .. }));
    assert_eq!(door.restore().unwrap(), Restored::default());
    assert_eq!(door.deliver_owed().unwrap(), Sweep::default());
    assert_eq!((rig.book().revision(), std::fs::read(&rig.world.tasks_file).unwrap()), before);
}

#[test]
fn the_names_of_the_keys_of_a_row_are_what_other_builds_and_other_owners_read() {
    let rig = Rig::new("state-keys");
    // A task that was only written down.
    let proposed = rig.proposed("press-0");
    let always = [
        "access", "account", "attempt", "caller", "changed", "delivery", "depth", "digest", "executor", "folder", "host", "id", "linked", "made", "origin", "owner", "packet", "phase", "press", "project",
        "title",
    ];
    assert_eq!(keys(&row_of(&rig, &proposed)), set(always));

    // One that went through everything has more, and no key that is not part of the contract.
    let lived = long_life(&rig);
    let row = row_of(&rig, &lived.id);
    let present = keys(&row);
    assert!(set(["asks", "child", "follows", "grant", "outcome", "report", "round", "stops"]).is_subset(&present), "{present:?}");
    assert!(present.is_disjoint(&set(["note", "place", "reason", "start", "stopping"])), "what is over and settled is not left in the row: {present:?}");
    let known: BTreeSet<&str> = always.into_iter().chain(["asks", "child", "follows", "grant", "note", "outcome", "place", "reason", "report", "round", "start", "stopping", "stops"]).collect();
    assert!(present.is_subset(&known), "a key that is no part of the contract: {:?}", present.difference(&known).collect::<Vec<_>>());
    assert_eq!(keys(&row["caller"]), set(["agent", "host", "thread"]));
    assert_eq!(keys(&row["executor"]), set(["agent", "model"]));
    assert_eq!(keys(&row["packet"]), set(["bytes", "digest"]), "the brief itself is let go of once the Thread has it");
    assert_eq!(keys(&row["child"]), set(["native", "started"]));
    assert_eq!(keys(&row["report"]), set(["at", "kind", "link", "text"]));
    assert_eq!(keys(&row["report"]["link"]), set(["agent", "host", "thread"]));
    assert_eq!(keys(&row["delivery"]), set(["at", "receipt", "state"]));
    assert_eq!(keys(&row["asks"][0]), set(["at", "kind", "request", "seq", "state", "text"]));
    assert_eq!(keys(&row["asks"][0]["state"]), set(["at", "by", "digest", "state"]));
    assert_eq!(keys(&row["follows"][0]), set(["at", "digest", "key", "press", "run", "seq", "state"]));
    assert_eq!(keys(&row["follows"][0]["state"]), set(["at", "state"]));

    // The words that a place, an outcome, an access and a state are written as.
    let words = [&row["phase"], &row["outcome"], &row["access"], &row["origin"]["kind"], &row["report"]["kind"], &row["delivery"]["state"], &row["asks"][0]["kind"], &row["asks"][0]["state"]["state"]];
    let said = [json!("ended"), json!("done"), json!("read"), json!("on_demand"), json!("result"), json!("delivered"), json!("question"), json!("answered")];
    assert_eq!(words, [&said[0], &said[1], &said[2], &said[3], &said[4], &said[5], &said[6], &said[7]]);
    assert_eq!(row["follows"][0]["state"]["state"], "sent");
    let scheduled = Origin::Scheduled { automation: "nightly".into(), run: "run-7".into() };
    assert_eq!(serde_json::to_value(&scheduled).unwrap(), json!({ "kind": "scheduled", "automation": "nightly", "run": "run-7" }));
    assert_eq!(scheduled.scheduled_key().as_deref(), Some("scheduled:nightly:run-7"));

    // What each door knows an operation by is made of the id and a letter for the kind, and is what the doors really sent: a restart and an upgrade find the same keys.
    let id = &lived.id;
    assert_eq!(
        [id.key(2), id.follow_key(3), id.answer_key(1), id.report_key(0), id.stop_key(1)],
        [format!("{id}-2"), format!("{id}-f3"), format!("{id}-a1"), format!("{id}-r0"), format!("{id}-s1")]
    );
    let started = rig.agents.seen().into_iter().find(|ask| &ask.id == id).unwrap();
    assert_eq!(started.key, id.key(1));
    assert_eq!(rig.agents.messages().into_iter().map(|one| one.key).collect::<Vec<_>>(), (1..=3).map(|seq| id.follow_key(seq)).collect::<Vec<_>>());
    assert_eq!(rig.agents.answers().into_iter().map(|one| one.key).collect::<Vec<_>>(), vec![id.answer_key(lived.asked)]);
    assert_eq!(rig.parent.heard().into_iter().map(|one| one.key).collect::<Vec<_>>(), vec![id.report_key(0), id.report_key(1)]);
}

#[test]
fn the_file_keeps_the_brief_only_until_the_thread_has_it_and_never_an_answer_or_a_message_that_arrived() {
    let rig = Rig::new("state-canary");
    let door = rig.dispatcher("run-a");
    let asked = Case { packet: "CANARY-BRIEF read src/parser and say whether the error handling is complete.".into(), ..case(&rig.world, "press-1") };
    let id = rig.waiting_as(&asked);
    let text = || std::fs::read_to_string(&rig.world.tasks_file).unwrap();
    assert!(text().contains("CANARY-BRIEF"), "a task that waits keeps the brief that was shown, so that a start sends that and no other");

    let Dispatched::Started { native, .. } = door.dispatch(&id, &rig.here()).unwrap() else { panic!("a task that waits is started now") };
    assert!(!text().contains("CANARY-BRIEF"), "the Thread has the brief now, and the file has no use for it");
    assert!(rig.agents.seen()[0].first_message.contains("CANARY-BRIEF"), "and it was what the Thread was started with");

    let route = rig.asking(&native, "req-1", AskKind::Question);
    let reply = Say { id: &id, by: Actor::Person, request: "req-1", seq: route.seq, text: "CANARY-ANSWER the one in src/parser" };
    door.answer(&reply, &rig.here()).unwrap();
    let more = FollowUp { id: &id, by: Actor::Person, press: "f-1", text: "CANARY-FOLLOW also check the lexer" };
    door.follow_up(&more, &rig.here()).unwrap();
    assert!(rig.agents.answers()[0].text.contains("CANARY-ANSWER") && rig.agents.messages()[0].text.contains("CANARY-FOLLOW"), "both reached the Thread");
    let held = text();
    assert!(!held.contains("CANARY-ANSWER") && !held.contains("CANARY-FOLLOW"), "what the Thread has is the Thread's: the file has the digest of an answer, and no message that arrived");

    door.finished(&child(&native), &End { how: Ending::Done, words: "CANARY-RESULT the parser is checked" }).unwrap();
    let held = text();
    assert!(held.contains("CANARY-RESULT"), "what the parent is told is kept until it is told, and after it as the receipt of it");
    assert!(!held.contains("CANARY-BRIEF") && !held.contains("CANARY-ANSWER") && !held.contains("CANARY-FOLLOW"));
}

#[test]
fn a_row_of_an_older_shape_is_the_task_it_was_and_the_doors_of_today_go_on_from_it() {
    let rig = Rig::new("state-older");
    // The earliest shape had none of the keys that are written for a task at its start.
    let waiting = rig.proposed("press-1");
    let mut early = row_of(&rig, &waiting);
    for later in ["attempt", "linked", "delivery"] {
        early.as_object_mut().unwrap().remove(later);
    }
    assert_eq!(serde_json::from_value::<Operation>(early).unwrap(), rig.op(&waiting), "what is not there is what it is by default");

    // A task that runs, written by a build that knew no delivery: a restart goes on with it, and what it ends with is told like any other.
    let (running, native) = rig.running("press-2");
    let mut older = row_of(&rig, &running);
    older.as_object_mut().unwrap().remove("delivery");
    let mut doc = file::load(&rig.world.tasks_file).doc;
    let at = doc.operations.iter().position(|row| row["id"] == running.as_str()).unwrap();
    doc.operations[at] = older;
    file::save(&rig.world.tasks_file, &doc).unwrap();
    assert_eq!(rig.op(&running).delivery, Delivery::Owed);
    let door = rig.dispatcher("run-b");
    assert_eq!(door.restore().unwrap(), Restored::default());
    let ended = door.finished(&child(&native), &End { how: Ending::Done, words: "all of it is checked" }).unwrap();
    assert!(ended.fresh && matches!(ended.told, Told::Delivered { .. }), "{ended:?}");
    kept(&rig, &running);
}

#[test]
fn a_row_that_cannot_be_read_and_a_second_row_of_one_task_are_kept_aside_through_every_later_change() {
    let rig = Rig::new("state-unread");
    let first = rig.proposed("press-1");
    let mut doc = file::load(&rig.world.tasks_file).doc;
    let broken = json!({ "id": "task-not-one", "phase": "on_the_moon", "title": "From a build that knew more" });
    let twin = doc.operations[0].clone();
    doc.operations.push(broken.clone());
    doc.operations.push(twin.clone());
    file::save(&rig.world.tasks_file, &doc).unwrap();
    let book = rig.book();
    assert_eq!(book.all().len(), 1, "neither is made a task");
    assert_eq!(book.unread().to_vec(), vec![broken.clone(), twin.clone()]);

    // Every change after that carries them along, once, and none of them takes the place of a task.
    let second = rig.proposed("press-2");
    rig.dispatcher("run-a").approve(&second, &rig.here()).unwrap();
    let book = rig.book();
    assert_eq!(book.all().len(), 2);
    assert_eq!(book.unread().to_vec(), vec![broken, twin]);
    assert!(book.get(&first).is_some() && book.get(&second).is_some());
}

#[test]
fn a_file_of_a_newer_build_is_not_written_over_by_any_door() {
    let rig = Rig::new("state-newer");
    let text = format!(r#"{{"version": {}, "operations": [{{"made_by": "a newer build"}}]}}"#, VERSION + 1);
    std::fs::create_dir_all(rig.world.tasks_file.parent().unwrap()).unwrap();
    std::fs::write(&rig.world.tasks_file, &text).unwrap();
    let asked = case(&rig.world, "press-1");
    let refused = rig.dispatcher("run-a").hand_out(&asked.proposal(&rig.world), &rig.here(), Go::IfCovered).unwrap_err();
    assert!(matches!(refused, Refused::Fault(Fault::Newer(_))), "{refused:?}");
    assert!(matches!(rig.dispatcher("run-a").restore().unwrap_err(), Fault::Newer(_)));
    assert_eq!(rig.dispatcher("run-a").deliver_owed().unwrap(), Sweep::default(), "there is nothing that is owed in a file that cannot be read");
    assert_eq!(std::fs::read_to_string(&rig.world.tasks_file).unwrap(), text, "the file is as the newer build left it");
    assert_eq!(rig.agents.sessions(), 0, "and nothing was started");
}
