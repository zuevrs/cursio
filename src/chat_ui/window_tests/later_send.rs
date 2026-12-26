//! A message that is set to go to the Thread at a moment the person chose (`later_send.rs`, `send_later`, `later_kept`), in a window over a real pane whose agent is told by hand.
//!
//! The clock is a number that the test hands to the Thread's look (`ChatView::later_look`), as the window's tick does every second; the agent is the stand-in pane, told what an agent tells, and
//! what the window said to it is what `said_so` holds. A window that ends is the first window of a test, left as it is (what it had written is what a window that is killed leaves); the next
//! window is made over the same keys of the same state folder. Nothing is said to the agent but by a look at the moment or by the person's own press, made here by calling what the press calls.

use super::composer_and_bar::setting;
use super::send_recovery::{followed, line_says, said_count, send_with};
use super::*;
use crate::later_kept;
use crate::returns::{self, Signal};
use crate::send_later::{Held, State};
use crate::session::Outcome;

/// The moment that the test's clock begins at.
const NOW: i64 = 1_800_000_000;

/// What the agent says of the settings that the message was written under: the model and the mode.
fn settings(model: &str, mode: &str) -> Event {
    Event::Settings { items: vec![setting("model", "Model", "model", model, model), setting("mode", "Mode", "mode", mode, mode)] }
}

/// A window over a Thread whose agent is up and has said its settings, and the state folder of this test.
fn thread(cx: &mut TestAppContext, label: &str) -> (impl Sized + use<>, WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir(label);
    forget_told();
    let (guard, handle, terminal, view) = chat_window(cx, true, vec![settings("sonnet", "default")]);
    (drafts, guard, handle, terminal, view)
}

/// The person writes `words` in the field and sets them for the moment that `when` says, at `now`: what the palette's answer does.
fn set_for(view: &Entity<ChatView>, words: &str, when: &str, now: i64, window: &mut Window, cx: &mut App) -> Result<(), String> {
    view.update(cx, |view, cx| {
        view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
        view.later_choose(when, now, window, cx).map(|_| ())
    })
}

/// The window's tick at `now`, for this Thread.
fn look(view: &Entity<ChatView>, now: i64, cx: &mut App) {
    view.update(cx, |view, cx| view.later_look(now, cx));
}

/// The ticks of a window that is awake, a minute apart (the window's own come each second: a minute is as far as the rules ask them to be), from `from` up to but not including `to`.
fn ticks(view: &Entity<ChatView>, from: i64, to: i64, cx: &mut App) {
    for now in (from..to).step_by(60) {
        look(view, now, cx);
    }
}

