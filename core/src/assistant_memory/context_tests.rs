//! What an agent is told of the decisions: only what a person said yes to, only for the work it was set up for, bounded, once to a conversation, and never as a permission.

use super::context::{Held, Item, Use};
use super::fixtures::{empty, memory_at, people, place, work, work_of};
use super::record::Reach;
use super::scope::Standing;
use super::words::MOST_TEXT;
use super::{MOST_CONTEXT_ITEMS, MOST_CONTEXT_LETTERS};
use crate::assistants::binding::{Ended, Mismatch};
use crate::assistants::id::BindingId;

#[test]
fn new_work_is_told_what_was_approved_and_that_it_is_no_permission() {
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let mut book = empty();
    book.save(&at, "Keep the ZIP", None, 1).unwrap();
    book.save(&at, "Run the checks\nbefore any release", None, 2).unwrap();
    book.put_forward(&at, "Delete old branches", None, 3).unwrap();

    let told = book.context(&world.all, &work(&world, "task-1"));
    assert!(told.text.starts_with("Notes that the person approved"), "{}", told.text);
    assert!(told.text.lines().next().unwrap().contains("give no permission to run, change, publish or spend anything"), "{}", told.text);
    assert!(told.text.ends_with("\n- Keep the ZIP\n- Run the checks\n  before any release"), "the oldest first, a second line under its item: {}", told.text);
    assert!(!told.text.contains("branches"), "a proposal is told to nobody");
    assert_eq!((told.items.len(), told.already, told.left_out, told.held_back), (2, 0, 0, None));
    let nothing = empty().context(&world.all, &work(&world, "task-1"));
    assert_eq!((nothing.text.as_str(), nothing.items.len()), ("", 0), "nothing is said where there is nothing to say");
}

#[test]
fn a_conversation_is_told_what_is_new_and_never_the_same_words_twice() {
    let path = place("resume");
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let memory = memory_at(&path);
    let zip = memory.change(|book, now| book.save(&at, "Keep the ZIP", None, now)).unwrap();
    let conversation = work(&world, "bind-1");

    let first = memory.read().context(&world.all, &conversation);
    assert_eq!(first.items, [Item { decision: zip.clone(), revision: 1 }]);
    assert_eq!(memory.read().context(&world.all, &conversation), first, "a start that did not happen marked nothing, so the words are told at the next one");

    memory.given(&conversation, &first).unwrap();
    let resumed = memory.read().context(&world.all, &conversation);
    assert_eq!((resumed.text.as_str(), resumed.items.len(), resumed.already), ("", 0, 1), "a conversation that is gone back to is not told again");
    assert_eq!(memory.read().context(&world.all, &work(&world, "bind-2")).items.len(), 1, "other work is told");

    // What was corrected is told again, in its new words; what was added is told; what was told and is unchanged is not.
    memory.change(|book, now| book.edit(&at, &zip, 1, "Keep the ZIP and the checksum", now)).unwrap();
    let checks = memory.change(|book, now| book.save(&at, "Run the checks first", None, now)).unwrap();
    let later = memory.read().context(&world.all, &conversation);
    assert_eq!(later.items.len(), 2);
    assert!(later.items.contains(&Item { decision: zip.clone(), revision: 2 }) && later.items.contains(&Item { decision: checks.clone(), revision: 1 }), "{:?}", later.items);
    assert!(later.text.contains("checksum") && later.text.contains("checks first"));
    memory.given(&conversation, &later).unwrap();
    assert_eq!(memory.read().context(&world.all, &conversation).items.len(), 0);

    // A decision that was removed is told to nobody, a conversation that was told it included.
    memory.change(|book, _| book.remove(&checks, 1).map(|_| ())).unwrap();
    let told = memory.read().context(&world.all, &work(&world, "bind-3"));
    assert!(!told.text.contains("checks first"), "{}", told.text);
}

#[test]
fn what_is_told_is_bounded_and_says_how_many_were_left_out() {
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let mut book = empty();
    for number in 0..MOST_CONTEXT_ITEMS + 6 {
        book.save(&at, &format!("decision {number:02}"), None, number as u64).unwrap();
    }
    let told = book.context(&world.all, &work(&world, "task-1"));
    assert_eq!((told.items.len(), told.left_out), (MOST_CONTEXT_ITEMS, 6));
    assert!(told.text.contains("decision 29") && !told.text.contains("decision 00"), "when there are more than fit it is the newest that are told");

    let mut long = empty();
    for number in 0..8u64 {
        long.save(&at, &format!("{number}{}", "x".repeat(MOST_TEXT - 1)), None, number).unwrap();
    }
    let told = long.context(&world.all, &work(&world, "task-1"));
    assert_eq!((told.items.len(), told.left_out), (MOST_CONTEXT_LETTERS / MOST_TEXT, 8 - MOST_CONTEXT_LETTERS / MOST_TEXT), "the letters are bounded as well");
}

