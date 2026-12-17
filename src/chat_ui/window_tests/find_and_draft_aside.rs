//! A draft that Control-S puts aside and the find of the Thread each keep to their own, and neither disturbs the other. The draft goes aside and the bar is walked over a long Thread on words that
//! many messages say, typed in capitals of two scripts: the walk lands on each message that says them, in their order and none twice, forwards and back, while the draft stays in the slot as it was
//! put there (its words, its files in their order, where its selection stood), the field stays empty and nothing is sent. The bar is shut, the Thread is read where the walk ended, the draft comes back
//! into the field with its words, its files and its selection as they stood, and a restart after all this finds them once. With the draft in the field instead, the letters that are typed while the
//! bar has the keyboard are the bar's and not the draft's, the Enter of the bar sends nothing, and the keyboard that goes back to the field finds its selection where it was. The slot and the bar are
//! driven by what their keys call (`stash_key`, `find_step`), so that no key of one platform is asked; Enter and Escape are pressed as the window hears them. No agent runs.

use std::ops::Range;

use super::find_long_thread::{bar, field, items_of, read_through, reading, told, type_in_the_bar};
use super::follow_idle::{frames, moment};
use super::*;
use crate::chat_ui::find::{Budget, matches};

/// Words of two scripts, a dash and a picture, with a word in them that the tests select.
const WORDS: &str = "Привет, мир — 你好 🌍";

/// Where `word` stands in the words of the draft, as bytes.
fn place_of(word: &str) -> Range<usize> {
    let from = WORDS.find(word).expect("the word is in the words of the draft");
    from..from + word.len()
}

/// Where the caret stands, or what is selected, in the field of the Thread.
fn selection(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Range<usize> {
    cx.update(|cx| view.read(cx).composer.read(cx).selected_range())
}

/// What the slot holds: the words, the paths of the files in their order and where the selection stood. None where nothing is put aside.
fn slot(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<(String, Vec<String>, Range<usize>)> {
    cx.update(|cx| view.read(cx).stash.as_ref().map(|stash| (stash.text.clone(), stash.files.iter().map(|file| file.path.clone()).collect(), stash.selected.clone())))
}

/// Control-S in the field, by what the key calls. Whether the key was taken.
fn stash_key(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.stash_key(window, cx))).unwrap()
}

/// A Thread of `turns` turns with a draft in its field: `WORDS` with the word `мир` selected, as a person's hand leaves them, and two files with a space, brackets and Cyrillic letters in their names
/// (files of the test's own, called after `label`).
fn thread_with_a_draft(cx: &mut TestAppContext, turns: usize, label: &str) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, Vec<String>) {
    let (first, second) = (a_file(&format!("Мой отчет ({label}).txt")), a_file(&format!("plan \u{2014} {label}.txt")));
    let files = vec![first.to_string_lossy().into_owned(), second.to_string_lossy().into_owned()];
    let (guard, handle, terminal, view) = chat_window(cx, true, told(turns));
    frames(cx, handle, &view, 700.0);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.find.set_budget(Budget::Items(50));
            view.attach(&[first.clone(), second.clone()], cx);
            view.type_text(WORDS, window, cx);
            view.composer.update(cx, |input, cx| input.set_selected_range(place_of("мир"), cx));
        });
    })
    .unwrap();
    forget_told();
    (guard, handle, terminal, view, files)
}

/// The bar is opened over the Thread, `words` are typed in it and every row is read.
fn look_for(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_find(window, cx))).unwrap();
    type_in_the_bar(cx, handle, view, words);
    read_through(cx, view);
}

/// The walk goes on to the next message that says the words, as Enter takes it in the bar.
fn on(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.press("enter", cx)).unwrap();
    moment(cx, 600);
}

/// The walk goes back to the message before, as Shift-Enter and the arrow take it.
fn back(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.find_step(false, cx))).unwrap();
    moment(cx, 600);
}

/// The message that the walk stands on.
fn standing(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<usize> {
    bar(cx, view).3
}

/// The bar is shut by Escape and the Thread is drawn.
fn shut(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| window.press("escape", cx)).unwrap();
    moment(cx, 300);
    frames(cx, handle, view, 700.0);
    assert!(cx.update(|cx| !view.read(cx).find.is_open()), "Escape shuts the bar");
}

