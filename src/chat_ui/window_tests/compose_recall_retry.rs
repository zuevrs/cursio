//! What an input method does in a draft that holds marks and pictures, and in a queued message that was taken back into the field, through a composition that is picked, let go of or
//! cancelled and a send that the link did not take. The marks are literal Markdown here (the text field's `kit-styles` is not on), so the words that the field shows, the words that
//! Undo gives back and the words that the agent is told are the same bytes, with a label where a picture's chip stands, and a chip is the same piece of the words before and after
//! the letters that stand beside it. No input method runs: the field is given the steps that one gives it (`replace_and_mark_text_in_range`, `replace_text_in_range`,
//! `unmark_text`), and what the window told the program is read from `said_so`. What the commands do while letters are marked is `format_while_composing.rs`.

use super::code_keys::{chosen, code_window, selection, told_after};
use super::edit_and_revert::{click_named, drawn_at};
use super::format_keys::{select, undo, words};
use super::link_rule;
use super::send_flip::say as said;
use super::*;
use crate::chat::{Event, Input};
use crate::chat_ui::format_bar::Action;
use crate::inline_media::CHIP_WORDS;
use gpui_kit::component::input::Redo;
use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

/// The input method marks `letters` where the caret is, over what it marked before, or over the words that are selected; `part` of them (in UTF-16 units, as the system says) is the part that it
/// has chosen. No letters are the end of the composition by a Cancel. The field has told the Thread of the step by the time this returns.
fn mark(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, letters: &str, part: Option<Range<usize>>) {
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| input.replace_and_mark_text_in_range(None, letters, part, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
}

/// The word that was picked takes the place of what was marked, and is marked no more.
fn pick(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, word: &str) {
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| input.replace_text_in_range(None, word, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
}

/// The person cancels the composition: the input method marks no letters in the place of the ones it had.
fn cancel(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    mark(cx, handle, view, "", None);
}

/// The system lets go of the composition: what was marked stays in the field as the letters it is, and nobody is told.
fn let_go(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| input.unmark_text(window, cx));
    })
    .unwrap();
    cx.run_until_parked();
}

/// Whether the field holds letters that are marked.
fn is_marked(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| input.marked_text_range(window, cx)).is_some()
    })
    .unwrap()
}

/// The key that brings back what Undo took: the Redo of the field.
fn redo(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    dispatch_action(cx, handle, Box::new(Redo));
}

/// What the window told the program after Return was pressed with the keyboard in the field.
fn enter(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Vec<Input> {
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
    })
    .unwrap();
    told_after(cx, handle, "enter")
}

/// Where `needle` stands in `text`.
fn of(text: &str, needle: &str) -> Range<usize> {
    let at = text.find(needle).unwrap_or_else(|| panic!("{needle:?} is in {text:?}"));
    at..at + needle.len()
}

/// The chips of the field that name a file: where each stands in the words, and the file.
fn chips(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<(Range<usize>, String)> {
    cx.update(|cx| view.read(cx).placed_chips(cx).into_iter().map(|place| (place.range, place.path)).collect())
}

/// Where the chips of `files` stand in `words` when each chip is the words `[Attachment]`, from the first to the last.
fn chips_in(words: &str, files: &[&PathBuf]) -> Vec<(Range<usize>, String)> {
    let places: Vec<Range<usize>> = words.match_indices(CHIP_WORDS).map(|(at, _)| at..at + CHIP_WORDS.len()).collect();
    assert_eq!(places.len(), files.len(), "a chip for each file in {words:?}");
    places.into_iter().zip(files).map(|(place, file)| (place, file.to_str().unwrap().to_string())).collect()
}

/// What the field says to the agent now: the words with a label where a picture stands, and the files in the order that the labels count.
fn said_now(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (String, Vec<String>) {
    cx.update(|cx| {
        let view = view.read(cx);
        let told = view.said_now(&view.draft(cx), cx);
        (told.text, told.files)
    })
}

/// The paths of `files`, as the program is told them.
fn names(files: &[&PathBuf]) -> Vec<String> {
    files.iter().map(|file| file.to_str().unwrap().to_string()).collect()
}

/// A picture in a folder of this run's own.
fn shot(dir: &Path, name: &str, tail: u8) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, [0x89, b'P', b'N', b'G', tail]).unwrap();
    path
}

