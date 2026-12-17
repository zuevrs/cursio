//! The right-click menu of the field of a Thread (b1695, `chat_ui/spelling.rs`): the guesses of the dictionary for the word at the cursor, or for the word that is selected, over the field's own
//! lines, with the lines under the words (the switch `spell_check`) off, and what a press on a guess does to the field. The dictionary is the stand-in of `crate::spelling::ask_stand_in`, so that
//! no dictionary of the system is asked and none of it depends on the languages of the computer.

use super::*;
use crate::chat_ui::spelling::{self, Line, Respell};
use crate::spelling::{self as engine, Dictionary};
use gpui_kit::component::native_menu::NativeMenu;
use std::ops::Range;

/// The words that the stand-in calls wrong, each with what it is mended to: `teh` has seven guesses (the menu lists five), `recieve` one, `zzyzx` none.
const WORDS: &str = "teh:the,tech,ten,tea,tee,tel,tex;recieve:receive;zzyzx:";

/// A dictionary that keeps what it was asked about a word: it calls `teh` wrong and has nothing to offer.
struct Records(std::cell::RefCell<Vec<(String, Range<usize>)>>);

impl Dictionary for Records {
    fn wrong(&self, text: &str) -> Vec<Range<usize>> {
        text.match_indices("teh").map(|(at, word)| at..at + word.len()).collect()
    }
    fn guesses(&self, text: &str, word: Range<usize>) -> Vec<String> {
        self.0.borrow_mut().push((text.to_string(), word));
        Vec::new()
    }
}

/// What the field holds, with `selected` of it selected (an empty range is the cursor).
fn holds(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str, selected: Range<usize>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| {
                input.set_value(text, window, cx);
                input.set_selected_range(selected, cx);
            })
        })
    })
    .expect("the window is open");
}

fn menu_lines(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<Line> {
    cx.update(|cx| {
        let dictionary = engine::dictionary();
        spelling::lines(view.read(cx).composer.read(cx), dictionary.as_deref())
    })
}

fn own(copyable: bool) -> Vec<Line> {
    vec![Line::Cut { off: !copyable }, Line::Copy { off: !copyable }, Line::Paste { off: false }, Line::Rule, Line::SelectAll]
}

fn guess(from: usize, to: usize, was: &str, with: &str) -> Line {
    Line::Guess(Respell { from, to, was: was.to_string(), with: with.to_string() })
}

/// The five best guesses for `teh` at 10..13 of "I recieve teh files", a line, and the field's own lines.
fn for_teh(copyable: bool) -> Vec<Line> {
    let mut want: Vec<Line> = ["the", "tech", "ten", "tea", "tee"].iter().map(|with| guess(10, 13, "teh", with)).collect();
    want.push(Line::Rule);
    want.extend(own(copyable));
    want
}

/// A word that the dictionary does not know gets its guesses (the five best) over the field's own lines, with a line between, whether the lines under the words are drawn or not; the cursor in a
/// word that is fine, or in a name, leaves the menu the field's own.
#[gpui_kit::test]
fn the_guesses_of_the_word_at_the_cursor_stand_over_the_fields_own_lines(cx: &mut TestAppContext) {
    engine::ask_stand_in(WORDS);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    assert!(!cx.update(|cx| view.read(cx).shows_spell_check()), "the lines under the words are off, and the menu is not");
    holds(cx, handle, &view, "I recieve teh files", 11..11);
    assert_eq!(menu_lines(cx, &view), for_teh(false), "five guesses, the best first, and not the sixth");
    assert_eq!(engine::MOST_GUESSES, 5);
    for at in [10, 13] {
        holds(cx, handle, &view, "I recieve teh files", at..at);
        assert_eq!(menu_lines(cx, &view), for_teh(false), "the cursor at either end of the word is still on it: {at}");
    }

    holds(cx, handle, &view, "I recieve teh files", 5..5);
    let mut want = vec![guess(2, 9, "recieve", "receive"), Line::Rule];
    want.extend(own(false));
    assert_eq!(menu_lines(cx, &view), want, "the word where the cursor is, and not the one before or after it");

    for (text, at) in [("I recieve teh files", 16), ("I recieve teh_files", 11), ("", 0)] {
        holds(cx, handle, &view, text, at..at);
        assert_eq!(menu_lines(cx, &view), own(false), "`{text}` at {at}: a word that is fine, a name with an underscore and an empty field are not asked about");
    }
}

/// A word that the dictionary does not know and has nothing for says so, in a line that is greyed.
#[gpui_kit::test]
fn a_word_with_no_guess_says_so_in_a_line_that_is_greyed(cx: &mut TestAppContext) {
    engine::ask_stand_in(WORDS);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    holds(cx, handle, &view, "zzyzx", 2..2);
    let mut want = vec![Line::NoGuesses, Line::Rule];
    want.extend(own(false));
    assert_eq!(menu_lines(cx, &view), want);
}

/// The dictionary is handed the text around the word and the place of the word in it, and not the word alone: it finds the language of a text from what it is given.
#[gpui_kit::test]
fn the_dictionary_is_handed_the_text_around_the_word_and_the_place_of_the_word_in_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let asked = Records(Default::default());
    holds(cx, handle, &view, "Fix the build. I recieve teh files. Then stop.", 26..26);
    cx.update(|cx| spelling::lines(view.read(cx).composer.read(cx), Some(&asked)));
    assert_eq!(*asked.0.borrow(), vec![("Fix the build. I recieve teh files. Then stop.".to_string(), 25..28)]);
    holds(cx, handle, &view, "teh", 1..1);
    cx.update(|cx| spelling::lines(view.read(cx).composer.read(cx), Some(&asked)));
    assert_eq!(asked.0.borrow().last(), Some(&("teh".to_string(), 0..3)), "a field of one word is handed over as it is");
}

