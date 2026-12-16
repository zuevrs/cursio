//! Words that were put aside are put back into a line as they stood (`Field::caret` and `Field::restore`): the text, the caret at the place the person left it, never inside a letter
//! or an emoji that is several chars, and whoever listens to the line is told of the change once, as of any other.

use super::*;
use crate::theme::{Appearance, Theme};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext, WindowOptions};
use std::cell::Cell;
use std::rc::Rc;

fn line(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Field>) {
    let guard = crate::probe::lock_window();
    let (handle, field) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| cx.new(|cx| Field::new("Reply", Theme::new(Appearance::Dark), 13.0, window, cx)))
            .expect("a window")
    });
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    (guard, handle, field)
}

fn restore(cx: &mut TestAppContext, handle: AnyWindowHandle, field: &Entity<Field>, text: &str, caret: usize) {
    cx.update_window(handle, |_, window, cx| field.update(cx, |field, cx| field.restore(text, caret, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

fn state(cx: &mut TestAppContext, field: &Entity<Field>) -> (String, usize) {
    cx.update(|cx| {
        let field = field.read(cx);
        (field.text().to_string(), field.caret(cx))
    })
}

#[gpui_kit::test]
fn words_come_back_with_the_caret_where_it_was_left(cx: &mut TestAppContext) {
    let (_guard, handle, field) = line(cx);
    restore(cx, handle, &field, "привет мир", "привет".len());
    assert_eq!(state(cx, &field), ("привет мир".to_string(), "привет".len()));
    // The line holds the words for the library too, not only for the field: what is typed next goes at the caret.
    cx.update_window(handle, |_, window, cx| field.update(cx, |field, cx| field.type_text(",", window, cx))).expect("the window is open");
    assert_eq!(state(cx, &field).0, "привет, мир");
}

#[gpui_kit::test]
fn a_caret_that_is_not_an_edge_of_a_letter_is_the_edge_before_it(cx: &mut TestAppContext) {
    let (_guard, handle, field) = line(cx);
    // `e` and the mark that makes it `é` are one letter to the person, three bytes: a place inside it is before it.
    restore(cx, handle, &field, "e\u{301}x", 2);
    assert_eq!(state(cx, &field).1, 0);
    // The middle of a character that is several bytes.
    restore(cx, handle, &field, "aёb", 2);
    assert_eq!(state(cx, &field).1, 1);
    // Past the end is the end.
    restore(cx, handle, &field, "abc", 40);
    assert_eq!(state(cx, &field), ("abc".to_string(), 3));
}

#[gpui_kit::test]
fn listeners_are_told_once_when_the_words_change_and_not_when_they_are_the_same(cx: &mut TestAppContext) {
    let (_guard, handle, field) = line(cx);
    let told = Rc::new(Cell::new(0));
    let count = told.clone();
    cx.update(|cx| cx.subscribe(&field, move |_, _: &FieldEvent, _| count.set(count.get() + 1)).detach());
    restore(cx, handle, &field, "half a thought", 4);
    assert_eq!(told.get(), 1);
    // The same words with the caret somewhere else are no change of the words.
    restore(cx, handle, &field, "half a thought", 9);
    assert_eq!(told.get(), 1);
    assert_eq!(state(cx, &field).1, 9);
}
