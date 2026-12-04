//! The reply of a slash command in the colours that omp printed it in (`/context` draws a bar for each part of the window): the card is open of itself and draws the lines that the log
//! was told in colour with their runs, the others as they were. The words of the card are plain; what carries the colours to the log is `acp::tests::slash_reply`, and what a run is
//! is `escapes::colours`.

use super::*;
use crate::acp::Detail;
use crate::chat::How;
use crate::escapes::{Fg, Inked, Style};

fn blue() -> Style {
    Style { fg: Fg::Palette(75), ..Style::default() }
}

/// A Thread with one reply of `/context` of three lines, and what the log was told of the colours of them.
fn thread(inks: Vec<Inked>) -> Vec<Event> {
    let lines: Vec<Detail> = ["Context window: 200000 tokens (85% used)", "\u{2588}\u{2588} System prompt  1755 tokens", "Free  0 tokens"]
        .iter()
        .map(|words| Detail::Output((*words).to_string()))
        .collect();
    let mut said = vec![
        Event::User { text: "/context".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "s1".into(), title: "/context".into(), kind: crate::activity::SLASH.into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "s1".into(), title: "/context".into(), ok: true, details: lines, stopped: false },
    ];
    if !inks.is_empty() {
        said.push(Event::Ink { id: "s1".into(), lines: inks });
    }
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 0 });
    said
}

/// The names of the lines that the card of the reply draws in colour.
fn coloured_lines(cx: &mut TestAppContext, inks: Vec<Inked>) -> Vec<String> {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, thread(inks));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 560.0);
        let mut found: Vec<String> = boxes.keys().filter(|name| name.starts_with("chat-ink-")).map(|name| name.to_string()).collect();
        found.sort();
        found
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_bar_that_omp_drew_in_colour_is_drawn_in_it_and_the_other_lines_are_not(cx: &mut TestAppContext) {
    let table = vec![Inked { text: "\u{2588}\u{2588} System prompt  1755 tokens".to_string(), runs: vec![(0, "\u{2588}\u{2588}".len(), blue())] }];
    assert_eq!(coloured_lines(cx, table), ["chat-ink-1-1"], "the second line of the card, and no other");
}

#[gpui_kit::test]
fn a_reply_that_was_told_no_colours_draws_none(cx: &mut TestAppContext) {
    assert_eq!(coloured_lines(cx, Vec::new()), Vec::<String>::new());
}
