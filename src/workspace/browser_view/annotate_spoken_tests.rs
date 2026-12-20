//! A comment that is SAID about an element picked in the Browser (`annotating.rs`), as the window takes it (`dictation_target.rs`). The Browser's pane has the keyboard once the page is pointed at, so a
//! person who picks an element and talks has the keyboard in the Browser and not in the Thread whose draft holds the chip. The words are a comment on that element: they are for that draft, written in it
//! beside the chip, or kept over its field when the keyboard has gone elsewhere by the time they come, and never typed into a program, sent, or carried to another Thread. The windows are those of
//! `annotating_tests` (a live page whose commands come out of a channel, a tab of three panes) with the words of a stand-in microphone handed over by the test: nothing is heard, no agent runs, and the
//! programs of the panes are told what an agent tells.
#![cfg(unix)]

use super::annotating_tests::{answer, chat_of, open_page, press, tell, toggle};
use super::*;
use crate::chat::Event as Told;
use crate::chat_ui::{ChatView, Dictated};
use crate::dictation::{Bar, Stage};
use crate::workspace::DictationSeat;
use crate::workspace::dictation_target::Arrival;
use crate::workspace::limit_continue_window_tests::no_accounts;
use gpui_kit::{AnyWindowHandle, TestAppContext};

pub(super) fn say(words: &str) -> Dictated {
    Dictated { words: words.into(), literal: words.into(), send: false }
}

/// Words that a send word ended: Return would follow them in the field that has the keyboard.
pub(super) fn say_and_send(words: &str) -> Dictated {
    Dictated { words: words.into(), literal: format!("{words} send"), send: true }
}

/// The pane `pane` shows a Thread of Claude's, as the one that `open_page` makes beside the shell does.
pub(super) fn make_a_thread(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&pane].terminal.clone();
        let told = [
            Told::Reset,
            Told::Hello { who: "Claude".into(), cwd: format!("/w/spoken-{pane}"), ready: true, session: Some(format!("spoken-{pane}")) },
            Told::Takes { image: true },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
    });
    cx.run_until_parked();
}

/// The keyboard goes to `pane`, as it does for a person who clicks in it.
pub(super) fn keyboard_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) {
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |ws, cx| {
                ws.voice_show(pane, window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// The picker is turned on and one element of the page is pressed: the chip `Annotation 1` is in the Thread that took it.
pub(super) fn pick_one(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    toggle(cx, handle, view);
    press(cx, handle, view, (120.0, 220.0), false);
    answer(cx, view, 1);
}

/// A talk begins with the keyboard where it is.
pub(super) fn begin(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, talk: u64) -> DictationSeat {
    handle
        .update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.dictation_begins(talk, window, cx)))
        .expect("the window is open")
        .expect("the keyboard is in a pane")
}

/// The words of the talk come, with the computer as it was.
pub(super) fn arrive(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, seat: &DictationSeat, said: &Dictated) -> Arrival {
    let arrival = handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.dictation_arrives(seat, true, said, window, cx))).expect("the window is open");
    cx.run_until_parked();
    arrival
}