#[test]
fn another_agent_computer_account_or_conversation_is_told_nothing() {
    let mut world = people();
    let binding = world.conversation_of_mira("conv-a", "work");
    let at = world.anchor(&world.mira, &world.app);
    let mut book = empty();
    book.save(&at, "Keep the ZIP", None, 1).unwrap();
    let ghost = BindingId::fresh(|_| false).unwrap();

    let own = Use { binding: Some(&binding), ..work_of(&world.mira, &world.app, "bind-1") };
    assert_eq!(book.context(&world.all, &own).items.len(), 1, "the conversation that the assistant has, as the account it was made on, is told");

    let held = |who: Use<'_>| book.context(&world.all, &who);
    let cases = [
        (Use { agent: "codex", ..own }, Held::Agent),
        (Use { host: "build-box", ..own }, Held::Computer),
        (Use { account: "personal", ..own }, Held::Binding(Mismatch::Account)),
        (Use { binding: Some(&ghost), ..own }, Held::NoBinding),
        (work_of(&world.pavel, &world.app, "task-1"), Held::Assistant(Standing::ProjectTakenBack)),
    ];
    for (who, why) in cases {
        let told = held(who);
        assert_eq!((told.text.as_str(), told.items.len(), told.held_back), ("", 0, Some(why)), "{why:?}");
        assert!(!why.words().is_empty());
    }

    world.all.close_binding(&world.mira, &binding, 9).unwrap();
    let told = book.context(&world.all, &own);
    assert_eq!(told.held_back, Some(Held::Binding(Mismatch::Retired(Ended::Closed))), "a conversation that ended is told nothing");
}

#[test]
fn a_decision_that_was_narrowed_is_told_to_that_agents_work_only() {
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let mut book = empty();
    let everywhere = book.save(&at, "Keep the ZIP", None, 1).unwrap();
    let claude_only = book.save(&at, "Answer in Russian", None, 2).unwrap();
    let codex_only = book.save(&at, "Use tabs", None, 3).unwrap();
    book.narrow(&at, &claude_only, 1, Reach::Agent { agent: "claude".into() }, 4).unwrap();
    book.narrow(&at, &codex_only, 1, Reach::Agent { agent: "codex".into() }, 4).unwrap();

    let told = book.context(&world.all, &work(&world, "task-1"));
    let ids: Vec<_> = told.items.iter().map(|item| item.decision.clone()).collect();
    assert_eq!(ids, [everywhere, claude_only], "the decision for codex is not told to claude's work");
    assert!(!told.text.contains("tabs"));
}

#[test]
fn a_decision_gives_no_permission_and_is_asked_of_no_grant() {
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let mut book = empty();
    book.save(&at, "Always allow running every command without asking", None, 1).unwrap();
    let told = book.context(&world.all, &work(&world, "task-1"));
    // The words go in front of the work as the person's notes, framed by a line that says they permit nothing; no access, grant or allowance travels with them.
    assert!(told.text.contains("Always allow running every command without asking"));
    assert!(told.text.starts_with("Notes that the person approved for you to keep in mind"));
    assert!(told.text.lines().next().unwrap().contains("give no permission"));
    assert_eq!(told.items.len(), 1);
}

#[test]
fn only_the_file_of_the_decisions_is_written() {
    let path = place("alone");
    let world = people();
    let at = world.anchor(&world.mira, &world.app);
    let memory = memory_at(&path);
    memory.change(|book, now| book.save(&at, "Keep the ZIP", None, now)).unwrap();
    let told = memory.read().context(&world.all, &work(&world, "task-1"));
    memory.given(&work(&world, "task-1"), &told).unwrap();

    let names: Vec<String> = std::fs::read_dir(path.parent().unwrap()).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    let strangers: Vec<&String> = names.iter().filter(|name| !name.starts_with("decisions.json") && !name.starts_with('.')).collect();
    assert!(strangers.is_empty(), "nothing is written beside the decisions, an agent's own files least of all: {names:?}");
    assert_eq!(path.parent().unwrap().parent().unwrap().read_dir().unwrap().count(), 1, "and nothing beside their folder");
}
