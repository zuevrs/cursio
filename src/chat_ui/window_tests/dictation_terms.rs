//! The corrected words in a Thread (`dictation_terms.rs`): the entries of a person put in when the words of a talk are written, left as they were said where they are a command, code or kept words, and the
//! offer to keep a word that the person put right by hand, which is for those words and no others. The window begins a talk and hands over the words; here that is done by hand. No microphone is
//! opened, nothing is sent to an agent but what a test reads back, and the store of accounts is the test's own.

use super::composer_axis::drawn_in;
use super::dictation_seat::{TALK, arrive_with, begun, draft, kept, own_accounts, said, said_with_send_word, select, told_words, type_in};
use super::mentions_and_drafts::click_on;
use super::*;
use crate::chat_ui::{ChatEvent, Wrote};
use crate::config::voice_terms::{TermEdit, VoiceTerm};
use crate::dictation::terms::Corrections;
use crate::dictation::terms::learn::Offer;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

fn entry(heard: &str, text: &str) -> VoiceTerm {
    VoiceTerm { heard: heard.into(), text: text.into(), project: None, machine: None }
}

/// The corrected words of a person with one entry for every project, and `send` as the word that sends.
fn mine(heard: &str, text: &str) -> Corrections {
    Corrections { terms: vec![entry(heard, text)], send_words: vec!["send".into()], ..Corrections::default() }
}

/// What the Thread asks of its window when an offer is pressed: the offer, and where the words were typed.
type Asked = Rc<RefCell<Vec<(Offer, Option<String>, Option<String>)>>>;

fn listen(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Asked, Subscription) {
    let asked: Asked = Rc::default();
    let into = asked.clone();
    let sub = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::KeepTerm { offer, machine, project } = event {
                into.borrow_mut().push((offer.clone(), machine.clone(), project.clone()));
            }
        })
    });
    (asked, sub)
}

/// The words have stood as they are for longer than a difference in them takes to be read as a correction.
fn stand_still(cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_millis(1500));
    cx.run_until_parked();
}

/// What the offer over the field says: the words heard, the words to type, and whether it can be kept for the project and for every project.
fn offer(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<(String, String, bool, bool)> {
    cx.update(|cx| view.read(cx).term_offer_for_test())
}

/// The window answers the press on the offer: `edit` is the change that it sent to be written (none where it sent nothing), and `trouble` says why it was not kept.
fn answer(cx: &mut TestAppContext, view: &Entity<ChatView>, edit: Option<&TermEdit>, trouble: Option<&str>) {
    cx.update(|cx| view.update(cx, |view, cx| view.term_answered(edit, trouble.map(str::to_string), cx)));
    cx.run_until_parked();
}

/// A correction that stands over the field: `открой Cursio `, with the offer to keep it, and the press on `All projects` that asks the window.
fn pressed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    arrive_with(cx, handle, view, true, &said("открой курсио"), &Corrections::default());
    select(cx, view, 13..25);
    type_in(cx, handle, "Cursio");
    stand_still(cx);
    assert!(offer(cx, view).is_some(), "the correction is offered");
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-term-offer-all")).unwrap();
    cx.run_until_parked();
}