/// What the Thread of `pane` has in its field.
pub(super) fn draft(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> String {
    cx.update(|cx| view.read(cx).panes[&pane].chat.as_ref().expect("a Thread").read(cx).draft(cx))
}

/// What the Thread of `pane` keeps over its field.
pub(super) fn kept(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> Option<String> {
    cx.update(|cx| view.read(cx).panes[&pane].chat.as_ref().expect("a Thread").read(cx).kept_dictation_for_test())
}

/// The numbers of the chips that the Thread of `pane` holds for elements of a page.
pub(super) fn chips(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> Vec<u32> {
    let chat = chat_of(cx, view, pane);
    cx.update(|cx| chat.read(cx).annotation_numbers())
}

/// Every byte that the terminals of `panes` were asked to send, one entry for each call.
pub(super) fn bytes(cx: &mut TestAppContext, view: &Entity<Workspace>, panes: &[PaneId]) -> Vec<Vec<Vec<u8>>> {
    cx.update(|cx| panes.iter().map(|pane| view.read(cx).panes[pane].terminal.read(cx).written_bytes()).collect())
}

/// What the strip over the field of the Thread of `pane` shows.
pub(super) fn strip_in(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> Option<Bar> {
    cx.update(|cx| view.read(cx).panes[&pane].chat.as_ref().expect("a Thread").read(cx).dictation().cloned())
}

#[gpui_kit::test]
fn a_comment_said_with_the_browser_in_front_is_written_in_the_draft_that_holds_the_picked_element_and_nothing_is_sent(cx: &mut TestAppContext) {
    let _store = no_accounts("annotate-spoken-7950");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 7950, true);
    let (shell, thread, browser) = (7950, 7951, 7952);
    ChatView::forget_told();
    pick_one(cx, handle, &view);
    assert_eq!(chips(cx, &view, thread), [1], "the element is a chip of the Thread's draft");
    // The page is what the person points at, so it is where the keyboard is when they begin to talk.
    keyboard_to(cx, handle, &view, browser);
    let before = bytes(cx, &view, &[shell, thread, browser]);
    let seat = begin(cx, handle, &view, 1);
    let arrival = arrive(cx, handle, &view, &seat, &say("make this one bigger"));
    assert_eq!(arrival, Arrival::Typed, "the words are a comment on the element and are written where the element's chip is");
    assert_eq!(draft(cx, &view, thread), "make this one bigger ", "the comment is in the draft that holds the chip");
    assert_eq!(chips(cx, &view, thread), [1], "and the chip is still beside it");
    assert_eq!(kept(cx, &view, thread), None, "nothing is left over the field");
    assert_eq!(bytes(cx, &view, &[shell, thread, browser]), before, "no byte reached any program");
    assert!(ChatView::said_so().is_empty(), "nothing was sent: Return is the person's: {:?}", ChatView::said_so());
}

#[gpui_kit::test]
fn the_strip_of_a_talk_begun_in_the_browser_stands_over_the_field_of_the_thread_that_will_hold_the_words(cx: &mut TestAppContext) {
    let _store = no_accounts("annotate-spoken-7955");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 7955, true);
    let (other, thread, browser) = (7955, 7956, 7957);
    make_a_thread(cx, &view, other);
    keyboard_to(cx, handle, &view, thread);
    pick_one(cx, handle, &view);
    keyboard_to(cx, handle, &view, browser);
    let seat = begin(cx, handle, &view, 1);
    let bar = Bar { stage: Stage::Listening, words: "make it".into(), levels: vec![0.2, 0.7] };
    cx.update(|cx| view.update(cx, |ws, cx| ws.dictation_bar_at(Some(bar.clone()), Some(&seat), cx)));
    assert_eq!(strip_in(cx, &view, thread), Some(bar.clone()), "the talk is shown where its words will be");
    assert_eq!(strip_in(cx, &view, other), None, "and no other Thread shows it");
    cx.update(|cx| view.update(cx, |ws, cx| ws.dictation_bar_at(None, Some(&seat), cx)));
    assert_eq!(strip_in(cx, &view, thread), None, "no talk, no strip");
}

#[gpui_kit::test]
fn words_that_come_after_the_keyboard_went_to_another_thread_are_kept_in_the_thread_of_the_pick_and_are_put_in_when_the_person_is_back(cx: &mut TestAppContext) {
    let _store = no_accounts("annotate-spoken-7960");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 7960, true);
    let (other, thread, browser) = (7960, 7961, 7962);
    make_a_thread(cx, &view, other);
    ChatView::forget_told();
    keyboard_to(cx, handle, &view, thread);
    pick_one(cx, handle, &view);
    keyboard_to(cx, handle, &view, browser);
    let seat = begin(cx, handle, &view, 1);
    let before = bytes(cx, &view, &[other, thread, browser]);
    // The recognizer is still at work and the person goes to the other Thread.
    keyboard_to(cx, handle, &view, other);
    let arrival = arrive(cx, handle, &view, &seat, &say("make this one bigger"));
    assert_eq!(arrival, Arrival::Kept, "the keyboard left the pane that the words were said in");
    assert_eq!(kept(cx, &view, thread).as_deref(), Some("make this one bigger"), "they are kept over the field of the Thread that holds the element");
    assert_eq!((draft(cx, &view, thread), chips(cx, &view, thread)), (String::new(), vec![1]), "its draft is as it was, chip and all");
    assert_eq!((draft(cx, &view, other), kept(cx, &view, other), chips(cx, &view, other)), (String::new(), None, vec![]), "the Thread that has the keyboard was given nothing");
    assert_eq!(bytes(cx, &view, &[other, thread, browser]), before, "no byte reached any program");
    // The person is back, and puts the words in by hand: they stand in the draft with the chip, and nothing is sent.
    keyboard_to(cx, handle, &view, browser);
    let chat = chat_of(cx, &view, thread);
    handle.update(cx, |_, window, cx| chat.update(cx, |chat, cx| chat.insert_kept_dictation(window, cx))).expect("the window is open");
    assert_eq!(draft(cx, &view, thread), "make this one bigger ", "the comment is in the draft");
    assert_eq!((chips(cx, &view, thread), kept(cx, &view, thread)), (vec![1], None), "beside the chip, and no longer kept");
    assert_eq!(draft(cx, &view, other), "", "and the other Thread has none of it");
    assert!(ChatView::said_so().is_empty(), "nothing was sent");
}

#[gpui_kit::test]
fn a_talk_that_is_cancelled_has_no_words_to_come_and_the_next_talk_is_written_as_the_first_would_have_been(cx: &mut TestAppContext) {
    let _store = no_accounts("annotate-spoken-7965");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 7965, true);
    let (shell, thread, browser) = (7965, 7966, 7967);
    ChatView::forget_told();
    pick_one(cx, handle, &view);
    keyboard_to(cx, handle, &view, browser);
    let before = bytes(cx, &view, &[shell, thread, browser]);
    let cancelled = begin(cx, handle, &view, 1);
    cx.update(|cx| view.update(cx, |ws, cx| ws.dictation_ends(&cancelled, cx)));
    // A last word of the recognizer that comes after the talk was given up is nobody's.
    assert_eq!(arrive(cx, handle, &view, &cancelled, &say("late words")), Arrival::Gone);
    assert_eq!((draft(cx, &view, thread), kept(cx, &view, thread)), (String::new(), None), "nothing is written and nothing is kept");
    // The person tries again: a talk of its own, with a place of its own.
    let again = begin(cx, handle, &view, 2);
    assert_eq!(arrive(cx, handle, &view, &again, &say("make this one bigger")), Arrival::Typed);
    assert_eq!(draft(cx, &view, thread), "make this one bigger ");
    assert_eq!(chips(cx, &view, thread), [1]);
    // Its words come once: a second call for them is no phrase of a talk that is over.
    assert_eq!(arrive(cx, handle, &view, &again, &say("make this one bigger")), Arrival::Gone);
    assert_eq!(draft(cx, &view, thread), "make this one bigger ", "the draft was not written twice");
    assert_eq!(bytes(cx, &view, &[shell, thread, browser]), before, "no byte reached any program");
    assert!(ChatView::said_so().is_empty(), "nothing was sent");
}