/// The same marks round the same words whichever mark it is: what the command writes.
const MARKS: [(Action, &str); 4] =
    [(Action::Bold, "one **two** three"), (Action::Italic, "one *two* three"), (Action::Strike, "one ~~two~~ three"), (Action::Underline, "one <u>two</u> three")];

/// A Thread with "one two three" in its field, `two` marked with `action`, and the words that it marked selected, as a mark key leaves them.
fn marked_words(cx: &mut TestAppContext, action: Action) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, view) = code_window(cx, "one two three", 4..7);
    cx.update_window(handle, |_, window, cx| {
        assert!(view.update(cx, |view, cx| view.format_field(action, window, cx)), "{action:?} writes its marks");
    })
    .unwrap();
    (guard, handle, view)
}

#[gpui_kit::test]
fn letters_made_up_over_words_that_a_mark_was_put_round_stay_between_the_marks_and_every_step_is_exact(cx: &mut TestAppContext) {
    for (action, marked) in MARKS {
        let (_guard, handle, view) = marked_words(cx, action);
        assert_eq!(words(&view, cx), marked);
        assert_eq!(chosen(&view, cx), "two", "{action:?} leaves the words that it marked selected");
        mark(cx, handle, &view, "ni", Some(0..2));
        assert_eq!(words(&view, cx), marked.replacen("two", "ni", 1), "{action:?}: the letters stand in the place of the words, between the marks");
        assert!(is_marked(cx, handle, &view), "{action:?}: and they are marked");
        pick(cx, handle, &view, "\u{4f60}");
        let composed = marked.replacen("two", "\u{4f60}", 1);
        assert_eq!(words(&view, cx), composed, "{action:?}: the word that was picked is between the marks");
        assert!(!is_marked(cx, handle, &view));
        undo(cx, handle);
        assert_eq!(words(&view, cx), marked, "{action:?}: one Undo gives the words back between their marks");
        redo(cx, handle);
        assert_eq!(words(&view, cx), composed, "{action:?}: and Redo the word that was picked");
        assert_eq!(enter(cx, handle, &view), vec![said(&composed)], "{action:?}: the agent is told the very bytes that the field held");
    }
}

#[gpui_kit::test]
fn letters_that_the_system_let_go_of_over_marked_words_are_words_of_the_draft_between_their_marks(cx: &mut TestAppContext) {
    let (_guard, handle, view) = marked_words(cx, Action::Bold);
    mark(cx, handle, &view, "ni", Some(0..2));
    let_go(cx, handle, &view);
    assert!(!is_marked(cx, handle, &view));
    assert_eq!(words(&view, cx), "one **ni** three", "the letters stay where they were, between the marks");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "one **two** three", "one Undo takes the letters back and gives the words their place");
    redo(cx, handle);
    assert_eq!(enter(cx, handle, &view), vec![said("one **ni** three")], "and what is told is what the field holds");
}

#[gpui_kit::test]
fn a_composition_cancelled_over_selected_words_leaves_the_marks_as_they_were_written_and_one_undo_gives_the_words_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = marked_words(cx, Action::Bold);
    mark(cx, handle, &view, "ni", Some(0..2));
    cancel(cx, handle, &view);
    assert!(!is_marked(cx, handle, &view));
    assert_eq!(words(&view, cx), "one **** three", "the words that the letters took are not in the field, and the marks are the characters that were written");
    assert_eq!(selection(&view, cx), 6..6, "the caret stands between the marks, where the letters were");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "one **two** three", "one Undo gives the words back between their marks");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "one two three", "and the next one takes the marks off, as the first press of the key made them one step");
}

