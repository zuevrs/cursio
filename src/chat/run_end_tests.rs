//! What the Thread's log makes of the end of a program that the agent left running (`b2043`, the study `research105a_thread_work_rows_vs_all`, R28): one row at the
//! end of the Thread that no retry check and no quiet switch counts as something said, the words of a dump, what a Markdown copy of the Thread leaves out, and the wait
//! of a line that comes while the turn is at work.

use super::*;
use crate::running::End;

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

fn over(id: &str) -> Event {
    Event::ToolEnded { id: id.into(), title: "Ran it".into(), ok: true, details: Vec::new(), stopped: false }
}

fn ended(name: &str, secs: u64) -> Event {
    Event::RunEnded { name: name.into(), how: End::Ended, secs, exit: None }
}

#[test]
fn the_end_of_a_program_is_one_row_at_the_end_of_the_thread_with_what_the_engine_told() {
    let log = told(vec![
        Event::User { text: "start it".into(), queued: false, files: Vec::new() },
        begun("c1", "execute"),
        over("c1"),
        ended("npm run dev", 720),
    ]);
    assert_eq!(log.items.len(), 3);
    assert_eq!(log.items[2], Item::RunEnded { name: "npm run dev".into(), how: End::Ended, secs: 720, exit: None });
}

#[test]
fn a_dump_says_the_end_in_one_line_that_is_no_note() {
    let log = told(vec![ended("npm run dev", 720), Event::RunEnded { name: "make".into(), how: End::Stopped, secs: 4, exit: Some(2) }]);
    let said = log.describe().join("\n");
    assert!(said.contains("run ended: npm run dev 720s"), "{said}");
    assert!(said.contains("run stopped: make 4s exit 2"), "{said}");
    assert!(!said.contains("note"), "a script that waits for a note does not find this one: {said}");
}

#[test]
fn a_question_said_again_after_a_failed_turn_is_still_a_retry_with_the_end_of_a_program_between() {
    let user = |text: &str| Item::User { text: text.into(), queued: false, files: Vec::new() };
    let items = vec![user("build it"), Item::Footer { how: How::Failed, words: "failed".into(), secs: 3 }, Item::RunEnded { name: "make".into(), how: End::Ended, secs: 3, exit: None }, user("build it")];
    assert!(said_again(&items, 0, 3), "the line that a program's end leaves is the window's, as a note or a checkpoint is, and is no answer to the question");
}

#[cfg(feature = "gui")]
#[test]
fn a_thread_written_out_as_markdown_leaves_the_end_of_a_program_out_as_it_leaves_the_footer_of_a_turn() {
    let user = |text: &str| Item::User { text: text.into(), queued: false, files: Vec::new() };
    let items = vec![user("start the server"), Item::Said("It is up.".into()), Item::RunEnded { name: "npm run dev".into(), how: End::Ended, secs: 720, exit: None }];
    let said = super::export::thread_markdown("omp", &items);
    assert!(!said.contains("npm run dev") && !said.contains("ended"), "the line is the window's own and not anyone's words: {said}");
    assert!(said.contains("It is up."), "{said}");
    assert!(!super::export::has_words(&[Item::RunEnded { name: "make".into(), how: End::Stopped, secs: 1, exit: None }]), "a Thread of this line alone has nothing to write");
}

#[test]
fn an_end_that_comes_while_the_turn_is_at_work_waits_for_the_turn_so_that_the_answer_being_written_stays_the_last_thing() {
    let mut log = told(vec![
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: None, secs: 3 },
        Event::Said { text: "The server is up and".into(), fresh: true },
        ended("npm run dev", 720),
        ended("make watch", 30),
    ]);
    assert!(matches!(log.items.as_slice(), [Item::User { .. }, Item::Said(_)]), "the answer that is being written is still the last item: {:?}", log.items);
    log.apply(Event::Done { how: How::Fine, words: "done".into(), secs: 4 });
    let names: Vec<&str> = log.items.iter().filter_map(|item| if let Item::RunEnded { name, .. } = item { Some(name.as_str()) } else { None }).collect();
    assert_eq!(names, ["npm run dev", "make watch"], "both come after the turn's end, in the order they ended");
    let footer = log.items.iter().position(|item| matches!(item, Item::Footer { .. })).expect("the turn ended");
    assert!(log.items[footer + 1..].iter().all(|item| matches!(item, Item::RunEnded { .. })) && log.items.len() == footer + 3, "{:?}", log.items);
    assert!(log.held_ends.is_empty(), "nothing waits any more");
}

#[test]
fn an_end_that_comes_between_turns_is_a_row_at_once_and_so_does_one_while_the_work_is_that_of_no_turn() {
    let mut log = told(vec![Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]);
    log.apply(ended("npm run dev", 5));
    assert!(matches!(log.items.last(), Some(Item::RunEnded { .. })), "no turn is at work: it is a row");
    log.apply(Event::Reset);
    assert!(log.items.is_empty() && log.held_ends.is_empty(), "a Thread that begins again has none, held or not");
}

#[test]
fn an_end_that_waits_is_shown_when_the_program_ends_with_no_end_of_a_turn_to_wait_for() {
    let mut log = told(vec![
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: None, secs: 1 },
        ended("npm run dev", 5),
    ]);
    assert_eq!(log.items.len(), 1, "it waits while the turn is at work");
    log.apply(Event::Over);
    assert!(matches!(log.items.last(), Some(Item::RunEnded { name, .. }) if name == "npm run dev"), "the program is over and no turn will end: {:?}", log.items);
    assert!(log.held_ends.is_empty());
}
