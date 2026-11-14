//! The empty Thread has nothing under its field, for every agent (fix394, his A801 after A754: «зачем нужны только там»). It had three starters there for an agent that
//! told no commands (`Explain this project`, `Review uncommitted changes`, `Fix failing tests`) and none for an agent that told some, so one empty Thread differed from
//! another by a rule of data. Now the room is the same for all: the row over the field, the field, and under it nothing, at every width and height of a pane. The window
//! of these tests is the Thread alone (no head over it), so the "pane" is the window and its foot is the window's.

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::Boxes;
use super::menus_and_slash::slash_window;
use super::*;

/// The widths that the room is walked at: a phone's, a middle pane's and a wide one's.
const WIDTHS: [f32; 3] = [320.0, 520.0, 900.0];
/// The heights, from a pane that has hardly the field to one that has all the room there is.
const HEIGHTS: [f32; 14] = [150.0, 180.0, 210.0, 240.0, 270.0, 300.0, 330.0, 360.0, 390.0, 420.0, 450.0, 500.0, 600.0, 700.0];

fn drawn(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// The empty Thread of an agent that is up in `/w` and has said `said`, drawn at every width and height of the walk: the boxes of what is named in it.
fn walk(cx: &mut TestAppContext, said: Vec<Event>) -> Vec<(f32, f32, Boxes)> {
    let mut events = vec![Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
    events.extend(said);
    let (_guard, handle, _terminal, _view) = slash_window(cx, events);
    cx.update_window(handle, |_, window, cx| {
        let mut seen = Vec::new();
        for width in WIDTHS {
            for height in HEIGHTS {
                seen.push((width, height, drawn(window, cx, width, height)));
            }
        }
        seen
    })
    .unwrap()
}

/// What an agent that told its commands says: the slash lists what it can be asked, which is what the starters were left out for.
fn told() -> Vec<Event> {
    vec![Event::Commands { items: vec![chat::Command { name: "compact".into(), about: "Free up room".into(), hint: None }] }]
}

/// The names of the Thread's own controls in `boxes`, for a message that says what was drawn.
fn names(boxes: &Boxes) -> Vec<&String> {
    boxes.keys().filter(|name| name.starts_with("chat-")).collect()
}

#[gpui_kit::test]
fn the_empty_thread_has_no_starters_at_any_size_and_is_the_same_for_an_agent_that_told_no_commands_and_one_that_told_some(cx: &mut TestAppContext) {
    let told_none = walk(cx, Vec::new());
    let told_some = walk(cx, told());
    for ((width, height, boxes), (_, _, other)) in told_none.iter().zip(&told_some) {
        // No starter under the field of either, however much room the pane has.
        for (who, seen) in [("told no commands", boxes), ("told its commands", other)] {
            assert!(!seen.keys().any(|name| name.starts_with("chat-state-starter")), "{width}x{height}, {who}: a starter is drawn: {:?}", names(seen));
        }
        // And the room is one room: the same controls in the same places, whatever the agent told.
        assert_eq!(boxes, other, "{width}x{height}: the empty Thread of an agent that told nothing is not the one of an agent that told its commands: {:?} against {:?}", names(boxes), names(other));
    }
    // The row over the field and the field are there where the pane has the room: the walk reads a room and not an empty window.
    for (width, height, boxes) in told_none.iter().filter(|(_, height, _)| *height >= 600.0) {
        for name in ["chat-field", "chat-state-room", "chat-new-folder", "chat-new-agent"] {
            assert!(boxes.contains_key(name), "{width}x{height}: {name} is drawn: {:?}", names(boxes));
        }
    }
}

/// What the engine says of a door that would not open or could not be reached: the one word that stays in the footer (`acp::engine::door`), as `thread_calm.rs` has it
/// for an agent that takes no tools.
fn no_tools() -> chat::Quiet {
    chat::Quiet {
        word: "No tools".into(),
        reason: "The address that this Thread gives the agent for Cursio's tools would not open, so it has none of them.".into(),
        what_to_do: "Open the Thread again.".into(),
        details: String::new(),
    }
}

#[gpui_kit::test]
fn a_door_that_failed_still_says_no_tools_in_the_empty_thread_and_an_open_one_says_nothing_there(cx: &mut TestAppContext) {
    // `Tools: LEVEL` was the footer's word for an open door (dsh's alone, the one agent that takes its tools at an address); it is not drawn for any agent now, and the Tools page
    // of Settings says which tools there are. The word of a door that did not open stays: that is a state that the person can mend.
    for (what, said, failed) in [("a door that did not open", vec![Event::Quiet { key: chat::QuietKey::Tools, quiet: Some(no_tools()) }], true), ("a door that is open", Vec::new(), false)] {
        let mut events = vec![Event::Hello { who: "dsh".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
        events.extend(said);
        let (_guard, handle, _terminal, _view) = slash_window(cx, events);
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn(window, cx, 900.0, 700.0);
            assert_eq!(boxes.contains_key("chat-footer-no-tools"), failed, "{what}: `No tools` is said exactly where the door failed: {:?}", names(&boxes));
            assert!(!boxes.contains_key("chat-footer-door"), "{what}: no `Tools: LEVEL` word: {:?}", names(&boxes));
            assert!(!boxes.keys().any(|name| name.starts_with("chat-state-starter")), "{what}: no starter under the field: {:?}", names(&boxes));
        })
        .unwrap();
    }
}
