//! Where the words of a dictation go in a Thread's field (`dictation_seat.rs`, `dictation::Place`): the place where the talk began, carried over what is written in the time between, or the words
//! are kept over the field for the person to put in (`dictation_kept.rs`). The window begins a talk when the key goes down and hands the words over when they come; here that is done by hand.
//! No microphone is opened, nothing is sent to an agent but what a test reads back, and the store of accounts is the test's own.

use super::composer_axis::drawn_in;
use super::menus_and_slash::names_with;
use super::mentions_and_drafts::click_on;
use super::*;
use crate::chat::Input;
use crate::chat_ui::{Dictated, Wrote};
use crate::dictation::terms::Corrections;
use crate::sessions::Product;
use std::ops::Range;

/// The number of the talk that is going on.
pub(super) const TALK: u64 = 7;

/// An empty store of accounts that is the test's own: what the person has on this Mac is never read. The path is given too, for the tests that put accounts in it.
pub(super) fn own_accounts(name: &str) -> (&'static std::path::Path, impl Drop) {
    let store: &'static std::path::Path = Box::leak(crate::testkit::scratch::fresh(name).into_boxed_path());
    (store, crate::testkit::accounts::accounts_dir_for_test(store))
}

/// Words that were said, with no send word and no sending.
pub(super) fn said(words: &str) -> Dictated {
    Dictated { words: words.into(), literal: words.into(), send: false }
}

/// Words that a send word ended: the words without it, the words as they were said, and Return after them.
pub(super) fn said_with_send_word(words: &str) -> Dictated {
    Dictated { words: words.into(), literal: format!("{words} send"), send: true }
}

/// Words after which Return follows because the setting says so (or `Send voice input` was pressed): no word of it was said.
fn said_with_the_setting(words: &str) -> Dictated {
    Dictated { words: words.into(), literal: words.into(), send: true }
}

/// What the window told the agent, as the words of each message.
pub(super) fn told_words() -> Vec<String> {
    said_so()
        .into_iter()
        .filter_map(|input| match input {
            Input::Say { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

/// A Thread that is up and ready, with `text` in its field and `selected` selected in it and the keyboard there, and the talk `TALK` begun.
pub(super) fn begun(cx: &mut TestAppContext, text: &str, selected: Range<usize>) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| {
            input.set_value(text, window, cx);
            input.set_selected_range(selected, cx);
            input.focus(window, cx);
        });
        view.update(cx, |view, _| view.empty = text.trim().is_empty());
        drawn_in(window, cx, 900.0);
        view.update(cx, |view, cx| view.dictation_begins(TALK, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    (guard, handle, view)
}

/// What the field holds.
pub(super) fn draft(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| view.read(cx).draft(cx))
}

/// What is selected in the field, in bytes.
fn selected(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Range<usize> {
    cx.update(|cx| view.read(cx).composer.read(cx).selected_range())
}

/// The person moves the caret, or selects words: no edit.
pub(super) fn select(cx: &mut TestAppContext, view: &Entity<ChatView>, range: Range<usize>) {
    cx.update(|cx| view.read(cx).composer.clone().update(cx, |input, cx| input.set_selected_range(range, cx)));
    cx.run_until_parked();
}

/// The person types `text` where the caret is, through the input method's own door, as every key and every word that is picked arrives.
pub(super) fn type_in(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str) {
    cx.update_window(handle, |_, window, cx| window.input(text, cx)).unwrap();
    cx.run_until_parked();
}

/// The person pastes `text` over what is selected.
fn paste(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| input.replace(text.to_string(), window, cx));
    })
    .unwrap();
    cx.run_until_parked();
}

/// The words of the talk come. Whether the keyboard is still in the pane (the window's word) is `same_place`.
fn arrive(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, same_place: bool, said: &Dictated) -> Wrote {
    arrive_with(cx, handle, view, same_place, said, &Corrections::default())
}

/// The same, with the corrected words that the window hands over with the words.
pub(super) fn arrive_with(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, same_place: bool, said: &Dictated, corrections: &Corrections) -> Wrote {
    let wrote = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.dictation_arrives(TALK, same_place, said, corrections, window, cx))).unwrap();
    cx.run_until_parked();
    wrote
}

