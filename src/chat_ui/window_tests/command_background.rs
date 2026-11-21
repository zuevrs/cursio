//! `Move to background` on the row of a command that is at work (b1699, `command_background.rs`): where the agent's steer moves the command that the turn waits for to the background
//! (Claude Code's adapter, which says in `initialize` that it takes a message into a turn), the row of the newest command that is at work has the action, in the line of the row and no
//! taller than it, and its press tells the agent one fixed sentence as the person's own message, told as a message that waits and then pressed `Send now`. No other agent, no agent that
//! would stop the turn for a steer, no command that ended and no older command at work has it. No agent runs: what the window tells it is read from `said_so`.

use super::*;
use crate::chat::Event;
use crate::vendors::VendorId;

type Seen = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

/// An agent that is ready and a turn that waits for a command: the person's message, the turn begun and the command's start (a call with no end is at work).
fn at_work(who: &str, takes_in_turn: bool, commands: &[&str]) -> Vec<Event> {
    let mut said = vec![Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
    if takes_in_turn {
        said.push(Event::TakesInTurn { can: true });
    }
    said.push(Event::User { text: "build it".into(), queued: false, files: Vec::new() });
    said.push(Event::Started);
    for (n, command) in commands.iter().enumerate() {
        said.push(Event::ToolBegan { id: format!("call-{n}"), title: format!("Run {command}"), kind: "execute".into(), parent: None, agent: None, args: None });
    }
    said
}

fn say(text: &str) -> chat::Input {
    chat::Input::Say { text: text.into(), files: Vec::new() }
}

/// The names of the actions that the window drew, at 860 points.
fn actions(cx: &mut TestAppContext, handle: AnyWindowHandle) -> (Vec<String>, Seen) {
    cx.update_window(handle, |_, window, cx| {
        let boxes: Seen = drawn_at(window, cx, 860.0);
        (names_with(&boxes, "chat-background-"), boxes)
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_command_at_work_of_claude_code_has_the_action_in_its_line_and_the_press_steers_with_the_fixed_sentence(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, _view) = chat_window(cx, true, at_work("Claude", true, &["cargo build --release"]));
    let (names, boxes) = actions(cx, handle);
    assert_eq!(names, ["chat-background-1"], "the one command at work has the action: {:?}", names_with(&boxes, "chat-"));
    let (row, action, object) = (boxes["chat-tool-1"], boxes["chat-background-1"], boxes["chat-line-object-1"]);
    assert!(row.3 <= 30.0, "the row is one line with it: {row:?}");
    // MENDED to the new fact (the zone of the rows, S13-02): the line of a row is `rich::TOOL_LINE`, which was 22 and is 24; the number is read now and not pasted.
    assert!(action.3 <= rich::TOOL_LINE + 0.5, "the action is no taller than the line of the row: {action:?}");
    assert!(action.0 >= object.0 + object.2 - 1.0 && action.0 + action.2 <= row.0 + row.2, "it stands after the words of the command and inside the row: row {row:?}, object {object:?}, action {action:?}");

    // At the width of a narrow pane the command is what gives way: the action is whole, in the line of the row, and the row is one line still.
    cx.update_window(handle, |_, window, cx| {
        let boxes: Seen = drawn_at(window, cx, 360.0);
        let (row, action) = (boxes["chat-tool-1"], boxes["chat-background-1"]);
        assert!(row.3 <= 30.0, "one line at 360 points: {row:?}");
        // The same mend as above: the height is the line of the row, read from `rich::TOOL_LINE` (it was 22.5 over 22).
        assert!(action.0 >= row.0 && action.0 + action.2 <= row.0 + row.2 + 0.5 && action.3 <= rich::TOOL_LINE + 0.5, "the action is whole and inside the row at 360 points: row {row:?}, action {action:?}");
    })
    .unwrap();

    forget_told();
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-background-1")).unwrap();
    assert_eq!(
        said_so(),
        vec![say(crate::chat_ui::command_background::BACKGROUND_WORDS), chat::Input::SendNow { at: 0, text: crate::chat_ui::command_background::BACKGROUND_WORDS.into() }],
        "told as a message that waits, then sent now at its place in the strip: the steer that moves the command"
    );

    // The message is in the strip once the agent's program has heard it: the action is gone, and a second press tells nothing.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::User { text: crate::chat_ui::command_background::BACKGROUND_WORDS.into(), queued: true, files: Vec::new() }], cx))
    });
    let (names, _) = actions(cx, handle);
    assert!(names.is_empty(), "the command was asked once, and the row does not offer it again: {names:?}");
}

#[gpui_kit::test]
fn an_agent_whose_steer_does_not_move_the_command_has_no_action_and_nor_has_one_that_would_stop_the_turn(cx: &mut TestAppContext) {
    // Codex, omp and OpenCode take a message into a turn, and their cards do not say that it moves a running command; Claude Code's adapter that has not said that it takes one in would
    // stop the turn for the sentence, which a press on a row never does.
    for (who, takes) in [("Codex", false), ("omp", false), ("OpenCode", true), ("Claude", false)] {
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, at_work(who, takes, &["cargo build --release"]));
        let (names, boxes) = actions(cx, handle);
        assert!(names.is_empty(), "{who} (takes in turn: {takes}) has no action: {names:?}, rows {:?}", names_with(&boxes, "chat-tool-"));
        assert!(boxes.contains_key("chat-tool-1"), "the command is drawn all the same, a row of its own: {:?}", names_with(&boxes, "chat-"));
    }
}

#[gpui_kit::test]
fn only_the_newest_command_at_work_has_the_action_and_a_command_that_ended_has_none(cx: &mut TestAppContext) {
    // Two commands at work: the action is on the newest, and the press moves what the turn waits for, which is one thing.
    let (_guard, handle, terminal, _view) = chat_window(cx, true, at_work("Claude", true, &["sleep 60", "cargo build --release"]));
    let (names, boxes) = actions(cx, handle);
    assert_eq!(names, ["chat-background-2"], "the newer of the two commands: {:?}", names_with(&boxes, "chat-"));
    // The newer one ends: the older is the newest at work and has it now.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::ToolEnded { id: "call-1".into(), title: "Run cargo build --release".into(), ok: true, details: Vec::new(), stopped: false }], cx)
        })
    });
    let (names, _) = actions(cx, handle);
    assert_eq!(names, ["chat-background-1"], "the older one that still runs");
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::ToolEnded { id: "call-0".into(), title: "Run sleep 60".into(), ok: true, details: Vec::new(), stopped: false }], cx)
        })
    });
    let (names, _) = actions(cx, handle);
    assert!(names.is_empty(), "no command at work, no action: {names:?}");
}

#[gpui_kit::test]
fn a_press_on_a_row_that_no_longer_offers_the_action_tells_the_agent_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work("Codex", false, &["cargo build --release"]));
    forget_told();
    let told = cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.move_to_background(1, cx))).unwrap();
    assert!(!told && said_so().is_empty(), "an agent whose steer moves nothing is told nothing by the press: {:?}", said_so());
}

#[test]
fn only_the_card_of_claude_code_says_that_its_steer_moves_a_command() {
    for id in VendorId::ALL {
        assert_eq!(id.spec().acp_quirks.steer_moves_command_to_background(), id == VendorId::Claude, "{}", id.spec().key);
    }
}
