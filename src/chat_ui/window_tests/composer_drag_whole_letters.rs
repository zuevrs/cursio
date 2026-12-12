//! A selection that the mouse drags in the field of a Thread is made of whole letters when the button is let go (`whole_letters`). The editing library takes the offset of a drag from the place under the
//! pointer, and where a letter is drawn in several glyphs (an accent of its own, a family of emoji) that place can be inside the letter. How the text is shaped is not what these tests are about, so the
//! offset that the library would have taken is put in the field by hand between the press and the release, which are made as the window hears them.

use super::format_keys::{field_with, say, select, selected_words};
use super::*;
use gpui_kit::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, PlatformInput, Pixels, Point};
use std::ops::Range;

const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
const ACCENTED: &str = "e\u{301}";

/// The offset inside the family of `text` (`ab`, the family, `cd`): between its first and its second member.
fn inside_the_family() -> usize {
    "ab".len() + "\u{1F468}\u{200D}".len()
}

/// The middle of the first letter of `text`, as drawn: a place in the field.
fn first_letter(view: &Entity<ChatView>, cx: &App, text: &str) -> Point<Pixels> {
    let len = text.chars().next().map_or(0, char::len_utf8);
    let glyph = view.read(cx).composer.read(cx).range_to_bounds(&(0..len)).expect("the field has drawn its words");
    gpui_kit::point(glyph.origin.x + glyph.size.width / 2.0, glyph.origin.y + glyph.size.height / 2.0)
}

/// The corner of the window, well away from the field at its foot.
fn corner() -> Point<Pixels> {
    gpui_kit::point(gpui_kit::px(1.0), gpui_kit::px(1.0))
}

fn press(window: &mut Window, cx: &mut App, position: Point<Pixels>) {
    let (button, modifiers) = (MouseButton::Left, Modifiers::none());
    window.dispatch_event(PlatformInput::MouseDown(MouseDownEvent { button, position, modifiers, click_count: 1, first_mouse: false }), cx);
}

/// The button is let go, and the frame after it. What the release defers runs when the update that holds it ends.
fn release(window: &mut Window, cx: &mut App, position: Point<Pixels>) {
    let (button, modifiers) = (MouseButton::Left, Modifiers::none());
    window.dispatch_event(PlatformInput::MouseUp(MouseUpEvent { button, position, modifiers, click_count: 1 }), cx);
    window.render_frame(cx);
}

/// With `text` in the field: the left button goes down on its first letter, the library leaves `range` selected (where its drag ends), and the button is let go over the field, or in the corner of the
/// window when `away`. What is selected after it.
fn dragged(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str, range: Range<usize>, away: bool) -> Range<usize> {
    cx.update_window(handle, |_, window, cx| {
        say(view, text, 0..0, window, cx);
        let over = first_letter(view, cx, text);
        press(window, cx, over);
        select(view, range, cx);
        release(window, cx, if away { corner() } else { over });
    })
    .unwrap();
    cx.update_window(handle, |_, _, cx| view.read(cx).composer.read(cx).selected_range()).unwrap()
}

fn words_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> String {
    cx.update_window(handle, |_, _, cx| selected_words(view, cx)).unwrap()
}

#[gpui_kit::test]
fn a_drag_that_ends_inside_a_family_of_emoji_or_between_a_letter_and_its_accent_takes_the_letter_whole(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    // The family: a drag to the right ends inside it, a drag to the left begins inside it.
    let text = format!("ab{FAMILY}cd");
    let inside = inside_the_family();
    assert_eq!(dragged(cx, handle, &view, &text, 0..inside, false), 0.."ab".len() + FAMILY.len(), "a drag to the right that ends inside a family");
    assert_eq!(words_of(cx, handle, &view), format!("ab{FAMILY}"));
    assert_eq!(dragged(cx, handle, &view, &text, inside..text.len(), false), "ab".len()..text.len(), "a drag to the left that ends inside a family");
    assert_eq!(words_of(cx, handle, &view), format!("{FAMILY}cd"));
    // An accent that is a glyph of its own: a drag that ends between the letter and its accent has both.
    let text = format!("x{ACCENTED}y");
    let between = "xe".len();
    assert_eq!(dragged(cx, handle, &view, &text, 0..between, false), 0.."x".len() + ACCENTED.len(), "a drag to the right that ends between a letter and its accent");
    assert_eq!(dragged(cx, handle, &view, &text, between..text.len(), false), "x".len()..text.len(), "a drag to the left that ends between a letter and its accent");
}

#[gpui_kit::test]
fn a_drag_that_ends_between_letters_is_left_as_the_mouse_made_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    let text = "привет мир";
    let across = "п".len().."привет".len() - "т".len();
    assert_eq!(dragged(cx, handle, &view, text, across.clone(), false), across, "a drag across a Cyrillic word");
    let text = format!("ab{FAMILY}cd");
    assert_eq!(dragged(cx, handle, &view, &text, 0.."ab".len(), false), 0.."ab".len(), "a drag that ends at the front of a family leaves the family out");
    let whole = 0.."ab".len() + FAMILY.len();
    assert_eq!(dragged(cx, handle, &view, &text, whole.clone(), false), whole, "a drag that ends after a family has it whole already");
}

#[gpui_kit::test]
fn a_button_let_go_away_from_the_field_still_makes_what_was_dragged_whole(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    let text = format!("ab{FAMILY}cd");
    assert_eq!(dragged(cx, handle, &view, &text, 0..inside_the_family(), true), 0.."ab".len() + FAMILY.len());
}

#[gpui_kit::test]
fn a_click_that_lands_inside_a_letter_puts_the_caret_where_the_letter_begins(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    let text = format!("ab{FAMILY}cd");
    let inside = inside_the_family();
    assert_eq!(dragged(cx, handle, &view, &text, inside..inside, false), "ab".len().."ab".len());
}

#[gpui_kit::test]
fn a_button_let_go_that_no_press_in_the_field_began_leaves_the_selection_of_the_field_alone(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    let text = format!("ab{FAMILY}cd");
    let inside = "ab".len() + "\u{1F468}".len();
    cx.update_window(handle, |_, window, cx| {
        // A selection that a program made, and a release over the field and one away from it with no press behind them.
        say(&view, &text, inside..inside, window, cx);
        let over = first_letter(&view, cx, &text);
        release(window, cx, over);
        release(window, cx, corner());
    })
    .unwrap();
    assert_eq!(cx.update_window(handle, |_, _, cx| view.read(cx).composer.read(cx).selected_range()).unwrap(), inside..inside);
}