/// The words that are kept over the field.
pub(super) fn kept(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<String> {
    cx.update(|cx| view.read(cx).kept_dictation_for_test())
}

/// Command-Z, as the system says it.
fn undo(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let key = if cfg!(target_os = "macos") { "cmd-z" } else { "ctrl-z" };
    cx.update_window(handle, |_, window, cx| window.press(key, cx)).unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_words_go_where_the_talk_began_whatever_was_written_before_that_place_and_after_it_and_undo_takes_back_the_words_alone(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-moves");
    let (_guard, handle, view) = begun(cx, "one two", 4..4);
    // The person goes to the front and writes before the place, and then to the end and writes after it.
    select(cx, &view, 0..0);
    type_in(cx, handle, "A ");
    select(cx, &view, 9..9);
    type_in(cx, handle, " three");
    assert_eq!(draft(cx, &view), "A one two three");
    assert_eq!(arrive(cx, handle, &view, true, &said("and a half")), Wrote::Written);
    assert_eq!(draft(cx, &view), "A one and a half two three", "the words are where the talk began, and what the person wrote is all there");
    assert_eq!(selected(cx, &view), 26..26, "the caret is where the person had it: at the end, after the words that came before it");
    assert_eq!(kept(cx, &view), None, "nothing is kept: the words are in the field");
    // The words are one step of undo, and the person's own steps are as they were.
    undo(cx, handle);
    assert_eq!(draft(cx, &view), "A one two three", "one Undo takes the words back and nothing else");
}

#[gpui_kit::test]
fn a_caret_that_was_not_at_the_end_is_where_the_words_go_and_the_caret_that_moved_on_is_not(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-caret");
    let (_guard, handle, view) = begun(cx, "start end", 6..6);
    // The person moves the caret to the very end, which is no edit: the words still go to the caret of the talk's beginning.
    select(cx, &view, 9..9);
    assert_eq!(arrive(cx, handle, &view, true, &said("middle")), Wrote::Written);
    assert_eq!(draft(cx, &view), "start middle end");
}

#[gpui_kit::test]
fn a_range_that_was_selected_is_written_over_while_its_words_stand_there_and_the_words_are_kept_when_they_do_not(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-range");
    let (_guard, handle, view) = begun(cx, "fix the logn test", 8..17);
    select(cx, &view, 0..0);
    type_in(cx, handle, "Please ");
    assert_eq!(draft(cx, &view), "Please fix the logn test");
    assert_eq!(arrive(cx, handle, &view, true, &said("login test")), Wrote::Written);
    assert_eq!(draft(cx, &view), "Please fix the login test ", "the words that were selected are the words that were written over, and the rest is as it was");
}

#[gpui_kit::test]
fn a_range_that_was_selected_and_then_changed_is_not_written_over_and_the_words_are_kept(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-range-changed");
    let (_guard, handle, view) = begun(cx, "fix the logn test", 8..17);
    select(cx, &view, 10..10);
    type_in(cx, handle, "x");
    assert_eq!(draft(cx, &view), "fix the loxgn test");
    assert_eq!(arrive(cx, handle, &view, true, &said("login test")), Wrote::Kept);
    assert_eq!(draft(cx, &view), "fix the loxgn test", "what the person wrote is not written over");
    assert_eq!(kept(cx, &view).as_deref(), Some("login test"), "the words are kept for the person to put in");
}

#[gpui_kit::test]
fn letters_with_more_than_one_byte_do_not_move_the_place_off_a_character(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-unicode");
    let text = "na\u{ef}ve caf\u{e9} \u{2014} ";
    let (_guard, handle, view) = begun(cx, text, text.len()..text.len());
    // An emoji (four bytes) and a combining accent are written before the place.
    select(cx, &view, 0..0);
    type_in(cx, handle, "\u{1f642} ");
    select(cx, &view, 0..0);
    type_in(cx, handle, "e\u{301} ");
    assert_eq!(arrive(cx, handle, &view, true, &said("\u{e7}a va")), Wrote::Written);
    assert_eq!(draft(cx, &view), "e\u{301} \u{1f642} na\u{ef}ve caf\u{e9} \u{2014} \u{e7}a va ", "the words stand after the dash, and no character is split");
}

#[gpui_kit::test]
fn a_paste_before_the_place_moves_it_and_the_words_still_go_where_the_talk_began(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-paste");
    let big = "a line that was pasted\n".repeat(200);
    let (_guard, handle, view) = begun(cx, "first ", 6..6);
    select(cx, &view, 0..0);
    paste(cx, handle, &view, &big);
    assert_eq!(arrive(cx, handle, &view, true, &said("second")), Wrote::Written);
    assert_eq!(draft(cx, &view), format!("{big}first second "), "the words are after `first`, wherever the paste put it");
}

#[gpui_kit::test]
fn what_is_written_at_the_place_is_where_the_words_were_to_go_and_they_are_kept(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-at-the-place");
    let (_guard, handle, view) = begun(cx, "first ", 6..6);
    paste(cx, handle, &view, "pasted ");
    assert_eq!(arrive(cx, handle, &view, true, &said("second")), Wrote::Kept);
    assert_eq!(draft(cx, &view), "first pasted ", "what was pasted is not broken into");
    assert_eq!(kept(cx, &view).as_deref(), Some("second"));
}

#[gpui_kit::test]
fn a_draft_that_is_back_to_what_it_was_when_the_talk_began_finds_the_place_again(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-undone");
    let (_guard, handle, view) = begun(cx, "one two", 4..4);
    type_in(cx, handle, "x");
    assert_eq!(draft(cx, &view), "one xtwo");
    undo(cx, handle);
    assert_eq!(draft(cx, &view), "one two", "the letter is taken back");
    assert_eq!(arrive(cx, handle, &view, true, &said("and")), Wrote::Written);
    assert_eq!(draft(cx, &view), "one and two");
}

#[gpui_kit::test]
fn letters_that_an_input_method_has_marked_are_not_written_through_and_the_words_wait_for_the_person(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-marked");
    let (_guard, handle, view) = begun(cx, "start end", 6..6);
    // The person goes to the front and begins a word of an input method there: away from the place, so that the place stands, but the field holds letters that are not words yet.
    select(cx, &view, 0..0);
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| input.replace_and_mark_text_in_range(None, "ni", Some(2..2), window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(arrive(cx, handle, &view, true, &said("middle")), Wrote::Kept);
    assert_eq!(draft(cx, &view), "nistart end", "the letters that are marked are as they were");
    let marked = cx.update_window(handle, |_, window, cx| view.read(cx).composer.clone().update(cx, |input, cx| input.marked_text_range(window, cx)).is_some()).unwrap();
    assert!(marked, "and they are still marked: the composition is the person's");
    assert_eq!(kept(cx, &view).as_deref(), Some("middle"));
}

#[gpui_kit::test]
fn a_send_word_sends_only_what_the_field_held_when_the_talk_began_with_the_words_the_only_change(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-send");
    let (_guard, handle, view) = begun(cx, "", 0..0);
    assert_eq!(arrive(cx, handle, &view, true, &said_with_send_word("fix the login")), Wrote::Sent);
    assert_eq!(told_words(), ["fix the login"], "the words went to the agent, and the send word did not");
    assert_eq!(draft(cx, &view), "", "and the field is empty again");
}

#[gpui_kit::test]
fn a_send_word_after_the_draft_was_edited_sends_nothing_and_the_words_are_kept_with_the_word_in_them(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-send-edited");
    let (_guard, handle, view) = begun(cx, "note ", 5..5);
    select(cx, &view, 0..0);
    type_in(cx, handle, "A ");
    assert_eq!(arrive(cx, handle, &view, true, &said_with_send_word("fix the login")), Wrote::Kept);
    assert_eq!(told_words(), Vec::<String>::new(), "nothing was sent: the draft is not what it was when the person said send");
    assert_eq!(draft(cx, &view), "A note ", "and nothing was written in it");
    assert_eq!(kept(cx, &view).as_deref(), Some("fix the login send"), "the words are kept as they were said, the send word in them: the person reads them and takes it out");
}

#[gpui_kit::test]
fn a_send_word_after_a_file_was_attached_sends_nothing_and_the_words_are_kept(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-send-files");
    let (_guard, handle, view) = begun(cx, "", 0..0);
    let file = a_file("notes.txt");
    cx.update(|cx| view.update(cx, |view, cx| view.attach(&[file], cx)));
    cx.run_until_parked();
    assert_eq!(arrive(cx, handle, &view, true, &said_with_send_word("fix the login")), Wrote::Kept);
    assert_eq!(told_words(), Vec::<String>::new(), "a message with a file that was not there is not sent by a word that was said before");
    assert_eq!(draft(cx, &view), "");
    assert_eq!(kept(cx, &view).as_deref(), Some("fix the login send"));
}

#[gpui_kit::test]
fn a_send_word_after_a_question_came_sends_nothing_because_a_send_lets_the_question_go_and_the_words_are_kept(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-send-question");
    let (_guard, handle, view) = begun(cx, "", 0..0);
    // The agent asks while the person is still talking: the person has not seen the question, and a send would let it go.
    let terminal = cx.update(|cx| view.read(cx).terminal.clone());
    let ask = Event::Ask {
        id: 41,
        what: AskKind::Question,
        title: "Which screenshot?".into(),
        details: vec![],
        offers: vec!["Left".into(), "Right".into()],
        shape: chat::Shape::default(),
    };
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[ask], cx)));
    cx.run_until_parked();
    assert_eq!(arrive(cx, handle, &view, true, &said_with_send_word("the left one")), Wrote::Kept);
    assert!(said_so().is_empty(), "nothing was told to the agent: the question was neither answered nor let go of");
    assert_eq!(draft(cx, &view), "");
    assert_eq!(kept(cx, &view).as_deref(), Some("the left one send"));
}

