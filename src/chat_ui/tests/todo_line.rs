//! What the live line says while the agent updates its to-do list (b2312, his A965b: Cursor's line says `Updating todos`), as data with no window (`window_tests::live_line_todos`
//! draws it). The call that updates the list is no row and no item (`todo_calls`): the log keeps it out and now remembers that it goes on (`ChatLog::hushed_running`), which is
//! the one thing that the line reads of it. It is told while the call goes on, and goes with the call's end, the end of the turn and the next message of the person.

use crate::chat::{ChatLog, Event, How, Item};
use crate::chat_ui::live_line::{facts as facts_of_log, words};

fn told(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

fn begun(id: &str, kind: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: "Run it".into(), kind: kind.into(), parent: None, agent: None, args: None }
}

fn todo_begun(id: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: "Update todos".into(), kind: "other".into(), parent: None, agent: None, args: None }
}

fn over(id: &str) -> Event {
    Event::ToolEnded { id: id.into(), title: "Ran it".into(), ok: true, details: Vec::new(), stopped: false }
}

fn message(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

// ---- what the log remembers --------------------------------------------------------------------------------------------------------------

#[test]
fn the_call_that_updates_the_todo_list_is_at_work_from_its_beginning_to_its_end_and_is_never_an_item() {
    let mut log = told(vec![message("plan it"), Event::Started]);
    assert!(!log.updating_todos(), "nothing goes on yet");
    log.apply(todo_begun("t1"));
    assert!(log.updating_todos(), "the call goes on");
    assert!(log.items.iter().all(|item| !matches!(item, Item::Tool(_))), "and it is no item: the line cannot read it among them: {:?}", log.items);
    log.apply(over("t1"));
    assert!(!log.updating_todos(), "the call ended");
}

#[test]
fn a_call_of_any_other_kind_is_not_a_todo_update_and_a_late_telling_of_one_that_ended_is_no_new_work() {
    // The title of a todo update with the kind of a command is a command (`todo_calls`).
    let log = told(vec![
        Event::ToolBegan { id: "c".into(), title: "Update todos".into(), kind: "execute".into(), parent: None, agent: None, args: None },
        begun("r", "read"),
    ]);
    assert!(!log.updating_todos());
    // The same call told again after its end does not bring the work back.
    let mut log = told(vec![todo_begun("t1"), over("t1")]);
    log.apply(todo_begun("t1"));
    assert!(!log.updating_todos(), "a telling again, late, is no new work");
    // And told again while it goes on it is one call: its end ends it.
    let mut log = told(vec![todo_begun("t2"), todo_begun("t2")]);
    assert!(log.updating_todos());
    log.apply(over("t2"));
    assert!(!log.updating_todos());
}

#[test]
fn two_calls_that_update_the_list_keep_the_work_until_both_end() {
    let mut log = told(vec![todo_begun("t1"), todo_begun("t2")]);
    log.apply(over("t1"));
    assert!(log.updating_todos(), "one of them still goes on");
    log.apply(over("t2"));
    assert!(!log.updating_todos());
}

#[test]
fn the_end_of_the_turn_and_of_the_program_and_the_next_message_take_a_call_that_never_said_its_end() {
    for how in ["done", "over", "message"] {
        let mut log = told(vec![message("plan it"), Event::Started, todo_begun("t1")]);
        assert!(log.updating_todos());
        match how {
            "done" => log.apply(Event::Done { how: How::Fine, words: "done".into(), secs: 1 }),
            "over" => log.apply(Event::Over),
            _ => log.apply(message("and then?")),
        }
        assert!(!log.updating_todos(), "{how}: a call that has no end is not at work in what follows");
    }
}

#[test]
fn a_conversation_told_again_from_its_beginning_forgets_the_call_that_went_on() {
    let mut log = told(vec![message("go"), Event::Started, todo_begun("t1")]);
    assert!(log.updating_todos());
    log.apply(Event::Reset);
    assert!(!log.updating_todos());
}

// ---- what the line says ---------------------------------------------------------------------------------------------------------------

/// A Thread of an agent that is up and at work on a message.
fn at_work() -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: None });
    log.apply(message("go"));
    log.apply(Event::Started);
    log.apply(Event::Working { doing: None, secs: 0 });
    log
}

fn begins(log: &mut ChatLog, id: &str, title: &str, kind: &str) {
    log.apply(Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None });
}

fn ends(log: &mut ChatLog, id: &str, title: &str) {
    log.apply(Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: Vec::new(), stopped: false });
}

fn says(log: &ChatLog) -> Option<String> {
    facts_of_log(log, false, None).expect("the line may stand").doing
}

#[test]
fn the_line_says_updating_todos_while_the_call_that_updates_the_list_goes_on_and_goes_back_after_it() {
    let mut log = at_work();
    assert_eq!(says(&log).as_deref(), Some("Planning next moves"));
    begins(&mut log, "t1", "Update todos", "other");
    assert_eq!(says(&log).as_deref(), Some("Updating todos"), "the call has no row and no item, and the line says it all the same");
    let shown = words(true, says(&log).as_deref(), 3).expect("the agent is at work");
    assert_eq!((shown.verb.as_str(), shown.rest.as_str()), ("Updating", "todos"));
    ends(&mut log, "t1", "Update todos");
    assert_eq!(says(&log).as_deref(), Some("Planning next moves"), "back to what the turn knows between its calls");
}

#[test]
fn updating_todos_comes_before_the_words_that_stood_before_the_call_and_never_before_a_call_that_is_a_row() {
    // The agent wrote, then updated its list: it does not write now.
    // MENDED to the new fact (b2493, his A987a «Writing нет»): the text that stood last said `Writing` and says no word now; the line is silent under it (`Facts::writes`).
    let writes = |log: &ChatLog| facts_of_log(log, false, None).expect("the line may stand").writes;
    let mut log = at_work();
    log.apply(Event::Said { text: "I will make a list.".into(), fresh: true });
    assert_eq!((says(&log), writes(&log)), (None, true));
    begins(&mut log, "t1", "Update todos", "other");
    assert_eq!((says(&log).as_deref(), writes(&log)), (Some("Updating todos"), false), "the line says the update, and is no more silent under the text");
    ends(&mut log, "t1", "Update todos");
    assert_eq!((says(&log), writes(&log)), (None, true), "and the words that were the last are the words again: none, with the text as the sign");
    // The same after a thought that is the last item.
    let mut log = at_work();
    log.apply(Event::Thought { text: "**Planning the list**\n\nThree steps.".into() });
    begins(&mut log, "t1", "Update todos", "other");
    assert_eq!(says(&log).as_deref(), Some("Updating todos"));
    // A call that is a row of its own is what the agent does, and the update beside it is not said over it.
    begins(&mut log, "r1", "Read src/a.rs", "read");
    assert_eq!(says(&log).as_deref(), Some("Reading src/a.rs"));
}

#[test]
fn a_call_of_another_kind_that_is_named_like_the_update_is_not_said_as_one() {
    let mut log = at_work();
    begins(&mut log, "c1", "Update todos", "execute");
    let line = says(&log).expect("a command goes on");
    assert_ne!(line, "Updating todos", "it is a command that has a row, and the line says it as the row does");
    assert!(!log.updating_todos());
    assert!(log.items.iter().any(|item| matches!(item, Item::Tool(tool) if tool.id == "c1")), "it is a row: {:?}", log.items);
}
