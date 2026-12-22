//! A rewrite of the draft that a plugin makes late (`plugin_acts.rs`): the person went on while it was asked. What goes along with the draft and is no word of it (a quote of the Thread, a quote of
//! a Terminal, a file, a long paste) is theirs through the yes, Cancel, Escape, a second asking and Undo; what they took off is still put back by Undo, each step in its own turn; and a word that was
//! written, or other words selected, makes the answer too late, so nothing is written then. No plugin runs and no agent: the answers are made by hand, which is all the Thread ever sees of one.

use super::edit_and_revert::click_named;
use super::format_keys::{press, say, select, undo, words};
use super::plugin_acts::{Heard, chips, describe, draw, hear, quiet_notes, rewrite_line, say_yes, window};
use super::*;
use crate::chat_offer::Offer;
use crate::cmdblocks::Part;
use crate::excerpt::{self, Capture, Record, Run};
use crate::plugin_action::bind::Stale;
use crate::plugin_host::actions::{OnDraft, Target};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

type Late = (WindowGuard, AnyWindowHandle, Entity<ChatView>, Rc<RefCell<Heard>>);

/// A window over three turns with the stand-in source set, the keys bound and the keyboard in the field, which holds `text` with `selected` of it selected.
fn draft_window(cx: &mut TestAppContext, text: &str, selected: Range<usize>) -> Late {
    let on = Rc::new(Cell::new(true));
    let (guard, handle, view, heard) = window(cx, &on, Target::NewThread);
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        say(&view, text, selected, window, cx);
    })
    .unwrap();
    (guard, handle, view, heard)
}

/// The file `README.md` as a chip of the words, where the draft says `@REA`.
pub(super) fn put_the_chip_in(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        let written = view.update(cx, |view, cx| view.write_chip(&Offer::File("README.md".to_string()), 4..8, window, cx));
        assert!(written, "the file is written as a chip");
    })
    .unwrap();
}

/// The rewrite of the draft (all of it, or the selected words) is asked for, and what the Thread asked of the window is returned.
pub(super) fn ask_for(cx: &mut TestAppContext, view: &Entity<ChatView>, heard: &Rc<RefCell<Heard>>, on: OnDraft) -> ActAsk {
    cx.update(|cx| view.update(cx, |view, cx| view.begin_draft_act(&rewrite_line(on), cx)));
    heard.borrow().asked.last().expect("the Thread asked the window").clone()
}

/// The marks that the plugin was given for the chips of the draft, in the order of the words.
pub(super) fn marks(ask: &ActAsk) -> Vec<String> {
    ask.argument["anchors"].as_array().map(|list| list.iter().filter_map(|anchor| anchor["mark"].as_str().map(str::to_string)).collect()).unwrap_or_default()
}

/// The plugin is asked for the draft and answers `answer`, and the card that stands for it is said yes to.
fn rewritten(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, heard: &Rc<RefCell<Heard>>, on: OnDraft, answer: Value) {
    let ask = ask_for(cx, view, heard, on);
    assert!(hear(cx, view, ask.ticket, Ok(answer)), "the answer is this Thread's");
    draw(cx, handle);
    say_yes(cx, handle);
}

/// A file goes along, as a drop puts it on: its path.
pub(super) fn put_on(cx: &mut TestAppContext, view: &Entity<ChatView>, name: &str) -> String {
    let path = a_file(name);
    cx.update(|cx| view.update(cx, |view, cx| view.attach(std::slice::from_ref(&path), cx)));
    cx.run_until_parked();
    path.to_string_lossy().into_owned()
}

/// Words that were selected in a Terminal go along as one chip.
pub(super) fn put_on_a_terminal_quote(cx: &mut TestAppContext, view: &Entity<ChatView>, quoted: &str) {
    let run = Run { started: 11_000, digest: excerpt::digest("seq 1 2"), part: Part::Output, first: 1, lines: 1, command: Some("seq 1 2".to_string()), exit: Some(0), twin: false, serial: None, cwd: None, output: None };
    let capture = Capture::new(quoted, Record { pane: 7, run: Some(run), project: Some("/projects/secret-app".to_string()), at: 11_000 }).expect("words to quote");
    assert!(cx.update(|cx| view.update(cx, |view, cx| view.add_excerpt(&capture, cx))), "the quote is a chip");
}