#[gpui_kit::test]
fn a_send_that_the_setting_asks_for_is_not_done_where_the_draft_was_edited_and_the_words_are_written_all_the_same(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-send-setting");
    let (_guard, handle, view) = begun(cx, "note ", 5..5);
    select(cx, &view, 0..0);
    type_in(cx, handle, "A ");
    assert_eq!(arrive(cx, handle, &view, true, &said_with_the_setting("fix the login")), Wrote::Written);
    assert_eq!(told_words(), Vec::<String>::new(), "no word of it was said: the setting does not send a draft that has other words in it");
    assert_eq!(draft(cx, &view), "A note fix the login", "the words are written where the talk began, with no space after them that nothing follows");
    assert_eq!(kept(cx, &view), None);
}

#[gpui_kit::test]
fn the_keyboard_that_left_the_pane_even_for_a_moment_keeps_the_words_in_the_thread_and_writes_nothing(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-left");
    let (_guard, handle, view) = begun(cx, "one ", 4..4);
    assert_eq!(arrive(cx, handle, &view, false, &said_with_send_word("fix the login")), Wrote::Kept, "the window says the keyboard is not where it was");
    assert_eq!(draft(cx, &view), "one ");
    assert_eq!(told_words(), Vec::<String>::new());
    assert_eq!(kept(cx, &view).as_deref(), Some("fix the login send"));
}