/// What the Thread waits for after a press: the words that the answer is for. They are the whole of what the talk wrote, as it stands (`открой Cursio`), and not only the word that was put right:
/// the entry that is asked for is that word, but the card is given back only while every word round it is as it was.
fn waits_for(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<String> {
    cx.update(|cx| view.read(cx).term_asked_for_test())
}

/// Why the offer over the field stands again.
fn trouble(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<String> {
    cx.update(|cx| view.read(cx).term_trouble_for_test())
}

#[gpui_kit::test]
fn the_words_of_a_talk_are_written_with_the_entries_put_in_and_a_send_word_still_sends(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-terms-write");
    let (guard, handle, view) = begun(cx, "", 0..0);
    let wrote = arrive_with(cx, handle, &view, true, &said("открой курсио и запусти"), &mine("курсио", "Cursio"));
    assert_eq!(wrote, Wrote::Written);
    assert_eq!(draft(cx, &view), "открой Cursio и запусти ", "the entry is put in, in the words that were said");
    assert_eq!(offer(cx, &view), None, "words that were typed as they were corrected are no correction");
    // The window that is open holds the one lock of the windows: the second opens when the first has let go of it, as the other tests of two windows do (`probe::lock_window`).
    drop(guard);
    // The word that sends is decided on the words as they were said: the same entry changes nothing about it, and the message that goes is the corrected one.
    let (_guard, handle, view) = begun(cx, "", 0..0);
    forget_told();
    let wrote = arrive_with(cx, handle, &view, true, &said_with_send_word("открой курсио"), &mine("курсио", "Cursio"));
    assert_eq!(wrote, Wrote::Sent);
    assert_eq!(told_words(), vec!["открой Cursio".to_string()]);
}

#[gpui_kit::test]
fn an_entry_that_would_end_with_a_send_word_changes_nothing_and_a_correction_never_sends_or_stops_a_send(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-terms-send");
    // A file that was written by hand with an entry that the window would not keep: the send word is taken off the words before any entry is looked at, so it cannot match.
    let by_hand = Corrections { terms: vec![entry("запусти send", "Run")], send_words: vec!["send".into()], ..Corrections::default() };
    let (guard, handle, view) = begun(cx, "", 0..0);
    forget_told();
    assert_eq!(arrive_with(cx, handle, &view, true, &said_with_send_word("запусти"), &by_hand), Wrote::Sent);
    assert_eq!(told_words(), vec!["запусти".to_string()], "the message is what was said, and it was sent");
    // The first window lets go of the lock of the windows before the second is opened (`probe::lock_window`).
    drop(guard);
    // Words that no send word ended are not sent, whatever an entry makes of them: the word that an entry types is text and nothing else.
    let into_a_send_word = Corrections { terms: vec![entry("отправь", "send")], send_words: vec!["send".into()], ..Corrections::default() };
    let (_guard, handle, view) = begun(cx, "", 0..0);
    forget_told();
    assert_eq!(arrive_with(cx, handle, &view, true, &said("отправь"), &into_a_send_word), Wrote::Written);
    assert_eq!((draft(cx, &view), told_words()), ("send ".to_string(), Vec::<String>::new()), "typed, and not a command");
}

#[gpui_kit::test]
fn paths_flags_variables_mentions_and_addresses_in_the_words_are_typed_as_they_were_said(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-terms-guard");
    let (_guard, handle, view) = begun(cx, "", 0..0);
    let words = "открой src/курсио.rs и --курсио и $курсио и @курсио и https://курсио.ру и курсио.";
    assert_eq!(arrive_with(cx, handle, &view, true, &said(words), &mine("курсио", "Cursio")), Wrote::Written);
    assert_eq!(draft(cx, &view), "открой src/курсио.rs и --курсио и $курсио и @курсио и https://курсио.ру и Cursio. ", "only the word that is prose is put right");
}

#[gpui_kit::test]
fn a_draft_that_is_a_command_or_code_is_typed_into_as_it_was_said(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-terms-command");
    for (start, expected) in [
        ("/model ", "/model курсио "),
        ("!ls ", "!ls курсио "),
        ("# note ", "# note курсио "),
        ("look:\n```\nlet x = ", "look:\n```\nlet x = курсио "),
        ("run `", "run `курсио "),
        ("run ``", "run ``курсио "),
        ("see src/", "see src/курсио "),
        ("~~~rs\nlet x = ", "~~~rs\nlet x = курсио "),
    ] {
        let (_guard, handle, view) = begun(cx, start, start.len()..start.len());
        assert_eq!(arrive_with(cx, handle, &view, true, &said("курсио"), &mine("курсио", "Cursio")), Wrote::Written);
        assert_eq!(draft(cx, &view), expected, "after {start:?} the words are what was said");
        select(cx, &view, start.len()..start.len() + "курсио".len());
        type_in(cx, handle, "Other");
        stand_still(cx);
        assert!(offer(cx, &view).is_none(), "an edit inside {start:?} must not teach the dictionary");
    }
    // A message that is prose in the same Thread is corrected, so the two are told apart by where the words go.
    let (_guard, handle, view) = begun(cx, "see ", 4..4);
    arrive_with(cx, handle, &view, true, &said("курсио"), &mine("курсио", "Cursio"));
    assert_eq!(draft(cx, &view), "see Cursio ");
}

#[gpui_kit::test]
fn words_that_are_kept_for_the_person_are_the_words_that_were_said(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-terms-kept");
    let (_guard, handle, view) = begun(cx, "fix the logn test", 8..17);
    select(cx, &view, 10..10);
    type_in(cx, handle, "x");
    assert_eq!(arrive_with(cx, handle, &view, true, &said("логин"), &mine("логин", "Login")), Wrote::Kept);
    assert_eq!(kept(cx, &view).as_deref(), Some("логин"), "the words that are kept are not changed: the person puts them in");
    assert_eq!(offer(cx, &view), None);
}

#[gpui_kit::test]
fn a_word_put_right_by_hand_is_offered_after_it_stands_and_keeping_it_asks_the_window_for_that_entry_only(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-terms-offer");
    let (_guard, handle, view) = begun(cx, "", 0..0);
    let (asked, _sub) = listen(cx, &view);
    arrive_with(cx, handle, &view, true, &said("открой курсио"), &Corrections::default());
    assert_eq!(draft(cx, &view), "открой курсио ");
    // The person puts the name right: nothing is offered while the words are changing, and nothing is saved by itself.
    select(cx, &view, 13..25);
    type_in(cx, handle, "Cursio");
    assert_eq!(draft(cx, &view), "открой Cursio ");
    assert_eq!(offer(cx, &view), None, "a correction is not read half way");
    stand_still(cx);
    assert_eq!(offer(cx, &view), Some(("курсио".to_string(), "Cursio".to_string(), false, true)), "a Thread with no project can keep it for all of them");
    assert!(asked.borrow().is_empty(), "nothing was asked, and nothing is written");
    // The card is drawn over the field, and its press is the only way to keep the words.
    let drawn = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    for name in ["chat-term-offer", "chat-term-offer-words", "chat-term-offer-dismiss", "chat-term-offer-all"] {
        assert!(drawn.contains_key(name), "{name} is drawn");
    }
    assert!(!drawn.contains_key("chat-term-offer-project"), "a Thread with no project has no `This project`");
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-term-offer-all")).unwrap();
    cx.run_until_parked();
    let asked = asked.borrow();
    assert_eq!(asked.len(), 1);
    assert_eq!((asked[0].0.correction.heard.as_str(), asked[0].0.correction.text.as_str()), ("курсио", "Cursio"));
    assert_eq!((asked[0].1.clone(), asked[0].2.clone()), (None, None));
    assert_eq!(offer(cx, &view), None, "the card goes with the press");
    assert_eq!(draft(cx, &view), "открой Cursio ", "and the words are as the person left them");
}

#[gpui_kit::test]
fn the_offer_is_for_the_words_as_they_stand_and_goes_with_any_change_to_them(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-terms-offer-moves");
    let (_guard, handle, view) = begun(cx, "", 0..0);
    let (asked, _sub) = listen(cx, &view);
    arrive_with(cx, handle, &view, true, &said("открой курсио"), &Corrections::default());
    select(cx, &view, 13..25);
    type_in(cx, handle, "Cursio");
    stand_still(cx);
    assert_eq!(offer(cx, &view).map(|one| one.1), Some("Cursio".to_string()));
    // One more letter: the offer for the words as they were is gone at once, and the words as they are now are read when they stand still.
    select(cx, &view, 19..19);
    type_in(cx, handle, "x");
    assert_eq!(offer(cx, &view), None, "an offer is never for words that are not there any more");
    stand_still(cx);
    assert_eq!(offer(cx, &view).map(|one| one.1), Some("Cursiox".to_string()));
    // The person takes the letter away again: the offer is for the words that stand there now, and a press keeps those.
    select(cx, &view, 19..20);
    cx.update_window(handle, |_, window, cx| window.press("backspace", cx)).unwrap();
    cx.run_until_parked();
    assert_eq!(draft(cx, &view), "открой Cursio ");
    assert_eq!(offer(cx, &view), None);
    stand_still(cx);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.keep_term_for_test(true, window, cx))).unwrap();
    assert_eq!(asked.borrow().len(), 1, "the press is for the words that stand there now");
    assert_eq!(asked.borrow()[0].0.correction.text, "Cursio");
}

