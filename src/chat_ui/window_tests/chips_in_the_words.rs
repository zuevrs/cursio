//! The chips inside the words of the field (b3282): a file, a folder or any other mention that is CHOSEN from the list of an `@` stands in the words as one piece (an inline token of the
//! library's field), drawn as a chip with the picture of what it is and its name. The words it stands for are the words that were written before there were chips, so the text of the
//! field, what is sent and what is saved are the same; the caret and the selection take the chip whole, one Backspace after it takes it out, the x of the chip takes it out too, and a file
//! that is chosen is that chip alone: no card of it stands over the field (it used to, and stayed when the chip was taken out). Words that are typed whole by hand stay words. What a chip is, is
//! `tests/prompt_chips_model.rs`.

use super::edit_and_revert::click_named;
use super::format_keys::{field_with, press, select, undo};
use super::*;
use std::ops::Range;

/// A window with an empty field, over a project folder of this run's own (`README.md` and `src/lib.rs`).
fn at_window(cx: &mut TestAppContext, name: &str) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, view) = field_with(cx, "", 0..0);
    let dir = a_project(name);
    cx.update(|cx| {
        let terminal = view.read(cx).terminal.clone();
        terminal.update(cx, |terminal, _| terminal.cwd = Some(dir));
    });
    (guard, handle, view)
}

/// What is in the field, as a hand has typed it: the whole text and the caret after it, and the offers made for it.
fn type_all(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| {
                input.set_value("", window, cx);
                input.insert(text.to_string(), window, cx);
            })
        })
    })
    .unwrap();
    cx.run_until_parked();
}

/// More words typed after what is in the field.
fn type_more(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.insert(text.to_string(), window, cx)))).unwrap();
    cx.run_until_parked();
}

fn offered(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).offers().map(|(rows, _)| rows).unwrap_or_default())
}

fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, title: &str) {
    let at = offered(cx, view).iter().position(|row| row == title).unwrap_or_else(|| panic!("{title} is offered: {:?}", offered(cx, view)));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(Some(at), window, cx))).unwrap();
    cx.run_until_parked();
}

/// The chips that the field holds: the id of each, where it stands in the words, and the name that it shows.
fn chips(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<(String, Range<usize>, String)> {
    cx.update(|cx| {
        view.read(cx).composer.read(cx).tokens().iter().map(|span| (span.token().id().to_string(), span.range(), span.token().label().to_string())).collect()
    })
}

fn words_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| view.read(cx).draft(cx))
}