/// A selection that is exactly one word asks about that word, with Cut and Copy on; a part of a word and a selection of more are the field's own menu with those two on.
#[gpui_kit::test]
fn a_selected_word_gets_its_guesses_and_a_longer_selection_does_not(cx: &mut TestAppContext) {
    engine::ask_stand_in(WORDS);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    holds(cx, handle, &view, "I recieve teh files", 10..13);
    assert_eq!(menu_lines(cx, &view), for_teh(true), "the double-click on a word and the right-click on it");
    for selected in [2..13, 10..12] {
        holds(cx, handle, &view, "I recieve teh files", selected.clone());
        assert_eq!(menu_lines(cx, &view), own(true), "{selected:?}: two words, or a part of one, are no word");
    }
}

/// A field that cannot be typed in has no guesses, and Cut and Paste are greyed as the kit greys them.
#[test]
fn a_field_that_cannot_be_typed_in_has_no_guesses() {
    // The composer of a Thread is never shut by the window, so this is the rule alone, with what a shut field tells of itself (`is_editable` false): the same text and the same cursor that
    // give five guesses above give none, and Cut and Paste are greyed.
    engine::ask_stand_in(WORDS);
    let dictionary = engine::dictionary();
    let dictionary = dictionary.as_deref();
    assert_eq!(
        spelling::lines_of(false, false, "I recieve teh files", 11..11, 11, &[], dictionary),
        vec![Line::Cut { off: true }, Line::Copy { off: true }, Line::Paste { off: true }, Line::Rule, Line::SelectAll],
        "nothing can be changed, so nothing is offered to change"
    );
    assert_eq!(spelling::lines_of(true, false, "I recieve teh files", 11..11, 11, &[], dictionary).len(), 5 + 1 + 5, "and a field that can be typed in has its guesses, a line, and its own five lines");
    assert_eq!(spelling::lines_of(true, false, "I recieve teh files", 11..11, 11, &[], None), own(false), "a computer with no dictionary: the field's own menu");
}

/// A press on a guess writes it over the word, puts the cursor after it, and does nothing when the word is no longer where the menu saw it or when the line was the greyed one.
#[gpui_kit::test]
fn a_press_on_a_guess_writes_it_over_the_word_and_a_stale_press_does_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    holds(cx, handle, &view, "I recieve teh files", 11..11);
    let press = |cx: &mut TestAppContext, respell: Respell| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.respell(&respell, window, cx))).expect("the window is open");
    };
    let state = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).composer.read(cx).value().to_string());
    let cursor = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).composer.read(cx).cursor());

    press(cx, Respell { from: 10, to: 13, was: "teh".into(), with: "the".into() });
    assert_eq!((state(cx), cursor(cx)), ("I recieve the files".to_string(), 13), "written over the word, and the cursor is after it");

    press(cx, Respell { from: 10, to: 13, was: "teh".into(), with: "tea".into() });
    assert_eq!(state(cx), "I recieve the files", "the field no longer holds `teh` there");
    press(cx, Respell { from: 2, to: 9, was: "recieve".into(), with: String::new() });
    assert_eq!(state(cx), "I recieve the files", "the greyed line is never pressed, and if it were nothing is written");
    press(cx, Respell { from: 2, to: 99, was: "recieve".into(), with: "receive".into() });
    assert_eq!(state(cx), "I recieve the files", "a place that is not in the field");
    press(cx, Respell { from: 2, to: 9, was: "recieve".into(), with: "receive".into() });
    assert_eq!(state(cx), "I receive the files");
}

/// The menu that the field's right-click asks for is the one these lines make, and it is not empty: the whole way from the field's state to the menu of the system, as far as the system's own menu
/// can be run in a test.
#[gpui_kit::test]
fn the_fields_menu_builder_reads_the_field_when_it_is_asked(cx: &mut TestAppContext) {
    engine::ask_stand_in(WORDS);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    holds(cx, handle, &view, "I recieve teh files", 11..11);
    let build = cx.update(|cx| spelling::menu_of(view.read(cx).composer.downgrade(), None));
    let menu = cx.update_window(handle, |_, window, cx| build(NativeMenu::new(), window, cx)).expect("the window is open");
    assert!(!menu.is_empty());
    assert!(spelling::native(Vec::new()).is_empty(), "no lines, no menu");
    assert!(!spelling::native(own(false)).is_empty());
}

/// The builder is kept inside the field it asks about, so it must not own the field: with the last strong handle gone the field is freed, and the builder, asked after that, gives back the menu it
/// was handed.
#[gpui_kit::test]
fn the_fields_menu_builder_does_not_keep_the_field_alive(cx: &mut TestAppContext) {
    use gpui_kit::AppContext as _;
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, Vec::new());
    let field = cx.update_window(handle, |_, window, cx| cx.new(|cx| gpui_kit::component::input::TextareaState::new(window, cx))).expect("the window is open");
    let build = spelling::menu_of(field.downgrade(), None);
    let weak = field.downgrade();
    drop(field);
    cx.run_until_parked();
    assert!(weak.upgrade().is_none(), "the builder kept the field alive");
    let menu = cx.update_window(handle, |_, window, cx| build(NativeMenu::new(), window, cx)).expect("the window is open");
    assert!(menu.is_empty(), "a field that is gone has no lines to offer");
}