#[gpui_kit::test]
fn a_composition_cancelled_between_marks_changes_nothing_and_leaves_no_step_of_undo_of_its_own(cx: &mut TestAppContext) {
    for (action, marked) in MARKS {
        let (_guard, handle, view) = marked_words(cx, action);
        let inside = of(marked, "two").end;
        cx.update(|cx| select(&view, inside..inside, cx));
        mark(cx, handle, &view, "ni", Some(2..2));
        assert_eq!(words(&view, cx), marked.replacen("two", "twoni", 1), "{action:?}: the letters are written after the words, inside the marks");
        cancel(cx, handle, &view);
        assert_eq!(words(&view, cx), marked, "{action:?}: the cancel leaves the words as they were");
        assert_eq!(selection(&view, cx), inside..inside, "{action:?}: and the caret where it was");
        undo(cx, handle);
        assert_eq!(words(&view, cx), "one two three", "{action:?}: the first Undo takes the marks off: the cancel left no step that would do nothing");
    }
}

#[gpui_kit::test]
fn letters_picked_between_marks_are_one_step_and_the_agent_is_told_them_in_place(cx: &mut TestAppContext) {
    let (_guard, handle, view) = marked_words(cx, Action::Italic);
    let inside = of("one *two* three", "two").end;
    cx.update(|cx| select(&view, inside..inside, cx));
    mark(cx, handle, &view, "ni", Some(2..2));
    pick(cx, handle, &view, "\u{4f60}");
    assert_eq!(words(&view, cx), "one *two\u{4f60}* three");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "one *two* three", "one Undo takes the picked word and no more");
    redo(cx, handle);
    assert_eq!(enter(cx, handle, &view), vec![said("one *two\u{4f60}* three")]);
}

// ---- a picture's chip among the letters --------------------------------------------------------------------------------------------------------------

/// A Thread whose field holds `**Look**: ` and a chip of the picture `own`, and a full stop after it, the chip written as a picture that was dropped is. The words of `Look` are marked bold.
fn with_a_chip(cx: &mut TestAppContext, own: &PathBuf) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, view) = code_window(cx, "Look: .", 6..6);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.drop_paths(std::slice::from_ref(own), window, cx))).unwrap();
    assert_eq!(words(&view, cx), format!("Look: {CHIP_WORDS}."), "the picture stands in the words");
    cx.update(|cx| select(&view, 0..4, cx));
    cx.update_window(handle, |_, window, cx| {
        assert!(view.update(cx, |view, cx| view.format_field(Action::Bold, window, cx)));
    })
    .unwrap();
    assert_eq!(words(&view, cx), format!("**Look**: {CHIP_WORDS}."));
    assert_eq!(chips(cx, &view), [(10..22, names(&[own]).remove(0))], "the chip moved with the words that were marked in front of it");
    (guard, handle, view)
}

