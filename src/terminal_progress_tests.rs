//! What the terminal of a pane keeps of its program's progress (`OSC 9;4`, `progress.rs`): the last word, until the program takes it back or ends;
//! the window is told of what is another and never of the same word said again; a word that is not said again is let go of when thirty
//! seconds have passed, by a look of the terminal's own (no event and no key of the person is needed); the bar that goes round is looked at
//! again at each step; and the bytes of the program reach all this by the way they come in, cut anywhere. The clock is the window's motion clock
//! and the executor's, which a test moves by hand.

use super::*;
use crate::progress::{Progress, State};
use crate::theme::{Appearance, Theme};
use crate::testkit::wire::pane_info_for_test;
use gpui_kit::{AppContext as _, Entity, TestAppContext};
use std::cell::Cell;
use std::rc::Rc;

impl Terminal {
    /// What a test of the window says to a pane's terminal as if its program had said it: `handle_events` is private to `terminal`, and this
    /// file is a part of it.
    pub(crate) fn hear_progress_in_test(&mut self, said: Progress, cx: &mut Context<Self>) {
        self.handle_events(vec![Incoming::Progress(said)], cx);
    }
}

/// A terminal that is attached to nothing, and how many times it has told its window that its progress is another.
fn pane(id: u32, cx: &mut TestAppContext) -> (Session, Entity<Terminal>, Rc<Cell<u32>>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &pane_info_for_test(id), palette, cx)));
    session.unregister(id);
    let told = Rc::new(Cell::new(0));
    cx.update(|cx| {
        let told = told.clone();
        cx.subscribe(&terminal, move |_, event: &TerminalEvent, _| {
            if matches!(event, TerminalEvent::Progress) {
                told.set(told.get() + 1);
            }
        })
        .detach();
    });
    (session, terminal, told)
}

fn say(cx: &mut TestAppContext, terminal: &Entity<Terminal>, state: State, percent: Option<u8>) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hear_progress_in_test(Progress { state, percent }, cx)));
    cx.run_until_parked();
}

/// How the pane shows its program's progress now.
fn shown(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Option<(State, u8)> {
    cx.update(|cx| terminal.read(cx).progress().map(|(shown, _)| (shown.state, shown.percent)))
}

/// Time passes for the window and for what waits in the executor.
fn pass(cx: &mut TestAppContext, time: Duration) {
    crate::widgets::advance_clock(time);
    cx.executor().advance_clock(time);
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_word_is_told_once_however_often_it_is_said_and_a_remove_takes_it_away(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, terminal, told) = pane(61, cx);
    assert_eq!((shown(cx, &terminal), told.get()), (None, 0), "a program that says nothing shows nothing and tells nobody");

    for _ in 0..5 {
        say(cx, &terminal, State::Normal, Some(30));
    }
    assert_eq!((shown(cx, &terminal), told.get()), (Some((State::Normal, 30)), 1), "five times the same word is one piece of news");
    say(cx, &terminal, State::Normal, Some(31));
    assert_eq!((shown(cx, &terminal), told.get()), (Some((State::Normal, 31)), 2));
    say(cx, &terminal, State::Remove, None);
    assert_eq!((shown(cx, &terminal), told.get()), (None, 3), "a program that takes its bar away is news");
    say(cx, &terminal, State::Remove, None);
    assert_eq!(told.get(), 3, "and one that takes nothing away is not");
}

#[gpui_kit::test]
fn the_bytes_of_a_program_reach_its_pane_as_progress_cut_anywhere_and_a_program_that_never_says_it_shows_nothing(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, terminal, told) = pane(62, cx);
    // The pane's own pump waits a moment to fold a burst into one redraw, and a test of this kind does not wait: it takes what came in.
    let feed = |cx: &mut TestAppContext, bytes: &[u8]| {
        cx.update(|cx| {
            terminal.read(cx).sink.feed(bytes);
            terminal.update(cx, |terminal, cx| terminal.flush_incoming(cx));
        });
        cx.run_until_parked();
    };

    // Words, colours, a title and a notification are no progress.
    feed(cx, b"plain words\r\n\x1b[31mred\x1b[0m\x1b]0;a title\x07\x1b]9;a notice for the user\x07");
    assert_eq!((shown(cx, &terminal), told.get()), (None, 0));

    // A progress cut in two, anywhere in it, is said once when its end comes.
    feed(cx, b"\x1b]9;4;1");
    assert_eq!(shown(cx, &terminal), None, "it has not ended yet");
    feed(cx, b";42\x1b");
    assert_eq!(shown(cx, &terminal), None, "nor has it now: an escape may be the start of its end");
    feed(cx, b"\\more words\r\n");
    assert_eq!((shown(cx, &terminal), told.get()), (Some((State::Normal, 42)), 1));

    feed(cx, b"\x1b]9;4;3\x07");
    assert_eq!(shown(cx, &terminal), Some((State::Indeterminate, 0)));
    feed(cx, b"\x1b]9;4;0\x07");
    assert_eq!(shown(cx, &terminal), None);
}