#[gpui_kit::test]
fn a_talk_that_was_given_up_or_whose_words_came_once_has_no_second_word_here(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-given-up");
    let (_guard, handle, view) = begun(cx, "one ", 4..4);
    // Cancelled: nothing of it comes later.
    cx.update(|cx| view.update(cx, |view, _| view.dictation_ends(TALK)));
    assert_eq!(arrive(cx, handle, &view, true, &said("fix the login")), Wrote::Gone);
    assert_eq!((draft(cx, &view), kept(cx, &view)), ("one ".to_string(), None), "a talk that was given up leaves nothing in the field and nothing kept");
    // A talk that begins again: its words come once, and a second call for them is no new phrase.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.dictation_begins(TALK, window, cx))).unwrap();
    assert_eq!(arrive(cx, handle, &view, true, &said("fix")), Wrote::Written);
    assert_eq!(arrive(cx, handle, &view, true, &said("fix")), Wrote::Gone, "the same words twice are written once");
    assert_eq!(draft(cx, &view), "one fix ");
}

#[gpui_kit::test]
fn the_words_of_an_older_talk_find_no_place_and_leave_the_place_of_the_newer_one_alone(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-newer");
    let (_guard, handle, view) = begun(cx, "one ", 4..4);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.dictation_begins(TALK + 1, window, cx))).unwrap();
    assert_eq!(arrive(cx, handle, &view, true, &said("old words")), Wrote::Gone);
    let wrote = cx
        .update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.dictation_arrives(TALK + 1, true, &said("new words"), &Corrections::default(), window, cx)))
        .unwrap();
    assert_eq!(wrote, Wrote::Written);
    assert_eq!(draft(cx, &view), "one new words ");
}