/// Words of the answer in the Thread (the row 1) are quoted as a hand does it: they are selected, and the button of the bar is pressed.
pub(super) fn cite_by_the_bar(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, quoted: &str) {
    cx.update_window(handle, |_, window, cx| {
        let (top, bottom) = view.read(cx).spans.borrow().span_of(1).expect("the row of the answer was drawn");
        let at = gpui_kit::point(px(400.0), px(top + (bottom - top) * 0.5));
        view.update(cx, |view, cx| {
            view.picked = Some(cursor::Picked::new(quoted, at));
            cx.notify();
        });
        window.render_frame(cx);
        click_named(window, cx, "chat-selection-quote");
    })
    .unwrap();
    cx.run_until_parked();
}

/// The files that go along with the draft, as their paths say, in the order of the row.
pub(super) fn attached(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).attached())
}

/// What each of them is, where it is a chip of something and not a plain file.
pub(super) fn kinds(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<Option<context::Kind>> {
    cx.update(|cx| view.read(cx).files.iter().map(|file| file.pill.as_ref().map(|pill| pill.kind)).collect())
}

/// The keyboard is in the field again (a press on the bar of the Thread may leave it elsewhere) and `typed` is typed there.
fn type_in_the_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, typed: &str) {
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
    })
    .unwrap();
    draw(cx, handle);
    cx.update_window(handle, |_, window, cx| window.input(typed, cx)).unwrap();
    cx.run_until_parked();
}

fn press_escape(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
    })
    .unwrap();
    press(cx, handle, "escape");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_late_answer_for_the_whole_draft_after_quotes_and_a_file_were_put_on_still_rewrites_it_and_all_of_them_stay_through_the_yes_and_the_undo(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-late-whole");
    let (_guard, handle, view, heard) = draft_window(cx, "see @REA and so on", 0..0);
    put_the_chip_in(cx, handle, &view);
    let (before_words, before_chips) = (words(&view, cx), chips(cx, &view));
    assert_eq!(before_chips.len(), 1, "the draft holds one chip");
    let first = put_on(cx, &view, "late-whole-first.txt");
    let ask = ask_for(cx, &view, &heard, OnDraft::Draft);
    let mark = marks(&ask).remove(0);

    // While the plugin works the person goes on with what is no word: a passage of the answer is quoted, some lines of a Terminal are quoted and another file goes along.
    cite_by_the_bar(cx, handle, &view, "Answer 0.");
    put_on_a_terminal_quote(cx, &view, "alpha\nbeta");
    let second = put_on(cx, &view, "late-whole-second.txt");
    let held = attached(cx, &view);
    assert_eq!(held.len(), 4, "a file, the quote of the Thread, the quote of the Terminal and a file: {held:?}");
    assert_eq!((held[0].as_str(), held[3].as_str()), (first.as_str(), second.as_str()));
    let kept_kinds = kinds(cx, &view);
    assert_eq!(kept_kinds, [None, Some(context::Kind::Citation), Some(context::Kind::Excerpt), None]);
    assert_eq!(words(&view, cx), before_words, "none of them is a word of the draft");

    assert!(hear(cx, &view, ask.ticket, Ok(json!({ "text": format!("Report: {mark} done"), "note": "made" }))), "the answer is this Thread's");
    draw(cx, handle);
    let state = describe(cx, &view);
    assert_eq!(state.iter().filter(|line| line.starts_with("plugin act card")).count(), 1, "a quote and a file do not make the answer too late: its card stands: {state:?}");
    assert_eq!((words(&view, cx), attached(cx, &view)), (before_words.clone(), held.clone()), "and the card changed nothing");

    say_yes(cx, handle);
    assert_eq!(words(&view, cx), "Report: @README.md  done", "the rewrite took the place of the words and the chip stands where its mark stood");
    let after = chips(cx, &view);
    assert_eq!(after.len(), 1);
    assert_eq!((after[0].0.as_str(), after[0].2.as_str()), (before_chips[0].0.as_str(), before_chips[0].2.as_str()), "the same chip");
    assert_eq!((attached(cx, &view), kinds(cx, &view)), (held.clone(), kept_kinds.clone()), "the yes wrote words and touched no quote and no file");
    assert!(said_so().is_empty(), "nothing was sent");

    // More goes along after the yes: Undo takes the words back and keeps every one of them.
    let third = put_on(cx, &view, "late-whole-third.txt");
    undo(cx, handle);
    assert_eq!(words(&view, cx), before_words, "one Undo puts the words back");
    assert_eq!(chips(cx, &view), before_chips, "with the chip where it was");
    let all: Vec<String> = held.iter().cloned().chain([third]).collect();
    assert_eq!(attached(cx, &view), all, "and every quote and file stays, the one that was put on after the yes too");
    undo(cx, handle);
    assert_eq!((words(&view, cx), attached(cx, &view)), (before_words, all), "the next Undo is the field's own");
}

