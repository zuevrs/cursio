//! The turn that the agent ended with nothing said (`fix193` t5, b820). A real omp on a model that answered a picture with empty text ended the turn `done`,
//! and the Thread drew the message and nothing under it: a person could not tell an answer that was lost from none. The end of such a turn has ONE quiet line,
//! `{agent} ended the turn without saying anything.`; a turn that has anything in it (words, a thought, a call, a plan, a question, a note) has none. Pure: the
//! decision is `turn::said_nothing` over the items, and the words are `turn::empty_turn_words` of a log; `window_tests/empty_turn.rs` pins what is drawn.

use crate::acp::{Step, StepStatus};
use crate::chat::{AskKind, ChatLog, Event, How, Item};
use crate::chat_ui::turn::{empty_turn_words, said_nothing};

const WORDS: &str = "omp ended the turn without saying anything.";

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 2 }
}

fn log_of(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

/// The place of the last footer of a log, which every one of these has.
fn last_footer(log: &ChatLog) -> usize {
    log.items.iter().rposition(|item| matches!(item, Item::Footer { .. })).unwrap_or_else(|| panic!("the log has an end of a turn: {:?}", log.items))
}

/// Whether the last turn of the events said nothing.
fn nothing_said(events: Vec<Event>) -> bool {
    let log = log_of(events);
    said_nothing(&log.items, log.history, last_footer(&log))
}

fn user_item(text: &str, queued: bool) -> Item {
    Item::User { text: text.into(), queued, files: Vec::new() }
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "done".into(), secs: 1 }
}

fn said_item(text: &str) -> Item {
    Item::Said(text.into())
}

/// A log of these items, with a replay of `history` of them. The log has private fields, so it is set by its public ones and not by `..Default::default()`.
#[allow(clippy::field_reassign_with_default)]
fn log_with(items: Vec<Item>, history: usize) -> ChatLog {
    let mut log = ChatLog::default();
    log.items = items.into();
    log.history = history;
    log
}

#[test]
fn a_turn_with_a_message_and_nothing_else_before_its_end_said_nothing_and_the_line_names_the_agent() {
    let log = log_of(vec![hello("omp"), user("what is in this picture?"), Event::Started, done()]);
    let at = last_footer(&log);
    assert!(said_nothing(&log.items, log.history, at), "{:?}", log.items);
    assert_eq!(empty_turn_words(&log, at).as_deref(), Some(WORDS));
    // With no `Started` before the end too: an agent that did not say that it began.
    assert!(nothing_said(vec![hello("omp"), user("hello"), done()]));
}

#[test]
fn a_turn_with_anything_in_it_has_no_line_a_thought_alone_a_plan_alone_a_call_with_no_words_a_question_a_note_and_words() {
    let said = |text: &str| Event::Said { text: text.into(), fresh: true };
    let steps = vec![Step { what: "Look at the picture".into(), status: StepStatus::Pending }];
    let call = vec![
        Event::ToolBegan { id: "t1".into(), title: "Read src/lib.rs".into(), kind: "read".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "t1".into(), title: "Read src/lib.rs".into(), ok: true, details: Vec::new(), stopped: false },
    ];
    let asked = vec![
        Event::Ask { id: 1, what: AskKind::Question, title: "Which?".into(), details: Vec::new(), offers: vec!["A".into(), "B".into()], shape: crate::chat::Shape::default() },
        Event::Answered { id: 1, label: Some("A".into()), ok: true },
    ];
    let cases: Vec<(&str, Vec<Event>)> = vec![
        ("a thought alone", vec![Event::Thought { text: "Looking at the picture".into() }]),
        ("a plan alone", vec![Event::Plan { steps }]),
        ("a call that came to no words", call),
        ("a question that was answered", asked),
        ("a note", vec![Event::Note { text: "Reconnecting".into(), bad: false }]),
        ("words", vec![said("A cat.")]),
    ];
    for (what, between) in cases {
        let mut events = vec![hello("omp"), user("what is in this picture?"), Event::Started];
        events.extend(between);
        events.push(done());
        let log = log_of(events);
        let at = last_footer(&log);
        assert!(!said_nothing(&log.items, log.history, at), "{what} is a row, and the turn is not empty: {:?}", log.items);
        assert_eq!(empty_turn_words(&log, at), None, "{what}");
    }
}

#[test]
fn words_or_a_thought_of_only_blanks_are_nothing_as_nothing_is_drawn_of_them() {
    for blank in ["", "   ", " \n\t "] {
        let said = Event::Said { text: blank.into(), fresh: true };
        let thought = Event::Thought { text: blank.into() };
        assert!(nothing_said(vec![hello("omp"), user("go"), Event::Started, said, done()]), "words of {blank:?}");
        assert!(nothing_said(vec![hello("omp"), user("go"), Event::Started, thought, done()]), "a thought of {blank:?}");
    }
    // One letter is words.
    assert!(!nothing_said(vec![hello("omp"), user("go"), Event::Said { text: ".".into(), fresh: true }, done()]));
}