#[gpui_kit::test]
fn letters_made_up_beside_a_chip_leave_it_where_it_stands_whole_and_the_agent_is_told_its_label(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("compose-chip");
    let own = shot(&dir, "own.png", 1);
    let file = names(&[&own]).remove(0);
    let (_guard, handle, view) = with_a_chip(cx, &own);
    // After the chip, before the full stop.
    cx.update(|cx| select(&view, 22..22, cx));
    mark(cx, handle, &view, "ni", Some(2..2));
    assert_eq!(words(&view, cx), format!("**Look**: {CHIP_WORDS}ni."));
    assert_eq!(chips(cx, &view), [(10..22, file.clone())], "the letters after the chip do not touch it");
    pick(cx, handle, &view, "\u{4f60}");
    assert_eq!(words(&view, cx), format!("**Look**: {CHIP_WORDS}\u{4f60}."));
    assert_eq!(chips(cx, &view), [(10..22, file.clone())], "nor does the word that is picked");
    assert_eq!(said_now(cx, &view), ("**Look**: [Attachment 1]\u{4f60}.".to_string(), vec![file.clone()]), "the words say the picture where it stands, once");
    undo(cx, handle);
    assert_eq!(words(&view, cx), format!("**Look**: {CHIP_WORDS}."), "one Undo takes the word and leaves the chip");
    assert_eq!(chips(cx, &view), [(10..22, file.clone())]);
    redo(cx, handle);
    // Before the chip: it moves on by what is put in front of it.
    cx.update(|cx| select(&view, 10..10, cx));
    mark(cx, handle, &view, "hao", Some(3..3));
    assert_eq!(words(&view, cx), format!("**Look**: hao{CHIP_WORDS}\u{4f60}."));
    assert_eq!(chips(cx, &view), [(13..25, file.clone())], "the letters in front of the chip push it on, whole");
    cancel(cx, handle, &view);
    assert_eq!(words(&view, cx), format!("**Look**: {CHIP_WORDS}\u{4f60}."), "the letters that were cancelled are no longer there");
    assert_eq!(chips(cx, &view), [(10..22, file.clone())], "and the chip is where it stood");
    assert_eq!(enter(cx, handle, &view), vec![Input::Say { text: "**Look**: [Attachment 1]\u{4f60}.".into(), files: vec![file] }]);
}

#[gpui_kit::test]
fn letters_made_up_over_a_chip_take_it_as_a_selection_does_and_cancel_and_undo_give_the_picture_its_place_again(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("compose-over-chip");
    let own = shot(&dir, "own.png", 2);
    let file = names(&[&own]).remove(0);
    let (_guard, handle, view) = with_a_chip(cx, &own);
    cx.update(|cx| select(&view, 10..22, cx));
    mark(cx, handle, &view, "ni", Some(2..2));
    assert_eq!(words(&view, cx), "**Look**: ni.", "the letters are in the place of the chip");
    cancel(cx, handle, &view);
    assert_eq!(words(&view, cx), "**Look**: .");
    assert!(chips(cx, &view).is_empty(), "the chip is gone from the words");
    cx.update(|cx| assert_eq!(view.read(cx).unplaced(cx), [0], "its picture is a file of the row again, and is not lost"));
    assert_eq!(said_now(cx, &view), ("**Look**: .".to_string(), vec![file.clone()]), "the agent is told the words and the file");
    undo(cx, handle);
    assert_eq!(words(&view, cx), format!("**Look**: {CHIP_WORDS}."), "Undo gives the chip back");
    assert_eq!(chips(cx, &view), [(10..22, file.clone())], "in its place, as one piece");
    cx.update(|cx| assert!(view.read(cx).unplaced(cx).is_empty(), "and the picture stands in the words again, not in the row"));
    assert_eq!(enter(cx, handle, &view), vec![Input::Say { text: "**Look**: [Attachment 1].".into(), files: vec![file] }]);
}

// ---- a queued message that is taken back ------------------------------------------------------------------------------------------------------------

/// What a person said to a turn that works: it has three that wait behind it, the second with its words and `files` that went along.
fn waiting(second: &str, files: &[&PathBuf]) -> Vec<Event> {
    let user = |text: &str, queued: bool, files: Vec<String>| Event::User { text: text.into(), queued, files };
    vec![
        user("Running turn", false, Vec::new()),
        Event::Working { doing: Some("Inspecting".into()), secs: 3 },
        user("one", true, Vec::new()),
        user(second, true, names(files)),
        user("three", true, Vec::new()),
    ]
}

/// The move that puts a message that was told last of the three that wait back in the second place.
fn back_to_second(text: &str) -> Input {
    Input::QueueMove { from: 2, to: 1, text: Some(text.into()) }
}

/// What a person has written and not sent: `words`, the caret at the byte `caret`, and `files` standing with them.
fn write_draft(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, words: &str, caret: usize, files: &[&PathBuf]) {
    view.update(cx, |view, cx| {
        view.attach(&files.iter().map(|file| (*file).clone()).collect::<Vec<_>>(), cx);
        view.composer.update(cx, |input, cx| {
            input.set_value(words, window, cx);
            input.set_selected_range(caret..caret, cx);
        });
        view.empty = words.trim().is_empty();
    });
}

