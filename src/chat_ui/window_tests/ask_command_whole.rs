//! A command that a person is asked to allow is whole in the card (`b223`): the block of its lines goes on in the next line where a line does
//! not fit, and never ends in an ellipsis; the question names all of it and has the rest of it one press away (`more`) where it is longer than
//! three lines of the head; and a short command has the block it always had, to the point.

use super::*;
use crate::design::MD;

/// A command of more than 400 letters on one line.
fn long_command() -> String {
    let command = format!("cd /Users/someone/Projects/a-project && {}", "cargo test --release --package cursio --lib ".repeat(10));
    command.trim_end().to_string()
}

/// A chain that does not fit a card of 360 points and is of three commands: it is never taken apart, and never cut.
const CHAIN: &str = "cd /work/folder && cargo build --release && cargo test --release && echo done";

/// What the agent says when it asks leave to run `command`, titled by the command as an agent in a Thread titles it.
fn asking_to_run(command: &str) -> Vec<Event> {
    let mut said = vec![Event::User { text: "run it".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }];
    said.extend(permission(1, command, "execute", vec![Detail::Output(format!("$ {command}"))]));
    said
}

/// A window that is at work, with the card of the permission over its field.
fn asked(cx: &mut TestAppContext, command: &str) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, _terminal, view) = chat_window(cx, true, asking_to_run(command));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.ask_sync(window, cx))).unwrap();
    (guard, handle, view)
}

/// How many lines of the block's own height a block of this height is: it has `SM` over its lines and under them, and each line is `CODE` of 1.45.
fn lines_in(block: f32) -> f32 {
    (block - 2.0 * crate::design::SM) / (CODE * 1.45)
}

/// The least lines that `letters` letters need in a block this wide, whatever the font: the block's text has its sides' padding, the mark's
/// column and the gap beside it less than the block, and no font that a mono block is set in has a letter narrower than half its size.
fn least_lines(letters: usize, block_width: f32) -> usize {
    let room = block_width - 2.0 * MD - MD - crate::design::SM;
    (letters as f32 * CODE * 0.5 / room).ceil() as usize
}

#[gpui_kit::test]
fn a_command_that_does_not_fit_the_card_goes_on_in_the_next_line_and_is_not_cut(cx: &mut TestAppContext) {
    for command in [long_command(), CHAIN.to_string()] {
        let (_guard, handle, _view) = asked(cx, &command);
        for width in [860.0f32, 520.0, 360.0] {
            let block = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, width)).unwrap()["chat-ask-1-code"];
            let (lines, least) = (lines_in(block.3), least_lines(command.chars().count() + 2, block.2));
            if width <= 360.0 || command.chars().count() > 300 {
                assert!(least >= 2, "a command of {} letters does not fit one line of {width} points: {least}", command.chars().count());
            }
            assert!(lines + 0.5 >= least as f32, "{} letters at {width} points need {least} lines at the least and the block has {lines}: {block:?}", command.chars().count());
        }
        // The next window is of its own: this one only lent its conversation.
        cx.update_window(handle, |_, window, _| window.remove_window()).unwrap();
    }
}

#[gpui_kit::test]
fn a_short_command_has_the_block_it_always_had_at_every_width(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = asked(cx, "cargo test --release");
    for width in [860.0f32, 520.0, 360.0] {
        let block = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, width)).unwrap()["chat-ask-1-code"];
        let one = 2.0 * crate::design::SM + CODE * 1.45;
        assert!((block.3 - one).abs() < 0.5, "the block of a short command is one line, {one} points, at {width} points and is {}", block.3);
    }
}

#[gpui_kit::test]
fn the_question_of_a_long_command_has_the_rest_of_it_one_press_away(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = asked(cx, &long_command());
    let (cut, whole) = cx
        .update_window(handle, |_, window, cx| {
            let boxes = drawn_at(window, cx, 860.0);
            assert!(boxes.contains_key("chat-ask-1-more"), "a question of more than three lines has `more`: {:?}", boxes.keys().collect::<Vec<_>>());
            let cut = boxes["chat-ask-1"].3;
            click_on(window, cx, "chat-ask-1-more");
            (cut, drawn_again(window, cx)["chat-ask-1"].3)
        })
        .unwrap();
    assert!(whole > cut + 10.0, "one press on `more` gives the head the rest of the question: {cut} points high and then {whole}");
}

/// How tall the `Skipped` line is that a refused permission for `command` leaves in a Thread of `width` points.
fn skipped_height(cx: &mut TestAppContext, command: &str, width: f32) -> f32 {
    let said = vec![
        Event::User { text: "do it".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "call-2".into(), title: format!("Run {command}"), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::Ask {
            id: 2,
            what: AskKind::Permission,
            title: format!("Run {command}"),
            details: vec![Detail::Output(format!("$ {command}"))],
            offers: vec!["Allow once".into(), "Reject".into()],
            shape: chat::Shape::default(),
        },
        Event::Answered { id: 2, label: Some("Reject".into()), ok: false },
        Event::ToolEnded { id: "call-2".into(), title: command.into(), ok: false, details: vec![Detail::Output("rejected".into())], stopped: false },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    let boxes = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, width)).unwrap();
    let height = boxes["chat-answered-2"].3;
    cx.update_window(handle, |_, window, _| window.remove_window()).unwrap();
    height
}

#[gpui_kit::test]
fn a_refused_long_command_is_left_in_the_thread_whole_and_a_short_one_is_one_line(cx: &mut TestAppContext) {
    let short = skipped_height(cx, "rm -rf dist", 360.0);
    let long = skipped_height(cx, &long_command(), 360.0);
    assert!(
        long > short * 2.0,
        "{} letters wrap in a column of 360 points and do not end in an ellipsis: one line is {short} points and this is {long}",
        long_command().len()
    );
    // At rest the line is what it was: one line high at any width.
    assert_eq!(skipped_height(cx, "rm -rf dist", 900.0), short);
}

/// A command of 40 letters and `repeats` times 21: its question is a few letters longer.
fn command_of(repeats: usize) -> String {
    let command = format!("cd /Users/someone/Projects/a-project && {}", "cargo test --release ".repeat(repeats));
    command.trim_end().to_string()
}

#[gpui_kit::test]
fn what_the_width_of_the_card_would_hide_of_a_question_has_a_press_at_every_width(cx: &mut TestAppContext) {
    // 215 letters are four lines in a card of 360 points and two in one of 860: a clamp of three lines hid the end of it with no word, and the
    // old rule for `more` (240 letters) did not ask for the press. A permission's head is cut by letters, so the press is there at any width;
    // and what is all of it in the head (110 letters) has no press that gives nothing, at any width.
    for (command, has_press) in [(command_of(8), true), (command_of(3), false)] {
        let (_guard, handle, _view) = asked(cx, &command);
        for width in [860.0f32, 520.0, 360.0] {
            let boxes = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, width)).unwrap();
            assert_eq!(
                boxes.contains_key("chat-ask-1-more"),
                has_press,
                "{} letters of command and `more` at {width} points: {:?}",
                command.len(),
                boxes.keys().collect::<Vec<_>>()
            );
        }
        // The next window is of its own: this one only lent its conversation.
        cx.update_window(handle, |_, window, _| window.remove_window()).unwrap();
    }
}
