//! A message that the agent may not have, after a window that ended in the middle of it (`unsent.rs`, `send_policy`, `sends_kept`).
//!
//! The window that ends is the first window of a test, left as it is (nothing is saved at its end: what it had written is what a window that is killed leaves); the next window is made over
//! the same keys of the same state folder and is told by hand what the Thread's rows are. Nothing is ever said to the agent by a window that only came up (`said_so` stays empty), and every road
//! out of a card is a press, made here by calling what the press calls.

use super::send_recovery::{followed, line_says, quiet_notes, said_count, send_with};
use super::*;
use crate::chat::How;
use crate::send_policy::{Origin, Standing, Who};
use crate::sends_kept::{self, Kept};
use crate::session::Outcome;

pub(super) fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

/// The end of the agent's turn, as the Thread is told of it.
pub(super) fn turn_over() -> Event {
    Event::Done { how: How::Fine, words: String::new(), secs: 1 }
}

/// The records that the next window finds for this Thread, oldest first.
pub(super) fn on_disk(view: &Entity<ChatView>, state: &Path, cx: &App) -> Vec<Kept> {
    let keys = view.read(cx).draft_keys_all(cx);
    let mut all: Vec<Kept> = Vec::new();
    for key in keys {
        for record in sends_kept::read_in(state, &[key]) {
            if !all.iter().any(|seen| seen.id == record.id) {
                all.push(record);
            }
        }
    }
    all.sort_by_key(|record| record.at);
    all
}

/// What the card would offer in this window, oldest first: its words and where it stands.
pub(super) fn offered(terminal: &Entity<Terminal>, view: &Entity<ChatView>, cx: &App) -> Vec<(String, Standing, String)> {
    let now = view.read(cx).who_now(cx);
    terminal.read(cx).sends_for_test().offered(&now).into_iter().map(|sent| (sent.words.clone(), sent.trace.standing, sent.trace.id.clone())).collect()
}

/// The window comes up, is told by hand what the Thread's rows are, and looks at what the window before it left.
pub(super) fn comes_up(cx: &mut TestAppContext, rows: Vec<Event>, up: bool) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    forget_told();
    let (guard, handle, terminal, view) = chat_window(cx, up, rows);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.sync(cx))).unwrap();
    (guard, handle, terminal, view)
}