#[test]
fn a_turn_with_no_message_of_the_person_and_two_ends_in_a_row_are_no_empty_turn() {
    // Nobody was answered: the agent went on with a turn of its own, or an end was told twice.
    let twice = log_with(vec![user_item("go", false), said_item("done it"), footer(), footer()], 0);
    assert!(!said_nothing(&twice.items, 0, 2), "the first end has words");
    assert!(!said_nothing(&twice.items, 0, 3), "the second end has no message before it");
    let alone = log_with(vec![footer()], 0);
    assert!(!said_nothing(&alone.items, 0, 0), "an end and nothing before it");
    assert!(!nothing_said(vec![hello("omp"), done()]));
    // A place that is no end is no end of a turn, and a place beyond the items is none.
    assert!(!said_nothing(&twice.items, 0, 0) && !said_nothing(&twice.items, 0, 99));
}

#[test]
fn a_message_sent_into_the_turn_does_not_begin_another_and_one_that_waits_is_no_row_of_it() {
    // The agent said `x` to the first message, and the person steered it with a second: the turn has words, though nothing came after the second.
    let steered = log_with(vec![user_item("a", false), said_item("x"), user_item("b", false), footer()], 0);
    assert!(!said_nothing(&steered.items, 0, 3));
    // Two messages and nothing said to either.
    let two = log_with(vec![user_item("a", false), user_item("b", false), footer()], 0);
    assert!(said_nothing(&two.items, 0, 2));
    // A message that waits for its turn stands among the items and is neither words nor the beginning of a turn.
    let waits = log_with(vec![user_item("a", false), user_item("later", true), footer()], 0);
    assert!(said_nothing(&waits.items, 0, 2));
    let only_waits = log_with(vec![user_item("later", true), footer()], 0);
    assert!(!said_nothing(&only_waits.items, 0, 1), "a message that waits began no turn");
}

#[test]
fn a_replay_tells_turns_without_ends_and_only_the_turn_that_is_lived_here_is_asked() {
    // Two turns that a session's history told, with answers and no footer, and then a turn of this Thread that ended with nothing said.
    let items = vec![user_item("one", false), said_item("1"), user_item("two", false), said_item("2"), user_item("three", false), footer()];
    let replayed = log_with(items.clone(), 4);
    assert!(said_nothing(&replayed.items, replayed.history, 5), "the turn after the replay is the one that is asked");
    // Taken as a Thread with no replay, the answers above would be in its turn: that is why the replay's size is given.
    assert!(!said_nothing(&items, 0, 5));
}

#[test]
fn the_checkpoint_and_the_undo_of_the_turn_before_stand_under_its_end_and_are_no_rows_of_the_next() {
    let checkpoint = Item::Checkpoint { turn: 1, scope: "s".into(), root: "/w".into(), files: 2 };
    let items = vec![user_item("one", false), said_item("1"), footer(), checkpoint, user_item("two", false), footer()];
    assert!(!said_nothing(&items, 0, 2), "the first turn has words");
    assert!(said_nothing(&items, 0, 5), "the second said nothing, and what stands under the first end is not part of it");
}

#[test]
fn the_line_names_the_agent_that_ended_the_turn_by_its_card_and_never_by_the_one_the_thread_is_with_now() {
    // An empty turn of Claude, and then the Thread went on with another agent: the first turn's line is Claude's.
    let log = log_of(vec![hello("Claude"), user("hello"), done(), hello("Codex")]);
    let at = last_footer(&log);
    assert_eq!(log.who, "Codex", "the Thread is with Codex now");
    assert_eq!(empty_turn_words(&log, at).as_deref(), Some("Claude ended the turn without saying anything."), "{:?} {:?}", log.items, log.voices);
    // A log of no known agent says `The agent`.
    let nameless = log_with(vec![user_item("hello", false), footer()], 0);
    assert_eq!(empty_turn_words(&nameless, 1).as_deref(), Some("The agent ended the turn without saying anything."));
}

#[test]
fn the_words_say_who_and_what_with_a_full_stop_and_cut_nothing_of_a_name() {
    use crate::chat_states::words::ended_empty;
    assert_eq!(ended_empty("omp"), WORDS);
    assert_eq!(ended_empty("  Cursor Agent \n"), "Cursor Agent ended the turn without saying anything.");
    assert_eq!(ended_empty(""), "The agent ended the turn without saying anything.");
    assert_eq!(ended_empty("   "), "The agent ended the turn without saying anything.");
    let long = "an-agent-with-a-name-that-is-very-long-indeed";
    assert_eq!(ended_empty(long), format!("{long} ended the turn without saying anything."));
}
