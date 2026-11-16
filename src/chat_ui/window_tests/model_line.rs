//! The line that says the model changed (b2076) as a window writes and draws it: a model that the agent changes by itself is a warm line, `Model fallback`, with `Dismiss`,
//! whether a turn runs or not; an effort that it moves is a quiet line between two hairlines; what the person picks is NOT said here (the pick leaves its own note, `Model set to
//! ...`, `chat/setting_notes.rs`), and the start, a switch of agent and a change before anything was said leave none. The rules of what is a change are in `model_change.rs`.
//! No agent runs: the Thread is told what an agent would tell.

use super::*;
use crate::chat::{Choose, Event, Input, Setting};
use std::collections::BTreeMap;
use std::time::Duration;

type Seen = BTreeMap<String, (f32, f32, f32, f32)>;

/// What an agent tells of its settings when its model is `current`, of `one`, `two` and `three` (`Model One` ...).
fn model_is(current: &str) -> Event {
    let name = |value: &str| format!("Model {}", value[..1].to_uppercase() + &value[1..]);
    Event::Settings {
        items: vec![Setting {
            id: "model".into(),
            name: "Model".into(),
            category: "model".into(),
            current: current.into(),
            choices: ["one", "two", "three"].into_iter().map(|value| Choose { value: value.into(), name: name(value), note: String::new(), group: String::new() }).collect(),
            note: String::new(),
        }],
    }
}

/// A conversation that has had its first turn, with the model `current`: the rows 0, 1 and 2.
fn after_a_turn(current: &str) -> Vec<Event> {
    vec![
        model_is(current),
        Event::User { text: "foot offers".into(), queued: false, files: Vec::new() },
        Event::Said { text: "I read the three files.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, told: Vec<Event>) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
}

/// The window looks at the Thread, as it does when the agent first speaks, and the seconds in which the agent settles pass.
fn settled(cx: &mut TestAppContext, view: &Entity<ChatView>) {
    cx.update(|cx| view.update(cx, |view, cx| view.sync(cx)));
    crate::widgets::advance_clock(Duration::from_secs(10));
}

/// The person picks a model in the first menu (the window asks the agent), and the agent says that it did.
fn picks(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, value: &str) {
    cx.update(|cx| view.update(cx, |view, cx| view.tell(&Input::Set { id: "model".into(), value: value.into() }, cx)));
    hear(cx, terminal, view, vec![model_is(value)]);
}

/// The person sends a message, and the agent takes it up.
fn says(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, words: &str) {
    cx.update(|cx| view.update(cx, |view, cx| view.tell(&Input::Say { text: words.into(), files: Vec::new() }, cx)));
    hear(cx, terminal, view, vec![Event::User { text: words.into(), queued: false, files: Vec::new() }]);
}

/// The notes that say a change, in the order that the Thread holds them, with their rows.
fn lines(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<(usize, String)> {
    cx.update(|cx| {
        let log = terminal.read(cx).chat().expect("a Thread");
        log.items
            .iter()
            .enumerate()
            .filter_map(|(ix, item)| match item {
                Item::Note { text, bad: false } if text.contains('\u{2192}') => Some((ix, text.clone())),
                _ => None,
            })
            .collect()
    })
}

fn redrawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Seen {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |_, cx| cx.notify());
        drawn_boxes(window, cx)
    })
    .expect("the window is open")
}

/// What the person picks is said by the note of the pick and not here: the agent's telling it back is no fallback, however long after the start it comes, and the next
/// message has no line over it.
#[gpui_kit::test]
fn a_model_that_the_person_picks_leaves_no_line_of_this_kind(cx: &mut TestAppContext) {
    let (_guard, _handle, terminal, view) = chat_window(cx, true, after_a_turn("one"));
    settled(cx, &view);
    picks(cx, &terminal, &view, "two");
    assert!(lines(cx, &terminal).is_empty(), "the pick is told by its own note: {:?}", lines(cx, &terminal));
    says(cx, &terminal, &view, "now change the parser");
    picks(cx, &terminal, &view, "three");
    picks(cx, &terminal, &view, "one");
    says(cx, &terminal, &view, "and the lexer");
    assert!(lines(cx, &terminal).is_empty(), "two picks and a pick that went back: {:?}", lines(cx, &terminal));
    assert!(!cx.update(|cx| terminal.read(cx).chat().expect("a Thread").items.iter().any(|item| matches!(item, Item::Note { text, .. } if text.starts_with("Model fallback")))), "no fallback");
}

/// A model that the agent changes by itself between two turns is the warm line too, at once, with the message that comes after it below: the Thread says what the next
/// answer is given by before the person writes it.
#[gpui_kit::test]
fn a_model_that_the_agent_changes_between_two_turns_is_the_warm_line_over_the_next_message(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, after_a_turn("one"));
    settled(cx, &view);
    hear(cx, &terminal, &view, vec![model_is("two")]);
    let said = lines(cx, &terminal);
    assert_eq!(said, [(3, "Model fallback \u{b7} Model One \u{2192} Model Two".to_string())], "one line, at the end of the Thread");
    says(cx, &terminal, &view, "now change the parser");
    let boxes = redrawn(cx, handle, &view);
    let (words, dismiss, message) = (boxes["chat-note-3"], boxes["chat-model-dismiss-3"], boxes["msg-box-4"]);
    assert!(words.1 + words.3 <= message.1 + 0.5, "over the message: {words:?} {message:?}");
    assert!(dismiss.0 >= words.0 + words.2 - 0.5, "`Dismiss` is at the end of the line: {words:?} {dismiss:?}");
    hear(cx, &terminal, &view, vec![model_is("two")]);
    assert_eq!(lines(cx, &terminal), said, "told once: the same look says nothing more");
}