// Mended to the new fact: the rows showing the message no longer let its record go (the row is the window's program's word, and a power cut between it and the agent's own disk leaves the
// agent's session without the message): it goes when the Thread shows the turn after it as over.
#[gpui_kit::test]
fn a_message_is_in_the_file_before_the_line_is_told_and_goes_from_it_when_the_turn_after_its_row_is_over(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-ahead");
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| send_with(view, "fix the build", &[], window, cx));
        let tries = followed(&terminal, cx);
        assert_eq!(tries.len(), 1);
        let kept = on_disk(&view, drafts.path(), cx);
        assert_eq!(kept.len(), 1, "the message is in the file as soon as it has left the field");
        assert_eq!((kept[0].words.as_str(), kept[0].standing, kept[0].origin, kept[0].again), ("fix the build", Standing::Sending, Origin::Typed, 0));
        // The server read it: the file says that it is accepted, which is no more than that.
        line_says(&terminal, tries[0], Outcome::Heard, cx);
        view.update(cx, |view, cx| view.sync(cx));
        let kept = on_disk(&view, drafts.path(), cx);
        assert_eq!(kept.iter().map(|record| record.standing).collect::<Vec<_>>(), [Standing::Accepted], "read by the server is not yet in the Thread");
        // The Thread shows it: nothing is offered, and the words stay in the file while the turn is open.
        terminal.update(cx, |terminal, cx| terminal.hears(&[user("fix the build")], cx));
        view.update(cx, |view, cx| view.sync(cx));
        let kept = on_disk(&view, drafts.path(), cx);
        assert_eq!(kept.iter().map(|record| (record.words.as_str(), record.standing)).collect::<Vec<_>>(), [("fix the build", Standing::Taken)], "the rows show the message, and the turn is not over");
        assert!(offered(&terminal, &view, cx).is_empty());
        // The Thread shows the turn over: the record has done its work.
        terminal.update(cx, |terminal, cx| terminal.hears(&[turn_over()], cx));
        view.update(cx, |view, cx| view.sync(cx));
        assert!(on_disk(&view, drafts.path(), cx).is_empty(), "the agent has it, and nothing is left to offer");
        assert!(offered(&terminal, &view, cx).is_empty());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_window_that_ended_before_the_line_was_heard_leaves_a_card_and_the_next_window_says_nothing_to_the_agent(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-before-ack");
    {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| send_with(view, "run the tests", &[], window, cx))).unwrap();
    }
    let (_guard, handle, terminal, view) = comes_up(cx, Vec::new(), true);
    cx.update_window(handle, |_, _, cx| {
        let cards = offered(&terminal, &view, cx);
        assert_eq!(cards.iter().map(|(words, standing, _)| (words.as_str(), *standing)).collect::<Vec<_>>(), [("run the tests", Standing::Unknown)]);
        assert!(view.update(cx, |view, cx| view.unsent_strip(false, cx)).is_some(), "the card is over the field");
        assert!(said_so().is_empty(), "the window that came up said nothing to the agent: only a press does");
        assert_eq!(on_disk(&view, drafts.path(), cx).len(), 1, "and the file keeps it until the person decides");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_that_the_server_read_and_the_agent_has_not_shown_is_not_taken_for_done(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-after-ack");
    {
        let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| send_with(view, "summarise the diff", &[], window, cx));
            let tries = followed(&terminal, cx);
            line_says(&terminal, tries[0], Outcome::Heard, cx);
            view.update(cx, |view, cx| view.sync(cx));
        })
        .unwrap();
    }
    let (_guard, handle, terminal, view) = comes_up(cx, Vec::new(), true);
    cx.update_window(handle, |_, _, cx| {
        let cards = offered(&terminal, &view, cx);
        assert_eq!(cards.len(), 1, "the server's answer says it was read, and the Thread has no row for it: it may not have arrived");
        assert_eq!(cards[0].1, Standing::Unknown);
        assert!(said_so().is_empty());
        let _ = &drafts;
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_that_the_thread_shows_is_taken_whether_the_agent_is_replying_or_has_finished(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-shown");
    {
        let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| send_with(view, "first", &[], window, cx));
            let tries = followed(&terminal, cx);
            line_says(&terminal, tries[0], Outcome::Heard, cx);
            view.update(cx, |view, cx| view.sync(cx));
        })
        .unwrap();
    }
    // The window that comes up finds the row, and the agent in the middle of its answer.
    let rows = vec![user("first"), Event::Said { text: "Working on it".into(), fresh: true }];
    let (_guard, handle, terminal, view) = comes_up(cx, rows, true);
    cx.update_window(handle, |_, _, cx| {
        assert!(offered(&terminal, &view, cx).is_empty(), "while it replies the message is there: no card");
        // Mended to the new fact: the file lets it go when the turn is over, and not when the rows show it.
        let kept = on_disk(&view, drafts.path(), cx);
        assert_eq!(kept.iter().map(|record| record.standing).collect::<Vec<_>>(), [Standing::Taken], "and the file keeps its words until the agent has finished");
        assert!(view.update(cx, |view, cx| view.unsent_strip(false, cx)).is_none());
        terminal.update(cx, |terminal, cx| terminal.hears(&[turn_over()], cx));
        view.update(cx, |view, cx| view.sync(cx));
        assert!(on_disk(&view, drafts.path(), cx).is_empty(), "the agent has finished: the file lets it go");
        assert!(offered(&terminal, &view, cx).is_empty());
    })
    .unwrap();
}

