//! What a diagram's right-click line needs, without a window: the card notes the press that was on it and the row that opens the message's menu takes
//! the diagram's source for that press, once and only for it (a press that was not on a diagram gets no line), and the copy button and the line say
//! the same words for a diagram and are as they were for the other cards. The line as the menu draws it, and its press, are `window_tests/mermaid_copy.rs`.

use super::*;
use crate::chat_ui::visual::{Pressed, Visual, copy_source_words, note_press, take_press};

/// The source that a press gave back, if it gave one. Mended to the new fact (b3398): a press notes the drawing as well (none here: a figure is made by the card), and gives back both.
fn source_of(press: Option<Pressed>) -> Option<String> {
    press.map(|press| press.source)
}

const SOURCE: &str = "graph TD\n  A[Start] --> B{Done?}\n  B -->|yes| C[Ship]";

fn at(x: f32, y: f32) -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(px(x), px(y))
}

#[test]
fn a_press_that_was_on_a_diagram_gives_its_source_once() {
    note_press(at(10.0, 20.0), SOURCE, None);
    assert_eq!(source_of(take_press(at(10.0, 20.0))).as_deref(), Some(SOURCE));
    assert_eq!(source_of(take_press(at(10.0, 20.0))), None, "the source is taken once: a second ask has none");
}

#[test]
fn a_press_that_was_somewhere_else_gets_nothing_and_leaves_nothing_behind() {
    assert_eq!(source_of(take_press(at(0.0, 0.0))), None, "nothing was noted: a message that is not a diagram has no line");
    note_press(at(10.0, 20.0), SOURCE, None);
    assert_eq!(source_of(take_press(at(10.5, 20.0))), None, "another place is another press");
    assert_eq!(source_of(take_press(at(10.0, 20.0))), None, "and the ask that missed has cleared what was noted: no later menu has a line that is not its own");
}

#[test]
fn the_newest_press_is_the_one_that_is_kept() {
    note_press(at(1.0, 1.0), "graph LR\n  A --> B", None);
    note_press(at(2.0, 2.0), SOURCE, None);
    assert_eq!(source_of(take_press(at(2.0, 2.0))).as_deref(), Some(SOURCE));
    assert_eq!(source_of(take_press(at(1.0, 1.0))), None);
}

#[test]
fn the_source_that_is_given_back_is_whole_whatever_is_in_it() {
    let hostile = "graph TD\n  A[\"line one\r\nline two \u{1f980}\"] --> B\n\t%% a comment, with a tab and a trailing space \n";
    note_press(at(3.0, 4.0), hostile, None);
    assert_eq!(source_of(take_press(at(3.0, 4.0))).as_deref(), Some(hostile));
    note_press(at(3.0, 4.0), "", None);
    assert_eq!(source_of(take_press(at(3.0, 4.0))).as_deref(), Some(""), "an empty block is a press on a diagram all the same");
}

#[test]
fn the_button_and_the_line_name_a_diagram_s_source_and_the_other_cards_say_what_they_said() {
    assert_eq!(copy_source_words(Visual::Mermaid), "Copy Mermaid source");
    for kind in [Visual::Svg, Visual::Table, Visual::Plugin, Visual::Html] {
        assert_eq!(copy_source_words(kind), "Copy the source", "{kind:?}");
    }
}
