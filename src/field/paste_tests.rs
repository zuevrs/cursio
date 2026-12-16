//! What a paste puts in a line of text (`Field`) when the words come with line breaks, as a copied line, a page, a file of another system or a terminal leaves them. A line has no
//! breaks (`clean`): a run of them is one space, a break at either end of the words is no blank, and the carriage return of a Windows file's line end is never left in the line.
//! The paste is pressed through the window's own key path, with the clipboard of the test.

use super::keys_tests::{caret, held, lines_window};
use super::*;
use crate::probe::WindowGuard;
use crate::testkit::chords;
use crate::testkit::steps::press_keys;
use crate::theme::{Appearance, Theme};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, ClipboardItem, Entity, TestAppContext, WindowOptions};

/// A window of one line for a secret, the keyboard in it.
struct Solo(Entity<Field>);

impl Render for Solo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w_full().child(self.0.clone())
    }
}

fn secret_window(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Field>) {
    let guard = crate::probe::lock_window();
    let (handle, line) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        let mut made = None;
        let (handle, _) = gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            let line = cx.new(|cx| Field::secret("Secret", Theme::new(Appearance::Dark), 13.0, window, cx));
            made = Some(line.clone());
            cx.new(|_| Solo(line))
        })
        .expect("a window");
        (handle, made.expect("the line was made"))
    });
    cx.update_window(handle, |_, window, cx| {
        let focus = line.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, line)
}

/// `before` in the line with the caret at byte `at` of it and `selected` (a byte range of `before`, empty for none) selected.
fn stand(cx: &mut TestAppContext, handle: AnyWindowHandle, line: &Entity<Field>, before: &str, selected: std::ops::Range<usize>) {
    cx.update_window(handle, |_, window, cx| {
        let input = line.read(cx).input.clone();
        input.update(cx, |input, cx| {
            input.set_value(before.to_string(), window, cx);
            input.set_selected_range(selected, cx);
        });
    })
    .expect("the window is open");
    cx.run_until_parked();
}

fn paste(cx: &mut TestAppContext, handle: AnyWindowHandle, words: &str) {
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(words.to_string())));
    press_keys(cx, handle, &chords::secondary("v"));
}

#[gpui_kit::test]
fn the_breaks_of_a_paste_are_one_space_for_a_run_and_none_at_the_ends_and_never_a_carriage_return(cx: &mut TestAppContext) {
    let (_guard, handle, line, _second) = lines_window(cx);
    let cases: [(&str, &str, &str); 9] = [
        ("a line copied from a Windows file", "https://example.com/path\r\n", "https://example.com/path"),
        ("a line copied from a Mac file of before OS X", "one\r", "one"),
        ("lines of a Windows file", "one\r\ntwo\r\nthree", "one two three"),
        ("lines", "one\ntwo", "one two"),
        ("lines of a Mac file of before OS X", "one\rtwo", "one two"),
        ("a blank line between two", "one\n\ntwo", "one two"),
        ("breaks of every kind in a run", "one\r\n\ntwo\rthree", "one two three"),
        ("breaks before the words", "\r\n\none", "one"),
        ("nothing but breaks", "\r\n\r\n", ""),
    ];
    for (name, words, line_is) in cases {
        stand(cx, handle, &line, "", 0..0);
        paste(cx, handle, words);
        assert_eq!(held(cx, &line), line_is, "{name}: {words:?}");
        assert_eq!(caret(cx, &line), line_is.len(), "{name}: the caret stands after what came");
    }
}

#[gpui_kit::test]
fn a_paste_with_breaks_goes_where_the_caret_is_or_over_what_is_selected_and_one_undo_takes_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, line, _second) = lines_window(cx);
    stand(cx, handle, &line, "keep SELECTED keep", 5..13);
    paste(cx, handle, "x\r\ny");
    assert_eq!(held(cx, &line), "keep x y keep", "what was selected is replaced, and the break is a space");
    assert_eq!(caret(cx, &line), "keep x y".len());
    press_keys(cx, handle, &chords::secondary("z"));
    assert_eq!(held(cx, &line), "keep SELECTED keep", "one undo brings back what the paste replaced");

    stand(cx, handle, &line, "ab", 1..1);
    paste(cx, handle, "1\n2");
    paste(cx, handle, "3\r\n4");
    assert_eq!(held(cx, &line), "a1 23 4b", "two pastes in a row, each where the caret was left");
}

#[gpui_kit::test]
fn a_paste_of_words_without_breaks_is_what_it_was_whatever_the_letters_are(cx: &mut TestAppContext) {
    let (_guard, handle, line, _second) = lines_window(cx);
    let cases = [
        ("emoji with a joiner", "family \u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} here"),
        ("a letter and its combining accent", "cafe\u{301} \u{e9}"),
        ("a flag", "\u{1F1F8}\u{1F1EA}"),
        ("two blanks inside", "a  b"),
        ("a tab inside", "a\tb"),
    ];
    for (name, words) in cases {
        stand(cx, handle, &line, "", 0..0);
        paste(cx, handle, words);
        assert_eq!(held(cx, &line), words, "{name}: pasted as it came");
        assert_eq!(caret(cx, &line), words.len(), "{name}: the caret stands after it");
    }
}

#[gpui_kit::test]
fn a_secret_that_is_pasted_keeps_every_letter_and_loses_only_its_line_breaks(cx: &mut TestAppContext) {
    let (_guard, handle, line) = secret_window(cx);
    let cases = [
        ("a secret copied with a Windows line end", "hunter 2\r\n", "hunter 2"),
        ("a secret copied with a line end", "hunter 2\n", "hunter 2"),
        ("a secret with a break inside", "hunter\r\n2", "hunter2"),
        ("a secret with a tab", "hun\tter2", "hun\tter2"),
    ];
    for (name, words, secret) in cases {
        stand(cx, handle, &line, "", 0..0);
        paste(cx, handle, words);
        assert_eq!(held(cx, &line), secret, "{name}: {words:?}");
    }
}
