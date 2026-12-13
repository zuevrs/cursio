//! What is kept of a command at work to be told again to a window that comes late (`Telling::keep_one`): the lines it has printed are told as they change, a hundred of them each time
//! (`command_tail.rs`), and a window takes the last telling as all there is, so the program keeps ONE telling for the call and not a copy of every change of it: a build that prints for an
//! hour would otherwise fill the budget of what is kept and push the conversation out of what a window that comes late is told.

use super::hostile::{at_work, thread_of};
use super::*;

fn print(count: usize) -> Value {
    let lines: Vec<String> = (1..=count).map(|n| format!("line {n}")).collect();
    json!([{"type": "content", "content": {"type": "text", "text": lines.join("\n")}}])
}

fn begins(talk: &mut Talk) {
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "cargo build", "kind": "execute", "status": "in_progress", "content": []}));
}

fn goes_on(talk: &mut Talk, count: usize) {
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "in_progress", "content": print(count)}));
}

/// What the program keeps of the call `c1`, in its order: when it began, what it printed, and when it ended.
fn kept_of_the_call(talk: &Talk) -> Vec<&'static str> {
    talk.engine
        .chat
        .kept
        .iter()
        .filter_map(|event| match event {
            chat::Event::ToolBegan { id, .. } if id == "c1" => Some("began"),
            chat::Event::Output { id, .. } if id == "c1" => Some("output"),
            chat::Event::ToolEnded { id, .. } if id == "c1" => Some("ended"),
            _ => None,
        })
        .collect()
}

/// What a window's log holds of the lines that the call `c1` has printed.
fn whole_of(log: &chat::ChatLog) -> Vec<chat::Detail> {
    log.items
        .iter()
        .find_map(|item| match item {
            chat::Item::Tool(tool) if tool.id == "c1" => Some(tool.whole.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

#[test]
fn a_command_at_work_is_kept_once_however_often_its_last_lines_changed() {
    let mut talk = at_work();
    let mut here = chat::ChatLog::default();
    begins(&mut talk);
    thread_of(&mut talk, &mut here);
    let mut sizes = Vec::new();
    for count in 1..=30 {
        goes_on(&mut talk, count);
        thread_of(&mut talk, &mut here);
        sizes.push(talk.engine.chat.size);
    }
    assert_eq!(kept_of_the_call(&talk), ["began", "output"], "thirty tellings of its lines are one in what is kept");
    // The telling that took the place of the one before it weighs what it has more: a line (80), and the count of what is kept is not the count of what was told.
    assert!(sizes.windows(2).all(|pair| pair[1] - pair[0] == 80), "{sizes:?}");
    // The window that was there has the last of them, and the window that comes late is told the same.
    assert_eq!(whole_of(&here).len(), 30);
    talk.says(chat::Input::Resend);
    let mut late = chat::ChatLog::default();
    for event in talk.heard() {
        late.apply(event);
    }
    assert_eq!(whole_of(&late), whole_of(&here));
}

#[test]
fn what_a_command_told_when_it_ended_is_kept_after_its_end_and_does_not_take_the_place_of_what_it_told_at_work() {
    let mut talk = at_work();
    let mut here = chat::ChatLog::default();
    begins(&mut talk);
    goes_on(&mut talk, 40);
    thread_of(&mut talk, &mut here);
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed", "content": print(100)}));
    thread_of(&mut talk, &mut here);
    assert_eq!(kept_of_the_call(&talk), ["began", "output", "ended", "output"], "the lines of the end come after the end, and are another telling");
    assert_eq!(whole_of(&here).len(), 100, "what the window that was there holds of the call that ended is what the end told");
    talk.says(chat::Input::Resend);
    let mut late = chat::ChatLog::default();
    for event in talk.heard() {
        late.apply(event);
    }
    assert_eq!(whole_of(&late), whole_of(&here));
}
