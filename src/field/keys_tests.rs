//! The keys of a line of text (`Field`: the palette's query, the search boxes, the rename lines and the lines of the settings), pressed through the window's own key path and not through the
//! functions that they call. A Tab is pressed as the system gives it, with the tab it types (`key_char`), so that a key that nothing takes would write a tab into the line, as the
//! system's own text delivery does it. What the keys that go by a word take is read where spaces lead to the word, and what the copy and the cut do is read where nothing is selected.

use super::*;
use crate::probe::WindowGuard;
use crate::testkit::steps::{clipboard, press_keys};
use crate::theme::{Appearance, Theme};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, ClipboardItem, Entity, Keystroke, Modifiers, TestAppContext, WindowOptions};

/// Two lines one over the other.
struct Lines {
    first: Entity<Field>,
    second: Entity<Field>,
}

impl Render for Lines {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w_full().flex().flex_col().child(self.first.clone()).child(self.second.clone())
    }
}

/// A window of two lines, the keyboard in the first.
pub(super) fn lines_window(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Field>, Entity<Field>) {
    let guard = crate::probe::lock_window();
    let (handle, first, second) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        let mut lines = None;
        let (handle, _) = gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            let first = cx.new(|cx| Field::new("First", Theme::new(Appearance::Dark), 13.0, window, cx));
            let second = cx.new(|cx| Field::new("Second", Theme::new(Appearance::Dark), 13.0, window, cx));
            lines = Some((first.clone(), second.clone()));
            cx.new(|_| Lines { first, second })
        })
        .expect("a window");
        let (first, second) = lines.expect("the lines were made");
        (handle, first, second)
    });
    cx.update_window(handle, |_, window, cx| {
        let focus = first.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, first, second)
}

/// `text` in the line with the caret at byte `at` of it and nothing selected.
fn put(cx: &mut TestAppContext, handle: AnyWindowHandle, line: &Entity<Field>, text: &str, at: usize) {
    cx.update_window(handle, |_, window, cx| {
        let input = line.read(cx).input.clone();
        input.update(cx, |input, cx| {
            input.set_value(text.to_string(), window, cx);
            input.set_selected_range(at..at, cx);
        });
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// What the library holds in the line, tab characters and all.
pub(super) fn held(cx: &mut TestAppContext, line: &Entity<Field>) -> String {
    cx.update(|cx| line.read(cx).input.read(cx).value().to_string())
}

pub(super) fn caret(cx: &mut TestAppContext, line: &Entity<Field>) -> usize {
    cx.update(|cx| line.read(cx).input.read(cx).cursor())
}

fn has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, line: &Entity<Field>) -> bool {
    cx.update_window(handle, |_, window, cx| line.read(cx).focus.is_focused(window)).expect("the window is open")
}

/// A key as a Mac delivers it: Tab brings the tab that it would type.
fn tab(shift: bool) -> Keystroke {
    Keystroke { modifiers: Modifiers { shift, ..Modifiers::none() }, key: "tab".into(), key_char: Some("\t".into()) }
}

fn press_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, shift: bool) {
    cx.update_window(handle, |_, window, cx| window.dispatch_keystroke(tab(shift), cx)).expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_tab_in_a_line_moves_the_keyboard_to_the_next_line_and_a_shift_tab_back_and_neither_writes_a_tab(cx: &mut TestAppContext) {
    let (_guard, handle, first, second) = lines_window(cx);
    put(cx, handle, &first, "one", 3);
    put(cx, handle, &second, "two", 3);
    cx.update_window(handle, |_, window, cx| {
        let focus = first.read(cx).focus.clone();
        window.focus(&focus, cx);
    })
    .expect("the window is open");
    press_tab(cx, handle, false);
    assert_eq!((held(cx, &first), held(cx, &second)), ("one".to_string(), "two".to_string()), "a Tab wrote nothing");
    assert!(has_the_keyboard(cx, handle, &second), "the keyboard went on to the next line");
    press_tab(cx, handle, true);
    assert_eq!((held(cx, &first), held(cx, &second)), ("one".to_string(), "two".to_string()), "a Shift and Tab wrote nothing");
    assert!(has_the_keyboard(cx, handle, &first), "and the keyboard came back");
}

#[gpui_kit::test]
fn a_tab_in_a_line_with_something_selected_leaves_the_selection_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, first, _second) = lines_window(cx);
    put(cx, handle, &first, "one two", 0);
    cx.update(|cx| first.read(cx).input.clone().update(cx, |input, cx| input.set_selected_range(4..7, cx)));
    press_tab(cx, handle, false);
    assert_eq!(held(cx, &first), "one two", "the selected word was not replaced by a tab");
}

