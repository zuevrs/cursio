//! What a command printed that one event cannot hold is filed whole, and the window is told where right after the part that one event holds
//! (`chat::filed_output`, `Draw::Filed`): a long print has a file to open to, a short one has none.

use super::hostile::at_work;
use super::*;
use crate::chat::filed_output::{WINDOW, whole_of_file};

/// A call `c1` that began and ended with `count` lines printed, and what a window was told of it.
fn ran(talk: &mut Talk, count: usize) -> Vec<chat::Event> {
    let text: String = (0..count).map(|at| format!("line {at}\n")).collect();
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "cargo build", "kind": "execute", "status": "in_progress"}));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": text}}]}));
    talk.heard()
}

fn filed_of(told: &[chat::Event]) -> Vec<(String, String, usize)> {
    told.iter().filter_map(|event| if let chat::Event::Filed { id, name, lines } = event { Some((id.clone(), name.clone(), *lines)) } else { None }).collect()
}

#[test]
fn a_command_that_printed_more_than_one_event_holds_tells_where_all_of_it_is() {
    let mut talk = at_work();
    let told = ran(&mut talk, 5000);
    // The part that one event holds, and right after it the file that has every line.
    let at = told.iter().position(|event| matches!(event, chat::Event::Output { id, .. } if id == "c1")).expect("the part that one event holds");
    let Some(chat::Event::Filed { id, name, lines }) = told.get(at + 1) else { panic!("{told:?}") };
    assert_eq!((id.as_str(), *lines), ("c1", 5000));
    let whole = whole_of_file(name, *lines).expect("the file is there");
    assert_eq!(whole.len(), WINDOW);
    assert_eq!(whole.first(), Some(&chat::Detail::Output("line 0".into())));
    assert_eq!(whole.last(), Some(&chat::Detail::Output("line 4999".into())));
    // A window that comes later is told it too.
    talk.says(chat::Input::Resend);
    assert_eq!(filed_of(&talk.heard()), [("c1".to_string(), name.clone(), 5000)]);
}

#[test]
fn a_command_whose_print_one_event_holds_whole_has_no_file() {
    let mut talk = at_work();
    let told = ran(&mut talk, 100);
    assert!(told.iter().any(|event| matches!(event, chat::Event::Output { id, lines } if id == "c1" && lines.len() == 100)), "{told:?}");
    assert!(filed_of(&told).is_empty(), "{told:?}");
    // Nor does one that printed less than a card shows.
    let mut talk = at_work();
    assert!(filed_of(&ran(&mut talk, 5)).is_empty());
}
