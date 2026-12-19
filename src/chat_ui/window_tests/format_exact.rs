//! What the agent is told of a draft that was formatted, and what the field holds while it is: the buttons write Markdown and nothing else, the same command twice and Undo and Redo give
//! the words back byte for byte (Cyrillic and emoji, quotes, doubled spaces and tabs), the chip of a mention that stands beside the words stays a chip, a long paste stays a file that goes
//! with them, and a draft that was saved and comes back is the same words. No agent runs: what the window tells it is read from `said_so`. What the commands are as plain data is
//! `tests/prompt_marks_exact.rs`.

use super::code_keys::{chosen, code_window, selection, told_after};
use super::edit_and_revert::click_named;
use super::format_keys::{field_with, select, undo, words};
use super::send_flip::say as said;
use super::*;
use crate::chat_offer::Offer;
use crate::chat_ui::format_bar::{self, Action, Button};
use gpui_kit::component::input::Redo;
use std::ops::Range;

/// Where `needle` stands in `text`.
fn of(text: &str, needle: &str) -> Range<usize> {
    let at = text.find(needle).unwrap_or_else(|| panic!("{needle:?} is in {text:?}"));
    at..at + needle.len()
}

/// The key that brings back what Undo took: the Redo of the field.
fn redo(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    dispatch_action(cx, handle, Box::new(Redo));
}

/// The words in `range` are selected, the window is drawn, and the command of `action` is run as a pointer runs it: by its button where the bar has one, and by its line in the menu
/// of the rest where it has not.
fn press_button(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, range: Range<usize>, action: Action) {
    let direct = format_bar::buttons(false, None).contains(&Button::Do(action));
    cx.update_window(handle, |_, window, cx| {
        select(view, range, cx);
        let _ = frames_of(window, cx);
        if direct {
            click_named(window, cx, action.id());
        }
    })
    .unwrap();
    cx.run_until_parked();
    if !direct {
        super::format_bar_window::pick_from_the_rest(cx, handle, action);
    }
}

/// Words that a text box is hard on: two scripts, an emoji, quotes of three kinds, doubled spaces and a tab.
const HARD: &str = "привет, «мир» 🦀 \"quoted\"  'single'\tdone  ok";

/// Words of HARD that run across a guillemet, a space and an emoji.
const SPAN: &str = "мир» 🦀";

#[gpui_kit::test]
fn the_agent_is_told_the_markdown_that_the_buttons_wrote_and_every_other_byte_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, view) = code_window(cx, HARD, 0..0);
    press_button(cx, handle, &view, of(HARD, "мир"), Action::Bold);
    let bold = HARD.replacen("мир", "**мир**", 1);
    assert_eq!(words(&view, cx), bold);
    assert_eq!(chosen(&view, cx), "мир", "the words that were marked are still selected");
    press_button(cx, handle, &view, of(&bold, "🦀"), Action::Code);
    let marked = bold.replacen("🦀", "`🦀`", 1);
    assert_eq!(words(&view, cx), marked);
    press_button(cx, handle, &view, of(&marked, "done  ok"), Action::Italic);
    let expected = marked.replacen("done  ok", "*done  ok*", 1);
    assert_eq!(words(&view, cx), expected, "the doubled space inside the words is kept");
    assert_eq!(told_after(cx, handle, "enter"), vec![said(&expected)], "and the agent is told those very bytes");
}

#[gpui_kit::test]
fn the_same_button_twice_and_undo_and_redo_give_the_words_back_byte_for_byte(cx: &mut TestAppContext) {
    for action in [Action::Bold, Action::Italic, Action::Underline, Action::Strike, Action::Code] {
        let (_guard, handle, view) = code_window(cx, HARD, 0..0);
        press_button(cx, handle, &view, of(HARD, SPAN), action);
        let once = words(&view, cx);
        assert_eq!(chosen(&view, cx), SPAN, "{action:?}: the words are still the selection");
        press_button(cx, handle, &view, of(&once, SPAN), action);
        let twice = words(&view, cx);
        assert_ne!(once, HARD, "{action:?} wrote its marks");
        assert_eq!(twice, HARD, "{action:?} twice is the words as they were");
        undo(cx, handle);
        assert_eq!(words(&view, cx), once, "{action:?}: Undo takes the second press back, and only it");
        undo(cx, handle);
        assert_eq!(words(&view, cx), HARD, "{action:?}: and the first");
        redo(cx, handle);
        assert_eq!(words(&view, cx), once, "{action:?}: Redo brings the first back");
        redo(cx, handle);
        assert_eq!(words(&view, cx), HARD, "{action:?}: and the second");
    }
}