#[gpui_kit::test]
fn copy_and_cut_with_nothing_selected_leave_the_clipboard_and_the_line_as_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, first, _second) = lines_window(cx);
    put(cx, handle, &first, "hello", 2);
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("keep-me".to_string())));
    for key in [crate::testkit::chords::secondary("c"), crate::testkit::chords::secondary("x")] {
        press_keys(cx, handle, &key);
        assert_eq!(clipboard(cx).as_deref(), Some("keep-me"), "{key} with nothing selected took nothing");
        assert_eq!(held(cx, &first), "hello", "and left the line alone");
    }
    // With something selected both do what they say.
    cx.update(|cx| first.read(cx).input.clone().update(cx, |input, cx| input.set_selected_range(1..4, cx)));
    press_keys(cx, handle, &crate::testkit::chords::secondary("c"));
    assert_eq!(clipboard(cx).as_deref(), Some("ell"));
    assert_eq!(held(cx, &first), "hello");
    press_keys(cx, handle, &crate::testkit::chords::secondary("x"));
    assert_eq!(clipboard(cx).as_deref(), Some("ell"));
    assert_eq!(held(cx, &first), "ho", "a cut takes the words out of the line");
}

#[gpui_kit::test]
fn the_keys_that_go_by_one_letter_take_the_whole_syllable_of_hangul_in_a_line(cx: &mut TestAppContext) {
    // The jamo of one syllable are three chars; the syllable of one char and one that ends in a consonant are one.
    for letter in ["\u{1112}\u{1161}\u{11AB}", "\u{D55C}", "\u{AC01}"] {
        let (_guard, handle, line, _second) = lines_window(cx);
        let text = format!("ab{letter}cd");
        put(cx, handle, &line, &text, 2 + letter.len());
        press_keys(cx, handle, "backspace");
        assert_eq!(held(cx, &line), "abcd", "one Backspace took {letter:?}");
        assert_eq!(caret(cx, &line), 2);
        put(cx, handle, &line, &text, 2);
        press_keys(cx, handle, "delete");
        assert_eq!(held(cx, &line), "abcd", "one Delete took {letter:?}");
        assert_eq!(caret(cx, &line), 2);
    }
}

#[gpui_kit::test]
fn the_keys_that_go_by_a_word_take_the_spaces_that_lead_to_the_word_and_stop_at_the_edge_of_the_text(cx: &mut TestAppContext) {
    let (_guard, handle, line, _second) = lines_window(cx);
    let back = if cfg!(target_os = "macos") { "alt-backspace" } else { "ctrl-backspace" };
    let forward = if cfg!(target_os = "macos") { "alt-delete" } else { "ctrl-delete" };
    // Back from the end, past the spaces that stand after the last word, and the word with them.
    put(cx, handle, &line, "one two   ", "one two   ".len());
    press_keys(cx, handle, back);
    assert_eq!(held(cx, &line), "one ", "the word and the spaces behind it");
    press_keys(cx, handle, back);
    assert_eq!(held(cx, &line), "", "and the next word, with nothing left over");
    press_keys(cx, handle, back);
    assert_eq!(held(cx, &line), "", "at the start of the text there is nothing more to take");
    // Forward from the start, past the spaces that lead to the first word, and the word with them. The Option key of a Mac does that; the Control key of the other systems stops where the
    // next word begins, as the editors of those systems do, so what it takes is read on a Mac only.
    if cfg!(target_os = "macos") {
        put(cx, handle, &line, "   one two", 0);
        press_keys(cx, handle, forward);
        assert_eq!(held(cx, &line), " two", "the spaces and the word after them");
        press_keys(cx, handle, forward);
        assert_eq!(held(cx, &line), "", "and the last word with the space before it");
    }
    press_keys(cx, handle, forward);
    assert_eq!(held(cx, &line), "", "at the end of the text there is nothing more to take");
}

#[gpui_kit::test]
fn a_paste_of_a_copied_line_with_its_line_break_puts_the_line_in_and_nothing_else(cx: &mut TestAppContext) {
    let (_guard, handle, line, _second) = lines_window(cx);
    let pasted = "https://example.com/path";
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(format!("{pasted}\n"))));
    put(cx, handle, &line, "", 0);
    press_keys(cx, handle, &crate::testkit::chords::secondary("v"));
    assert_eq!(held(cx, &line), pasted, "the line break of a copied line is not written, and no blank stands for it");
    assert_eq!(caret(cx, &line), pasted.len(), "and the caret stands after what came");
}