/// A window in which a message was sent, the server read it, and the Thread was told its row, and which ends there with the turn open (what a power cut leaves).
fn a_window_that_ends_with_the_row_shown_and_the_turn_open(cx: &mut TestAppContext, words: &str, drafts: &Path) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| send_with(view, words, &[], window, cx));
        let tries = followed(&terminal, cx);
        line_says(&terminal, tries[0], Outcome::Heard, cx);
        terminal.update(cx, |terminal, cx| terminal.hears(&[user(words)], cx));
        view.update(cx, |view, cx| view.sync(cx));
        assert!(offered(&terminal, &view, cx).is_empty(), "the Thread shows the message: nothing is offered");
        assert_eq!(on_disk(&view, drafts, cx).iter().map(|record| (record.words.as_str(), record.standing)).collect::<Vec<_>>(), [(words, Standing::Taken)], "and its words are in the file");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_that_the_thread_showed_and_the_agent_never_wrote_down_is_offered_by_the_next_window_and_by_the_one_after_it(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-shown-lost");
    a_window_that_ends_with_the_row_shown_and_the_turn_open(cx, "summarise the diff", drafts.path());
    // The agent's own session has no such message: the Thread that comes up shows none of the person's.
    for window in ["the first window after", "the second window after"] {
        let (_guard, handle, terminal, view) = comes_up(cx, Vec::new(), true);
        cx.update_window(handle, |_, _, cx| {
            let cards = offered(&terminal, &view, cx);
            assert_eq!(cards.iter().map(|(words, standing, _)| (words.as_str(), *standing)).collect::<Vec<_>>(), [("summarise the diff", Standing::Unknown)], "{window}: the words are not lost");
            assert!(view.update(cx, |view, cx| view.unsent_strip(false, cx)).is_some(), "{window}: and the card is over the field");
            assert!(said_so().is_empty(), "{window}: nothing is said to the agent by coming up");
            assert_eq!(on_disk(&view, drafts.path(), cx).iter().map(|record| record.standing).collect::<Vec<_>>(), [Standing::Unknown], "{window}: and the file keeps them until the person decides");
        })
        .unwrap();
    }
    // The person decides: the words come back into the field, and the file lets them go.
    let (_guard, handle, terminal, view) = comes_up(cx, Vec::new(), true);
    cx.update_window(handle, |_, window, cx| {
        let id = offered(&terminal, &view, cx)[0].2.clone();
        view.update(cx, |view, cx| view.unsent_put_back(&id, window, cx));
        assert_eq!(view.update(cx, |view, cx| view.draft(cx)), "summarise the diff");
        assert_eq!(said_count(), 0, "and nothing was sent by itself");
        assert!(on_disk(&view, drafts.path(), cx).is_empty());
    })
    .unwrap();
}

// The control of the one above: the agent wrote the message down, so the window that comes up finds its row. No card, nothing said, nothing twice, however many windows come up, until the
// Thread shows the turn over.
#[gpui_kit::test]
fn a_message_that_the_thread_showed_and_the_agent_wrote_down_is_not_offered_by_the_windows_after_it_and_goes_with_its_turn(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-shown-kept");
    a_window_that_ends_with_the_row_shown_and_the_turn_open(cx, "summarise the diff", drafts.path());
    for window in ["the first window after", "the second window after"] {
        let (_guard, handle, terminal, view) = comes_up(cx, vec![user("summarise the diff")], true);
        cx.update_window(handle, |_, _, cx| {
            assert!(offered(&terminal, &view, cx).is_empty(), "{window}: the row is there, so there is no card");
            assert!(view.update(cx, |view, cx| view.unsent_strip(false, cx)).is_none(), "{window}");
            assert!(said_so().is_empty(), "{window}: nothing is said again");
            assert_eq!(on_disk(&view, drafts.path(), cx).iter().map(|record| record.standing).collect::<Vec<_>>(), [Standing::Taken], "{window}: the words stay while the turn is open");
        })
        .unwrap();
    }
    {
        // The reply finished with the window closed. All the rows precede the view and there is no further sync.
        forget_told();
        let (_guard, handle, terminal, view) = chat_window(cx, true, vec![user("summarise the diff"), turn_over()]);
        cx.update_window(handle, |_, _, cx| {
            assert!(offered(&terminal, &view, cx).is_empty());
            assert!(said_so().is_empty());
            assert!(on_disk(&view, drafts.path(), cx).is_empty(), "the Thread shows the turn over: the agent has the message, and the file lets it go");
        })
        .unwrap();
    }
    let (_guard, handle, terminal, view) = comes_up(cx, Vec::new(), true);
    cx.update_window(handle, |_, _, cx| {
        assert!(offered(&terminal, &view, cx).is_empty(), "a later empty replay must not offer to repeat the completed work");
        assert!(said_so().is_empty());
        assert!(on_disk(&view, drafts.path(), cx).is_empty());
    })
    .unwrap();
}

#[gpui_kit::test]
fn two_messages_of_the_same_words_are_two_attempts_and_the_rows_settle_them_one_by_one(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-twins");
    {
        let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
        cx.update_window(handle, |_, window, cx| {
            for _ in 0..2 {
                view.update(cx, |view, cx| send_with(view, "go on", &[], window, cx));
            }
            for attempt in followed(&terminal, cx) {
                line_says(&terminal, attempt, Outcome::Heard, cx);
            }
            view.update(cx, |view, cx| view.sync(cx));
            let kept = on_disk(&view, drafts.path(), cx);
            assert_eq!(kept.len(), 2, "two sends of the same words are two records");
            assert_ne!(kept[0].id, kept[1].id, "which message is which is never told by its words");
        })
        .unwrap();
    }
    // One row for the two: the second may not have arrived, and only the second is offered. (A window of its own each time: the first is let go of before the next comes up.)
    {
        let (_guard, handle, terminal, view) = comes_up(cx, vec![user("go on")], true);
        cx.update_window(handle, |_, _, cx| {
            let cards = offered(&terminal, &view, cx);
            assert_eq!(cards.len(), 1, "one of the two was shown");
            // Mended to the new fact: the one that was shown stays in the file until its turn is over, beside the one that was not (it was one record, the one that was not shown).
            assert_eq!(on_disk(&view, drafts.path(), cx).iter().map(|record| record.standing).collect::<Vec<_>>(), [Standing::Taken, Standing::Unknown]);
        })
        .unwrap();
    }
    // Two rows: both arrived.
    let (_guard, handle, terminal, view) = comes_up(cx, vec![user("go on"), user("go on")], true);
    cx.update_window(handle, |_, _, cx| {
        assert!(offered(&terminal, &view, cx).is_empty(), "both were shown");
    })
    .unwrap();
}