/// A window whose field holds `see @README.md  and so on`, the file one chip of it, as it stands there when it is chosen from the list of an `@`.
fn with_a_file_chip(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, view) = field_with(cx, "see @REA and so on", 0..0);
    cx.update_window(handle, |_, window, cx| {
        let written = view.update(cx, |view, cx| view.write_chip(&Offer::File("README.md".to_string()), 4..8, window, cx));
        assert!(written, "the file is written as a chip");
    })
    .unwrap();
    (guard, handle, view)
}

/// The chips that the field holds: where each stands in the words, and what it stands for.
fn chips(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<(Range<usize>, String)> {
    cx.update(|cx| view.read(cx).composer.read(cx).tokens().iter().map(|span| (span.range(), span.token().text().to_string())).collect())
}

#[gpui_kit::test]
fn a_chip_beside_the_words_that_are_formatted_stays_a_chip_where_it_stood(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_file_chip(cx);
    let before = words(&view, cx);
    let chip = chips(cx, &view);
    assert_eq!(chip.len(), 1, "{chip:?}");
    press_button(cx, handle, &view, of(&before, "and so on"), Action::Bold);
    assert_eq!(words(&view, cx), before.replacen("and so on", "**and so on**", 1));
    assert_eq!(chips(cx, &view), chip, "the chip is where it was, as one piece");
    undo(cx, handle);
    assert_eq!(words(&view, cx), before);
    assert_eq!(chips(cx, &view), chip, "and after Undo");
}

#[gpui_kit::test]
fn words_that_hold_a_chip_keep_what_it_stands_for_when_they_are_formatted_and_when_it_is_taken_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = with_a_file_chip(cx);
    let before = words(&view, cx);
    let chip = chips(cx, &view);
    press_button(cx, handle, &view, 0..before.len(), Action::Bold);
    assert_eq!(words(&view, cx), format!("**{before}**"), "the words that the chip stands for are written as they were");
    undo(cx, handle);
    assert_eq!(words(&view, cx), before);
    assert_eq!(chips(cx, &view), chip, "Undo gives the chip back");
}

/// A text of fifty lines, long enough to be a chip.
fn long(tag: &str) -> String {
    (1..=50).map(|n| format!("{tag} line {n:04}: the quick brown fox jumps over it\n")).collect()
}

#[gpui_kit::test]
fn a_long_paste_stays_a_file_that_goes_with_the_formatted_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = code_window(cx, "what is this", 0..0);
    cx.update_window(handle, |_, window, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(long("alpha")));
        window.press(&crate::testkit::chords::secondary("v"), cx);
    })
    .unwrap();
    cx.run_until_parked();
    let kept = cx.update(|cx| view.read(cx).files.len());
    assert_eq!(kept, 1, "the paste is a file");
    let text = words(&view, cx);
    press_button(cx, handle, &view, of(&text, "this"), Action::Bold);
    assert_eq!(words(&view, cx), text.replacen("this", "**this**", 1));
    forget_told();
    cx.update_window(handle, |_, window, cx| window.press("enter", cx)).unwrap();
    cx.run_until_parked();
    let told = said_so();
    assert!(matches!(told.as_slice(), [chat::Input::Say { text: sent, files }] if sent.contains("what is **this**") && files.len() == 1), "{told:?}");
}

