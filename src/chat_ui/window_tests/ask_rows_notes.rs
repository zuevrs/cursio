//! The rows of a card whose list scrolls keep the height of what they say (the audit `night_ask_cards_all_agents`). A list of more rows than the card
//! shows is a box of a height of its own, and a row of it that is shrunk to fit (as the children of a flex column are) draws the line that says what
//! it is over the label of the row under it: sixty choices that each have a line of words could not be read.

use super::*;
use crate::chat_ui::ask_card::ROW_HEIGHT;

fn asked_with_notes(offers: usize) -> Vec<Event> {
    vec![
        Event::User { text: "choose".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
        Event::Ask {
            id: 22,
            what: AskKind::Question,
            title: "Which one?".into(),
            details: vec![],
            offers: (0..offers).map(|at| format!("Choice {at}")).collect(),
            shape: chat::Shape { notes: (0..offers).map(|at| format!("About choice {at}")).collect(), ..chat::Shape::default() },
        },
    ]
}

#[gpui_kit::test]
fn a_row_with_a_line_of_words_under_its_label_is_as_tall_as_both_in_a_list_that_scrolls_as_in_one_that_does_not(cx: &mut TestAppContext) {
    for offers in [3usize, 12, 60] {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, asked_with_notes(offers));
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let boxes = drawn_at(window, cx, 900.0);
            let (first, second) = (boxes["chat-ask-22-0"], boxes["chat-ask-22-1"]);
            assert!(first.3 > ROW_HEIGHT + 8.0, "{offers} rows: a row with a line under its label is taller than a row of one line: {first:?}");
            assert!(second.1 + 0.5 >= first.1 + first.3, "{offers} rows: the next row begins where this one ends: {first:?}, then {second:?}");
        })
        .unwrap();
        // The next window is of its own: this one only lent its conversation.
        cx.update_window(handle, |_, window, _| window.remove_window()).unwrap();
    }
}