#[gpui_kit::test]
fn another_agent_in_the_same_view_gets_neither_the_final_nor_the_recovery_strip(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-replaced-agent");
    let (_guard, handle, view) = begun(cx, "Ω", 0..0);
    let terminal = cx.update(|cx| view.read(cx).terminal.clone());
    let replacement = Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[replacement], cx)));
    cx.run_until_parked();
    let before = draft(cx, &view);
    assert_eq!(arrive(cx, handle, &view, false, &said_with_send_word("private note")), Wrote::Gone);
    assert_eq!(kept(cx, &view), None);
    assert_eq!(draft(cx, &view), before);
    assert!(told_words().is_empty());
}

#[gpui_kit::test]
fn an_account_that_was_switched_or_taken_away_since_the_talk_began_keeps_the_words_and_writes_nothing(cx: &mut TestAppContext) {
    let (store, _guard_of_the_store) = own_accounts("dictation-seat-account");
    let now = crate::limits::now();
    crate::accounts::add_in(store, Product::Claude, "alpha", now).unwrap();
    crate::accounts::add_in(store, Product::Claude, "beta", now).unwrap();
    crate::accounts::use_profile_in(store, Product::Claude, "alpha", now).unwrap();
    let (_guard, handle, view) = begun(cx, "one ", 4..4);
    crate::accounts::use_profile_in(store, Product::Claude, "beta", now).unwrap();
    assert_eq!(arrive(cx, handle, &view, true, &said_with_send_word("fix the login")), Wrote::Kept, "the Thread runs on another account than the one the talk began on");
    assert_eq!(draft(cx, &view), "one ");
    assert_eq!(told_words(), Vec::<String>::new());
    assert_eq!(kept(cx, &view).as_deref(), Some("fix the login send"));
    // A second phrase for the same Thread is added to the first, and nothing that was said is lost to the one after it.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.dictation_begins(TALK + 1, window, cx))).unwrap();
    let wrote = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.dictation_arrives(TALK + 1, false, &said("and the tests"), &Corrections::default(), window, cx))).unwrap();
    assert_eq!(wrote, Wrote::Kept);
    assert_eq!(kept(cx, &view).as_deref(), Some("fix the login send and the tests"));
}

#[gpui_kit::test]
fn a_thread_that_began_on_no_account_and_has_the_same_one_still_is_the_same_thread(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-no-account");
    let (_guard, handle, view) = begun(cx, "one ", 4..4);
    assert_eq!(arrive(cx, handle, &view, true, &said("two")), Wrote::Written, "no account is the same as no account");
    assert_eq!(draft(cx, &view), "one two ");
}