#[gpui_kit::test]
fn a_formatted_draft_that_was_saved_comes_back_as_the_same_words_with_no_bar_over_them(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("format-exact");
    let (_guard, handle, view) = code_window(cx, HARD, 0..0);
    press_button(cx, handle, &view, of(HARD, "мир"), Action::Bold);
    let held = words(&view, cx);
    cx.update(|cx| view.read(cx).draft_save_now(cx));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
            view.draft_keys.clear();
            view.draft_edited = false;
            view.empty = true;
            view.draft_restore(window, cx);
        });
        let _ = frames_of(window, cx);
    })
    .unwrap();
    assert_eq!(words(&view, cx), held, "the words come back as they were saved, marks and all");
    cx.update_window(handle, |_, window, cx| {
        let boxes = frames_of(window, cx);
        assert!(!boxes.keys().any(|name| name.starts_with("chat-format-")), "a restored draft has a caret and no bar");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_formatted_draft_put_aside_with_control_s_comes_back_as_the_same_words(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("format-exact-stash");
    let (_guard, handle, view) = code_window(cx, HARD, 0..0);
    press_button(cx, handle, &view, of(HARD, SPAN), Action::Italic);
    let held = words(&view, cx);
    assert_ne!(held, HARD, "the words were formatted");
    let kept = selection(&view, cx);
    super::draft_stash::key(cx, handle, "ctrl-s");
    assert_eq!(words(&view, cx), "", "the words are put aside");
    super::draft_stash::key(cx, handle, "ctrl-s");
    assert_eq!(words(&view, cx), held, "and are in the field again as they were, marks and all");
    assert_eq!(selection(&view, cx), kept, "with the same words selected");
}

/// Quotes `words` into the draft of the window the way a feature outside the field does, and says whether anything was written.
fn quote(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) -> bool {
    let written = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.quote_into_draft(words, window, cx))).unwrap();
    cx.run_until_parked();
    written
}

#[gpui_kit::test]
fn a_quote_written_into_the_draft_is_one_step_of_undo_and_the_caret_is_where_the_comment_goes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = code_window(cx, "my reply", 8..8);
    assert!(quote(cx, handle, &view, "one\ntwo"));
    let first = "my reply\n\n> one\n> two\n\n";
    assert_eq!(words(&view, cx), first);
    assert_eq!(selection(&view, cx), first.len()..first.len(), "the caret is on the line for the comment");
    // A second quote goes after the first, one blank line apart, and the comment is typed between them like any words.
    assert!(quote(cx, handle, &view, "three"));
    assert_eq!(words(&view, cx), format!("{first}> three\n\n"));
    undo(cx, handle);
    assert_eq!(words(&view, cx), first, "one undo takes the second quote back, and only it");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "my reply", "and the next the first");
    assert!(!quote(cx, handle, &view, " \n"), "words of blanks are not quoted");
    assert_eq!(words(&view, cx), "my reply");
}

#[gpui_kit::test]
fn a_quote_goes_to_the_end_of_the_draft_while_the_keyboard_is_not_in_the_field_and_takes_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = code_window(cx, "my reply", 2..2);
    cx.update_window(handle, |_, window, cx| window.blur(cx)).unwrap();
    assert!(!cx.update_window(handle, |_, window, cx| view.read(cx).focus.is_focused(window)).unwrap(), "the keyboard is not in the field");
    assert!(quote(cx, handle, &view, "w"));
    assert_eq!(words(&view, cx), "my reply\n\n> w\n\n", "the field had not the keyboard: the quote went to the end");
    assert!(cx.update_window(handle, |_, window, cx| view.read(cx).focus.is_focused(window)).unwrap(), "and the field has the keyboard now");
}

/// A turn at work, and three follow-ups that wait behind it.
fn three_wait() -> Vec<Event> {
    let user = |text: &str, queued: bool| Event::User { text: text.into(), queued, files: Vec::new() };
    vec![user("Running turn", false), Event::Working { doing: Some("Inspecting".into()), secs: 3 }, user("one", true), user("two", true), user("three", true)]
}

/// A window of the app's own keys with `draft` in the field (the caret at the byte 4) and the second message that waits taken back into the field to be changed: the field holds
/// `message`, the caret at its end, and nothing has been told since.
fn changing_two(cx: &mut TestAppContext, draft: &str, message: &str) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, _terminal, view) = chat_window(cx, true, three_wait());
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| {
                input.set_value(draft, window, cx);
                input.set_selected_range(4..4, cx);
            });
            view.empty = false;
            view.queue_edit(1, "two".into(), Vec::new(), window, cx);
            view.composer.update(cx, |input, cx| input.set_value(message, window, cx));
        });
        let _ = frames_of(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    forget_told();
    (guard, handle, view)
}

