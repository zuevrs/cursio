//! The time of day under a message that was told again from the session's own history (b570). The Thread of a session that was gone back to showed
//! the moment that the window LOADED the session as the time of every message the person had said in it (and of the end of each turn), as if
//! they were said a moment ago. A message shows the time that the agent's own file gave it (the rows of the preview carry it, `PreviewRow::at`, and
//! the replay's rows that say the same get it, `ChatLog::told_time`), and a message that no file gave a time shows none; only what is said in the
//! window is stamped with the moment it came. Each test is told to the window as the program of the pane tells it (no agent runs).

use super::omp_field_stays::{Begins, hello, omp_window};
use super::*;
use crate::chat::{Event, PreviewRow};
use crate::chat_ui::cards::strip_facts;
use crate::chat_ui::rows::clock_words;
use crate::widgets;
use std::time::{Duration, UNIX_EPOCH};

/// 2026-03-01 10:00:00 UTC in milliseconds: the moment of the first exchange that the file gave a time, a minute for each one after it. It is
/// far from the moment of any run of the test, so that a time that is the moment of the load cannot pass for it.
pub(super) const FILE_START: u64 = 1_772_359_200_000;

pub(super) fn file_time(exchange: usize) -> std::time::SystemTime {
    UNIX_EPOCH + Duration::from_millis(FILE_START + exchange as u64 * 60_000)
}

pub(super) fn asked(n: usize) -> String {
    format!("message {n}")
}

pub(super) fn answered(n: usize) -> String {
    format!("Answer {n}: what was found in the files, in a few words.")
}

/// What `cursio acp` reads from the file for the exchanges `range`, each with the time that the file gave it.
pub(super) fn timed_preview(range: std::ops::Range<usize>) -> Event {
    Event::Preview {
        rows: range
            .flat_map(|n| {
                let at = Some(FILE_START + n as u64 * 60_000);
                [PreviewRow { user: true, text: asked(n), at }, PreviewRow { user: false, text: answered(n), at }]
            })
            .collect(),
    }
}

/// The same exchanges as the agent replays them.
fn replay_of(range: std::ops::Range<usize>) -> Vec<Event> {
    range
        .flat_map(|n| {
            [Event::User { text: asked(n), queued: false, files: Vec::new() }, Event::Said { text: answered(n), fresh: true }]
        })
        .collect()
}

/// What the agent says when the replay is over and it is up.
pub(super) fn up() -> Vec<Event> {
    vec![hello(true, Some("s-1")), Event::Resumed { loaded: true, told: 0 }]
}

pub(super) fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..4 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

pub(super) fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, events: Vec<Event>) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
        view.update(cx, |view, cx| {
            view.sync(cx);
            view.note_preview(cx);
            view.come_back_now(cx);
        });
    });
}

/// The time of day that the buttons under the message `ix` say, or none where they say none (`StripFacts::stamp`).
fn strip_stamp(view: &Entity<ChatView>, terminal: &Entity<Terminal>, ix: usize, cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| {
        let item = terminal.read(cx).chat().and_then(|log| log.items.get(ix).cloned()).expect("the message is in the Thread");
        strip_facts(ix, &item, &view.downgrade(), cx).expect("the conversation is there").stamp
    })
}

/// What the buttons say of a moment, as the window says it: by the wall clock of the window, which a test that steps the clock holds at 12:00 of a fixed
/// day in 2026 (`step_clock_in_test`), so a moment of the file (March) is of an earlier day and says it (fix320).
pub(super) fn clock_of(at: std::time::SystemTime) -> String {
    clock_words(at, crate::chat_ui::when::wall(), &crate::sessions::utc_offset)
}

#[gpui_kit::test]
fn a_message_that_the_file_gave_a_time_shows_that_time_after_the_swap_and_one_it_did_not_shows_none(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1")), timed_preview(12..20)]);
    hear(cx, &terminal, &view, vec![Event::Loading { total: 40 }]);
    hear(cx, &terminal, &view, replay_of(0..20));
    hear(cx, &terminal, &view, up());
    settle(cx, handle);
    assert_eq!(cx.update(|cx| terminal.read(cx).chat().unwrap().items.len()), 40, "the twenty exchanges that the agent told");
    assert!(
        cx.update(|cx| view.read(cx).stamps.is_empty()),
        "none of the things that were told again is stamped with the moment that the window loaded them"
    );
    for n in 0..20 {
        let said = strip_stamp(&view, &terminal, 2 * n, cx);
        if n >= 12 {
            assert_eq!(said, Some(clock_of(file_time(n))), "the message {n} was read from the file with its time, and the replay's row that says it has it");
            // The file's day is in March and the window's is in October: the time says its day, which the clock alone (five letters) does not (fix320).
            assert!(said.as_deref().is_some_and(|stamp| stamp.len() > "00:00".len()), "the message {n} is of an earlier day than today: {said:?}");
        } else {
            assert_eq!(said, None, "the message {n} was not in the rows that were read: no file gave it a time, and the load is not one");
        }
    }
}

#[gpui_kit::test]
fn a_replay_that_no_file_was_read_for_has_no_time_under_a_message_and_what_is_said_after_it_has_the_moment_it_came(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1"))]);
    hear(cx, &terminal, &view, replay_of(0..4));
    hear(cx, &terminal, &view, up());
    settle(cx, handle);
    assert!(cx.update(|cx| view.read(cx).stamps.is_empty()), "the replay is no message that came now");
    for n in 0..4 {
        assert_eq!(strip_stamp(&view, &terminal, 2 * n, cx), None, "the message {n} has no time of its own that anyone knows");
    }
    // What the person says now is stamped as it always was.
    hear(cx, &terminal, &view, vec![Event::User { text: "and now this".into(), queued: false, files: Vec::new() }]);
    settle(cx, handle);
    let stamped: Vec<usize> = cx.update(|cx| view.read(cx).stamps.keys().copied().collect());
    assert_eq!(stamped, vec![8], "only the message of this moment has a time");
    assert!(strip_stamp(&view, &terminal, 8, cx).is_some());
    assert_eq!(strip_stamp(&view, &terminal, 6, cx), None, "and the last of the replay still has none");
}

#[gpui_kit::test]
fn the_stamps_that_are_made_before_the_thread_knows_that_it_is_a_replay_are_taken_away_when_it_does(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1"))]);
    // The replay comes while the agent is not up, one exchange at a time (the Thread is not drawn from it yet).
    for n in 0..3 {
        hear(cx, &terminal, &view, replay_of(n..n + 1));
        settle(cx, handle);
    }
    // The agent says that it is up, and `Event::Resumed`, which says that what was told is the session's history, comes a moment after it: for that
    // moment the three messages are messages that came, and are stamped as such.
    hear(cx, &terminal, &view, vec![hello(true, Some("s-1"))]);
    settle(cx, handle);
    assert_eq!(cx.update(|cx| view.read(cx).stamps.len()), 3, "this is the state that `Resumed` has to take back");
    hear(cx, &terminal, &view, vec![Event::Resumed { loaded: true, told: 0 }]);
    settle(cx, handle);
    assert!(
        cx.update(|cx| view.read(cx).stamps.is_empty()),
        "the stamps that were made before the Thread knew that it was a replay are taken away when it does"
    );
    for n in 0..3 {
        assert_eq!(strip_stamp(&view, &terminal, 2 * n, cx), None, "the message {n} shows no time");
    }
}
