//! Where a decision came from, and when a person is taken back to it: only to the assistant's own conversation, exactly, and never to another's in its place.

use super::fixtures::{empty, on, people, source};
use super::record::Source;
use super::source::{Way, way, way_of};
use crate::assistants::agent::Part;
use crate::assistants::binding::Ended;

fn saved(world: &super::fixtures::People, from: Option<Source>, words: &str) -> super::record::Decision {
    let at = world.anchor(&world.mira, &world.app);
    let mut book = empty();
    let id = book.save(&at, words, from, 1).unwrap();
    book.get(&id).unwrap().clone()
}

#[test]
fn a_conversation_that_is_the_assistants_own_may_be_opened_at_its_message() {
    let mut world = people();
    world.conversation_of_mira("conv-a", "work");
    let one = saved(&world, Some(source("conv-a")), "Keep the ZIP");
    assert_eq!(way(&world.all, &one, ""), Way::Open { agent: "claude".into(), session: "conv-a".into(), message: Some(3) });
}

#[test]
fn a_conversation_that_is_not_this_assistants_is_never_opened_in_its_place() {
    let mut world = people();
    world.conversation_of_mira("conv-a", "work");
    let pavels = world.all.bind(&world.pavel, Part::Talks, &world.other_app, &on("work"), 5).unwrap();
    world.all.attach_conversation(&world.pavel, &pavels, "conv-p").unwrap();

    // Another assistant's conversation, a conversation that nobody has, and the same number under another agent are all somebody else's.
    for (thread, agent) in [("conv-p", "claude"), ("conv-zzz", "claude"), ("conv-a", "codex")] {
        let one = saved(&world, Some(Source { agent: agent.into(), ..source(thread) }), "Keep the ZIP");
        assert_eq!(way(&world.all, &one, ""), Way::NotYours, "{agent} {thread}");
    }
}

#[test]
fn another_computer_and_a_conversation_of_an_earlier_account_are_not_opened() {
    let mut world = people();
    world.conversation_of_mira("conv-a", "work");
    let elsewhere = saved(&world, Some(Source { host: "build-box".into(), ..source("conv-a") }), "Keep the ZIP");
    assert_eq!(way(&world.all, &elsewhere, ""), Way::Elsewhere { host: "build-box".into() });

    // Closed on purpose, the conversation is still the assistant's own.
    let binding = world.all.binding_of(&world.mira, Part::Talks, &world.app).unwrap().id.clone();
    let one = saved(&world, Some(source("conv-a")), "Keep the ZIP");
    world.all.close_binding(&world.mira, &binding, 7).unwrap();
    assert!(matches!(way(&world.all, &one, ""), Way::Open { .. }));

    // Used under another account since, the assistant has another binding, and the old conversation is not opened as the one in use.
    let mut world = people();
    world.conversation_of_mira("conv-a", "work");
    let one = saved(&world, Some(source("conv-a")), "Keep the ZIP");
    world.all.bind(&world.mira, Part::Talks, &world.app, &on("personal"), 9).unwrap();
    assert_eq!(way(&world.all, &one, ""), Way::Earlier(Ended::Replaced));
}

#[test]
fn the_thread_of_a_task_of_the_assistant_is_a_source_and_that_of_another_assistants_task_is_not() {
    let mut world = people();
    let binding = world.conversation_of_mira("conv-a", "work");
    world.all.attach_task(&world.mira, &binding, "task-1", None, 6).unwrap();
    let pavels = world.all.bind(&world.pavel, Part::Talks, &world.other_app, &on("work"), 5).unwrap();
    world.all.attach_task(&world.pavel, &pavels, "task-p", None, 6).unwrap();

    let own = saved(&world, Some(Source { task: Some("task-1".into()), ..source("child-1") }), "Keep the ZIP");
    assert_eq!(way(&world.all, &own, ""), Way::Open { agent: "claude".into(), session: "child-1".into(), message: Some(3) });
    for task in ["task-p", "task-404"] {
        let alien = saved(&world, Some(Source { task: Some(task.into()), ..source("child-1") }), "Keep the ZIP");
        assert_eq!(way(&world.all, &alien, ""), Way::NotYours, "{task}");
    }
}