#[gpui_kit::test]
fn a_page_that_moves_on_while_the_words_are_awaited_leaves_the_comment_beside_the_chip_that_holds_what_was_read(cx: &mut TestAppContext) {
    let _store = no_accounts("annotate-spoken-7970");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 7970, true);
    let (thread, browser) = (7971, 7972);
    ChatView::forget_told();
    pick_one(cx, handle, &view);
    keyboard_to(cx, handle, &view, browser);
    let seat = begin(cx, handle, &view, 1);
    // The page is another one now: its outlines were of the old page, and the chip keeps what was read of the element.
    tell(cx, &view, Header::State { tab: 1, url: "http://127.0.0.1:3000/other".into(), title: "Other".into(), loading: false });
    cx.update(|cx| assert!(view.read(cx).browser.annotate.numbers().is_empty(), "the outlines of the old page are gone"));
    let arrival = arrive(cx, handle, &view, &seat, &say("make this one bigger"));
    assert_eq!(arrival, Arrival::Typed);
    assert_eq!((draft(cx, &view, thread), chips(cx, &view, thread)), ("make this one bigger ".to_string(), vec![1]), "the comment and the element are still in one draft");
    // The person goes on with the page that it is now, and talks again: the chip is still in the draft, so the comment goes beside it as the first did.
    let next = begin(cx, handle, &view, 2);
    assert_eq!(arrive(cx, handle, &view, &next, &say("and the padding")), Arrival::Typed);
    assert_eq!(draft(cx, &view, thread), "make this one bigger and the padding ");
    assert!(ChatView::said_so().is_empty(), "nothing was sent");
}

#[gpui_kit::test]
fn a_send_word_or_a_setting_that_sends_does_not_send_what_is_said_about_a_pick_from_the_browser(cx: &mut TestAppContext) {
    let _store = no_accounts("annotate-spoken-7975");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 7975, true);
    let (shell, thread, browser) = (7975, 7976, 7977);
    ChatView::forget_told();
    pick_one(cx, handle, &view);
    keyboard_to(cx, handle, &view, browser);
    let before = bytes(cx, &view, &[shell, thread, browser]);
    // A send word ends the phrase: the keyboard is not in the field that a message is sent from, so it is a word like the rest and its phrase is kept whole for the person to read.
    let seat = begin(cx, handle, &view, 1);
    assert_eq!(arrive(cx, handle, &view, &seat, &say_and_send("make this one bigger")), Arrival::Kept);
    assert_eq!(kept(cx, &view, thread).as_deref(), Some("make this one bigger send"));
    assert_eq!(draft(cx, &view, thread), "");
    // The setting that sends every dictation: the words are written and the message stays where it is.
    let seat = begin(cx, handle, &view, 2);
    let always = Dictated { words: "and the padding".into(), literal: "and the padding".into(), send: true };
    assert_eq!(arrive(cx, handle, &view, &seat, &always), Arrival::Typed);
    assert_eq!(draft(cx, &view, thread), "and the padding", "no space is left after words that Return was to follow, whether or not it could");
    assert_eq!(chips(cx, &view, thread), [1], "the chip is still there to go along when the person sends");
    assert_eq!(bytes(cx, &view, &[shell, thread, browser]), before, "no byte reached any program, Return least of all");
    assert!(ChatView::said_so().is_empty(), "nothing was sent: {:?}", ChatView::said_so());
}