#[gpui_kit::test]
fn where_another_field_of_the_thread_had_the_keyboard_the_words_are_typed_there_while_it_has_it_and_kept_when_it_does_not(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-find");
    let (_guard, handle, view) = begun(cx, "one ", 4..4);
    // The bar of the find has the keyboard when the talk begins.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.open_find(window, cx));
        view.update(cx, |view, cx| view.dictation_begins(TALK, window, cx));
    })
    .unwrap();
    assert_eq!(arrive(cx, handle, &view, true, &said("login")), Wrote::Written, "typed where the keyboard is, as it always was");
    assert_eq!(draft(cx, &view), "one ", "the field under the conversation is not touched");
    let found = cx.update(|cx| view.read(cx).find_field.read(cx).text().to_string());
    assert!(found.contains("login"), "the words are in the bar of the find: {found:?}");
    // A send word sends the message, and the bar of the find is not the message: it is typed there as a word, and nothing is sent.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.dictation_begins(TALK + 1, window, cx))).unwrap();
    let wrote = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.dictation_arrives(TALK + 1, true, &said_with_send_word("again"), &Corrections::default(), window, cx))).unwrap();
    assert_eq!(wrote, Wrote::Written);
    let found = cx.update(|cx| view.read(cx).find_field.read(cx).text().to_string());
    assert!(found.contains("again send"), "the send word is among the words that are looked for: {found:?}");
    assert!(said_so().is_empty(), "and nothing was sent");
    // The keyboard goes back to the field of the message while the talk goes on.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.dictation_begins(TALK, window, cx))).unwrap();
    cx.update_window(handle, |_, window, cx| window.press("escape", cx)).unwrap();
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| input.focus(window, cx));
    })
    .unwrap();
    assert_eq!(arrive(cx, handle, &view, true, &said("password")), Wrote::Kept, "the keyboard is not where the talk began");
    assert_eq!(draft(cx, &view), "one ");
    assert_eq!(kept(cx, &view).as_deref(), Some("password"));
}

#[gpui_kit::test]
fn kept_words_stand_over_the_field_with_dismiss_and_insert_and_insert_puts_them_in_at_the_caret_without_sending(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-kept-insert");
    let (_guard, handle, view) = begun(cx, "one two", 3..3);
    assert_eq!(arrive(cx, handle, &view, false, &said_with_send_word("fix the login")), Wrote::Kept);
    let drawn = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    for name in ["chat-dictation-kept", "chat-dictation-kept-words", "chat-dictation-kept-insert", "chat-dictation-kept-dismiss"] {
        assert!(drawn.contains_key(name), "{name} is drawn: {:?}", names_with(&drawn, "chat-dictation"));
    }
    let (strip, field) = (drawn["chat-dictation-kept"], drawn["chat-field"]);
    assert!(strip.1 + strip.3 <= field.1 + 0.5, "the line stands over the field, where the listening strip stood: {strip:?} {field:?}");
    // The person has moved the caret meanwhile: the words go in at the caret, after what is selected, and nothing is sent.
    select(cx, &view, 4..7);
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-dictation-kept-insert")).unwrap();
    cx.run_until_parked();
    assert_eq!(draft(cx, &view), "one two fix the login send ", "put in at the caret, with the send word among them, and what was selected is still there");
    assert_eq!(kept(cx, &view), None);
    assert_eq!(told_words(), Vec::<String>::new(), "Insert never sends");
    let gone = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    assert!(!gone.contains_key("chat-dictation-kept"), "the line goes with the words: {:?}", names_with(&gone, "chat-dictation"));
    // One step of undo takes them out again.
    undo(cx, handle);
    assert_eq!(draft(cx, &view), "one two");
}

#[gpui_kit::test]
fn dismiss_lets_the_kept_words_go_and_changes_nothing_in_the_field(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-kept-dismiss");
    let (_guard, handle, view) = begun(cx, "one two", 7..7);
    assert_eq!(arrive(cx, handle, &view, false, &said("fix the login")), Wrote::Kept);
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0);
        click_on(window, cx, "chat-dictation-kept-dismiss");
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!((draft(cx, &view), kept(cx, &view)), ("one two".to_string(), None));
}