#[test]
fn words_with_no_place_and_an_assistant_that_is_gone_open_nothing() {
    let mut world = people();
    world.conversation_of_mira("conv-a", "work");
    let typed = saved(&world, None, "Keep the ZIP");
    assert_eq!(way(&world.all, &typed, ""), Way::Nowhere);

    let one = saved(&world, Some(source("conv-a")), "Keep the ZIP");
    let seen = world.all.get(&world.mira).unwrap().revision;
    world.all.archive(&world.mira, seen, 8).unwrap();
    assert!(matches!(way(&world.all, &one, ""), Way::Open { .. }), "an assistant that is put away still has its conversations");
    let seen = world.all.get(&world.mira).unwrap().revision;
    world.all.let_go(&world.mira, seen).unwrap();
    assert_eq!(way(&world.all, &one, ""), Way::NotYours, "one that is let go of has none");
}

#[test]
fn a_row_of_the_history_is_opened_by_the_same_rule_and_only_for_its_own_assistant() {
    let mut world = people();
    world.conversation_of_mira("conv-a", "work");
    let own = source("conv-a");
    assert_eq!(way_of(&world.all, &world.mira, Some(&own), ""), Way::Open { agent: "claude".into(), session: "conv-a".into(), message: Some(3) });
    assert_eq!(way_of(&world.all, &world.pavel, Some(&own), ""), Way::NotYours, "the history of another assistant never opens this conversation");
    assert_eq!(way_of(&world.all, &world.mira, None, ""), Way::Nowhere, "a row that has no Thread opens nothing");
    let elsewhere = Source { host: "build-box".into(), ..source("conv-a") };
    assert_eq!(way_of(&world.all, &world.mira, Some(&elsewhere), ""), Way::Elsewhere { host: "build-box".into() });
}

#[test]
fn the_selected_reply_survives_edit_undo_and_rename_but_never_moves_projects() {
    use super::source::{fingerprints, save_reply};

    let mut world = people();
    world.conversation_of_mira("branch-9", "work");
    let at = world.anchor(&world.mira, &world.app);
    let path = super::fixtures::place("source-return");
    let memory = super::fixtures::memory_at(&path);
    let prompt = "ac".repeat(32);
    let reply = "59".repeat(32);
    let add = |book: &mut super::book::Book, now| {
        save_reply(book, &at, "Keep timestamps", source("branch-9"), now, &prompt, &reply)
    };
    let id = memory.change(add).unwrap();
    assert!(memory.change(add).is_err());
    memory.change(|book, now| book.edit(&at, &id, 1, "Conserver les dates", now)).unwrap();
    let read = super::fixtures::memory_at(&path).read();
    let edited = read.get(&id).unwrap();
    assert_eq!(fingerprints(edited), Ok(Some((prompt.as_str(), reply.as_str()))));
    memory.change(|book, now| book.undo(&at, &id, edited.revision, now)).unwrap();
    let mut one = memory.read().get(&id).unwrap().clone();
    assert_eq!(one.text, "Keep timestamps");
    let before = way(&world.all, &one, "");
    assert!(matches!(before, Way::Open { .. }));
    one.source.as_mut().unwrap().title = "Renamed".into();
    assert_eq!(way(&world.all, &one, ""), before);
    assert_eq!(fingerprints(&one), Ok(Some((prompt.as_str(), reply.as_str()))));
    one.project = world.other_app.clone();
    assert_eq!(way(&world.all, &one, ""), Way::NotYours);
    one.project = world.app.clone();
    one.owner = world.pavel.clone();
    assert_eq!(way(&world.all, &one, ""), Way::NotYours);
    let damaged = one.other.get_mut(super::source::TURN).unwrap();
    *damaged = serde_json::Value::String("λ".repeat(64));
    assert!(fingerprints(&one).is_err());
}