#[gpui_kit::test]
fn a_late_answer_for_the_selected_words_after_a_quote_and_a_file_were_put_on_replaces_those_words_alone_and_both_stay(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-late-selection");
    let (_guard, handle, view, heard) = draft_window(cx, "alpha beta gamma", 6..10);
    let ask = ask_for(cx, &view, &heard, OnDraft::Selection);
    assert_eq!(ask.argument["text"], "beta", "only the selected words are given");
    put_on(cx, &view, "late-selection-file.txt");
    cite_by_the_bar(cx, handle, &view, "Answer 0.");
    let held = attached(cx, &view);
    assert_eq!(kinds(cx, &view), [None, Some(context::Kind::Citation)]);

    assert!(hear(cx, &view, ask.ticket, Ok(json!("BETA!"))));
    draw(cx, handle);
    let state = describe(cx, &view);
    assert_eq!(state.iter().filter(|line| line.starts_with("plugin act card")).count(), 1, "a quote and a file do not move the selection: the card stands: {state:?}");
    say_yes(cx, handle);
    assert_eq!(words(&view, cx), "alpha BETA! gamma", "only the selected words were replaced");
    assert_eq!(attached(cx, &view), held, "and the quote and the file are where they were");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "alpha beta gamma");
    assert_eq!(attached(cx, &view), held);
}

#[gpui_kit::test]
fn a_late_answer_after_a_word_was_typed_or_the_selection_moved_is_dropped_whatever_else_was_put_on_and_nothing_is_lost(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-late-stale");
    let (_guard, handle, view, heard) = draft_window(cx, "alpha beta gamma", 6..10);
    put_on(cx, &view, "late-stale-file.txt");

    // A word is typed after the whole draft was asked for, with a quote and a file put on besides.
    let ask = ask_for(cx, &view, &heard, OnDraft::Draft);
    cite_by_the_bar(cx, handle, &view, "Answer 0.");
    put_on(cx, &view, "late-stale-second.txt");
    let held = attached(cx, &view);
    type_in_the_field(cx, handle, &view, "!");
    let typed = words(&view, cx);
    assert_ne!(typed, "alpha beta gamma", "a word was typed");
    assert!(hear(cx, &view, ask.ticket, Ok(json!("REWRITTEN"))));
    draw(cx, handle);
    assert!(describe(cx, &view).is_empty(), "no card for words that are not the words that were given");
    assert!(quiet_notes(cx, &view).iter().any(|note| note.contains(&Stale::Words.words())), "{:?}", quiet_notes(cx, &view));
    assert_eq!((words(&view, cx), attached(cx, &view)), (typed, held.clone()), "the draft is what the person wrote, and the quote and the files are all there");

    // Other words are selected after the selected words were asked for.
    cx.update_window(handle, |_, window, cx| say(&view, "alpha beta gamma", 6..10, window, cx)).unwrap();
    let ask = ask_for(cx, &view, &heard, OnDraft::Selection);
    cite_by_the_bar(cx, handle, &view, "Answer 0.");
    let held = attached(cx, &view);
    cx.update(|cx| select(&view, 0..5, cx));
    assert!(hear(cx, &view, ask.ticket, Ok(json!("BETA!"))));
    draw(cx, handle);
    assert!(describe(cx, &view).is_empty(), "no card for words that are not the ones that were selected");
    assert!(quiet_notes(cx, &view).iter().any(|note| note.contains(&Stale::Selection.words())), "{:?}", quiet_notes(cx, &view));
    assert_eq!((words(&view, cx), attached(cx, &view)), ("alpha beta gamma".to_string(), held.clone()));

    // A retry on the words that are selected now is a new asking, and what it makes is written once.
    let retry = ask_for(cx, &view, &heard, OnDraft::Selection);
    assert_eq!(retry.argument["text"], "alpha");
    assert_ne!(retry.ticket, ask.ticket);
    assert!(hear(cx, &view, retry.ticket, Ok(json!("ALPHA"))));
    draw(cx, handle);
    say_yes(cx, handle);
    assert_eq!(words(&view, cx), "ALPHA beta gamma");
    assert_eq!(attached(cx, &view), held);
    undo(cx, handle);
    assert_eq!((words(&view, cx), attached(cx, &view)), ("alpha beta gamma".to_string(), held));
    assert!(said_so().is_empty(), "nothing was sent");
}