/// The message of the second place as it was told: marks round words, two pictures named by their labels.
const MESSAGE: &str = "Compare [Attachment 1] with **the old** one: [Attachment 2], ~~not~~ the *new* one";

/// The message as the field holds it once it is taken back: each label is a chip of its picture.
fn shown() -> String {
    MESSAGE.replace("[Attachment 1]", CHIP_WORDS).replace("[Attachment 2]", CHIP_WORDS)
}

/// A window whose agent works with three that wait, the second of them `MESSAGE` with the pictures `a` and `b`; a draft of `half a thought` with the file `c` stands in the field, the caret at
/// 4, and the message is taken back into the field to be changed. Nothing is told since.
fn recalled(
    cx: &mut TestAppContext,
    link_up: bool,
    pictures: (&PathBuf, &PathBuf),
    c: &PathBuf,
) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (a, b) = pictures;
    let (guard, handle, terminal, view) = chat_window(cx, link_up, waiting(MESSAGE, &[a, b]));
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        write_draft(window, cx, &view, "half a thought", 4, &[c]);
        view.update(cx, |view, cx| view.queue_edit(1, MESSAGE.into(), names(&[a, b]), window, cx));
        assert!(view.read(cx).editing_what_was_said(), "the message was taken back");
        forget_told();
    })
    .unwrap();
    (guard, handle, terminal, view)
}

/// The draft that stood in the field before the message came is in it again, as it was: its words, its caret and its file.
fn draft_is_back(cx: &mut TestAppContext, view: &Entity<ChatView>, c: &PathBuf) {
    cx.update(|cx| {
        assert!(!view.read(cx).editing_what_was_said(), "the session is over");
        assert_eq!(view.read(cx).draft(cx), "half a thought", "the field has the words it had");
        assert_eq!(view.read(cx).attached(), names(&[c]), "and the file it had, and none of the message's");
        assert_eq!(view.read(cx).composer.read(cx).cursor(), 4, "and the caret where it stood");
    });
}

#[gpui_kit::test]
fn a_message_taken_back_holds_its_marks_as_written_and_a_chip_for_each_picture_where_its_label_stood(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("compose-recalled");
    let (a, b, c) = (shot(&dir, "a.png", 1), shot(&dir, "b.png", 2), shot(&dir, "c.png", 3));
    let (_guard, _handle, _terminal, view) = recalled(cx, true, (&a, &b), &c);
    assert_eq!(words(&view, cx), shown(), "the words are the message's, the marks the characters that were written");
    assert_eq!(chips(cx, &view), chips_in(&shown(), &[&a, &b]), "a chip of each picture where its label was, whole");
    assert_eq!(said_now(cx, &view), (MESSAGE.to_string(), names(&[&a, &b])), "and what the field says is what was told");
    cx.update(|cx| {
        assert_eq!(view.read(cx).attached(), names(&[&a, &b]), "the files are the message's alone");
        assert!(view.read(cx).unplaced(cx).is_empty(), "each stands in the words and in no row");
        assert_eq!(view.read(cx).composer.read(cx).cursor(), shown().len(), "the caret is at the end of the words");
    });
}