#[gpui_kit::test]
fn a_file_that_is_chosen_is_one_chip_in_the_words_and_the_words_are_what_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, view) = at_window(cx, "chip-file");
    type_all(cx, handle, &view, "see @REA");
    choose(cx, handle, &view, "README.md");
    assert_eq!(words_of(cx, &view), "see @README.md ", "the words are what they were before there were chips");
    assert_eq!(chips(cx, &view), [("file:README.md".to_string(), 4..15, "README.md".to_string())], "and the mention is one piece of them");
    // Mended to the new fact: a chosen file used to add a card over the field as well (the file was there twice, and the card stayed when the chip was taken out); now the chip is the one thing.
    cx.update(|cx| assert!(view.read(cx).attached().is_empty(), "no card of the file stands over the field: the chip in the words is all of it"));
    cx.update_window(handle, |_, window, cx| {
        let drawn = frames_of(window, cx);
        assert!(drawn.contains_key("chat-chip-4"), "the chip is drawn at the place of the words: {:?}", drawn.keys().filter(|name| name.starts_with("chat-chip")).collect::<Vec<_>>());
        assert!(drawn.contains_key("chat-chip-4-x"), "with its x");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_folder_is_a_chip_too_and_a_word_that_only_begins_a_mention_is_not(cx: &mut TestAppContext) {
    let (_guard, handle, view) = at_window(cx, "chip-folder");
    type_all(cx, handle, &view, "see @folder:sr");
    choose(cx, handle, &view, "src/");
    assert_eq!(words_of(cx, &view), "see @src/ ");
    let held = chips(cx, &view);
    assert_eq!(held.len(), 1, "{held:?}");
    assert!(held[0].0.starts_with("folder:src"), "{held:?}");
    assert_eq!((held[0].1.clone(), held[0].2.as_str()), (4..10, "src"));
    type_all(cx, handle, &view, "see @");
    choose(cx, handle, &view, "@folder:");
    assert_eq!(words_of(cx, &view), "see @folder:", "a word that waits for its end is words");
    assert!(chips(cx, &view).is_empty());
}

#[gpui_kit::test]
fn one_backspace_after_a_chip_takes_the_whole_chip_out_and_leaves_nothing_of_the_file_behind(cx: &mut TestAppContext) {
    let (_guard, handle, view) = at_window(cx, "chip-backspace");
    type_all(cx, handle, &view, "see @REA");
    choose(cx, handle, &view, "README.md");
    cx.update(|cx| select(&view, 15..15, cx));
    press(cx, handle, "backspace");
    assert_eq!(words_of(cx, &view), "see ", "one key takes the mention out of the words");
    assert!(chips(cx, &view).is_empty());
    // Mended to the new fact: the card that used to be left behind by the chip is not made any more.
    cx.update(|cx| assert!(view.read(cx).attached().is_empty(), "no card of the file is left behind"));
}

#[gpui_kit::test]
fn the_x_of_a_chip_takes_it_out_and_the_keyboard_stays_in_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, view) = at_window(cx, "chip-x");
    type_all(cx, handle, &view, "see @REA");
    choose(cx, handle, &view, "README.md");
    // The field eases in as the chip is written: for the first part of a second of the motion clock the box that clips its words is a few points tall, and a
    // press is heard only where that box already is, so a press at the middle of the x (which is drawn, though not yet clipped in) goes to nothing. A hand is slower than that: the
    // clock is run out first, as every test that reads a box right after something eases in does.
    crate::widgets::advance_clock(std::time::Duration::from_millis(800));
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-chip-4-x")).unwrap();
    assert_eq!(words_of(cx, &view), "see ");
    assert!(chips(cx, &view).is_empty());
    cx.update_window(handle, |_, window, cx| assert!(view.read(cx).focus.is_focused(window), "the keyboard is the field's")).unwrap();
}

#[gpui_kit::test]
fn a_chip_is_a_step_of_undo_of_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, view) = at_window(cx, "chip-undo");
    type_all(cx, handle, &view, "see @REA");
    choose(cx, handle, &view, "README.md");
    assert_eq!(chips(cx, &view).len(), 1);
    undo(cx, handle);
    assert!(chips(cx, &view).is_empty(), "the undo takes the chip back");
    assert!(!words_of(cx, &view).contains("@README.md"), "{}", words_of(cx, &view));
}

#[gpui_kit::test]
fn words_that_are_typed_whole_by_hand_stay_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = at_window(cx, "chip-typed");
    type_all(cx, handle, &view, "see @README.md ");
    assert_eq!(words_of(cx, &view), "see @README.md ");
    assert!(chips(cx, &view).is_empty(), "nothing was chosen, so nothing is a chip");
}

#[gpui_kit::test]
fn typing_goes_on_after_a_chip_in_the_words_and_the_chip_stays(cx: &mut TestAppContext) {
    let (_guard, handle, view) = at_window(cx, "chip-after");
    type_all(cx, handle, &view, "read @REA");
    choose(cx, handle, &view, "README.md");
    let end = words_of(cx, &view).len();
    cx.update(|cx| select(&view, end..end, cx));
    type_more(cx, handle, &view, "and tell me");
    assert_eq!(words_of(cx, &view), "read @README.md and tell me", "the words of the field are what they would have been");
    assert_eq!(chips(cx, &view), [("file:README.md".to_string(), 5..16, "README.md".to_string())]);
}