#[gpui_kit::test]
fn a_card_that_stands_while_a_quote_and_a_file_are_put_on_is_said_yes_to_and_one_that_a_word_was_typed_under_writes_nothing(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-late-card");
    let (_guard, handle, view, heard) = draft_window(cx, "my notes", 8..8);

    let ask = ask_for(cx, &view, &heard, OnDraft::Draft);
    assert!(hear(cx, &view, ask.ticket, Ok(json!("REWRITTEN"))));
    draw(cx, handle);
    put_on(cx, &view, "late-card-file.txt");
    cite_by_the_bar(cx, handle, &view, "Answer 0.");
    let held = attached(cx, &view);
    assert_eq!(describe(cx, &view).iter().filter(|line| line.starts_with("plugin act card")).count(), 1, "the card stands over the quote and the file");
    say_yes(cx, handle);
    assert_eq!(words(&view, cx), "REWRITTEN", "the yes after a quote and a file writes the rewrite");
    assert_eq!(attached(cx, &view), held);
    undo(cx, handle);
    assert_eq!((words(&view, cx), attached(cx, &view)), ("my notes".to_string(), held.clone()));

    let ask = ask_for(cx, &view, &heard, OnDraft::Draft);
    assert!(hear(cx, &view, ask.ticket, Ok(json!("REWRITTEN"))));
    draw(cx, handle);
    put_on(cx, &view, "late-card-second.txt");
    let held: Vec<String> = attached(cx, &view);
    type_in_the_field(cx, handle, &view, "!");
    say_yes(cx, handle);
    assert_eq!(words(&view, cx), "my notes!", "the yes finds that the draft changed and writes nothing");
    assert_eq!(attached(cx, &view), held, "and the quote and the files are all there");
    assert!(quiet_notes(cx, &view).iter().any(|note| note.contains(&Stale::Words.words())), "{:?}", quiet_notes(cx, &view));
    assert!(describe(cx, &view).is_empty(), "no card and no Undo of anything is left");
    assert!(said_so().is_empty(), "nothing was sent");
}