#[gpui_kit::test]
fn letters_made_up_over_marked_words_of_a_message_taken_back_are_sent_with_the_pictures_in_their_places_and_the_draft_comes_back(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("compose-recalled-send");
    let (a, b, c) = (shot(&dir, "a.png", 1), shot(&dir, "b.png", 2), shot(&dir, "c.png", 3));
    let (_guard, handle, _terminal, view) = recalled(cx, true, (&a, &b), &c);
    let before = shown();
    // The words of the bold mark are selected, and the letters are made up over them.
    cx.update(|cx| select(&view, of(&before, "the old"), cx));
    mark(cx, handle, &view, "ni", Some(0..2));
    let making = before.replacen("the old", "ni", 1);
    assert_eq!(words(&view, cx), making, "the letters are between the marks");
    assert_eq!(chips(cx, &view), chips_in(&making, &[&a, &b]), "and the chips stand in their places: the one after the words moved by what they were");
    pick(cx, handle, &view, "\u{4f60}");
    let composed = before.replacen("the old", "\u{4f60}", 1);
    assert_eq!(words(&view, cx), composed);
    assert_eq!(chips(cx, &view), chips_in(&composed, &[&a, &b]), "the chips are as whole after the pick");
    let told = MESSAGE.replacen("the old", "\u{4f60}", 1);
    assert_eq!(said_now(cx, &view), (told.clone(), names(&[&a, &b])), "the labels count the pictures from the first to the last");
    // Undo gives the words of the message back, and goes no further: the draft is not in this field.
    undo(cx, handle);
    assert_eq!(words(&view, cx), before, "one Undo gives the old words back between their marks");
    assert_eq!(chips(cx, &view), chips_in(&before, &[&a, &b]), "with the chips where they stood");
    undo(cx, handle);
    assert_eq!(words(&view, cx), before, "and a second takes nothing of the draft into the message");
    redo(cx, handle);
    assert_eq!(words(&view, cx), composed);
    assert_eq!(enter(cx, handle, &view), vec![Input::Say { text: told.clone(), files: names(&[&a, &b]) }, back_to_second(&told)], "told once, with its own files, and moved to where it stood");
    draft_is_back(cx, &view, &c);
}

#[gpui_kit::test]
fn a_composition_cancelled_in_a_message_taken_back_changes_nothing_and_cancel_puts_the_message_back_as_it_was_told(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("compose-recalled-cancel");
    let (a, b, c) = (shot(&dir, "a.png", 1), shot(&dir, "b.png", 2), shot(&dir, "c.png", 3));
    let (_guard, handle, _terminal, view) = recalled(cx, true, (&a, &b), &c);
    let before = shown();
    // Inside the bold mark, after `old`, and at the end.
    for at in [of(&before, "the old").end, before.len()] {
        cx.update(|cx| select(&view, at..at, cx));
        mark(cx, handle, &view, "hao", Some(3..3));
        assert_eq!(words(&view, cx), format!("{}hao{}", &before[..at], &before[at..]), "the letters are written where the caret stood");
        assert_eq!(chips(cx, &view), chips_in(&words(&view, cx), &[&a, &b]), "the chips are whole");
        cancel(cx, handle, &view);
        assert_eq!(words(&view, cx), before, "the cancel leaves the message as it was");
        assert_eq!(chips(cx, &view), chips_in(&before, &[&a, &b]));
        assert_eq!(selection(&view, cx), at..at, "with the caret where it was");
    }
    undo(cx, handle);
    assert_eq!(words(&view, cx), before, "Undo has no step of a composition that cancelled, and none of the draft");
    assert!(said_so().is_empty(), "nothing was told");
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        click_named(window, cx, "chat-edit-cancel");
    })
    .unwrap();
    assert_eq!(said_so(), vec![Input::Say { text: MESSAGE.into(), files: names(&[&a, &b]) }, back_to_second(MESSAGE)], "the message is told as it was, with its pictures, and put in its place");
    draft_is_back(cx, &view, &c);
}

// ---- a send that the link did not take ---------------------------------------------------------------------------------------------------------------

/// A link that takes every command while its switch is set and none while it is not. The pane is a session that is let go of, so the switch is all there is to the link.
fn link_you_can_break() -> (Rc<Cell<bool>>, impl Drop) {
    let switch = Rc::new(Cell::new(true));
    let rule = Rc::clone(&switch);
    (switch, link_rule::follow(move |_| rule.get()))
}

