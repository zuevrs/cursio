//! The question of a helper that asks stands in at most three lines of its row, whatever it is made of (`fix159` t2, after b562, the card that sticks to the top
//! of the Thread). The question is the agent's own words, and gpui's `line_clamp(n)` counts only the lines that a WRAP makes and never the lines that a `\n` ends
//! (`text_system.rs`, `shape_text`), so a question that is a list of forty short lines had no wrap to count and stayed forty lines, in a row of the bar over the
//! field. The family bar has its own height rule, `QUESTION_LINES` of `SUB_LINE`, which the question is cut to before it is laid out and held to by its box.

use super::family_bar::QUESTION_LINES;
use super::*;
use crate::design::card as anatomy;
use crate::family::{Bar, Kin};
use crate::rail::Look;
use std::collections::BTreeMap;
use std::rc::Rc;

type Boxes = BTreeMap<String, (f32, f32, f32, f32)>;

/// A helper (pane 4) that asks, with `said` for its question and nothing to press: the row has the question and the well to answer in.
fn asking(said: &str) -> Kin {
    Kin { pane: 4, name: "reviewer".into(), look: Look::Waiting, said: Some(said.into()), offers: None, how: None, mark: None, held: None }
}

/// The window, with the pane `width` wide and told this bar, drawn three times so that what is laid out has settled.
fn drawn(cx: &mut TestAppContext, bar: Bar, width: f32) -> Boxes {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(700.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        view.update(cx, |view, cx| {
            view.set_family_source(Rc::new(move |_| bar.clone()));
            cx.notify();
        });
        // The question stands in the card that the chip `Agents` of the row over the field opens (build125), so the card is opened first.
        frames_with_card(window, cx, &view, "chat-foot-chip-agents")
    })
    .unwrap()
}

#[gpui_kit::test]
fn a_question_of_forty_short_lines_stands_in_three_lines_of_its_row(cx: &mut TestAppContext) {
    let most = QUESTION_LINES as f32 * anatomy::SUB_LINE;
    for width in [900.0, 320.0] {
        let boxes = drawn(cx, Bar::new(vec![asking(&a_message_of_lines(40))], None), width);
        let question = boxes.get("chat-family-question-4").copied().unwrap_or_else(|| panic!("the question is drawn ({width} wide): {:?}", boxes.keys().collect::<Vec<_>>()));
        assert!(question.3 <= most + 0.5, "{width} wide: three lines of {} are {most}, and the question is {} high", anatomy::SUB_LINE, question.3);
        assert!(question.3 >= most - 0.5, "{width} wide: and it is as high as its three lines, as there is more under them: {question:?}");
        let row = boxes["chat-family-row-4"];
        assert!(row.3 < 200.0, "{width} wide: and the row of the helper is not a column of forty lines: {row:?}");
    }
}

#[gpui_kit::test]
fn a_question_of_one_two_and_three_lines_is_as_high_as_its_lines_and_four_are_three(cx: &mut TestAppContext) {
    for (lines, shown) in [(1, 1), (2, 2), (3, 3), (4, 3), (5, 3)] {
        let boxes = drawn(cx, Bar::new(vec![asking(&a_message_of_lines(lines))], None), 900.0);
        let question = boxes["chat-family-question-4"];
        let high = shown as f32 * anatomy::SUB_LINE;
        assert!((question.3 - high).abs() <= 0.5, "{lines} lines show {shown} of them, {high} high: {question:?}");
    }
}

#[gpui_kit::test]
fn a_question_with_blank_lines_and_carriage_returns_is_held_to_the_same_three_lines(cx: &mut TestAppContext) {
    let most = QUESTION_LINES as f32 * anatomy::SUB_LINE;
    for (what, said) in [
        ("blank lines", "Do you want me to go on?\n\n\n\n\n\n\n\nYes or no".to_string()),
        ("carriage returns", (1..=40).map(|at| format!("step {at}")).collect::<Vec<_>>().join("\r\n")),
        ("lines of spaces", "first\n   \n   \n   \n   \nlast".to_string()),
    ] {
        let boxes = drawn(cx, Bar::new(vec![asking(&said)], None), 900.0);
        let question = boxes["chat-family-question-4"];
        assert!(question.3 <= most + 0.5, "{what}: the question is {} high and three lines are {most}", question.3);
    }
}