#[gpui_kit::test]
fn put_in_field_keeps_a_newer_draft_its_selection_and_its_files_and_puts_the_message_after_it(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-put");
    let kept_file = a_file("unsent-put-note.md");
    {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| send_with(view, "the message that was lost", &[&kept_file], window, cx))).unwrap();
    }
    let (_guard, handle, terminal, view) = comes_up(cx, Vec::new(), true);
    let newer = a_file("unsent-put-newer.md");
    cx.update_window(handle, |_, window, cx| {
        let id = offered(&terminal, &view, cx)[0].2.clone();
        view.update(cx, |view, cx| {
            view.attach(&[newer.clone()], cx);
            view.composer.update(cx, |input, cx| {
                input.set_value("a newer draft", window, cx);
                input.set_selected_range(2..7, cx);
            });
        });
        view.update(cx, |view, cx| view.unsent_put_back(&id, window, cx));
        let (draft, selected) = view.update(cx, |view, cx| (view.draft(cx), view.composer.read(cx).selected_range()));
        assert_eq!(draft, "a newer draft\n\nthe message that was lost", "after what was written, with a blank line between");
        assert_eq!(selected, 2..7, "the selection of the draft is where it was");
        let attached = view.update(cx, |view, _| view.attached());
        assert!(attached.contains(&newer.to_str().unwrap().to_string()) && attached.contains(&kept_file.to_str().unwrap().to_string()), "{attached:?}");
        assert!(said_so().is_empty(), "nothing was sent");
        assert!(offered(&terminal, &view, cx).is_empty(), "the card goes: the message is in the field");
        assert!(on_disk(&view, drafts.path(), cx).is_empty(), "and the file lets it go");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_retry_waits_for_the_connection_even_if_the_agent_was_ready(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-reconnecting");
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        view.update(cx, |view, cx| send_with(view, "review the file", &[], window, cx));
        line_says(&terminal, followed(&terminal, cx)[0], Outcome::NotSent, cx);
        let id = offered(&terminal, &view, cx)[0].2.clone();
        for (reconnecting, lost) in [(true, false), (false, true)] {
            terminal.update(cx, |terminal, _| {
                terminal.reconnecting = reconnecting;
                terminal.lost = lost;
            });
            view.update(cx, |view, cx| view.unsent_say_again(&id, window, cx));
            assert_eq!(said_count(), 1);
            assert_eq!(offered(&terminal, &view, cx)[0].2, id);
        }
        terminal.update(cx, |terminal, _| terminal.lost = false);
        view.update(cx, |view, cx| view.unsent_say_again(&id, window, cx));
        assert_eq!(said_count(), 2);
        assert!(offered(&terminal, &view, cx).is_empty());
    })
    .unwrap();
}