#[gpui_kit::test]
fn a_message_taken_back_and_sent_after_letters_were_made_up_in_it_keeps_every_piece_through_a_refusal_and_is_told_once_on_the_press_after(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("compose-recalled-retry");
    let (a, b, c) = (shot(&dir, "a.png", 1), shot(&dir, "b.png", 2), shot(&dir, "c.png", 3));
    let (link, _link) = link_you_can_break();
    let (_guard, handle, terminal, view) = recalled(cx, false, (&a, &b), &c);
    let before = shown();
    cx.update(|cx| select(&view, of(&before, "the old"), cx));
    mark(cx, handle, &view, "ni", Some(0..2));
    pick(cx, handle, &view, "\u{4f60}");
    let composed = before.replacen("the old", "\u{4f60}", 1);
    let told = MESSAGE.replacen("the old", "\u{4f60}", 1);
    let sent = Input::Say { text: told.clone(), files: names(&[&a, &b]) };
    link.set(false);
    assert_eq!(enter(cx, handle, &view), vec![sent.clone()], "told, and it did not go: nothing is moved after it");
    cx.update(|cx| {
        assert!(view.read(cx).editing_what_was_said(), "the session stands");
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING], "and the Thread says that it did not go");
    });
    assert_eq!(words(&view, cx), composed, "the words are in the field as they were");
    assert_eq!(chips(cx, &view), chips_in(&composed, &[&a, &b]), "and the chips, each where it stood");
    cx.update(|cx| assert_eq!(view.read(cx).attached(), names(&[&a, &b]), "with the pictures of the message and not the file of the draft"));
    // The person makes up more letters at the end of the words, and cancels them, before the press that tries again.
    for letters in ["hao", "ma"] {
        cx.update(|cx| select(&view, composed.len()..composed.len(), cx));
        mark(cx, handle, &view, letters, None);
        assert_eq!(words(&view, cx), format!("{composed}{letters}"));
        cancel(cx, handle, &view);
        assert_eq!(words(&view, cx), composed, "a cancelled composition leaves the words as the refused send left them");
        assert_eq!(chips(cx, &view), chips_in(&composed, &[&a, &b]));
    }
    undo(cx, handle);
    assert_eq!(words(&view, cx), before, "Undo takes the picked word back: the cancelled letters left no step of their own");
    redo(cx, handle);
    assert_eq!(words(&view, cx), composed);
    // Nothing is told by itself while the link is mended.
    link.set(true);
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(said_so().len() == 1, "nothing is sent again by itself: {:?}", said_so());
    assert_eq!(enter(cx, handle, &view), vec![sent, back_to_second(&told)], "the press that comes tells it once, with its own files, and puts it where it stood");
    draft_is_back(cx, &view, &c);
}

#[gpui_kit::test]
fn a_draft_with_a_picture_whose_send_the_link_refused_is_told_once_whole_after_letters_were_made_up_and_cancelled(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("compose-retry");
    let own = shot(&dir, "own.png", 1);
    let file = names(&[&own]).remove(0);
    let (link, _link) = link_you_can_break();
    let (_guard, handle, terminal, view) = chat_window(cx, false, Vec::new());
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        let _ = drawn_at(window, cx, 900.0);
        write_draft(window, cx, &view, "Look: .", 6, &[]);
        view.update(cx, |view, cx| view.drop_paths(std::slice::from_ref(&own), window, cx));
        select(&view, 0..4, cx);
        assert!(view.update(cx, |view, cx| view.format_field(Action::Bold, window, cx)));
    })
    .unwrap();
    let draft = format!("**Look**: {CHIP_WORDS}.");
    assert_eq!(words(&view, cx), draft);
    // The letters are made up after the chip and cancelled; the press that sends is refused.
    cx.update(|cx| select(&view, 22..22, cx));
    mark(cx, handle, &view, "ni", Some(2..2));
    cancel(cx, handle, &view);
    assert_eq!(words(&view, cx), draft, "the cancel leaves the words as they were");
    link.set(false);
    let sent = Input::Say { text: "**Look**: [Attachment 1].".into(), files: vec![file.clone()] };
    assert_eq!(enter(cx, handle, &view), vec![sent.clone()], "told, and it did not go");
    cx.update(|cx| assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING]));
    assert_eq!(words(&view, cx), draft, "what was written stays in the field");
    assert_eq!(chips(cx, &view), [(10..22, file.clone())], "with its chip, whole");
    cx.update(|cx| assert_eq!(view.read(cx).attached(), vec![file.clone()], "and its file"));
    // Again: letters made up beside the chip, picked and taken back by Undo, then the press that tries once more.
    mark(cx, handle, &view, "hao", Some(3..3));
    pick(cx, handle, &view, "\u{597d}");
    undo(cx, handle);
    assert_eq!(words(&view, cx), draft, "Undo takes the word that was picked and nothing of the draft");
    assert_eq!(chips(cx, &view), [(10..22, file.clone())]);
    link.set(true);
    assert_eq!(enter(cx, handle, &view), vec![sent], "the press tells the same words and the file, once");
    cx.update(|cx| {
        assert!(view.read(cx).draft(cx).is_empty(), "and the field is empty once it went");
        assert!(view.read(cx).attached().is_empty());
    });
}