#[gpui_kit::test]
fn the_thread_the_last_pick_went_to_holds_the_words_and_when_it_holds_no_element_any_more_the_one_that_does_is_next(cx: &mut TestAppContext) {
    let _store = no_accounts("annotate-spoken-7980");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 7980, true);
    let (other, thread, browser) = (7980, 7981, 7982);
    make_a_thread(cx, &view, other);
    ChatView::forget_told();
    // The first pick went to the Thread that was in front then, the second to the one that is in front now.
    keyboard_to(cx, handle, &view, other);
    pick_one(cx, handle, &view);
    keyboard_to(cx, handle, &view, thread);
    pick_one(cx, handle, &view);
    assert_eq!((chips(cx, &view, other), chips(cx, &view, thread)), (vec![1], vec![1]));
    keyboard_to(cx, handle, &view, browser);
    let seat = begin(cx, handle, &view, 1);
    assert_eq!(arrive(cx, handle, &view, &seat, &say("this one is the second")), Arrival::Typed);
    assert_eq!((draft(cx, &view, other), draft(cx, &view, thread)), (String::new(), "this one is the second ".to_string()), "the words are for the Thread that the last pick went to");
    // Its chip is taken off: what it described is gone, and the words go to the one draft of the tab that still holds an element.
    let chat = chat_of(cx, &view, thread);
    cx.update(|cx| chat.update(cx, |chat, cx| chat.take_off_annotation(1, cx)));
    cx.update(|cx| view.update(cx, |ws, cx| ws.annotate_prune(cx)));
    let seat = begin(cx, handle, &view, 2);
    assert_eq!(arrive(cx, handle, &view, &seat, &say("this one is the first")), Arrival::Typed);
    assert_eq!((draft(cx, &view, other), draft(cx, &view, thread)), ("this one is the first ".to_string(), "this one is the second ".to_string()));
    assert!(ChatView::said_so().is_empty(), "nothing was sent");
}

#[gpui_kit::test]
fn with_no_element_picked_in_any_draft_the_browser_is_what_it_was_and_the_words_have_no_place(cx: &mut TestAppContext) {
    let _store = no_accounts("annotate-spoken-7985");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 7985, true);
    let (shell, thread, browser) = (7985, 7986, 7987);
    ChatView::forget_told();
    keyboard_to(cx, handle, &view, browser);
    let before = bytes(cx, &view, &[shell, thread, browser]);
    let seat = begin(cx, handle, &view, 1);
    assert_eq!(arrive(cx, handle, &view, &seat, &say_and_send("make it bigger")), Arrival::Gone, "no element, no comment: the page has no screen to type on");
    assert_eq!((draft(cx, &view, thread), kept(cx, &view, thread)), (String::new(), None));
    // An element that was picked and taken off again is no element.
    keyboard_to(cx, handle, &view, thread);
    pick_one(cx, handle, &view);
    let chat = chat_of(cx, &view, thread);
    cx.update(|cx| chat.update(cx, |chat, cx| chat.take_off_annotation(1, cx)));
    cx.update(|cx| view.update(cx, |ws, cx| ws.annotate_prune(cx)));
    keyboard_to(cx, handle, &view, browser);
    let seat = begin(cx, handle, &view, 2);
    assert_eq!(arrive(cx, handle, &view, &seat, &say("make it bigger")), Arrival::Gone);
    assert_eq!((draft(cx, &view, thread), kept(cx, &view, thread)), (String::new(), None));
    assert_eq!(bytes(cx, &view, &[shell, thread, browser]), before, "not a byte of it reached a program");
    assert!(ChatView::said_so().is_empty());
}

#[gpui_kit::test]
fn a_browser_with_no_thread_beside_it_has_no_place_for_words_either_and_no_program_is_typed_into(cx: &mut TestAppContext) {
    let _store = no_accounts("annotate-spoken-7990");
    let (_guard, handle, view, _rx, _peer) = open_page(cx, 7990, false);
    let (first, second, browser) = (7990, 7991, 7992);
    ChatView::forget_told();
    keyboard_to(cx, handle, &view, browser);
    let before = bytes(cx, &view, &[first, second, browser]);
    let seat = begin(cx, handle, &view, 1);
    assert_eq!(arrive(cx, handle, &view, &seat, &say("make it bigger")), Arrival::Gone);
    assert_eq!(bytes(cx, &view, &[first, second, browser]), before, "no program of the window was typed into");
    assert!(ChatView::said_so().is_empty());
}