#[gpui_kit::test]
fn an_offer_goes_with_a_dismiss_a_send_or_a_draft_that_is_emptied_and_is_not_made_again(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-terms-offer-goes");
    let (_guard, handle, view) = begun(cx, "", 0..0);
    let (asked, _sub) = listen(cx, &view);
    arrive_with(cx, handle, &view, true, &said("открой курсио"), &Corrections::default());
    select(cx, &view, 13..25);
    type_in(cx, handle, "Cursio");
    stand_still(cx);
    assert!(offer(cx, &view).is_some());
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.let_term_go_for_test(window, cx))).unwrap();
    stand_still(cx);
    assert_eq!(offer(cx, &view), None, "Dismiss lets the offer go, and the same words are not offered again");
    // A second phrase, corrected, and then sent: the message goes with the words as they are, and no offer stands for a draft that is not there.
    forget_told();
    select(cx, &view, 20..20);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.dictation_begins(TALK + 1, window, cx))).unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.dictation_arrives(TALK + 1, true, &said("и запусти курсио"), &Corrections::default(), window, cx))
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(draft(cx, &view), "открой Cursio и запусти курсио ");
    select(cx, &view, 38..50);
    type_in(cx, handle, "Cursio");
    stand_still(cx);
    assert_eq!(offer(cx, &view).map(|one| one.1), Some("Cursio".to_string()));
    cx.update_window(handle, |_, window, cx| window.press("enter", cx)).unwrap();
    cx.run_until_parked();
    assert_eq!(offer(cx, &view), None, "a message that was sent has no offer");
    assert_eq!(told_words().iter().map(|words| words.trim().to_string()).collect::<Vec<_>>(), vec!["открой Cursio и запусти Cursio".to_string()]);
    assert!(asked.borrow().is_empty(), "no press was made, so nothing was asked");
}