#[gpui_kit::test]
fn the_end_of_the_program_takes_what_it_said_with_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, terminal, told) = pane(63, cx);
    let info = |process: &str| Incoming::Info { process: process.to_string(), cwd: None, status: None, ports: Vec::new(), password: false };
    let tell = |cx: &mut TestAppContext, incoming: Incoming| {
        cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.handle_events(vec![incoming], cx)));
        cx.run_until_parked();
    };

    // A program runs in front of the shell, says a progress, and ends: the shell is back in front.
    tell(cx, info("zsh"));
    tell(cx, info("cargo"));
    say(cx, &terminal, State::Paused, Some(12));
    assert_eq!(shown(cx, &terminal), Some((State::Paused, 12)));
    tell(cx, info("rustc"));
    assert_eq!(shown(cx, &terminal), Some((State::Paused, 12)), "the program in front is another, and has not said that it ended");
    tell(cx, info("zsh"));
    assert_eq!(shown(cx, &terminal), None, "the shell is back in front: the program ended");
    let after_end = told.get();

    // The shell ended.
    say(cx, &terminal, State::Normal, Some(50));
    assert_eq!(told.get(), after_end + 1);
    tell(cx, Incoming::Exited(1));
    assert_eq!((shown(cx, &terminal), told.get()), (None, after_end + 2), "the shell ended, and what its program said with it");

    // And a shell that says that its command is over (OSC 133;D): the next prompt has no bar.
    say(cx, &terminal, State::Error, Some(80));
    assert_eq!(shown(cx, &terminal), Some((State::Error, 80)));
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.command_done(Finished { exit: Some(1), started: None, ended: 0 }, cx)));
    assert_eq!(shown(cx, &terminal), None, "a command that is over has no bar");
}

#[gpui_kit::test]
fn a_word_that_is_not_said_again_is_let_go_of_after_thirty_seconds_by_a_look_of_the_terminals_own(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, terminal, told) = pane(64, cx);
    say(cx, &terminal, State::Normal, Some(10));
    assert_eq!(told.get(), 1);

    pass(cx, Duration::from_secs(29));
    assert_eq!((shown(cx, &terminal), told.get()), (Some((State::Normal, 10)), 1), "29 seconds is not thirty, and a bar that only waits is no news");
    // The program says the same again: thirty seconds from now, and the look that was to be at thirty is for the new end.
    say(cx, &terminal, State::Normal, Some(10));
    pass(cx, Duration::from_secs(29));
    assert_eq!(shown(cx, &terminal), Some((State::Normal, 10)), "58 seconds in, and said at 29: still believed");
    assert_eq!(told.get(), 1);

    pass(cx, Duration::from_secs(2));
    assert_eq!(shown(cx, &terminal), None, "thirty seconds since the last word: it was killed, and nobody takes its bar away but this");
    assert_eq!(told.get(), 2, "and the window is told, so that it does not keep a bar that is gone");
    cx.update(|cx| assert!(terminal.read(cx).progress.is_empty(), "what is let go of is taken away, not only hidden"));
    pass(cx, Duration::from_secs(60));
    assert_eq!(told.get(), 2, "no look is left to wake it");
}

#[gpui_kit::test]
fn the_bar_that_goes_round_is_looked_at_again_at_each_of_its_seven_steps_and_only_while_it_is_there(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_session, terminal, told) = pane(65, cx);
    say(cx, &terminal, State::Indeterminate, None);
    assert_eq!(told.get(), 1);
    for step in 1..=7u32 {
        pass(cx, crate::progress::STEP);
        assert_eq!(told.get(), 1 + step, "a step: the window draws the head again");
    }
    // A bar with a number only waits for its end.
    say(cx, &terminal, State::Normal, Some(5));
    let before = told.get();
    pass(cx, crate::progress::STEP * 3);
    assert_eq!(told.get(), before, "no step for a bar that does not go round");
    say(cx, &terminal, State::Remove, None);
    let before = told.get();
    pass(cx, crate::progress::STEP * 3);
    assert_eq!((shown(cx, &terminal), told.get()), (None, before), "and none when there is none");
}