#[test]
fn a_linked_task_cannot_be_redirected_through_history_or_a_decision() {
    let mut world = people();
    let binding = world.conversation_of_mira("parent", "work");
    world.all.attach_task(&world.mira, &binding, "job", Some("child"), 8).unwrap();
    let alias = Source { task: Some("evicted".into()), ..source("parent") };
    assert_eq!(way_of(&world.all, &world.mira, Some(&alias), ""), Way::NotYours);
    let origin = Source { task: Some("job".into()), ..source("child") };
    for from in [
        source("parent"),
        Source { agent: "other".into(), ..source("child") },
        source(""),
    ] {
        let forged = Source { task: origin.task.clone(), ..from };
        assert_eq!(way_of(&world.all, &world.mira, Some(&forged), ""), Way::NotYours);
        if !forged.thread.is_empty() {
            assert_eq!(way(&world.all, &saved(&world, Some(forged), "Keep checksums"), ""), Way::NotYours);
        }
    }
    assert!(matches!(way_of(&world.all, &world.mira, Some(&origin), ""), Way::Open { .. }));
}

#[test]
fn replay_after_history_rollover_keeps_the_edited_offer_and_its_author() {
    use super::source::{propose_reply, recorded, save_reply, user_source};
    use crate::chat_restart::fork_at::fingerprint;

    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let path = super::fixtures::place("turn-rollover");
    let memory = super::fixtures::memory_at(&path);
    let input = "Preserve row identifiers";
    let answer = "Sort sections by priority";
    let prompt = fingerprint(input);
    let reply = fingerprint(answer);
    let propose = |book: &mut super::book::Book, now| {
        propose_reply(book, &at, input, source("audit"), now, &prompt, &reply)
    };
    let mut missing = source("audit");
    missing.message = None;
    assert!(memory.change(|book, now| propose_reply(book, &at, input, missing, now, &prompt, &reply)).is_err());
    assert!(memory.read().all().is_empty());
    let id = memory.change(propose).unwrap();
    let first = memory.read().get(&id).unwrap().clone();
    for seen in 1..=super::MOST_EARLIER as u64 + 1 {
        memory.change(|book, now| book.edit(&at, &id, seen, &format!("Column group {seen}"), now)).unwrap();
    }
    let loaded = super::fixtures::memory_at(&path).read();
    let shown = loaded.get(&id).unwrap();
    assert!(shown.before.iter().all(|old| old.text != input));
    assert!(user_source(shown));
    let mut damaged = shown.clone();
    damaged.other.remove(super::source::TURN);
    assert!(super::source::fingerprints(&damaged).is_err());
    assert!(!user_source(&damaged));
    assert_eq!(shown.source, first.source);
    assert_eq!(recorded(&loaded, &world.mira, &world.app, input), Some(shown.revision));
    assert_eq!(recorded(&loaded, &world.ola, &world.app, input), None);
    assert_eq!(recorded(&loaded, &world.mira, &world.other_app, input), None);
    assert!(memory.change(propose).is_err());
    assert!(memory.change(|book, now| save_reply(book, &at, " preserve  ROW identifiers ", source("elsewhere"), now, &prompt, &reply)).is_err());
    assert!(memory.change(|book, now| book.accept(&at, &id, first.revision, now)).is_err());
    assert_eq!(memory.read().all(), loaded.all());
    let other = memory.change(|book, now| propose_reply(book, &at, answer, source("audit"), now, &prompt, &reply)).unwrap();
    assert!(!user_source(memory.read().get(&other).unwrap()));
    memory.change(|book, now| book.accept(&at, &id, shown.revision, now)).unwrap();
    let current = memory.read();
    assert!(current.get(&id).unwrap().is_accepted());
    assert!(!current.get(&other).unwrap().is_accepted());
}