/// An effort that the agent moves is a quiet line between two hairlines, in the middle of the column, with nothing to dismiss: it is no warning.
#[gpui_kit::test]
fn an_effort_that_the_agent_moves_is_a_quiet_line_between_two_hairlines(cx: &mut TestAppContext) {
    let effort_is = |effort: &str| Event::Settings {
        items: vec![
            Setting {
                id: "effort".into(),
                name: "Thinking".into(),
                category: "thought_level".into(),
                current: effort.into(),
                choices: [("medium", "Medium"), ("high", "High")].into_iter().map(|(value, name)| Choose { value: value.into(), name: name.into(), note: String::new(), group: String::new() }).collect(),
                note: String::new(),
            },
        ],
    };
    let mut told = after_a_turn("one");
    told.push(effort_is("medium"));
    let (_guard, handle, terminal, view) = chat_window(cx, true, told);
    settled(cx, &view);
    hear(cx, &terminal, &view, vec![effort_is("high")]);
    assert_eq!(lines(cx, &terminal), [(3, "Thinking: Medium \u{2192} High".to_string())]);
    let boxes = redrawn(cx, handle, &view);
    let (words, left, right) = (boxes["chat-note-3"], boxes["chat-model-rule-3-left"], boxes["chat-model-rule-3-right"]);
    assert!(words.3 <= 20.0, "one line high: {words:?}");
    assert!(left.0 + left.2 <= words.0 + 0.5 && right.0 >= words.0 + words.2 - 0.5, "the words stand between the hairlines: {left:?} {words:?} {right:?}");
    assert!((left.3 - 1.0).abs() <= 0.5 && (right.3 - 1.0).abs() <= 0.5, "the hairlines are one point: {left:?} {right:?}");
    assert!((words.0 + words.2 / 2.0 - 430.0).abs() <= 40.0, "in the middle of the column of a pane of 860 points: {words:?}");
    assert!(!boxes.contains_key("chat-model-dismiss-3"), "nothing to dismiss in a quiet line");
}

/// A model that the agent changes while a turn runs, and that nobody picked, is a warm line at once, with the words `Model fallback`; `Dismiss` makes it quiet.
#[gpui_kit::test]
fn a_model_that_the_agent_changes_while_it_works_is_a_warm_line_and_dismiss_makes_it_quiet(cx: &mut TestAppContext) {
    let at_work = vec![
        model_is("one"),
        Event::User { text: "foot offers".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: None, secs: 3 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work);
    settled(cx, &view);
    hear(cx, &terminal, &view, vec![model_is("two")]);
    let said = lines(cx, &terminal);
    assert_eq!(said, [(1, "Model fallback \u{b7} Model One \u{2192} Model Two".to_string())], "at once, while the answer is being written");

    let warm = redrawn(cx, handle, &view);
    let (words, dismiss) = (warm["chat-note-1"], warm["chat-model-dismiss-1"]);
    assert!(words.3 <= 20.0, "one line high at 860 points: {words:?}");
    assert!(dismiss.0 >= words.0 + words.2 - 0.5 && dismiss.0 + dismiss.2 <= 860.0 + 0.5, "`Dismiss` is at the end of the line: {words:?} {dismiss:?}");
    assert!(!warm.contains_key("chat-model-rule-1-left"), "a warning has no hairlines");

    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-model-dismiss-1")).unwrap();
    let quiet = redrawn(cx, handle, &view);
    assert!(!quiet.contains_key("chat-model-dismiss-1"), "dismissed: {:?}", quiet.keys().collect::<Vec<_>>());
    assert!(quiet.contains_key("chat-model-rule-1-left") && quiet.contains_key("chat-note-1"), "the line stays, quiet, with the same words");
    assert_eq!(lines(cx, &terminal), said, "and the Thread still says the same");
}

/// A model that changes in the empty Thread, before anything was said, leaves no line: there is nothing that it is a change to.
#[gpui_kit::test]
fn a_change_before_the_first_message_leaves_no_line(cx: &mut TestAppContext) {
    let (_guard, _handle, terminal, view) = chat_window(cx, true, vec![model_is("one")]);
    settled(cx, &view);
    hear(cx, &terminal, &view, vec![model_is("two")]);
    says(cx, &terminal, &view, "hello");
    assert!(lines(cx, &terminal).is_empty(), "nothing was said before: {:?}", lines(cx, &terminal));
}

/// What the agent does with its model in the first seconds after it came up, with no pick, is its settling and not a change.
#[gpui_kit::test]
fn the_agents_own_settling_in_the_first_seconds_leaves_no_line(cx: &mut TestAppContext) {
    let (_guard, _handle, terminal, view) = chat_window(cx, true, after_a_turn("one"));
    cx.update(|cx| view.update(cx, |view, cx| view.sync(cx)));
    hear(cx, &terminal, &view, vec![model_is("two")]);
    says(cx, &terminal, &view, "go on");
    assert!(lines(cx, &terminal).is_empty(), "inside the settling, the agent's own: {:?}", lines(cx, &terminal));
}