#[gpui_kit::test]
fn a_change_that_cannot_be_told_from_the_words_round_them_is_no_offer_and_a_new_talk_ends_the_old_one(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-terms-lost");
    let (guard, handle, view) = begun(cx, "start ", 6..6);
    arrive_with(cx, handle, &view, true, &said("курсио"), &Corrections::default());
    assert_eq!(draft(cx, &view), "start курсио ");
    // An edit that begins before the words and ends inside them (over two letters of the first word): where they are cannot be told, and a guess is worse than none.
    select(cx, &view, 4..10);
    type_in(cx, handle, "X");
    stand_still(cx);
    assert_eq!(cx.update(|cx| view.read(cx).term_words_for_test()), None);
    assert_eq!(offer(cx, &view), None);
    // The first window lets go of the lock of the windows before the second is opened (`probe::lock_window`).
    drop(guard);
    // Words of a new talk are followed in their turn, and the offer is for them and not for the talk before.
    let (_guard, handle, view) = begun(cx, "", 0..0);
    arrive_with(cx, handle, &view, true, &said("первое слово"), &Corrections::default());
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.dictation_begins(TALK + 1, window, cx))).unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.dictation_arrives(TALK + 1, true, &said("второе курсио"), &Corrections::default(), window, cx))
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| view.read(cx).term_words_for_test()).as_deref(), Some("второе курсио"));
}

#[gpui_kit::test]
fn a_correction_of_a_word_that_has_an_entry_says_which_words_it_replaces(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-terms-replaces");
    let (_guard, handle, view) = begun(cx, "", 0..0);
    arrive_with(cx, handle, &view, true, &said("открой курсио"), &mine("курсио", "Cursio"));
    assert_eq!(draft(cx, &view), "открой Cursio ");
    select(cx, &view, 13..19);
    type_in(cx, handle, "CURSIO");
    stand_still(cx);
    assert_eq!(offer(cx, &view), Some(("курсио".to_string(), "CURSIO".to_string(), false, true)));
    let drawn = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    assert!(drawn.contains_key("chat-term-offer-note"), "the card says that the entry that is kept is replaced");
}

#[gpui_kit::test]
fn an_offer_that_the_window_could_not_keep_stands_again_with_the_reason_and_the_same_press_asks_for_the_same_entry(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-terms-offer-fails");
    let (_guard, handle, view) = begun(cx, "", 0..0);
    let (asked, _sub) = listen(cx, &view);
    arrive_with(cx, handle, &view, true, &said("открой курсио"), &Corrections::default());
    select(cx, &view, 13..25);
    type_in(cx, handle, "Cursio");
    stand_still(cx);
    let offered = offer(cx, &view);
    assert_eq!(offered, Some(("курсио".to_string(), "Cursio".to_string(), false, true)));
    // The press asks the window, and the Thread holds what it needs until the window answers.
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-term-offer-all")).unwrap();
    cx.run_until_parked();
    assert_eq!((asked.borrow().len(), offer(cx, &view)), (1, None), "the card goes with the press");
    assert_eq!(asked.borrow()[0].0.correction.text, "Cursio", "the entry that was asked for is the word that was put right and nothing round it");
    assert_eq!(waits_for(cx, &view).as_deref(), Some("открой Cursio"), "and the Thread waits for the answer for the words as they stand: the whole phrase");
    // The entry was not kept: the card is back over the field as it was, and says why in the ink of what did not go.
    answer(cx, &view, None, Some("The list is full"));
    assert_eq!((offer(cx, &view), trouble(cx, &view).as_deref(), waits_for(cx, &view)), (offered.clone(), Some("The list is full"), None));
    let drawn = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    for name in ["chat-term-offer", "chat-term-offer-body", "chat-term-offer-dismiss", "chat-term-offer-all"] {
        assert!(drawn.contains_key(name), "{name} is drawn");
    }
    assert_eq!(draft(cx, &view), "открой Cursio ", "the words are as the person left them");
    // The same press asks for the same entry again, for the place where the words were typed, and the card is gone with it.
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-term-offer-all")).unwrap();
    cx.run_until_parked();
    assert_eq!((asked.borrow().len(), offer(cx, &view)), (2, None));
    assert_eq!(asked.borrow()[1], asked.borrow()[0], "the same entry, for the same place");
    // An answer for another change is not for this press, and the answer that says it was kept lets the offer go for good: a late one that says it was not cannot bring it back.
    answer(cx, &view, Some(&TermEdit::Remove(entry("x", "y"))), Some("another"));
    assert_eq!((waits_for(cx, &view).as_deref(), offer(cx, &view)), (Some("открой Cursio"), None));
    answer(cx, &view, None, None);
    answer(cx, &view, None, Some("late"));
    assert_eq!((waits_for(cx, &view), offer(cx, &view), trouble(cx, &view)), (None, None, None));
    assert_eq!(asked.borrow().len(), 2, "nothing was asked a third time");
}

