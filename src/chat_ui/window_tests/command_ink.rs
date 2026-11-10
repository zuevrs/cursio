//! A command's output in the colours that it printed (`build227`, L5): the card of a command that is open draws the lines that the agent said in colour with their runs, and the
//! others as they were. The colours are told beside the words (`Event::Ink`); the words of the card are plain. A line that is drawn with colours is named `chat-ink-ROW-N`.

use super::*;
use crate::acp::Detail;
use crate::chat::How;
use crate::escapes::{Fg, Inked, Style};

fn red() -> Style {
    Style { fg: Fg::Ansi(1), ..Style::default() }
}

/// A Thread with one command that printed three lines, and what the log was told of the colours of them.
fn thread(inks: Vec<Inked>) -> Vec<Event> {
    let lines: Vec<Detail> = ["plain words", "ok red words", "more plain words"].iter().map(|words| Detail::Output((*words).to_string())).collect();
    let mut said = vec![
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "c1".into(), title: "cargo test".into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "c1".into(), title: "cargo test".into(), ok: true, details: lines, stopped: false },
    ];
    if !inks.is_empty() {
        said.push(Event::Ink { id: "c1".into(), lines: inks });
    }
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 3 });
    said
}

/// The names of the lines that the card of the command draws in colour, with its row open or shut.
fn coloured_lines(cx: &mut TestAppContext, inks: Vec<Inked>, open: bool) -> Vec<String> {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread(inks));
    cx.update_window(handle, |_, window, cx| {
        if open {
            view.update(cx, |view, cx| view.toggle("tool-1", 1, cx));
        }
        let boxes = drawn_at(window, cx, 560.0);
        let mut found: Vec<String> = boxes.keys().filter(|name| name.starts_with("chat-ink-")).map(|name| name.to_string()).collect();
        found.sort();
        found
    })
    .unwrap()
}

#[gpui_kit::test]
fn a_line_that_was_said_in_colour_is_drawn_in_it_and_the_others_are_not(cx: &mut TestAppContext) {
    let table = vec![Inked { text: "ok red words".to_string(), runs: vec![(3, 6, red())] }];
    assert_eq!(coloured_lines(cx, table, true), ["chat-ink-1-1"], "the second line of the card, and no other");
}

#[gpui_kit::test]
fn a_card_that_was_told_no_colours_draws_none(cx: &mut TestAppContext) {
    assert_eq!(coloured_lines(cx, Vec::new(), true), Vec::<String>::new());
}

#[gpui_kit::test]
fn a_line_of_the_table_that_the_card_does_not_say_is_not_drawn(cx: &mut TestAppContext) {
    let table = vec![Inked { text: "not a line of the card".to_string(), runs: vec![(0, 3, red())] }];
    assert_eq!(coloured_lines(cx, table, true), Vec::<String>::new());
}

#[gpui_kit::test]
fn the_card_that_is_shut_draws_no_colour(cx: &mut TestAppContext) {
    let table = vec![Inked { text: "ok red words".to_string(), runs: vec![(3, 6, red())] }];
    assert_eq!(coloured_lines(cx, table, false), Vec::<String>::new(), "a shut row is one line, and what it printed is behind its press");
}

#[gpui_kit::test]
fn a_table_that_points_out_of_its_line_is_drawn_without_a_fault(cx: &mut TestAppContext) {
    // Runs past the end, backwards and in the middle of a letter come from a server that is not this build: the card is drawn, the line is named, and nothing breaks.
    let table = vec![Inked { text: "ok red words".to_string(), runs: vec![(0, 99, red()), (5, 2, red()), (50, 60, red())] }];
    assert_eq!(coloured_lines(cx, table, true), ["chat-ink-1-1"]);
}