#[gpui_kit::test]
fn cancel_escape_and_a_second_asking_leave_the_draft_the_quote_and_the_file_as_they_are_and_only_the_last_asking_is_heard(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-late-cancel");
    let (_guard, handle, view, heard) = draft_window(cx, "my notes", 8..8);
    put_on(cx, &view, "late-cancel-file.txt");
    cite_by_the_bar(cx, handle, &view, "Answer 0.");
    let held = attached(cx, &view);
    let as_it_was = |cx: &mut TestAppContext| (words(&view, cx), attached(cx, &view));

    // Cancel on the card of an asking that waits.
    let first = ask_for(cx, &view, &heard, OnDraft::Draft);
    draw(cx, handle);
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-plugin-act-cancel")).unwrap();
    cx.run_until_parked();
    assert!(describe(cx, &view).is_empty(), "Cancel gave the asking up");
    assert!(!hear(cx, &view, first.ticket, Ok(json!("LATE"))), "an answer that comes after it finds nobody");
    assert_eq!(as_it_was(cx), ("my notes".to_string(), held.clone()));

    // Escape on the card that stands.
    let second = ask_for(cx, &view, &heard, OnDraft::Draft);
    assert_ne!(second.ticket, first.ticket, "a retry is an asking of its own");
    assert!(hear(cx, &view, second.ticket, Ok(json!("ESCAPED"))));
    draw(cx, handle);
    press_escape(cx, handle, &view);
    assert!(describe(cx, &view).is_empty(), "Escape gave the card up");
    assert!(!hear(cx, &view, second.ticket, Ok(json!("ESCAPED"))), "the card was the answer, which is spent");
    assert_eq!(as_it_was(cx), ("my notes".to_string(), held.clone()));

    // Two askings one after the other: the first is put away by the second.
    let third = ask_for(cx, &view, &heard, OnDraft::Draft);
    let fourth = ask_for(cx, &view, &heard, OnDraft::Draft);
    assert!(!hear(cx, &view, third.ticket, Ok(json!("THIRD"))), "the first asking was put away by the second: its answer is not taken");
    assert!(hear(cx, &view, fourth.ticket, Ok(json!("FOURTH"))));
    draw(cx, handle);
    say_yes(cx, handle);
    assert_eq!(as_it_was(cx), ("FOURTH".to_string(), held.clone()), "the last asking is written once");
    assert!(!hear(cx, &view, fourth.ticket, Ok(json!("FOURTH"))), "and its answer cannot be written again");
    undo(cx, handle);
    assert_eq!(as_it_was(cx), ("my notes".to_string(), held), "one Undo takes it back and the quote and the file stay");
}

#[gpui_kit::test]
fn the_undo_of_a_rewrite_stays_after_a_retry_that_is_cancelled_fails_changes_nothing_or_is_too_slow_and_goes_one_step_back_after_one_that_is_written(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-late-retry");
    let (_guard, handle, view, heard) = draft_window(cx, "my notes", 8..8);
    put_on(cx, &view, "late-retry-file.txt");
    cite_by_the_bar(cx, handle, &view, "Answer 0.");
    let held = attached(cx, &view);
    rewritten(cx, handle, &view, &heard, OnDraft::Draft, json!("FIRST"));
    assert_eq!(words(&view, cx), "FIRST");

    for ending in ["Cancel", "Escape", "a failure", "no change", "no answer"] {
        let asking = ask_for(cx, &view, &heard, OnDraft::Draft);
        match ending {
            "Cancel" => {
                draw(cx, handle);
                cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-plugin-act-cancel")).unwrap();
                cx.run_until_parked();
            }
            "Escape" => {
                assert!(hear(cx, &view, asking.ticket, Ok(json!("SECOND"))));
                draw(cx, handle);
                press_escape(cx, handle, &view);
            }
            "a failure" => assert!(hear(cx, &view, asking.ticket, Err("timeout: the plugin ran out of time".to_string()))),
            "no change" => assert!(hear(cx, &view, asking.ticket, Ok(json!("FIRST")))),
            _ => {
                cx.executor().advance_clock(super::super::plugin_acts::ANSWER_WITHIN + Duration::from_secs(1));
                cx.run_until_parked();
            }
        }
        let state = describe(cx, &view);
        assert!(state.len() == 1 && state[0].starts_with("plugin act changed"), "{ending}: only the rewrite that can be taken back stands: {state:?}");
        assert_eq!((words(&view, cx), attached(cx, &view)), ("FIRST".to_string(), held.clone()), "{ending}: the draft, the quote and the file are as they were");
    }

    // A retry that is written is the step that Undo takes back; the rewrite before it is the draft that comes back.
    rewritten(cx, handle, &view, &heard, OnDraft::Draft, json!("SECOND"));
    assert_eq!(words(&view, cx), "SECOND");
    undo(cx, handle);
    assert_eq!((words(&view, cx), attached(cx, &view)), ("FIRST".to_string(), held));
}