#[gpui_kit::test]
fn send_again_says_the_same_words_once_and_a_second_press_finds_nothing(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-again");
    let attachment = a_file("retry-restart.md");
    {
        let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| send_with(view, "deploy to staging", &[&attachment], window, cx))).unwrap();
        cx.update(|cx| line_says(&terminal, followed(&terminal, cx)[0], Outcome::NotSent, cx));
    }
    {
        let (_guard, handle, terminal, view) = comes_up(cx, Vec::new(), true);
        cx.update_window(handle, |_, window, cx| {
            let id = offered(&terminal, &view, cx)[0].2.clone();
            view.update(cx, |view, cx| view.unsent_say_again(&id, window, cx));
            let said: Vec<String> = said_so()
                .into_iter()
                .filter_map(|input| match input {
                    chat::Input::Say { text, .. } => Some(text),
                    _ => None,
                })
                .collect();
            assert_eq!(said, ["deploy to staging"], "the same words, once");
            view.update(cx, |view, cx| view.unsent_say_again(&id, window, cx));
            assert_eq!(said_count(), 1, "a second press of the same card finds no message and says nothing");
            let kept = on_disk(&view, drafts.path(), cx);
            assert_eq!(kept.len(), 1, "the old record was replaced by the new attempt's");
            assert_eq!((kept[0].again, kept[0].standing), (1, Standing::Sending), "which says how many times the words went");
            assert_ne!(kept[0].id, id);
        })
        .unwrap();
    }
    let (_guard, handle, terminal, view) = comes_up(cx, Vec::new(), true);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(said_count(), 0);
        let cards = offered(&terminal, &view, cx);
        assert_eq!(cards.len(), 1);
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("unrelated", window, cx));
            view.unsent_put_back(&cards[0].2, window, cx);
            assert_eq!(view.draft(cx), "unrelated\n\ndeploy to staging");
            assert!(view.attached().contains(&attachment.to_string_lossy().into_owned()));
        });
        assert!(on_disk(&view, drafts.path(), cx).is_empty());
        assert_eq!(said_count(), 0);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_that_never_left_is_sent_again_plainly_and_one_that_may_have_arrived_is_warned_of(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-words");
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| send_with(view, "never left", &[], window, cx));
        let tries = followed(&terminal, cx);
        line_says(&terminal, tries[0], Outcome::NotSent, cx);
        let cards = offered(&terminal, &view, cx);
        assert_eq!(cards.iter().map(|(_, standing, _)| *standing).collect::<Vec<_>>(), [Standing::NotSent], "the line says that it never left, and that is known");
        view.update(cx, |view, cx| view.unsent_dismiss(&cards[0].2, cx));
        view.update(cx, |view, cx| send_with(view, "maybe arrived", &[], window, cx));
        let tries = followed(&terminal, cx);
        line_says(&terminal, tries[0], Outcome::Unsure, cx);
        let cards = offered(&terminal, &view, cx);
        assert_eq!(cards.iter().map(|(_, standing, _)| *standing).collect::<Vec<_>>(), [Standing::Unknown], "the line ended after it left: the window cannot tell");
        assert!(!quiet_notes(&terminal, cx).is_empty(), "and the Thread says so in its plain note as it did");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_file_that_is_gone_or_changed_is_not_sent_again_and_put_in_field_keeps_the_ones_that_are_there(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-files");
    let (gone, changed, fine) = (a_file("unsent-gone.png"), a_file("unsent-changed.txt"), a_file("unsent-fine.md"));
    {
        let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| send_with(view, "look at these", &[&gone, &changed, &fine], window, cx))).unwrap();
        cx.update(|cx| line_says(&terminal, followed(&terminal, cx)[0], Outcome::NotSent, cx));
    }
    std::fs::remove_file(&gone).unwrap();
    std::fs::write(&changed, "now it says something else entirely, and longer").unwrap();
    let (_guard, handle, terminal, view) = comes_up(cx, Vec::new(), true);
    cx.update_window(handle, |_, window, cx| {
        let id = offered(&terminal, &view, cx)[0].2.clone();
        view.update(cx, |view, cx| view.unsent_say_again(&id, window, cx));
        assert_eq!(said_count(), 0, "a message whose file is gone or is not as it was is not sent again: it would not be the message");
        assert_eq!(offered(&terminal, &view, cx).len(), 1, "and the card stays");
        view.update(cx, |view, cx| view.unsent_put_back(&id, window, cx));
        let attached = view.update(cx, |view, _| view.attached());
        assert!(attached.contains(&fine.to_str().unwrap().to_string()), "the file that is there comes back: {attached:?}");
        assert!(view.update(cx, |view, _| view.is_missing(gone.to_str().unwrap())));
        assert_eq!(view.update(cx, |view, cx| view.draft(cx)), "look at these", "the words come back whole");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_server_that_is_down_refuses_the_press_and_the_message_stays_where_it_was(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-offline");
    {
        let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| send_with(view, "while the link was up", &[], window, cx))).unwrap();
        cx.update(|cx| line_says(&terminal, followed(&terminal, cx)[0], Outcome::NotSent, cx));
    }
    let (_guard, handle, terminal, view) = comes_up(cx, Vec::new(), false);
    cx.update_window(handle, |_, window, cx| {
        let id = offered(&terminal, &view, cx)[0].2.clone();
        view.update(cx, |view, cx| view.unsent_say_again(&id, window, cx));
        let notes = quiet_notes(&terminal, cx);
        let all: Vec<String> = terminal.read(cx).chat().map(|log| log.items.iter().filter_map(|item| if let Item::Note { text, .. } = item { Some(text.clone()) } else { None }).collect()).unwrap_or_default();
        assert!(all.iter().any(|text| text.contains("not sent")), "the Thread says why: {all:?} {notes:?}");
        let cards = offered(&terminal, &view, cx);
        assert_eq!(cards.len(), 1, "the record is still the one that it was");
        assert_eq!(cards[0].2, id, "not replaced by a new attempt that was never made");
        assert_eq!(on_disk(&view, drafts.path(), cx).len(), 1);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_of_another_thread_is_not_counted_against_these_rows_not_offered_and_not_touched(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-other");
    {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| send_with(view, "for the other folder", &[], window, cx))).unwrap();
        // The folder that the Thread worked in when this was said is another one than the next window's.
        cx.update_window(handle, |_, _, cx| {
            let keys = view.read(cx).draft_keys_all(cx);
            let mut records = sends_kept::read_in(drafts.path(), &keys[..1]);
            for record in &mut records {
                record.who = Who { project: "/somewhere/else".into(), ..record.who.clone() };
            }
            sends_kept::write_in(drafts.path(), &keys, &records).unwrap();
        })
        .unwrap();
    }
    let (_guard, handle, terminal, view) = comes_up(cx, vec![user("an unrelated row")], true);
    cx.update_window(handle, |_, window, cx| {
        assert!(offered(&terminal, &view, cx).is_empty(), "it was said in another folder");
        assert!(view.update(cx, |view, cx| view.unsent_strip(false, cx)).is_none());
        // Whatever this window writes of its own, the record of the other Thread stays as it was, unsettled by these rows.
        view.update(cx, |view, cx| send_with(view, "mine", &[], window, cx));
        let kept = on_disk(&view, drafts.path(), cx);
        assert!(kept.iter().any(|record| record.words == "for the other folder" && record.who.project == "/somewhere/else"), "{kept:?}");
        assert!(kept.iter().any(|record| record.words == "mine"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_is_checked_again_at_the_press_when_the_thread_moved_to_another_folder(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-moved");
    {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| send_with(view, "was said at /w", &[], window, cx))).unwrap();
    }
    let (_guard, handle, terminal, view) = comes_up(cx, Vec::new(), true);
    cx.update_window(handle, |_, window, cx| {
        let id = offered(&terminal, &view, cx)[0].2.clone();
        // The folder now owns its saved messages. Keep its original keys before changing folders.
        let original = view.read(cx).draft_keys_all(cx);
        // The agent goes on in another folder before the press.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Hello { who: "Claude".into(), cwd: "/elsewhere".into(), ready: true, session: Some("s1".into()) }], cx));
        view.update(cx, |view, cx| view.unsent_say_again(&id, window, cx));
        assert_eq!(said_count(), 0, "nothing of the old folder is said in the new one");
        view.update(cx, |view, cx| view.unsent_put_back(&id, window, cx));
        assert_eq!(view.update(cx, |view, cx| view.draft(cx)), "", "and its words are not put into the field of another Thread");
        let kept = sends_kept::read_in(drafts.path(), &original);
        assert_eq!(kept.len(), 1, "the record is not lost");
        assert_eq!(kept[0].id, id);
        assert!(on_disk(&view, drafts.path(), cx).is_empty(), "the new folder holds no copy");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_command_that_the_server_read_leaves_nothing_to_be_taken_for_lost(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-command");
    {
        let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| send_with(view, "/compact", &[], window, cx));
            let tries = followed(&terminal, cx);
            line_says(&terminal, tries[0], Outcome::Heard, cx);
            view.update(cx, |view, cx| view.sync(cx));
            assert!(on_disk(&view, drafts.path(), cx).is_empty(), "the agent may show no row for a command: a row that never comes is no proof");
        })
        .unwrap();
    }
    let (_guard, handle, terminal, view) = comes_up(cx, Vec::new(), true);
    cx.update_window(handle, |_, _, cx| assert!(offered(&terminal, &view, cx).is_empty())).unwrap();
}

#[gpui_kit::test]
fn the_arrow_that_brings_a_lost_message_back_lets_go_of_its_file_too(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-arrow");
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| send_with(view, "lost for a moment", &[], window, cx));
        let tries = followed(&terminal, cx);
        line_says(&terminal, tries[0], Outcome::NotSent, cx);
        view.update(cx, |view, cx| view.sync(cx));
        assert_eq!(on_disk(&view, drafts.path(), cx).len(), 1);
        view.update(cx, |view, cx| assert!(view.recall_step(true, window, cx)));
        assert!(on_disk(&view, drafts.path(), cx).is_empty(), "the next window must not offer what is in the field");
        assert!(offered(&terminal, &view, cx).is_empty());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_spoken_message_has_the_same_record_and_card_as_a_typed_one(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-spoken");
    {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
        cx.update_window(handle, |_, _, cx| {
            view.update(cx, |view, cx| view.say_by_voice("read me the failing test", false, cx)).expect("the words went");
            let kept = on_disk(&view, drafts.path(), cx);
            assert_eq!((kept.len(), kept[0].origin), (1, Origin::Spoken));
        })
        .unwrap();
    }
    let (_guard, handle, terminal, view) = comes_up(cx, Vec::new(), true);
    cx.update_window(handle, |_, window, cx| {
        let cards = offered(&terminal, &view, cx);
        assert_eq!(cards.iter().map(|(words, standing, _)| (words.as_str(), *standing)).collect::<Vec<_>>(), [("read me the failing test", Standing::Unknown)]);
        assert!(!terminal.read(cx).has_lost_send(), "a spoken message is not in the arrow: it was never written in the field");
        view.update(cx, |view, cx| view.unsent_put_back(&cards[0].2, window, cx));
        assert_eq!(view.update(cx, |view, cx| view.draft(cx)), "read me the failing test", "but the person may take it into the field and read it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_that_was_refused_by_the_line_leaves_no_record_in_the_file(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-refused");
    let (_guard, handle, terminal, view) = chat_window(cx, false, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("into a link that is down", window, cx));
            view.send(window, cx);
        });
        assert_eq!(view.update(cx, |view, cx| view.draft(cx)), "into a link that is down", "the words stay in the field");
        assert!(on_disk(&view, drafts.path(), cx).is_empty(), "and the file has no record of a message that never left the field");
        assert!(followed(&terminal, cx).is_empty());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_said_in_one_conversation_is_not_offered_in_another_of_the_same_pane_and_comes_back_with_its_own(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-conversations");
    {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| send_with(view, "said in the first conversation", &[], window, cx))).unwrap();
    }
    // The same pane, another conversation of the agent's: what was said in the first is not counted against these rows and is not put before the person.
    let other = Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) };
    {
        let (_guard, handle, terminal, view) = comes_up(cx, vec![other], true);
        cx.update_window(handle, |_, window, cx| {
            assert!(offered(&terminal, &view, cx).is_empty(), "it was said in another conversation");
            assert!(view.update(cx, |view, cx| view.unsent_strip(false, cx)).is_none());
            view.update(cx, |view, cx| send_with(view, "said in the second", &[], window, cx));
            let kept = on_disk(&view, drafts.path(), cx);
            assert!(kept.iter().any(|record| record.words == "said in the second" && record.who.session.as_deref() == Some("s2")), "{kept:?}");
        })
        .unwrap();
    }
    // The first conversation, gone back to: its own file is found by its own key, and the message is offered there.
    let (_guard, handle, terminal, view) = comes_up(cx, Vec::new(), true);
    cx.update_window(handle, |_, _, cx| {
        let cards = offered(&terminal, &view, cx);
        assert_eq!(cards.iter().map(|(words, _, _)| words.as_str()).collect::<Vec<_>>(), ["said in the first conversation"], "{cards:?}");
        assert_eq!(said_count(), 0, "and nothing was said to the agent by coming back");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_that_comes_back_while_another_field_has_the_keyboard_has_its_card_and_does_not_take_the_keyboard(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-focus");
    {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| send_with(view, "said before the window ended", &[], window, cx))).unwrap();
    }
    let (_guard, handle, terminal, view) = comes_up(cx, Vec::new(), true);
    cx.update_window(handle, |_, window, cx| {
        // The keyboard is in another pane's field when this Thread is looked at.
        let elsewhere = cx.focus_handle();
        elsewhere.focus(window, cx);
        view.update(cx, |view, cx| view.sync(cx));
        assert_eq!(offered(&terminal, &view, cx).len(), 1, "the card does not wait for the pane to be in front");
        assert!(view.update(cx, |view, cx| view.unsent_strip(false, cx)).is_some());
        assert!(elsewhere.is_focused(window), "looking at the Thread and drawing its card give nothing the keyboard: only a press of the person's does");
    })
    .unwrap();
}

#[gpui_kit::test]
fn words_that_waited_for_the_agent_are_followed_from_the_hand_over_and_the_row_the_window_made_is_their_own(cx: &mut TestAppContext) {
    use super::held_messages::{hear, on_its_way, say, up};
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-held");
    let (_guard, handle, terminal, view) = chat_window(cx, true, on_its_way());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        say(&view, "first words", window, cx);
        assert!(followed(&terminal, cx).is_empty(), "while the agent is not up the words wait in the window, and the draft has them: the line has none");
        assert!(on_disk(&view, drafts.path(), cx).is_empty());
    })
    .unwrap();
    hear(cx, handle, &terminal, vec![up()]);
    cx.update_window(handle, |_, _, cx| {
        let kept = on_disk(&view, drafts.path(), cx);
        assert_eq!(kept.len(), 1, "handed to the line, they are in the file as any message is");
        assert_eq!((kept[0].words.as_str(), kept[0].rows_before), ("first words", 0), "the row that the window put for them is theirs, not one that came before");
        assert_eq!(kept[0].standing, Standing::Sending, "and the window's own row is no sign that the agent has them: the record stays open until the agent tells them");
        assert_eq!(followed(&terminal, cx).len(), 1);
    })
    .unwrap();
    // The agent tells them: that is the row, and nothing is offered. Mended to the new fact: the record goes with the end of the turn and not with the row.
    hear(cx, handle, &terminal, vec![user("first words")]);
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(on_disk(&view, drafts.path(), cx).iter().map(|record| record.standing).collect::<Vec<_>>(), [Standing::Taken], "the Thread shows the message, and its turn is not over");
        assert!(offered(&terminal, &view, cx).is_empty());
    })
    .unwrap();
    hear(cx, handle, &terminal, vec![turn_over()]);
    cx.update_window(handle, |_, _, cx| {
        assert!(on_disk(&view, drafts.path(), cx).is_empty(), "the turn is over: the agent has the message");
        assert!(offered(&terminal, &view, cx).is_empty());
    })
    .unwrap();
}

