//! The citations of the Thread that is open (`view_cite`): what Quote makes of words that stand whole in a message, the comment of each chip, the way to the passage and back, and what the chips
//! keep company with (a draft, a stash, an undo, a message that is sent). No agent runs: the Thread is told by hand, what the window says to the agent is read with `said_so`, and the files that
//! chips are made of are in a folder of this run's own.

use super::draft_stash::{field, key, thread_of, write};
use super::edit_and_revert::click_named;
use super::menus_and_slash::write_and_send;
use super::*;
use crate::chat_ui::thread_refs::{cite, passages};
use crate::cited::Whose;

/// What the agent said: four paragraphs, the last two the same.
const ANSWER: &str = "The answer is forty-two.\n\nThe second paragraph says forty-two again.\n\nSame line.\n\nSame line.";

fn turn() -> Vec<Event> {
    vec![
        Event::User { text: "Plan the move".into(), queued: false, files: Vec::new() },
        Event::Said { text: ANSWER.into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The Thread with the turn above, with the keyboard in the field.
fn opened(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut said = vec![Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
    said.extend(turn());
    thread_of(cx, said, true)
}

/// Quote on `words`, selected in the answer (the item 1), with the pointer let go `how_far` (0 to 1) down it.
pub(super) fn quote(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str, how_far: f32) {
    cx.update_window(handle, |_, window, cx| {
        let (top, bottom) = view.read(cx).spans.borrow().span_of(1).expect("the row of the answer was drawn");
        let at = gpui_kit::point(px(400.0), px(top + (bottom - top) * how_far));
        view.update(cx, |view, cx| {
            view.picked = Some(cursor::Picked::new(words, at));
            cx.notify();
        });
        window.render_frame(cx);
        click_named(window, cx, "chat-selection-quote");
    })
    .unwrap();
    cx.run_until_parked();
}

pub(super) fn chips(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).attached())
}

pub(super) fn made_of(path: &str) -> cite::Made {
    cite::read(path).unwrap_or_else(|| panic!("{path} holds a citation"))
}

/// The comment of the chip at `at`, written through the pencil and the keys: the pencil is pressed, the words are typed and Return keeps them.
pub(super) fn comment(cx: &mut TestAppContext, handle: AnyWindowHandle, at: usize, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        click_named(window, cx, &format!("chat-cite-edit-{at}"));
        window.input(words, cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// The comment of the chip at `at` changed in place: the pencil is pressed, the field opens with the words that stand and the caret at their end, so they are taken away with Backspace, `words` are
/// typed in their place (none is a comment taken away) and Return keeps them.
fn rewrite(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, at: usize, words: &str) {
    let standing = made_of(&chips(cx, view)[at]).cited.comment.chars().count();
    cx.update_window(handle, |_, window, cx| {
        click_named(window, cx, &format!("chat-cite-edit-{at}"));
        for _ in 0..standing {
            window.press("backspace", cx);
        }
        window.input(words, cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// The keyboard is back in the field of the message, as a press on it puts it (a comment that was kept leaves it on the pencil of its chip).
pub(super) fn back_in_the_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

pub(super) fn place_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>, path: &str) -> passages::Place {
    let made = made_of(path);
    cx.update(|cx| passages::place_in(&terminal.read(cx).chat().expect("a Thread").items, &made.record.anchor))
}

#[gpui_kit::test]
fn quote_makes_a_chip_of_the_passage_with_its_place_and_leaves_the_field_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = opened(cx);
    write(cx, handle, &view, "my own words");
    quote(cx, handle, &view, "forty-two", 0.1);
    let files = chips(cx, &view);
    assert_eq!(files.len(), 1, "one chip: {files:?}");
    assert_eq!(field(cx, &view), "my own words", "the quote is no text in the field: the words of the person are as they were");
    let made = made_of(&files[0]);
    assert_eq!((made.cited.text.as_str(), made.cited.whose, made.cited.comment.as_str()), ("forty-two", Whose::Reply, ""), "the words as they were picked, from the answer, with no comment yet");
    assert_eq!(place_of(cx, &terminal, &files[0]), passages::Place::At { item: 1, part: 0, parts: 1 }, "and the place that they stand in");
}

#[gpui_kit::test]
fn words_that_are_in_no_message_are_quoted_into_the_field_as_they_always_were(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = opened(cx);
    quote(cx, handle, &view, "never said by anybody", 0.1);
    assert!(chips(cx, &view).is_empty(), "no chip: there is no place to keep");
    assert!(field(cx, &view).contains("> never said by anybody"), "the words are quoted in the field: {:?}", field(cx, &view));
}

#[gpui_kit::test]
fn the_same_paragraph_said_twice_is_two_chips_and_each_goes_to_its_own_place(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = opened(cx);
    quote(cx, handle, &view, "Same line.", 0.55);
    quote(cx, handle, &view, "Same line.", 0.97);
    let files = chips(cx, &view);
    assert_eq!(files.len(), 2, "two chips for the two places: {files:?}");
    let (first, second) = (made_of(&files[0]), made_of(&files[1]));
    assert_ne!(first.record.anchor, second.record.anchor, "their places are told apart, though the words are the same");
    assert_eq!(place_of(cx, &terminal, &files[0]), passages::Place::At { item: 1, part: 2, parts: 1 }, "the first is the first of the two paragraphs");
    assert_eq!(place_of(cx, &terminal, &files[1]), passages::Place::At { item: 1, part: 3, parts: 1 }, "the second is the second of them");
    // The list is taken to the one that was pressed, and the row that it lights is the n-th that says the words.
    cx.update(|cx| view.update(cx, |view, cx| view.jump_to_cite(&files[1], cx)));
    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.lit_item(), Some(1), "the answer that holds the passage is lit");
        assert_eq!(view.hit_nth(), 1, "and it is the second paragraph of those that begin with these words");
    });
    cx.update(|cx| view.update(cx, |view, cx| view.jump_to_cite(&files[0], cx)));
    cx.update(|cx| assert_eq!(view.read(cx).hit_nth(), 0, "the first one is the first of them"));
}

#[gpui_kit::test]
fn each_chip_has_a_comment_of_its_own_written_with_the_keys_and_the_others_stay_as_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = opened(cx);
    quote(cx, handle, &view, "forty-two", 0.1);
    quote(cx, handle, &view, "Same line.", 0.97);
    comment(cx, handle, 0, "why this matters");
    comment(cx, handle, 1, "and why this one");
    let files = chips(cx, &view);
    assert_eq!(files.len(), 2, "still two chips");
    assert_eq!((made_of(&files[0]).cited.comment.as_str(), made_of(&files[1]).cited.comment.as_str()), ("why this matters", "and why this one"), "each has its own words");
    assert_eq!((made_of(&files[0]).cited.text.as_str(), made_of(&files[1]).cited.text.as_str()), ("forty-two", "Same line."), "and the passages are what they were");
    // The first one's comment goes: the second keeps its own, and the file of the second is the file it was.
    rewrite(cx, handle, &view, 0, "");
    let after = chips(cx, &view);
    assert_eq!(made_of(&after[0]).cited.comment, "", "the comment of the first is gone");
    assert_eq!(after[1], files[1], "the second chip was not touched");
    // Escape puts a comment away as it was.
    cx.update_window(handle, |_, window, cx| {
        click_named(window, cx, "chat-cite-edit-1");
        window.input("a thought that is dropped", cx);
        window.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(chips(cx, &view)[1], files[1], "Escape left the chip and its comment as they were");
    assert_eq!(made_of(&chips(cx, &view)[1]).cited.comment, "and why this one");
    // A comment is changed where it stands: the passage and its place are what they were, and the chip that was not touched is not touched.
    rewrite(cx, handle, &view, 1, "and why, said better");
    let edited = chips(cx, &view);
    assert_eq!(made_of(&edited[1]).cited.comment, "and why, said better", "the second has its new words");
    assert_eq!(made_of(&edited[1]).cited.text, "Same line.", "of the same passage");
    assert_eq!(place_of(cx, &terminal, &edited[1]), place_of(cx, &terminal, &files[1]), "in the same place");
    assert_eq!(edited[0], after[0], "and the first chip, which has no comment, is as it was");
}

#[gpui_kit::test]
fn a_chip_that_the_keyboard_has_is_taken_off_by_backspace_and_put_back_by_undo_with_its_comment(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = opened(cx);
    quote(cx, handle, &view, "forty-two", 0.1);
    comment(cx, handle, 0, "keep this");
    let kept = chips(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        let stop = view.read(cx).stop_handle("chat-cite-0", cx);
        window.focus(&stop, cx);
        window.render_frame(cx);
        window.press("backspace", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(chips(cx, &view).is_empty(), "Backspace took the chip off");
    let put_back = cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.put_back_chip(cx))).unwrap();
    assert!(put_back, "Undo puts it back");
    assert_eq!(chips(cx, &view), kept, "the same chip, with the comment that it had");
    assert_eq!(made_of(&kept[0]).cited.comment, "keep this");
}

#[gpui_kit::test]
fn the_chips_of_a_draft_that_is_put_aside_come_back_with_it_in_their_order_and_with_their_comments(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = opened(cx);
    quote(cx, handle, &view, "forty-two", 0.1);
    quote(cx, handle, &view, "Same line.", 0.97);
    comment(cx, handle, 1, "second comment");
    let kept = chips(cx, &view);
    back_in_the_field(cx, handle, &view);
    write(cx, handle, &view, "the long thought");
    key(cx, handle, "ctrl-s");
    assert!(chips(cx, &view).is_empty() && field(cx, &view).is_empty(), "the draft and its chips are aside");
    forget_told();
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "one thing first", window, cx)).unwrap();
    cx.run_until_parked();
    let told = said_so();
    assert_eq!(told.len(), 1, "one message was said: {told:?}");
    assert!(matches!(&told[0], chat::Input::Say { text, files } if text == "one thing first" && files.is_empty()), "and none of the chips that were aside went with it: {told:?}");
    assert_eq!(chips(cx, &view), kept, "the chips are back, in their order, with the files that they were");
    assert_eq!(field(cx, &view), "the long thought");
    assert_eq!(made_of(&chips(cx, &view)[1]).cited.comment, "second comment");
}

#[gpui_kit::test]
fn chips_go_with_the_message_as_files_in_the_order_they_were_put_in_and_nothing_of_them_is_in_its_words(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = opened(cx);
    quote(cx, handle, &view, "Same line.", 0.97);
    quote(cx, handle, &view, "forty-two", 0.1);
    comment(cx, handle, 0, "first comment");
    let kept = chips(cx, &view);
    forget_told();
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "what do you think", window, cx)).unwrap();
    cx.run_until_parked();
    let told = said_so();
    let Some(chat::Input::Say { text, files }) = told.first() else { panic!("the message was said: {told:?}") };
    assert_eq!(text, "what do you think", "the words are the person's own and no more");
    assert_eq!(files, &kept, "the chips went along as files, in the order they were put in");
    assert!(chips(cx, &view).is_empty(), "and the field has none left");
}

