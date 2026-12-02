//! The code that a command ended with is not a word of its row (`rich::exit_code` is the rule, `tests/command_exit.rs` pins it as numbers): the box that the row opens to has it as a line of its
//! own under what the box scrolls, so that a print longer than the box shows keeps it in sight, and a command that printed nothing but a code opens to that one line.

use super::*;
use crate::chat::{Detail, How};

fn call(id: &str, title: &str, ok: bool, details: Vec<Detail>) -> [Event; 2] {
    [
        Event::ToolBegan { id: id.into(), title: title.into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: id.into(), title: title.into(), ok, details, stopped: false },
    ]
}

/// A turn of three commands: one that failed after a print of forty lines (item 1), one that printed nothing and ended with 1, as OpenCode words an `rg` that found nothing (2), and one that
/// went well (3).
fn turn() -> Vec<Event> {
    let mut printed: Vec<Detail> = (1..=40).map(|at| Detail::Output(format!("test case_{at} ... ok"))).collect();
    printed.push(Detail::Exit(101));
    let mut said = vec![Event::User { text: "check it".into(), queued: false, files: Vec::new() }, Event::Started];
    said.extend(call("c1", "Run cargo test --release", false, printed));
    said.extend(call("c2", "Run rg nothing src", true, vec![Detail::Exit(1)]));
    said.extend(call("c3", "Run ls src", true, vec![Detail::Output("lib.rs".into())]));
    said.push(Event::Said { text: "One of them failed.".into(), fresh: true });
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 3 });
    said
}

/// The window with the run open, at 860, drawn until the move of the run is over.
fn shut(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) -> Boxes {
    view.update(cx, |view, cx| {
        view.folds.insert(1, true);
        cx.notify();
    });
    drawn_at(window, cx, 860.0);
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    drawn_at(window, cx, 860.0)
}

/// A press on the row that a script knows by `name`, and the window drawn again once the move that it makes is over.
fn opened(window: &mut Window, cx: &mut App, name: &str) -> Boxes {
    click_on(window, cx, name);
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    for _ in 0..3 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

#[gpui_kit::test]
fn the_row_says_no_code_and_the_box_has_it_under_what_scrolls(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turn());
    cx.update_window(handle, |_, window, cx| {
        let rest = shut(window, cx, &view);
        for ix in 1..=3 {
            assert!(names_with(&rest, &format!("chat-line-chip-{ix}-")).is_empty(), "the row of the command {ix} has no word of a code: {:?}", names_with(&rest, "chat-line-"));
        }
        // The first opens to its print, which scrolls in the box, and under the box one line more: the code, inside the card.
        let open = opened(window, cx, "chat-tool-1");
        let (card, out) = (open["chat-shell-card-1"], open["chat-tool-out-1"]);
        assert!(out.3 <= 200.5, "the print of forty lines is held in a box of at most 200 points that scrolls: {out:?}");
        assert!(card.1 + card.3 >= out.1 + out.3 + 14.0, "a line stands under the box that scrolls, inside the card: card {card:?}, scroll {out:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_command_that_printed_nothing_but_a_code_opens_to_that_one_line(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turn());
    cx.update_window(handle, |_, window, cx| {
        shut(window, cx, &view);
        let open = opened(window, cx, "chat-tool-2");
        let card = open.get("chat-shell-card-2").copied().unwrap_or_else(|| panic!("the command that ended with 1 opens to a box: {:?}", names_with(&open, "chat-")));
        assert!(card.3 >= 14.0 && card.3 < 80.0, "and the box is the one line of its code: {card:?}");
        assert!(!open.contains_key("chat-tool-out-2"), "no box of lines that scrolls, it printed none: {:?}", names_with(&open, "chat-tool-"));
    })
    .unwrap();
}