#[test]
fn the_records_of_a_pane_go_to_the_number_that_a_restart_gave_it_as_the_words_do() {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("unsent-renumbered");
    let record = Kept {
        id: "0000000000000001-1".into(),
        origin: Origin::Typed,
        standing: Standing::Unknown,
        words: "from before the restart".into(),
        chips: Vec::new(),
        files: Vec::new(),
        rows_before: 3,
        at: 10,
        who: Who::default(),
        again: 0,
    };
    // Only the same owner's stale destination may be replaced. Unclaimed files belong to neither pane.
    for key in ["chat-pane::4", "chat-pane::9"] {
        assert_eq!(crate::chat_ui::draft_owner::test_key(drafts.path(), key, "claude", "/w"), key);
    }
    sends_kept::write_in(drafts.path(), &["chat-pane::4".to_string()], std::slice::from_ref(&record)).unwrap();
    sends_kept::write_in(drafts.path(), &["chat-pane::9".to_string()], &[Kept { id: "stale".into(), ..record.clone() }]).unwrap();
    ChatView::carry_drafts_of_a_restart("", &[(4, 9)]);
    let at_nine = sends_kept::read_in(drafts.path(), &["chat-pane::9".to_string()]);
    assert_eq!(at_nine.iter().map(|each| each.id.as_str()).collect::<Vec<_>>(), ["0000000000000001-1"], "the record of the pane that had 4 is the record of the pane that has 9, over what a pane that is gone left there");
    assert!(sends_kept::read_in(drafts.path(), &["chat-pane::4".to_string()]).is_empty(), "and the number that no pane has now holds nothing");

    // The same move with two unclaimed files must preserve both in place. Neither can be taken for this agent's.
    let old = ["chat-pane::14".to_string()];
    let next = ["chat-pane::19".to_string()];
    let other = Kept { id: "another".into(), words: "from another pane".into(), ..record.clone() };
    sends_kept::write_in(drafts.path(), &old, std::slice::from_ref(&record)).unwrap();
    sends_kept::write_in(drafts.path(), &next, std::slice::from_ref(&other)).unwrap();
    ChatView::carry_drafts_of_a_restart("", &[(14, 19)]);
    assert_eq!(sends_kept::read_in(drafts.path(), &old), [record]);
    assert_eq!(sends_kept::read_in(drafts.path(), &next), [other]);
    for key in old.iter().chain(&next) {
        let own = crate::chat_ui::draft_owner::test_key(drafts.path(), key, "claude", "/w");
        assert!(sends_kept::read_in(drafts.path(), &[own]).is_empty());
    }
}