#[gpui_kit::test]
fn a_press_on_the_chip_takes_the_list_to_the_passage_and_back_puts_it_where_it_was_once(cx: &mut TestAppContext) {
    // A Thread with a long answer after the cited one, so that the list has somewhere to be taken back from.
    let mut said = vec![Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
    said.extend(turn());
    for n in 0..30 {
        said.push(Event::User { text: format!("question {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("answer {n}: {}", "words ".repeat(40)), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    let (_guard, handle, _terminal, view) = thread_of(cx, said, true);
    cx.update(|cx| {
        let located = {
            let terminal = view.read(cx).terminal.clone();
            let log = terminal.read(cx);
            let items = &log.chat().expect("a Thread").items;
            cite::locate(items, 1, "forty-two", None).expect("the words are in the answer")
        };
        let who = cite::Who { agent: "claude".into(), session: "s1".into(), name: "Plan the move".into(), by: "Claude Code".into() };
        let made = view.read(cx).terminal.read(cx).chat().and_then(|log| cite::made(&log.items, &located, &who, std::time::SystemTime::now())).expect("a citation");
        let snapshot = context::Snapshot { kind: context::Kind::Citation, label: made.words().label, text: made.file_text() };
        view.update(cx, |view, cx| assert!(view.keep_context_as(snapshot, None, cx), "the chip is among the files"));
    });
    let path = chips(cx, &view)[0].clone();
    assert!(!cx.update(|cx| view.read(cx).cite_returns()), "nothing took the list anywhere yet");
    cx.update(|cx| view.update(cx, |view, cx| view.jump_to_cite(&path, cx)));
    cx.run_until_parked();
    cx.update(|cx| {
        assert_eq!(view.read(cx).lit_item(), Some(1), "the answer is lit where it was said");
        assert!(view.read(cx).cite_returns(), "and Back has somewhere to put the list");
    });
    // A second press, while away, keeps the place where the list was first.
    cx.update(|cx| view.update(cx, |view, cx| view.jump_to_cite(&path, cx)));
    let back = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.cite_back(window, cx))).unwrap();
    assert!(back, "Back was this one's");
    assert!(!cx.update(|cx| view.read(cx).cite_returns()), "and it is spent");
    let again = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.cite_back(window, cx))).unwrap();
    assert!(!again, "the next Back is the window's own");
    cx.update_window(handle, |_, window, _| assert_eq!(crate::controls::stop_here(window).as_deref(), Some("chat-cite-0"), "the keyboard is on the chip that was pressed")).unwrap();
}

#[gpui_kit::test]
fn a_chip_whose_passage_is_not_in_the_thread_says_so_and_shows_nothing_in_its_place(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = opened(cx);
    quote(cx, handle, &view, "forty-two", 0.1);
    let path = chips(cx, &view)[0].clone();
    // The Thread is told again without the answer: the passage is gone from it, and the chip keeps what it picked.
    let again = [
        Event::Reset,
        Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "Another start".into(), queued: false, files: Vec::new() },
    ];
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&again, cx)));
    cx.update(|cx| view.update(cx, |view, cx| view.jump_to_cite(&path, cx)));
    cx.run_until_parked();
    cx.update(|cx| {
        assert_eq!(view.read(cx).lit_item(), None, "nothing is lit in its place");
        let said = terminal.read(cx).chat().map(|log| log.items.iter().any(|item| matches!(item, Item::Note { text, .. } if text.contains("cited passage")))).unwrap_or(false);
        assert!(said, "a note says that it is not there");
    });
    assert_eq!(made_of(&path).cited.text, "forty-two", "the chip still holds the words as they were picked");
}

#[gpui_kit::test]
fn a_comment_written_while_the_list_is_at_the_passage_leaves_back_with_the_keyboard_on_the_chip_as_it_is_now(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = opened(cx);
    quote(cx, handle, &view, "forty-two", 0.1);
    let before = chips(cx, &view)[0].clone();
    cx.update(|cx| view.update(cx, |view, cx| view.jump_to_cite(&before, cx)));
    cx.update(|cx| assert!(view.read(cx).cite_returns(), "the list was taken to the passage"));
    // The comment is written with the list still there: a chip with another comment is another file.
    comment(cx, handle, 0, "written while away");
    let after = chips(cx, &view)[0].clone();
    assert_ne!(after, before, "the chip is another file now");
    assert_eq!(made_of(&after).cited.comment, "written while away");
    let back = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.cite_back(window, cx))).unwrap();
    assert!(back, "Back was this one's");
    cx.update_window(handle, |_, window, _| assert_eq!(crate::controls::stop_here(window).as_deref(), Some("chat-cite-0"), "the keyboard is on the chip that was pressed, as it stands now")).unwrap();
}