/// What a restart does to the Thread: what is in memory is let go of, and the draft that the window saved is read again as a window that comes up reads it.
fn restart(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update(|cx| view.read(cx).draft_save_now(cx));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.stash = None;
            view.files.clear();
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
            view.draft_keys.clear();
            view.draft_edited = false;
            view.empty = true;
            view.draft_restore(window, cx);
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_draft_put_aside_is_whole_after_a_walk_of_the_find_over_a_long_thread_and_comes_back_with_its_files_and_selection_and_after_a_restart(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("find-and-draft-aside");
    let (_guard, handle, terminal, view, files) = thread_with_a_draft(cx, 160, "walk");
    let word = place_of("мир");
    let empty = (String::new(), Vec::new());
    assert_eq!(field(cx, &view), (WORDS.to_string(), files.clone()), "the draft is in the field with its two files");
    assert_eq!(selection(cx, &view), word, "and the word is selected");
    // The draft goes aside: the slot has it as it stood, and the field is empty.
    assert!(stash_key(cx, handle, &view), "the key is taken where there is a draft");
    let aside = Some((WORDS.to_string(), files.clone(), word.clone()));
    assert_eq!((field(cx, &view), slot(cx, &view)), (empty.clone(), aside.clone()), "the draft is in the slot as it stood and nothing is in the field");
    // The bar is walked over the Thread on words that many messages say, typed in capitals.
    look_for(cx, handle, &view, "NEEDLE 2");
    let items = items_of(cx, &terminal);
    let found = matches(&items, "needle 2");
    assert!(found.len() >= 10, "many messages say the words: {found:?}");
    assert_eq!(standing(cx, &view), Some(found[0]), "the walk begins at the first message that says them");
    let mut walked = vec![standing(cx, &view)];
    for _ in 0..4 {
        on(cx, handle);
        walked.push(standing(cx, &view));
    }
    assert_eq!(walked, found[..5].iter().copied().map(Some).collect::<Vec<_>>(), "each step lands on the next message that says them, in their order, and none twice");
    for at in [3, 2] {
        back(cx, handle, &view);
        assert_eq!(standing(cx, &view), Some(found[at]), "and back goes over the same messages");
    }
    // Words of another script, in capitals as well: the second message that says them is two steps from the first.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.find_empty(window, cx))).unwrap();
    type_in_the_bar(cx, handle, &view, "СЛИЯНИЕ");
    read_through(cx, &view);
    let said = matches(&items, "слияние");
    assert!(said.len() >= 10, "many messages say them: {said:?}");
    assert_eq!(standing(cx, &view), Some(said[0]));
    on(cx, handle);
    on(cx, handle);
    assert_eq!(standing(cx, &view), Some(said[2]), "two steps from the first message that says them");
    frames(cx, handle, &view, 700.0);
    let place = reading(cx, &view);
    assert!(place.0.is_some() && !place.1, "the walk took the reader away from the end: {place:?}");
    // The walk did nothing to the draft or to the field, and the agent was told nothing.
    assert_eq!((field(cx, &view), slot(cx, &view)), (empty.clone(), aside.clone()), "the slot and the field are as they were while the bar is open");
    assert!(said_so().is_empty(), "nothing was said to the agent: {:?}", said_so());
    // The bar is shut: the Thread is read where the walk ended, and the key brings the draft back as it stood.
    shut(cx, handle, &view);
    assert_eq!(reading(cx, &view), place, "shutting the bar leaves the Thread where it was read");
    assert_eq!((field(cx, &view), slot(cx, &view)), (empty, aside), "the draft is in the slot still");
    assert!(stash_key(cx, handle, &view), "the key brings it back");
    frames(cx, handle, &view, 700.0);
    assert_eq!(field(cx, &view), (WORDS.to_string(), files.clone()), "the words and the two files are in the field again, in their order");
    assert_eq!(selection(cx, &view), word, "with the word selected that was");
    assert_eq!(slot(cx, &view), None, "and the slot is empty");
    assert_eq!(reading(cx, &view), place, "bringing the draft back leaves the Thread where it was read");
    assert!(said_so().is_empty(), "{:?}", said_so());
    // A restart after the walk finds the words and the files once.
    restart(cx, handle, &view);
    assert_eq!(field(cx, &view), (WORDS.to_string(), files), "a restart finds the draft once, with its files");
    assert_eq!(slot(cx, &view), None);
}

#[gpui_kit::test]
fn a_draft_that_is_aside_during_a_walk_of_the_find_is_found_in_the_field_once_by_a_restart_in_front_of_the_words_written_after_the_walk(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("find-and-draft-aside-restart");
    let (_guard, handle, terminal, view, files) = thread_with_a_draft(cx, 120, "restart");
    assert!(stash_key(cx, handle, &view), "the draft goes aside");
    look_for(cx, handle, &view, "NEEDLE 4");
    let found = matches(&items_of(cx, &terminal), "needle 4");
    on(cx, handle);
    on(cx, handle);
    assert_eq!(standing(cx, &view), Some(found[2]), "the walk is on the third message that says the words");
    shut(cx, handle, &view);
    // The words that follow the walk have a file of their own.
    let third = a_file("ответ (1).txt");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.attach(std::slice::from_ref(&third), cx);
            view.type_text("half a reply", window, cx);
        })
    })
    .unwrap();
    let mut all = files;
    all.push(third.to_string_lossy().into_owned());
    restart(cx, handle, &view);
    assert_eq!(field(cx, &view), (format!("{WORDS}\n\nhalf a reply"), all), "the draft that was aside comes first, the words after the walk follow it, and each file is there once");
    assert_eq!(slot(cx, &view), None, "nothing is in the field and in the slot at once");
}

