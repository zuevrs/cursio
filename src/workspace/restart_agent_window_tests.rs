//! `Restart agent` by name (`resume_compact_doors.rs`): a row of the palette that does what `/restart` and the door of the pill of a Thread that lost its server do, by the one path
//! (`ChatView::restart_agent`). It is listed over a Thread and over no Terminal, found by typing its title and taken with Enter, and the Thread's engine is told once; over a Terminal there is no
//! agent to begin again, and nothing is told. A real window of GPUI's test platform; the Thread is a stand-in pane whose program told what an agent tells (nothing real is started), and what the
//! window says to the agent is read from the one place that records it.

use super::chrome_window_tests::hear;
use super::chrome_window_tests::scene as window_of;
use super::float_window_tests::run;
use super::*;
use crate::chat::{Event, How, Input};
use crate::chat_ui::ChatView;
use crate::palette::{Choice, Show};
use crate::testkit::steps::press_keys as press;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// What the palette lists for `command` now: how its row ends and the line under its title; none when it is not listed.
fn row(cx: &mut TestAppContext, view: &Entity<Workspace>, command: Command) -> Option<(Show, Option<String>)> {
    cx.update(|cx| view.read(cx).palette_entries(cx).into_iter().find(|entry| entry.choice == Choice::Command(command)).map(|entry| (entry.show, entry.detail)))
}

/// The row of `command` found as a person finds it: the palette opened, its title typed, and Enter.
fn take_the_row(cx: &mut TestAppContext, handle: AnyWindowHandle, command: Command) {
    let letters: Vec<String> = command.title().to_lowercase().chars().map(|letter| if letter == ' ' { "space".to_string() } else { letter.to_string() }).collect();
    press(cx, handle, "cmd-p");
    press(cx, handle, &letters.join(" "));
    press(cx, handle, "enter");
}

/// How many times the engines were told to begin their agents again since the test began.
fn restarts_told() -> usize {
    ChatView::said_so().into_iter().filter(|said| matches!(said, Input::RestartAgent)).count()
}

/// A Thread of `who` that is ready and has answered once.
fn a_thread_of(pane: PaneId, who: &str) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: who.into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("restart-{pane}")) },
        Event::User { text: "Which file calls new()?".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

#[gpui_kit::test]
fn the_row_is_listed_over_a_thread_and_over_no_terminal(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window_of(cx, 1000.0, &[8401, 8402], None, None);
    // A Terminal has the keyboard: there is no agent to begin again, and the row is not listed.
    assert_eq!(row(cx, &view, Command::RestartAgent), None, "over a Terminal there is no row");

    hear(cx, handle, &view, 8402, &a_thread_of(8402, "Claude Code"));
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(8402, window, cx));
    assert_eq!(row(cx, &view, Command::RestartAgent), Some((Show::Nothing, None)), "over a Thread it is a row like any other");

    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(8401, window, cx));
    assert_eq!(row(cx, &view, Command::RestartAgent), None, "and it goes with the keyboard");
}

#[gpui_kit::test]
fn the_row_found_by_its_title_tells_the_engine_of_the_thread_in_front_once_and_a_terminal_is_told_nothing(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let (_guard, handle, view) = window_of(cx, 1000.0, &[8411, 8412], None, None);
    hear(cx, handle, &view, 8412, &a_thread_of(8412, "Claude Code"));
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(8412, window, cx));
    ChatView::forget_told();

    take_the_row(cx, handle, Command::RestartAgent);
    assert_eq!(restarts_told(), 1, "{:?}", ChatView::said_so());
    assert_eq!(ChatView::said_so().len(), 1, "and nothing else is said to the agent: {:?}", ChatView::said_so());

    // The same press, by the command, over the Terminal beside: no Thread has the keyboard, so no engine is told.
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(8411, window, cx));
    run(cx, handle, &view, |ws, window, cx| ws.run_command(Command::RestartAgent, window, cx));
    assert_eq!(restarts_told(), 1, "{:?}", ChatView::said_so());
}