/// The words of the messages that were said to the agent, in order.
fn said_words() -> Vec<String> {
    said_so()
        .into_iter()
        .filter_map(|input| match input {
            chat::Input::Say { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

/// Why the message that waits is held, if it is.
fn held(view: &Entity<ChatView>, cx: &App) -> Option<Held> {
    view.read(cx).later_item().and_then(|later| later.held().cloned())
}

#[gpui_kit::test]
fn a_message_that_is_set_leaves_the_field_and_is_said_once_at_its_moment_and_not_before(cx: &mut TestAppContext) {
    let (_drafts, _guard, handle, _terminal, view) = thread(cx, "later-once");
    cx.update_window(handle, |_, window, cx| {
        set_for(&view, "run the migration", "in 2h", NOW, window, cx).expect("it is set");
        let later = view.read(cx).later_item().cloned().expect("it waits");
        assert_eq!((later.due, later.is_waiting()), (NOW + 7200, true));
        assert_eq!(view.read(cx).draft(cx), "", "the field is empty again, as after a send");
        assert!(view.update(cx, |view, cx| view.later_waiting_strip(false, cx)).is_some(), "the line over the field says when it goes");
        // The window looks as it ticks: nothing is told before the moment, however often it is looked at.
        ticks(&view, NOW, NOW + 7200, cx);
        look(&view, NOW + 7199, cx);
        assert_eq!(said_count(), 0, "nothing is told to the agent before the moment");
        look(&view, NOW + 7200, cx);
        assert_eq!(said_words(), ["run the migration"], "told once, at the moment");
        assert!(view.read(cx).later_item().is_none(), "and it is the Thread's own message now");
        look(&view, NOW + 7200, cx);
        look(&view, NOW + 7201, cx);
        ticks(&view, NOW + 7260, NOW + 8000, cx);
        assert_eq!(said_count(), 1, "the same moment looked at twice, and every look after it, tell nothing");
        assert!(view.update(cx, |view, cx| view.later_waiting_strip(false, cx)).is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_that_waits_does_not_hold_back_what_is_typed_after_it_and_a_busy_thread_queues_it_and_never_steers(cx: &mut TestAppContext) {
    let (_drafts, _guard, handle, terminal, view) = thread(cx, "later-busy");
    cx.update_window(handle, |_, window, cx| {
        set_for(&view, "check the logs tomorrow", "in 1h", NOW, window, cx).expect("it is set");
        // A message typed now goes now, in its turn, and the one that waits is neither before it nor in the agent's queue.
        view.update(cx, |view, cx| send_with(view, "what is the branch?", &[], window, cx));
        assert_eq!(said_words(), ["what is the branch?"], "typed after, and told at once");
        assert!(view.read(cx).later_item().is_some_and(|later| later.is_waiting()), "the one that waits still waits");
        // The agent is in the middle of a turn when the moment comes.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Working { doing: Some("thinking".into()), secs: 0 }], cx));
        ticks(&view, NOW, NOW + 3600, cx);
        look(&view, NOW + 3600, cx);
        assert_eq!(said_words(), ["what is the branch?", "check the logs tomorrow"], "told once, after the other: the agent queues it behind the turn");
        assert!(said_so().iter().all(|input| !matches!(input, chat::Input::SendNow { .. })), "a message that comes by itself never steers a turn");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_computer_that_slept_across_the_moment_holds_the_message_for_the_person_who_may_say_it_now(cx: &mut TestAppContext) {
    let (_drafts, _guard, handle, _terminal, view) = thread(cx, "later-slept");
    cx.update_window(handle, |_, window, cx| {
        set_for(&view, "run the nightly build", "in 2h", NOW, window, cx).expect("it is set");
        ticks(&view, NOW, NOW + 3600, cx);
        // The computer sleeps and wakes an hour after the moment: the first look finds the moment far behind.
        look(&view, NOW + 7200 + 3600, cx);
        assert_eq!(held(&view, cx), Some(Held::Overdue));
        assert_eq!(said_count(), 0, "no message is said late by itself");
        ticks(&view, NOW + 11_000, NOW + 12_000, cx);
        assert_eq!(said_count(), 0, "and a hold is not looked at again");
        assert!(view.update(cx, |view, cx| view.later_strip(false, cx)).is_some(), "the card over the field says it was held");
        assert!(view.update(cx, |view, cx| view.later_waiting_strip(false, cx)).is_none(), "and the line that says when it goes is gone");
        // The person says it, once.
        let id = view.read(cx).later_item().map(|later| later.id.clone()).unwrap();
        view.update(cx, |view, cx| view.later_say_now(&id, cx));
        assert_eq!(said_words(), ["run the nightly build"]);
        view.update(cx, |view, cx| view.later_say_now(&id, cx));
        assert_eq!(said_count(), 1, "a second press finds nothing");
        assert!(view.read(cx).later_item().is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_return_of_the_computer_across_the_moment_holds_the_message_though_the_looks_on_both_sides_were_close(cx: &mut TestAppContext) {
    let (_drafts, _guard, handle, _terminal, view) = thread(cx, "later-woke");
    crate::returns::start_over();
    cx.update_window(handle, |_, window, cx| {
        set_for(&view, "run the nightly build", "in 30m", NOW, window, cx).expect("it is set");
        ticks(&view, NOW, NOW + 1800, cx);
        // The computer slept for a few seconds across the moment, and the system said that it woke: the look after it is a minute after the one before, as late as a busy window's, which says a message.
        crate::returns::make_one(crate::returns::Signal::Woke);
        look(&view, NOW + 1800, cx);
        assert_eq!(held(&view, cx), Some(Held::Overdue), "the window was told of the return, so the moment that came across it is not kept");
        assert_eq!(said_count(), 0, "and nothing went to the agent by itself");
        assert!(view.update(cx, |view, cx| view.later_strip(false, cx)).is_some(), "the card over the field says it was held");
        // The person's own press says it, once.
        let id = view.read(cx).later_item().map(|later| later.id.clone()).unwrap();
        view.update(cx, |view, cx| view.later_say_now(&id, cx));
        assert_eq!(said_words(), ["run the nightly build"]);
        assert!(view.read(cx).later_item().is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_changed_model_or_mode_holds_the_message_and_it_is_said_only_on_the_persons_word(cx: &mut TestAppContext) {
    let (_drafts, _guard, handle, terminal, view) = thread(cx, "later-rights");
    cx.update_window(handle, |_, window, cx| {
        set_for(&view, "refactor the parser", "in 30m", NOW, window, cx).expect("it is set");
        // The person switched the agent to another model after it was written.
        terminal.update(cx, |terminal, cx| terminal.hears(&[settings("opus", "default")], cx));
        ticks(&view, NOW, NOW + 1800, cx);
        look(&view, NOW + 1800, cx);
        assert_eq!(held(&view, cx), Some(Held::Model));
        assert_eq!(said_count(), 0);
        // Edit puts it back in the field, and nothing is said.
        let id = view.read(cx).later_item().map(|later| later.id.clone()).unwrap();
        view.update(cx, |view, cx| view.later_edit(&id, window, cx));
        assert_eq!(view.read(cx).draft(cx), "refactor the parser");
        assert!(view.read(cx).later_item().is_none());
        assert_eq!(said_count(), 0);
        // The same with the mode: what the agent may do without asking is not what it was.
        view.update(cx, |view, cx| view.clear_field(window, cx));
        terminal.update(cx, |terminal, cx| terminal.hears(&[settings("opus", "default")], cx));
        set_for(&view, "delete the old build", "in 30m", NOW + 2000, window, cx).expect("it is set again");
        terminal.update(cx, |terminal, cx| terminal.hears(&[settings("opus", "bypass")], cx));
        ticks(&view, NOW + 2000, NOW + 3800, cx);
        look(&view, NOW + 3800, cx);
        assert_eq!(held(&view, cx), Some(Held::Rights), "the mode is part of what it was written for");
        assert_eq!(said_count(), 0);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_that_moved_holds_the_message_and_no_press_sends_it_there(cx: &mut TestAppContext) {
    let (_drafts, _guard, handle, terminal, view) = thread(cx, "later-moved");
    cx.update_window(handle, |_, window, cx| {
        set_for(&view, "apply the patch", "in 30m", NOW, window, cx).expect("it is set");
        // The agent is started again in another folder: the words were written for the Thread that was here.
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Hello { who: "Claude".into(), cwd: "/another/place".into(), ready: true, session: Some("s1".into()) }], cx)
        });
        ticks(&view, NOW, NOW + 1800, cx);
        look(&view, NOW + 1800, cx);
        assert!(matches!(held(&view, cx), Some(Held::Moved { .. })), "{:?}", held(&view, cx));
        assert_eq!(said_count(), 0);
        let id = view.read(cx).later_item().map(|later| later.id.clone()).unwrap();
        view.update(cx, |view, cx| view.later_say_now(&id, cx));
        assert_eq!(said_count(), 0, "the press does not carry the words into a Thread they were not written for");
        assert!(view.read(cx).later_item().is_some(), "and the message is still there for the person to edit or cancel");
        // Cancel lets go of it, and its words stay in the arrow's history.
        view.update(cx, |view, cx| view.later_cancel(&id, cx));
        assert!(view.read(cx).later_item().is_none());
        assert!(view.update(cx, |view, cx| view.recall_step(true, window, cx)));
        assert_eq!(view.read(cx).draft(cx), "apply the patch");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_file_that_went_with_the_message_must_be_there_as_it_was_and_is_attached_again_by_edit(cx: &mut TestAppContext) {
    let (_drafts, _guard, handle, _terminal, view) = thread(cx, "later-files");
    let kept = a_file("later-spec.md");
    let path = kept.to_str().unwrap().to_string();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.attach(&[kept.clone()], cx));
        set_for(&view, "review the spec", "in 30m", NOW, window, cx).expect("it is set");
        assert!(view.update(cx, |view, _| view.attached()).is_empty(), "the file went with the message");
        // The file is another file at the moment.
        std::fs::write(&kept, "a longer text than the one that was attached").unwrap();
        ticks(&view, NOW, NOW + 1800, cx);
        look(&view, NOW + 1800, cx);
        assert!(matches!(held(&view, cx), Some(Held::File { gone: false, .. })), "{:?}", held(&view, cx));
        assert_eq!(said_count(), 0);
        let id = view.read(cx).later_item().map(|later| later.id.clone()).unwrap();
        view.update(cx, |view, cx| view.later_say_now(&id, cx));
        assert_eq!(said_count(), 0, "a file that is not what it was is not sent by a press");
        view.update(cx, |view, cx| view.later_edit(&id, window, cx));
        assert_eq!(view.read(cx).draft(cx), "review the spec");
        assert_eq!(view.update(cx, |view, _| view.attached()), [path], "Edit attaches the file again, as a person does");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_goes_with_its_files_when_nothing_changed(cx: &mut TestAppContext) {
    let (_drafts, _guard, handle, _terminal, view) = thread(cx, "later-files-fine");
    let kept = a_file("later-fine.md");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.attach(&[kept.clone()], cx));
        set_for(&view, "read it", "in 30m", NOW, window, cx).expect("it is set");
        ticks(&view, NOW, NOW + 1800, cx);
        look(&view, NOW + 1800, cx);
        let told = said_so();
        assert!(
            matches!(told.as_slice(), [chat::Input::Say { text, files }] if text == "read it" && files == &[kept.to_str().unwrap().to_string()]),
            "{told:?}"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_agent_that_is_not_up_holds_it_and_one_that_comes_up_lets_the_person_say_it(cx: &mut TestAppContext) {
    let (_drafts, _guard, handle, terminal, view) = thread(cx, "later-not-up");
    cx.update_window(handle, |_, window, cx| {
        set_for(&view, "continue the work", "in 30m", NOW, window, cx).expect("it is set");
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: false, session: Some("s1".into()) }], cx)
        });
        ticks(&view, NOW, NOW + 1800, cx);
        look(&view, NOW + 1800, cx);
        assert_eq!(held(&view, cx), Some(Held::NotUp));
        let id = view.read(cx).later_item().map(|later| later.id.clone()).unwrap();
        view.update(cx, |view, cx| view.later_say_now(&id, cx));
        assert_eq!(said_count(), 0, "while the agent is not running the press says nothing either");
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }], cx)
        });
        view.update(cx, |view, cx| view.later_say_now(&id, cx));
        assert_eq!(said_words(), ["continue the work"], "the agent is up, and the person's press says it once");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_line_that_is_down_at_the_moment_holds_the_message_and_it_is_not_tried_again_by_itself(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("later-link-down");
    forget_told();
    let (_guard, handle, terminal, view) = chat_window(cx, false, vec![settings("sonnet", "default")]);
    cx.update_window(handle, |_, window, cx| {
        set_for(&view, "summarise the day", "in 30m", NOW, window, cx).expect("it is set");
        ticks(&view, NOW, NOW + 1800, cx);
        look(&view, NOW + 1800, cx);
        assert_eq!(held(&view, cx), Some(Held::NotTaken), "the line did not take it: it never left");
        assert!(followed(&terminal, cx).is_empty(), "and nothing of it is left in the book of the messages that were said");
        let tried = said_count();
        ticks(&view, NOW + 1860, NOW + 3000, cx);
        assert_eq!(said_count(), tried, "a message that was refused is never tried again by a look");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_whose_receipt_is_uncertain_after_the_hand_over_is_a_card_and_is_never_said_again_by_itself(cx: &mut TestAppContext) {
    let (_drafts, _guard, handle, terminal, view) = thread(cx, "later-unsure");
    cx.update_window(handle, |_, window, cx| {
        set_for(&view, "run the benchmark", "in 30m", NOW, window, cx).expect("it is set");
        ticks(&view, NOW, NOW + 1800, cx);
        look(&view, NOW + 1800, cx);
        assert_eq!(said_words(), ["run the benchmark"]);
        // The line ended after it left: the window cannot tell whether it arrived.
        let tries = followed(&terminal, cx);
        assert_eq!(tries.len(), 1, "the Thread's book of what was said follows it");
        line_says(&terminal, tries[0], Outcome::Unsure, cx);
        view.update(cx, |view, cx| view.sync(cx));
        assert!(view.update(cx, |view, cx| view.unsent_strip(false, cx)).is_some(), "the card of a message that may not have arrived is over the field");
        ticks(&view, NOW + 1860, NOW + 5000, cx);
        assert_eq!(said_count(), 1, "nothing says it again but a press on that card");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_window_that_ended_leaves_the_message_in_its_file_and_the_next_one_holds_what_it_found_late_and_says_nothing_by_itself(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("later-restart");
    forget_told();
    let keys = {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![settings("sonnet", "default")]);
        cx.update_window(handle, |_, window, cx| {
            set_for(&view, "deploy to staging", "in 2h", NOW, window, cx).expect("it is set");
            let keys = view.read(cx).draft_keys_all(cx);
            let kept: Vec<_> = keys.iter().flat_map(|key| later_kept::read_in(drafts.path(), std::slice::from_ref(key))).collect();
            assert_eq!(kept.len(), keys.len(), "the file is there under every key of the Thread");
            assert!(kept.iter().all(|later| later.words == "deploy to staging" && later.is_waiting() && later.due == NOW + 7200));
            keys
        })
        .unwrap()
    };
    assert!(!keys.is_empty());
    // The next window comes up an hour after the moment. Its first look finds the message late, and it says nothing to the agent.
    forget_told();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![settings("sonnet", "default")]);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| view.sync(cx));
        assert!(view.read(cx).later_item().is_some_and(|later| later.is_waiting()), "the message that was set is found, waiting");
        look(&view, NOW + 7200 + 3600, cx);
        assert_eq!(held(&view, cx), Some(Held::Overdue));
        assert_eq!(said_count(), 0);
        assert!(view.update(cx, |view, cx| view.later_strip(false, cx)).is_some());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_window_that_ended_while_the_message_was_handed_over_never_says_it_again_by_itself(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("later-sending");
    forget_told();
    {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![settings("sonnet", "default")]);
        cx.update_window(handle, |_, window, cx| {
            set_for(&view, "send the invoice", "in 30m", NOW, window, cx).expect("it is set");
            // What a window that is killed after it claimed the message and before the line answered leaves: the file says it was being said.
            let mut later = view.read(cx).later_item().cloned().unwrap();
            later.state = State::Sending { at: NOW + 1800 };
            let keys = view.read(cx).draft_keys_all(cx);
            later_kept::write_in(drafts.path(), &keys, Some(&later)).unwrap();
        })
        .unwrap();
    }
    forget_told();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![settings("sonnet", "default")]);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| view.sync(cx));
        assert_eq!(held(&view, cx), Some(Held::Unknown), "it may have gone");
        ticks(&view, NOW + 1900, NOW + 4000, cx);
        assert_eq!(said_count(), 0, "a message that may have gone is never said again by a look");
    })
    .unwrap();
}

#[gpui_kit::test]
fn two_windows_that_wake_together_say_it_once_because_one_of_them_finds_the_claim_taken(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("later-claim");
    forget_told();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![settings("sonnet", "default")]);
    cx.update_window(handle, |_, window, cx| {
        set_for(&view, "close the ticket", "in 30m", NOW, window, cx).expect("it is set");
        ticks(&view, NOW, NOW + 1800, cx);
        // The other window of the same Thread made its claim a moment before this one's look.
        let id = view.read(cx).later_item().map(|later| later.id.clone()).unwrap();
        assert_eq!(later_kept::claim(drafts.path(), &id), later_kept::Claim::Won);
        look(&view, NOW + 1800, cx);
        assert_eq!(said_count(), 0, "this window does not say what the other one said");
        assert_eq!(held(&view, cx), Some(Held::Unknown));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_that_another_window_cancelled_is_not_said_by_the_window_that_still_holds_a_copy(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("later-overtaken");
    forget_told();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![settings("sonnet", "default")]);
    cx.update_window(handle, |_, window, cx| {
        set_for(&view, "close the ticket", "in 30m", NOW, window, cx).expect("it is set");
        ticks(&view, NOW, NOW + 1800, cx);
        // The other window of the same Thread cancelled it: what it did stands in the file, which holds nothing of it now.
        let keys = view.read(cx).draft_keys_all(cx);
        later_kept::clear_in(drafts.path(), &keys);
        look(&view, NOW + 1800, cx);
        assert_eq!(said_count(), 0, "a copy that is out of date says nothing");
        assert!(view.read(cx).later_item().is_none(), "it is let go of with no card over the field: the person cancelled it");
        assert!(later_kept::read_in(drafts.path(), &keys).is_empty(), "and nothing is written over what the other window left");
        look(&view, NOW + 1801, cx);
        assert_eq!(said_count(), 0);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_stale_card_after_sleep_cannot_send_edit_or_cancel_a_replaced_message(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("later-stale-card");
    forget_told();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![settings("sonnet", "default")]);
    cx.update_window(handle, |_, window, cx| {
        set_for(&view, "original", "in 30m", NOW, window, cx).unwrap();
        let keys = view.read(cx).draft_keys_all(cx);
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("my draft", window, cx)));
        for action in ["send", "edit", "cancel"] {
            let mut next = view.read(cx).later_item().unwrap().clone();
            let id = next.id.clone();
            if action == "send" {
                look(&view, next.due + 3600, cx);
                assert_eq!(held(&view, cx), Some(Held::Overdue));
            }
            // Another window replaces the message after this one has drawn the card.
            next.id = crate::send_policy::new_id();
            next.words = format!("replacement after {action}");
            next.due += 7200;
            later_kept::write_in(drafts.path(), &keys, Some(&next)).unwrap();
            view.update(cx, |view, cx| match action {
                "send" => view.later_say_now(&id, cx),
                "edit" => view.later_edit(&id, window, cx),
                _ => view.later_cancel(&id, cx),
            });
            assert_eq!(said_count(), 0);
            assert_eq!(view.read(cx).draft(cx), "my draft");
            assert_eq!(view.read(cx).later_item().unwrap().id, next.id);
            assert_eq!(later_kept::read_in(drafts.path(), &keys)[0].id, next.id);
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn edit_and_cancel_keep_what_else_is_written_and_a_cancel_that_comes_after_the_moment_finds_it_gone(cx: &mut TestAppContext) {
    let (_drafts, _guard, handle, _terminal, view) = thread(cx, "later-edit");
    cx.update_window(handle, |_, window, cx| {
        set_for(&view, "first thing tomorrow", "in 1h", NOW, window, cx).expect("it is set");
        // The person writes something else in the meantime: it is theirs, and stays.
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("another thought", window, cx)));
        let id = view.read(cx).later_item().map(|later| later.id.clone()).unwrap();
        view.update(cx, |view, cx| view.later_edit(&id, window, cx));
        assert_eq!(view.read(cx).draft(cx), "another thought\n\nfirst thing tomorrow", "the message is put after what was written, with a blank line between");
        assert!(view.read(cx).later_item().is_none());
        assert_eq!(said_count(), 0);
        // Set again, and cancelled: the draft is as it was, and nothing is said.
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("", window, cx)));
        set_for(&view, "never mind", "in 1h", NOW + 100, window, cx).expect("it is set again");
        let id = view.read(cx).later_item().map(|later| later.id.clone()).unwrap();
        view.update(cx, |view, cx| view.later_cancel(&id, cx));
        assert!(view.read(cx).later_item().is_none());
        // A cancel and an edit that come after the message went find nothing and change nothing.
        set_for(&view, "go now", "in 1h", NOW + 200, window, cx).expect("and again");
        let id = view.read(cx).later_item().map(|later| later.id.clone()).unwrap();
        ticks(&view, NOW + 200, NOW + 3800, cx);
        look(&view, NOW + 3800, cx);
        assert_eq!(said_words(), ["go now"]);
        view.update(cx, |view, cx| view.later_cancel(&id, cx));
        view.update(cx, |view, cx| view.later_edit(&id, window, cx));
        assert_eq!(said_count(), 1, "a message that went is not said again, and not brought back into the field");
        assert_eq!(view.read(cx).draft(cx), "", "the field is as it was");
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_is_not_a_message_or_not_a_moment_is_refused_in_words_and_the_field_is_left_as_it_was(cx: &mut TestAppContext) {
    let (_drafts, _guard, handle, _terminal, view) = thread(cx, "later-refused");
    cx.update_window(handle, |_, window, cx| {
        // Nothing is written.
        assert!(set_for(&view, "", "in 1h", NOW, window, cx).is_err());
        // A command is run now: it is no message.
        assert!(set_for(&view, "/compact", "in 1h", NOW, window, cx).is_err());
        assert_eq!(view.read(cx).draft(cx), "/compact", "the field is as it was");
        // A moment that cannot be read, that is behind, or that is too far.
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("a real message", window, cx)));
        for when in ["soonish", "in 0m", "in 20d", ""] {
            let why = set_for(&view, "a real message", when, NOW, window, cx).expect_err(when);
            assert!(!why.is_empty());
            assert_eq!(view.read(cx).draft(cx), "a real message", "{when:?}: the words are still in the field");
            assert!(view.read(cx).later_item().is_none());
        }
        // One message waits at a time.
        set_for(&view, "a real message", "in 1h", NOW, window, cx).expect("the first");
        let why = set_for(&view, "a second message", "in 2h", NOW, window, cx).expect_err("a second");
        assert!(!why.is_empty());
        assert_eq!(view.read(cx).later_item().map(|later| later.words.as_str()), Some("a real message"));
        assert_eq!(view.read(cx).draft(cx), "a second message", "and what was written stays in the field");
    })
    .unwrap();
}

/// What the agent says when it begins and has no conversation to name yet (`session`), or names one.
fn hello(session: Option<&str>) -> Event {
    Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: session.map(str::to_string) }
}

/// The ids of the messages that the file of `key` holds.
fn kept_under(state: &std::path::Path, key: &str) -> Vec<String> {
    later_kept::read_in(state, &[key.to_string()]).into_iter().map(|later| later.id).collect()
}

#[gpui_kit::test]
fn a_thread_that_does_not_know_its_conversation_takes_no_message_and_then_only_its_own_though_another_left_one_under_its_number(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("later-foreign");
    forget_told();
    // The window before: this Thread set a message, which stands under its session and under the number of its pane.
    let (mine, number) = {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![settings("sonnet", "default")]);
        cx.update_window(handle, |_, window, cx| {
            set_for(&view, "my message", "in 2h", NOW, window, cx).expect("it is set");
            let number = view.read(cx).draft_keys_all(cx).into_iter().find(|key| key.starts_with("chat-pane:")).expect("the number of its pane");
            (view.read(cx).later_item().cloned().expect("it waits"), number)
        })
        .unwrap()
    };
    // A restart gave the number to another Thread, and nothing carried its message there: the number holds the other Thread's message, and the session of that Thread holds it too.
    let mut theirs = mine.clone();
    theirs.id = "another-1".into();
    theirs.words = "the message of the other Thread".into();
    theirs.who.session = Some("s2".into());
    later_kept::write_in(drafts.path(), std::slice::from_ref(&number), Some(&theirs)).unwrap();
    later_kept::write_in(drafts.path(), &["chat-session::s2".to_string()], Some(&theirs)).unwrap();
    // The window after: this Thread is up, and has not said its conversation yet.
    forget_told();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![settings("sonnet", "default"), hello(None)]);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| view.sync(cx));
        look(&view, NOW, cx);
        assert!(view.read(cx).later_item().is_none(), "nothing says whose the message under its number is: it takes none, and the other Thread's is not shown in it");
        // It says its conversation: the message that is its own is taken, from the key of its session, and the one under its number is left alone.
        terminal.update(cx, |terminal, cx| terminal.hears(&[hello(Some("s1"))], cx));
        view.update(cx, |view, cx| view.sync(cx));
        look(&view, NOW, cx);
        assert_eq!(view.read(cx).later_item().map(|later| later.id.as_str()), Some(mine.id.as_str()), "its own message, and not the one that stood under its number");
        assert_eq!(said_count(), 0, "nothing is said by taking a message in");
        // What the other Thread left is its own still: its session's file holds it, once. This Thread's own is under its number now, over what the other left there, once.
        assert_eq!(kept_under(drafts.path(), "chat-session::s2"), ["another-1"]);
        assert_eq!(kept_under(drafts.path(), &number), [mine.id.clone()]);
        assert_eq!(kept_under(drafts.path(), "chat-session::s1"), [mine.id.clone()]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_write_that_failed_leaves_the_message_in_the_window_and_under_the_key_that_could_be_written_and_is_made_again_once(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("later-write-failed");
    forget_told();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![settings("sonnet", "default")]);
    cx.update_window(handle, |_, window, cx| {
        let keys = view.read(cx).draft_keys_all(cx);
        let number = keys.iter().find(|key| key.starts_with("chat-pane:")).cloned().expect("the number of its pane");
        let session = keys.iter().find(|key| key.starts_with("chat-session:")).cloned().expect("the session of its Thread");
        // Where the file of the number of this pane would be a folder stands: nothing can be written there.
        let fault = later_kept::path(drafts.path(), &number);
        std::fs::create_dir_all(&fault).unwrap();
        set_for(&view, "send the report", "in 30m", NOW, window, cx).expect("it is set");
        let id = view.read(cx).later_item().map(|later| later.id.clone()).expect("it waits");
        assert_eq!(kept_under(drafts.path(), &session), [id.clone()], "the key that could be written holds it: nothing is lost for the one that could not");
        assert!(kept_under(drafts.path(), &number).is_empty(), "and nothing stands under the number");
        // The fault is gone: the next look at what the Thread is told writes it again, under both keys, once.
        std::fs::remove_dir(&fault).unwrap();
        view.update(cx, |view, cx| view.sync(cx));
        assert_eq!(kept_under(drafts.path(), &number), [id.clone()], "written again, once");
        assert_eq!(kept_under(drafts.path(), &session), [id.clone()]);
        // It goes once at its moment, and no copy of it is left for a window after to take for a message that waits.
        ticks(&view, NOW, NOW + 1800, cx);
        look(&view, NOW + 1800, cx);
        assert_eq!(said_words(), ["send the report"]);
        assert!(kept_under(drafts.path(), &number).is_empty() && kept_under(drafts.path(), &session).is_empty());
    })
    .unwrap();
}

// ---- two Computers: a return is the return of one of them ------------------------------------------------------------------------------------

/// A Thread of its own beside the window's, on the Computer `computer` (the line to it is a stand-in's): its agent is up and has said its conversation `session` and its settings. It is made as the window
/// makes one (`returned::thread_at_work_on`) and is not drawn: what it does with its message is what the window's tick makes of it (`look`).
fn thread_on(cx: &mut TestAppContext, handle: AnyWindowHandle, computer: &str, id: u32, session: &str) -> Entity<ChatView> {
    let line = Session::connect(false).expect("a server inside the test");
    line.close();
    line.set_machine_for_test(computer);
    let theme = Theme::new(Appearance::Dark);
    cx.update_window(handle, |_, window, cx| {
        let terminal = cx.new(|cx| {
            let mut pane = Terminal::spawn(&line, id, Some(PathBuf::from("/w-later")), None, 100, theme.term, cx);
            pane.set_size(80, 24, 8.0, 16.0);
            let said = crate::vendors::session_actions::Said::starting(1, "claude", crate::vendors::session_actions::Route::Acp);
            pane.hears(&[Event::Reset, Event::Declared { said }, hello(Some(session)), settings("sonnet", "default")], cx);
            pane
        });
        cx.new(|cx| ChatView::new(terminal, theme, "Menlo".into(), false, window, cx))
    })
    .unwrap()
}

/// What the Thread of the conversation `session` said to its agent, in order.
fn said_in(session: &str) -> Vec<String> {
    said_by_threads()
        .into_iter()
        .filter(|(by, _)| by.as_deref() == Some(session))
        .filter_map(|(_, input)| match input {
            chat::Input::Say { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

/// A Thread on this Mac (the window's own, in the conversation `s1`) and one on the Computer minibox (in `s9`), each with a message that is set for half an hour from `NOW`, and looked at each minute until
/// then. No computer has come back yet.
fn two_computers(cx: &mut TestAppContext, label: &str) -> (impl Sized + use<>, WindowGuard, AnyWindowHandle, Entity<ChatView>, Entity<ChatView>) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir(label);
    forget_told();
    returns::start_over();
    let (guard, handle, _terminal, here) = chat_window(cx, true, vec![settings("sonnet", "default")]);
    let far = thread_on(cx, handle, "minibox", 9, "s9");
    cx.update_window(handle, |_, window, cx| {
        set_for(&here, "run the nightly build", "in 30m", NOW, window, cx).expect("it is set on this Mac");
        set_for(&far, "restart the worker", "in 30m", NOW, window, cx).expect("it is set on minibox");
        ticks(&here, NOW, NOW + 1800, cx);
        ticks(&far, NOW, NOW + 1800, cx);
    })
    .unwrap();
    (drafts, guard, handle, here, far)
}

#[gpui_kit::test]
fn a_computer_that_rejoins_at_the_moment_holds_only_the_message_of_its_own_thread_and_the_other_goes_once_on_time(cx: &mut TestAppContext) {
    let _line = crate::terminal::pretend_link_up();
    let (_drafts, _guard, handle, here, far) = two_computers(cx, "later-rejoined");
    cx.update_window(handle, |_, _, cx| {
        // The line to minibox is lost and comes back in the minute that both moments lie in: the Thread on minibox was away, and the Thread on this Mac was not.
        returns::link("minibox", false);
        assert!(returns::link("minibox", true), "a return of minibox");
        look(&here, NOW + 1800, cx);
        assert_eq!(said_in("s1"), ["run the nightly build"], "the message of the Thread whose Computer never went is said once, at its moment");
        assert!(here.read(cx).later_item().is_none(), "and it is the Thread's own message now");
        look(&far, NOW + 1800, cx);
        assert_eq!(held(&far, cx), Some(Held::Overdue), "the Thread on the Computer that came back asks for the person's word");
        assert!(said_in("s9").is_empty(), "and nothing of it went by itself");
        assert!(far.update(cx, |view, cx| view.later_strip(false, cx)).is_some(), "the card over its field says it was held");
        assert!(here.update(cx, |view, cx| view.later_strip(false, cx)).is_none(), "and the other Thread has no card");
        // Looks after that say nothing more, in either.
        ticks(&here, NOW + 1860, NOW + 3000, cx);
        ticks(&far, NOW + 1860, NOW + 3000, cx);
        assert_eq!(said_by_threads().len(), 1, "nothing is said again, and nothing is said by itself for the Thread that was asked");
        // The person's own press, on minibox, says it once.
        let id = far.read(cx).later_item().map(|later| later.id.clone()).expect("it still waits for the person");
        far.update(cx, |view, cx| view.later_say_now(&id, cx));
        far.update(cx, |view, cx| view.later_say_now(&id, cx));
        assert_eq!(said_in("s9"), ["restart the worker"], "said once, by the press");
        assert_eq!(said_in("s1"), ["run the nightly build"], "and the message that went on time is not said again");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_wake_of_this_mac_across_the_moment_holds_the_message_of_the_thread_on_every_computer(cx: &mut TestAppContext) {
    let _line = crate::terminal::pretend_link_up();
    let (_drafts, _guard, handle, here, far) = two_computers(cx, "later-woke-both");
    cx.update_window(handle, |_, _, cx| {
        // The Mac slept across the moment and woke: every Thread was away with it, whichever Computer its agent runs on.
        returns::make_one(Signal::Woke);
        look(&here, NOW + 1800, cx);
        look(&far, NOW + 1800, cx);
        assert_eq!(held(&here, cx), Some(Held::Overdue));
        assert_eq!(held(&far, cx), Some(Held::Overdue), "the Thread on minibox was not looked at while the Mac slept either");
        assert!(said_by_threads().is_empty(), "no message is said late by itself");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_return_of_a_computer_that_came_before_the_message_was_set_holds_nothing_on_either(cx: &mut TestAppContext) {
    let _line = crate::terminal::pretend_link_up();
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("later-rejoined-before");
    forget_told();
    returns::start_over();
    let (_guard, handle, _terminal, here) = chat_window(cx, true, vec![settings("sonnet", "default")]);
    let far = thread_on(cx, handle, "minibox", 9, "s9");
    // The line to minibox came back before either message was set.
    returns::link("minibox", false);
    assert!(returns::link("minibox", true));
    cx.update_window(handle, |_, window, cx| {
        set_for(&here, "run the nightly build", "in 30m", NOW, window, cx).expect("it is set on this Mac");
        set_for(&far, "restart the worker", "in 30m", NOW, window, cx).expect("it is set on minibox");
        ticks(&here, NOW, NOW + 1800, cx);
        ticks(&far, NOW, NOW + 1800, cx);
        look(&here, NOW + 1800, cx);
        look(&far, NOW + 1800, cx);
        assert_eq!(said_in("s1"), ["run the nightly build"]);
        assert_eq!(said_in("s9"), ["restart the worker"], "a return that was before the message is none of its business");
        assert!(here.read(cx).later_item().is_none() && far.read(cx).later_item().is_none());
    })
    .unwrap();
    assert!(kept_under(drafts.path(), "chat-session:minibox:s9").is_empty(), "nothing of a message that went is left for a window after to take for one that waits");
}

#[gpui_kit::test]
fn cancelling_after_a_move_leaves_the_new_folders_schedule_alone(cx: &mut TestAppContext) {
    let (_drafts, _guard, handle, terminal, view) = thread(cx, "later-moved-other");
    let state = crate::scrollsave::draft_state_dir().expect("test draft folder");
    cx.update_window(handle, |_, window, cx| {
        set_for(&view, "original", "in 30m", NOW, window, cx).unwrap();
        let original = view.read(cx).draft_keys_all(cx);
        let mut other = view.read(cx).later_item().unwrap().clone();
        let id = other.id.clone();
        other.id = crate::send_policy::new_id();
        other.words = "other".into();
        terminal.update(cx, |pane, cx| {
            pane.hears(&[Event::Hello { who: "Claude".into(), cwd: "/other".into(), ready: true, session: Some("s1".into()) }], cx)
        });
        let current = view.read(cx).draft_keys_all(cx);
        assert!(!current.is_empty() && current.iter().all(|key| !original.contains(key)));
        later_kept::write_in(&state, &current, Some(&other)).unwrap();
        view.update(cx, |view, cx| view.later_cancel(&id, cx));
        assert!(later_kept::read_in(&state, &original).is_empty());
        for key in current {
            assert_eq!(kept_under(&state, &key), [other.id.clone()]);
        }
        assert_eq!(said_count(), 0);
    })
    .unwrap();
}