#[gpui_kit::test]
fn the_bar_over_a_draft_in_the_field_takes_the_letters_and_the_enter_that_are_for_it_and_the_keyboard_goes_back_to_the_selection(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("find-over-a-draft");
    let (_guard, handle, terminal, view, files) = thread_with_a_draft(cx, 120, "bar");
    let word = place_of("мир");
    let draft = (WORDS.to_string(), files.clone());
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_find(window, cx))).unwrap();
    assert!(cx.update_window(handle, |_, window, cx| view.read(cx).find_has_keyboard(window, cx)).unwrap(), "the bar has the keyboard");
    // The letters that are typed now are the words of the bar, and not the draft's: the draft is not changed by them and its selection is where it was.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.type_text("СЛИЯНИЕ", window, cx);
            view.find_changed(cx);
        })
    })
    .unwrap();
    read_through(cx, &view);
    let found = matches(&items_of(cx, &terminal), "слияние");
    assert!(found.len() >= 10 && bar(cx, &view).0 == found.len(), "the letters are what the bar looks for: {:?}", bar(cx, &view));
    assert_eq!((field(cx, &view), selection(cx, &view)), (draft.clone(), word.clone()), "the draft and its selection are as they were");
    // The Enter of the bar walks and sends nothing.
    for (step, &at) in found.iter().enumerate().take(4).skip(1) {
        on(cx, handle);
        assert_eq!(standing(cx, &view), Some(at), "step {step} lands on the next message that says the words");
    }
    assert!(said_so().is_empty(), "the Enter of the bar sent nothing of the draft: {:?}", said_so());
    assert_eq!((field(cx, &view), selection(cx, &view)), (draft.clone(), word.clone()), "the draft and its selection are as they were after the walk");
    // The bar is shut and the keyboard is in the field again, with the word still selected: what is typed replaces that word and nothing else.
    shut(cx, handle, &view);
    let (in_the_field, in_the_bar) = cx.update_window(handle, |_, window, cx| (view.read(cx).focus.is_focused(window), view.read(cx).find_has_keyboard(window, cx))).unwrap();
    assert!(in_the_field && !in_the_bar, "the keyboard went back to the field");
    assert_eq!(selection(cx, &view), word, "and its selection is where it was");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("!", window, cx))).unwrap();
    let changed = format!("{}!{}", &WORDS[..word.start], &WORDS[word.end..]);
    assert_eq!(field(cx, &view), (changed, files), "what is typed replaces the selected word and nothing else of the draft, with its files");
    assert!(said_so().is_empty(), "{:?}", said_so());
}
