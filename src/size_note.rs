//! The note of a pane that another window holds at another size (build108, t4; the hunt line b492, after Rex's `Another client resized this
//! terminal to ...`). A pane has one size; two windows of two sizes cannot both have a pane that fits. The one that asked last has it (see
//! `server_sizes.rs`), and the other draws the pane as it is: the program's lines stay at the width the program has, and this one line, over the
//! foot of the text at the left, says why the pane does not fill the window and gives the way to take it: a press makes this window's size the
//! pane's (`Terminal::take_size`), and the other window is told in its turn.
//!
//! What it says (`words`), when it is there (`shows`) and where it stands (`EDGE`) are data, pinned below. It lies over the text and takes no room
//! from it, the way the button that brings back the live screen does (`jump_button`); it is quiet (the floating tone, the dim text), and it has no
//! key of its own: a pane's keys are the program's.

use crate::design::{self, Surface as _};
use crate::probe;
use crate::theme::Theme;
use gpui_kit::{
    AnyElement, App, InteractiveElement, IntoElement as _, MouseButton, MouseDownEvent, ParentElement, SharedString, Styled,
    Window, div, px, relative,
};

/// What the note is called to a script (`ctl pane-size-note`) and to the tests.
pub const NAME: &str = "pane-size-note";

/// How far from the left edge and from the foot of the text it stands.
pub const EDGE: f32 = 12.0;

/// The least width of a pane that has it: in a narrower one the words would be most of the pane.
pub const NARROWEST: f32 = 200.0;

/// From this width the note says all of it; below, the short form.
pub const WIDE: f32 = 520.0;

/// The size of its words.
pub const TEXT_SIZE: f32 = 11.0;

/// Whether the pane has the note: it is at least `NARROWEST` points wide. (A pane that is not held has none: the view asks `Terminal::ceded`.)
pub fn shows(width: f32) -> bool {
    width >= NARROWEST
}

/// What it says of a pane held at `columns` by `rows`: who did it, what the size is, and what a press does.
pub fn words(held: (u16, u16), width: f32) -> String {
    let (columns, rows) = held;
    if width >= WIDE {
        tr_f!("Another window resized this pane to {columns} \u{d7} {rows}. Use this window's size", columns = columns, rows = rows)
    } else {
        tr_f!("Another window set {columns} \u{d7} {rows}. Use mine", columns = columns, rows = rows)
    }
}

/// What the note is made of: a frame of step 1 with the small corner (`design::POP.small()`: 12 across and `HALF` above and below its one line, the one ring and the tight
/// shadow). It had 9 and 4 (build168, s8).
fn frame(theme: &Theme) -> gpui_kit::Div {
    div().elevated(theme, design::POP.small())
}

/// The note, to be a child of the pane's view (which is `relative`). `on_press` is what a press on it does; it takes the press for itself, so
/// that the pane under it does not begin a selection.
pub fn note(theme: &Theme, held: (u16, u16), width: f32, on_press: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static) -> AnyElement {
    let (dim, text) = (theme.text_dim, theme.text);
    let face = frame(theme)
        .id(NAME)
        .absolute()
        .left(px(EDGE))
        .bottom(px(EDGE))
        .max_w(relative(0.8))
        .whitespace_nowrap()
        .overflow_hidden()
        .text_ellipsis()
        .text_size(px(TEXT_SIZE))
        .text_color(dim)
        .cursor_pointer()
        .hover(move |style| style.text_color(text))
        .on_mouse_down(MouseButton::Left, on_press)
        .child(SharedString::from(words(held, width)));
    probe::named(face, || NAME.to_string()).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_pane_is_told_who_did_it_and_what_the_size_is_and_what_a_press_does() {
        assert_eq!(words((80, 24), 800.0), "Another window resized this pane to 80 \u{d7} 24. Use this window's size");
        assert_eq!(words((80, 24), WIDE), words((80, 24), 800.0), "from the width that is called wide");
    }

    #[test]
    fn a_narrow_pane_gets_the_short_form_and_it_still_has_the_size_and_the_way() {
        let short = words((132, 43), 300.0);
        assert_eq!(short, "Another window set 132 \u{d7} 43. Use mine");
        assert!(short.chars().count() < words((132, 43), 800.0).chars().count());
        assert_eq!(words((80, 24), WIDE - 0.1), "Another window set 80 \u{d7} 24. Use mine");
    }

    #[test]
    fn the_words_hold_for_the_largest_and_the_smallest_sizes_a_pane_can_be_told() {
        for held in [(u16::MAX, u16::MAX), (2, 1), (0, 0)] {
            for width in [NARROWEST, 300.0, 800.0, f32::NAN, f32::INFINITY] {
                let said = words(held, width);
                assert!(said.contains(&format!("{} \u{d7} {}", held.0, held.1)), "{said}");
                assert!(said.contains("Use"), "the way to take the pane is always said: {said}");
            }
        }
    }

    #[test]
    fn a_pane_has_the_note_from_two_hundred_points_and_not_below_and_a_width_that_is_no_number_has_none() {
        for (width, has) in [(199.9, false), (200.0, true), (1200.0, true), (0.0, false), (f32::NAN, false), (-5.0, false)] {
            assert_eq!(shows(width), has, "{width} points");
        }
    }

    #[test]
    fn it_stands_twelve_points_from_the_left_and_the_foot_as_the_jump_button_stands_from_the_foot() {
        assert_eq!(EDGE, 12.0);
        assert_eq!(EDGE, crate::jump_button::BOTTOM, "the two stand at one height, one at each side");
    }

    /// build168 s8: its words are one of the four sizes of a floating thing, 11 (they were 11.5).
    #[test]
    fn its_words_are_in_a_size_of_the_four() {
        assert!(crate::design::frame_check::SIZES.contains(&TEXT_SIZE), "{TEXT_SIZE} is none of {:?}", crate::design::frame_check::SIZES);
        assert_eq!(TEXT_SIZE, 11.0);
    }

    /// build168 s8: the note is a frame of step 1 with the small corner (it is a line of text in a box of 26, which is under the 28 that a control's corner is for): 12 across
    /// and `HALF` above and below, where it was 9 and 4, and the one ring and the tight shadow, in every scheme.
    #[test]
    fn the_note_is_a_small_step_one_frame_in_every_scheme() {
        use crate::design::frame_check::{assert_frame, assert_room, themes, told};
        for (name, theme) in themes() {
            let style = told(&mut frame(&theme));
            assert_frame(&style, &theme, design::POP.small(), name);
            assert_room(&style, (12.0, 12.0, 6.0, 6.0), name);
        }
    }
}