#[gpui_kit::test]
fn tab_puts_kept_words_in_and_escape_lets_them_go_and_neither_does_anything_where_the_letters_are_marked(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-seat-kept-keys");
    let (_guard, handle, view) = begun(cx, "one ", 4..4);
    assert_eq!(arrive(cx, handle, &view, false, &said("fix the login")), Wrote::Kept);
    // Letters of an input method are marked in the field: Tab and Escape are the method's then.
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| input.replace_and_mark_text_in_range(None, "ni", Some(2..2), window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    // Neither key is ours while letters are marked: the method takes them (a press of Escape through the test window would end the composition, which a real one never lets through).
    let (inserted, dismissed) = cx
        .update_window(handle, |_, window, cx| view.update(cx, |view, cx| (view.insert_kept_by_key(window, cx), view.dismiss_kept_by_key(cx))))
        .unwrap();
    assert_eq!((inserted, dismissed), (false, false), "Tab and Escape do nothing to the kept words in the middle of a composition");
    assert_eq!(kept(cx, &view).as_deref(), Some("fix the login"));
    assert_eq!(draft(cx, &view), "one ni");
    // The composition ends with the word that was picked, and the keys are ours again.
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| input.replace_text_in_range(None, "\u{4f60}", window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(draft(cx, &view), "one \u{4f60}", "the word that was picked took the place of the letters");
    cx.update_window(handle, |_, window, cx| window.press("tab", cx)).unwrap();
    cx.run_until_parked();
    assert_eq!(draft(cx, &view), "one \u{4f60} fix the login ", "Tab puts the words in at the caret, with a space between them and the word before");
    assert_eq!(kept(cx, &view), None);
    assert_eq!(arrive(cx, handle, &view, true, &said("and run it")), Wrote::Gone, "that talk is over: its place was used by the words that came");
    // A second phrase is kept (the person wrote at the caret in the time between), and Escape lets it go.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.dictation_begins(TALK + 1, window, cx))).unwrap();
    type_in(cx, handle, "x");
    let wrote = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.dictation_arrives(TALK + 1, true, &said("and run it"), &Corrections::default(), window, cx))).unwrap();
    assert_eq!(wrote, Wrote::Kept);
    assert_eq!(kept(cx, &view).as_deref(), Some("and run it"));
    cx.update_window(handle, |_, window, cx| window.press("escape", cx)).unwrap();
    cx.run_until_parked();
    assert_eq!((kept(cx, &view), told_words()), (None, Vec::<String>::new()), "Escape dismissed them, and it was not the stop of an agent");
    assert_eq!(draft(cx, &view), "one \u{4f60} fix the login x");
}

#[gpui_kit::test]
fn cancelled_and_duplicate_results_leave_the_accepted_disk_record_alone(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("dictation-durable-field");
    let _accounts = own_accounts("dictation-durable-field");
    let (_guard, handle, view) = begun(cx, "", 0..0);
    let keys = cx.update(|cx| view.read(cx).draft_keys_all(cx));
    let disk = || crate::scrollsave::read_chat_draft_in(drafts.path(), &keys).unwrap();
    assert_eq!(arrive(cx, handle, &view, true, &said("check indexes")), Wrote::Written);
    let accepted = disk();
    assert_eq!(accepted.text, draft(cx, &view));
    assert!(!accepted.text.is_empty());
    assert_eq!(arrive(cx, handle, &view, true, &said("duplicate")), Wrote::Gone);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| {
        view.dictation_begins(TALK, window, cx);
        view.dictation_ends(TALK);
    })).unwrap();
    assert_eq!(arrive(cx, handle, &view, true, &said("late result")), Wrote::Gone);
    cx.update(|cx| view.read(cx).draft_save_now(cx));
    assert_eq!(disk(), accepted);
}