/// The window has told the agent that the message at the second place of the queue goes again with `text`, and moved it back to the place it had, by the words that it told (MENDED to the new
/// fact: the move used to name none and went by the places alone).
fn told_again(text: &str) -> Vec<chat::Input> {
    vec![said(text), chat::Input::QueueMove { from: 2, to: 1, text: Some(text.to_string()) }]
}

#[gpui_kit::test]
fn a_message_taken_back_to_be_changed_can_be_formatted_and_goes_again_with_its_marks_where_it_stood(cx: &mut TestAppContext) {
    let (_guard, handle, view) = changing_two(cx, "half a thought", "two");
    press_button(cx, handle, &view, 0..3, Action::Bold);
    assert_eq!(words(&view, cx), "**two**", "the words of the message are formatted like any words of the field");
    // The caret goes to the end, so that no bar is over the words, and Return sends the message.
    cx.update_window(handle, |_, window, cx| {
        select(&view, 7..7, cx);
        let _ = frames_of(window, cx);
    })
    .unwrap();
    forget_told();
    cx.update_window(handle, |_, window, cx| window.press("enter", cx)).unwrap();
    cx.run_until_parked();
    assert_eq!(said_so(), told_again("**two**"));
    assert_eq!(words(&view, cx), "half a thought", "the draft that was held apart is in the field again, as it was");
    assert_eq!(selection(&view, cx), 4..4, "with its caret");
}

#[gpui_kit::test]
fn escape_puts_a_formatted_message_back_as_it_was_told_and_the_draft_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, view) = changing_two(cx, "half a thought", "two");
    press_button(cx, handle, &view, 0..3, Action::Italic);
    assert_eq!(words(&view, cx), "*two*");
    cx.update_window(handle, |_, window, cx| {
        select(&view, 5..5, cx);
        let _ = frames_of(window, cx);
    })
    .unwrap();
    forget_told();
    cx.update_window(handle, |_, window, cx| window.press("escape", cx)).unwrap();
    cx.run_until_parked();
    assert_eq!(said_so(), told_again("two"), "the message goes back as it was told, without the marks");
    assert_eq!(words(&view, cx), "half a thought");
}

#[gpui_kit::test]
fn return_in_a_message_that_holds_code_is_a_line_and_the_other_key_tells_the_message_as_it_is(cx: &mut TestAppContext) {
    let message = "```sh\n  ls\n```";
    let (_guard, handle, view) = changing_two(cx, "half a thought", message);
    let caret = message.find("ls").unwrap() + 2;
    cx.update_window(handle, |_, window, cx| {
        select(&view, caret..caret, cx);
        let _ = frames_of(window, cx);
    })
    .unwrap();
    assert!(told_after(cx, handle, "enter").is_empty(), "Return in the code sends nothing");
    assert_eq!(words(&view, cx), "```sh\n  ls\n  \n```");
    assert_eq!(told_after(cx, handle, "secondary-enter"), told_again("```sh\n  ls\n  \n```"), "the other key tells the message with every byte");
    assert_eq!(words(&view, cx), "half a thought");
}

#[gpui_kit::test]
fn marked_words_that_are_copied_and_pasted_are_the_same_bytes_and_one_undo_takes_the_paste_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = code_window(cx, HARD, 0..0);
    press_button(cx, handle, &view, of(HARD, SPAN), Action::Bold);
    let marked = words(&view, cx);
    assert!(marked.contains(&format!("**{SPAN}**")));
    cx.update_window(handle, |_, window, cx| {
        select(&view, 0..marked.len(), cx);
        window.press(&crate::testkit::chords::secondary("c"), cx);
        assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()), Some(marked.clone()), "what is copied is the words with their marks, every byte");
        select(&view, marked.len()..marked.len(), cx);
        window.press(&crate::testkit::chords::secondary("v"), cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(words(&view, cx), format!("{marked}{marked}"), "and pasted as they were");
    undo(cx, handle);
    assert_eq!(words(&view, cx), marked, "one undo takes the paste back");
}