// ---- words that come back into a field that has letters marked ----------------------------------------------------------------------------------------

#[gpui_kit::test]
fn messages_that_waited_come_back_in_front_of_a_draft_whose_letters_are_still_marked(cx: &mut TestAppContext) {
    let (_guard, handle, view) = code_window(cx, "hello ", 6..6);
    mark(cx, handle, &view, "ni", Some(2..2));
    assert_eq!(words(&view, cx), "hello ni");
    let waiting = vec![("earlier **words**".to_string(), Vec::new())];
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.take_back_waiting(&waiting, window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(words(&view, cx), "earlier **words**\n\nhello ni", "what waited stands in front, a paragraph of its own, and the letters are where they were");
}

#[gpui_kit::test]
fn messages_with_pictures_that_waited_come_back_in_front_of_a_draft_whose_letters_are_still_marked(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("compose-waiting");
    let a = shot(&dir, "a.png", 1);
    let (_guard, handle, view) = code_window(cx, "hello ", 6..6);
    mark(cx, handle, &view, "ni", Some(2..2));
    let waiting = vec![("look [Attachment 1] **here**".to_string(), names(&[&a]))];
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.take_back_waiting(&waiting, window, cx))).unwrap();
    cx.run_until_parked();
    let raw = format!("look {CHIP_WORDS} **here**\n\nhello ni");
    assert_eq!(words(&view, cx), raw, "what waited stands in front, with its chip where its label stood");
    assert_eq!(chips(cx, &view), chips_in(&raw, &[&a]));
    assert_eq!(said_now(cx, &view), ("look [Attachment 1] **here**\n\nhello ni".to_string(), names(&[&a])));
}

// ---- what the Thread takes the field for after a composition was cancelled over all of its words ------------------------------------------------------

#[gpui_kit::test]
fn a_composition_cancelled_over_all_the_words_of_a_draft_leaves_a_field_that_escape_takes_for_empty_and_undo_gives_the_words_back(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, waiting("two", &[]));
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn_at(window, cx, 900.0);
        write_draft(window, cx, &view, "**two**", 7, &[]);
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        select(&view, 0..7, cx);
    })
    .unwrap();
    mark(cx, handle, &view, "ni", Some(2..2));
    assert_eq!(words(&view, cx), "ni", "the letters take the place of all of the words that were selected, marks and all");
    cancel(cx, handle, &view);
    assert_eq!(words(&view, cx), "", "nothing is written in the field once the letters are gone");
    cx.update(|cx| assert!(view.read(cx).empty, "and the Thread takes the field for empty, as it does for any field that nothing is written in"));
    assert_eq!(told_after(cx, handle, "escape"), vec![Input::Cancel], "so the Escape that comes next stops the agent that works");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "**two**", "one Undo gives the words back with their marks");
}