#[gpui_kit::test]
fn an_offer_that_was_not_kept_goes_with_a_dismiss_and_is_not_given_back_for_words_that_changed_meanwhile(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-terms-offer-fails-goes");
    let (guard, handle, view) = begun(cx, "", 0..0);
    let (asked, _sub) = listen(cx, &view);
    pressed(cx, handle, &view);
    answer(cx, &view, None, Some("The list is full"));
    assert!(offer(cx, &view).is_some() && trouble(cx, &view).is_some());
    // Dismiss lets the offer go, and the words are not offered again.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.let_term_go_for_test(window, cx))).unwrap();
    stand_still(cx);
    assert_eq!((offer(cx, &view), waits_for(cx, &view)), (None, None));
    drop(guard);
    // The words change while the window is answering: the offer was for the words as they were, and is not given back for these.
    let (_guard, handle, view) = begun(cx, "", 0..0);
    let (asked_again, _sub_again) = listen(cx, &view);
    pressed(cx, handle, &view);
    select(cx, &view, 19..19);
    type_in(cx, handle, "x");
    answer(cx, &view, None, Some("The list is full"));
    assert_eq!((offer(cx, &view), waits_for(cx, &view), draft(cx, &view)), (None, None, "открой Cursiox ".to_string()));
    stand_still(cx);
    assert_eq!(offer(cx, &view), None, "the words as they stand are not offered over a press that was for others");
    assert_eq!((asked.borrow().len(), asked_again.borrow().len()), (1, 1), "each press asked once, and no answer asked again");
}

#[gpui_kit::test]
fn an_offer_is_held_for_the_whole_phrase_so_a_change_to_another_word_of_it_while_the_window_answers_gives_no_card_back(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-terms-offer-fails-phrase");
    let (_guard, handle, view) = begun(cx, "", 0..0);
    let (asked, _sub) = listen(cx, &view);
    pressed(cx, handle, &view);
    // The entry that was asked for is the words as they were heard, and the Thread holds the phrase that they stand in.
    assert_eq!(asked.borrow()[0].0.correction.heard, "курсио", "the entry is the word that was put right and nothing round it");
    assert_eq!(waits_for(cx, &view).as_deref(), Some("открой Cursio"), "and the Thread holds the whole phrase");
    // Another word of the phrase is put right while the window answers: the card was made for the phrase as it was, and is not given back though the word it was about is as it was.
    select(cx, &view, 0..12);
    type_in(cx, handle, "закрой");
    answer(cx, &view, None, Some("The list is full"));
    assert_eq!((offer(cx, &view), waits_for(cx, &view), draft(cx, &view)), (None, None, "закрой Cursio ".to_string()));
    stand_still(cx);
    assert_eq!(offer(cx, &view), None, "the phrase as it stands is not offered over a press that was for the phrase as it was");
    assert_eq!(asked.borrow().len(), 1, "the press asked once, and no answer asked again");
}

#[gpui_kit::test]
fn a_talk_that_begins_while_the_window_is_answering_ends_the_press_it_was_waiting_for(cx: &mut TestAppContext) {
    let _store = own_accounts("dictation-terms-offer-fails-talk");
    let (_guard, handle, view) = begun(cx, "", 0..0);
    pressed(cx, handle, &view);
    assert!(waits_for(cx, &view).is_some());
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.dictation_begins(TALK + 1, window, cx))).unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.dictation_arrives(TALK + 1, true, &said("и запусти"), &Corrections::default(), window, cx))
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(waits_for(cx, &view), None, "the words of the new talk are the ones that are offered next");
    answer(cx, &view, None, Some("The list is full"));
    assert_eq!(offer(cx, &view), None, "an answer that comes after is for words that are not followed any more");
}