#[gpui_kit::test]
fn undo_puts_back_a_quote_or_a_file_that_was_taken_off_after_a_rewrite_before_it_takes_the_rewrite_back(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-late-steps");
    let (_guard, handle, view, heard) = draft_window(cx, "my notes", 8..8);
    let file = put_on(cx, &view, "late-steps-file.txt");
    cite_by_the_bar(cx, handle, &view, "Answer 0.");
    let held = attached(cx, &view);
    assert_eq!(held.len(), 2, "a file and a quote: {held:?}");

    // The quote is taken off by its x after the rewrite landed: that is the last thing done to the draft, so the first Undo puts it back and the next takes the rewrite back.
    rewritten(cx, handle, &view, &heard, OnDraft::Draft, json!("FIRST"));
    cx.update(|cx| view.update(cx, |view, cx| view.detach(1, cx)));
    assert_eq!(attached(cx, &view), [file.clone()]);
    undo(cx, handle);
    assert_eq!((words(&view, cx), attached(cx, &view)), ("FIRST".to_string(), held.clone()), "the first Undo puts back what was taken off last, and the rewrite stands");
    undo(cx, handle);
    assert_eq!((words(&view, cx), attached(cx, &view)), ("my notes".to_string(), held.clone()), "the next Undo takes the rewrite back");

    // The button of the card takes the rewrite back and nothing else: the step of the quote is still there for the key.
    rewritten(cx, handle, &view, &heard, OnDraft::Draft, json!("SECOND"));
    cx.update(|cx| view.update(cx, |view, cx| view.detach(1, cx)));
    draw(cx, handle);
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-plugin-act-undo")).unwrap();
    cx.run_until_parked();
    assert_eq!((words(&view, cx), attached(cx, &view)), ("my notes".to_string(), vec![file]), "the card's Undo takes the rewrite back, and the quote stays off");
    undo(cx, handle);
    assert_eq!(attached(cx, &view), held, "and the key still puts the quote back");
}

#[gpui_kit::test]
fn undo_takes_the_chip_of_a_long_paste_off_before_it_takes_back_the_rewrite_that_came_before_the_paste(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-late-paste");
    let (_guard, handle, view, heard) = draft_window(cx, "my notes", 8..8);
    let file = put_on(cx, &view, "late-paste-file.txt");
    rewritten(cx, handle, &view, &heard, OnDraft::Draft, json!("FIRST"));
    assert!(cx.update(|cx| view.update(cx, |view, cx| view.chip_of_long_words("b".repeat(1200), cx))).is_none(), "a long paste is a chip");
    assert_eq!(attached(cx, &view).len(), 2);
    undo(cx, handle);
    assert_eq!((words(&view, cx), attached(cx, &view)), ("FIRST".to_string(), vec![file]), "the first Undo takes the chip of the paste off, and the rewrite stands");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "my notes", "the next Undo takes the rewrite back");
}

#[gpui_kit::test]
fn a_picture_that_waits_for_its_place_when_a_late_rewrite_lands_goes_after_the_new_words_where_the_caret_was(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-late-pick");
    let dir = crate::testkit::scratch::fresh("plugin-late-pick");
    let picture = dir.join("late-pick.png");
    std::fs::write(&picture, [0x89, b'P', b'N', b'G', 1]).unwrap();
    let (_guard, handle, view, heard) = draft_window(cx, "alpha beta gamma", 16..16);
    let place = cx.update(|cx| view.update(cx, |view, cx| view.begin_pick(cx))).expect("the place of the caret is held while the list of files is open");

    rewritten(cx, handle, &view, &heard, OnDraft::Draft, json!("ALPHA BETA GAMMA AND DELTA"));
    assert_eq!(words(&view, cx), "ALPHA BETA GAMMA AND DELTA");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let _ = view.attach_picked(std::slice::from_ref(&picture), Some(place), window, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
    let at = words(&view, cx).len();
    let stands: Vec<Range<usize>> = cx.update(|cx| view.read(cx).placed_chips(cx).into_iter().map(|place| place.range).collect());
    let chip = crate::inline_media::CHIP_WORDS.len();
    assert_eq!(stands, [at - chip..at], "the picture stands at the end of the new words, where the caret was, and not in the middle of them");
    assert_eq!(attached(cx, &view), [picture.to_string_lossy().into_owned()], "and it goes along");
}
