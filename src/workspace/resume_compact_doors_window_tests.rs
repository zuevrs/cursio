//! `Resume when the limit resets` and `Compact context` by name (`resume_compact_doors.rs`): two rows of the palette that press the very buttons that a Thread already has, `Resume at 18:40` of
//! its limit line and `Compact context` of its tray. The first row is listed exactly where the line draws its button; the second over a Thread whose agent has the command, quiet with its reason while
//! the tray would wait; a press that cannot work says why and asks nothing; a press that can works as the button's does, found by typing its title and taken with Enter. A real window of GPUI's test
//! platform; the Thread is a stand-in pane whose program told what an agent tells (nothing real is started), and what the window says to the agent is read from the one place that records it.

use super::chrome_window_tests::scene as window_of;
use super::chrome_window_tests::hear;
use super::float_window_tests::run;
use super::limit_continue_window_tests::{PANE, Scene, controls, no_accounts};
use super::limit_resume_hand_window_tests::{CLAUDE, CLAUDE_ALL, armed, at_the_limit_as, continued, look, reset_of_the_wait};
use super::*;
use crate::chat::{Event, How, Input};
use crate::chat_ui::ChatView;
use crate::palette::{Choice, Show};
use crate::reasons::{Reason, Spot};
use crate::testkit::steps::press_keys as press;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// What the palette lists for `command` now: how its row ends and the line under its title; none when it is not listed.
fn row(cx: &mut TestAppContext, view: &Entity<Workspace>, command: Command) -> Option<(Show, Option<String>)> {
    cx.update(|cx| {
        view.read(cx).palette_entries(cx).into_iter().find(|entry| entry.choice == Choice::Command(command)).map(|entry| (entry.show, entry.detail))
    })
}

/// What the pane says of itself in its quiet note, as a press that cannot work says it.
fn note_of(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> Option<String> {
    cx.update(|cx| view.read(cx).panes[&pane].note.as_ref().map(|note| note.text.clone()))
}

/// The row of `command` found as a person finds it: the palette opened, its title typed, and Enter.
fn take_the_row(cx: &mut TestAppContext, handle: AnyWindowHandle, command: Command) {
    let letters: Vec<String> = command.title().to_lowercase().chars().map(|letter| if letter == ' ' { "space".to_string() } else { letter.to_string() }).collect();
    press(cx, handle, "cmd-p");
    press(cx, handle, &letters.join(" "));
    press(cx, handle, "enter");
}

/// How many times the agents were told to compact since the test began.
fn compacts_told() -> usize {
    ChatView::said_so().into_iter().filter(|said| matches!(said, Input::Say { text, .. } if text == "/compact")).count()
}

/// A Thread of `who` that is ready and has answered once.
fn a_thread_of(pane: PaneId, who: &str) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: who.into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("doors-{pane}")) },
        Event::User { text: "Which file calls new()?".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// A turn that runs: his message, the start, and what the agent does.
fn a_turn_that_runs() -> Vec<Event> {
    vec![Event::User { text: "tidy the notes".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: Some("thinking".into()), secs: 3 }]
}

/// The turn that runs ends.
fn the_turn_ends() -> Vec<Event> {
    vec![Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]
}

/// The keys bound as the app binds them, and the keyboard in the pane that the scene shows, as a window of a person has them.
fn keys_in_the_pane(cx: &mut TestAppContext, scene: &Scene) {
    cx.update(crate::app::bind_keys);
    run(cx, scene.handle, &scene.ws, |ws, window, cx| ws.focus_current(window, cx));
}

#[gpui_kit::test]
fn resume_is_listed_exactly_where_the_limit_line_draws_its_button(cx: &mut TestAppContext) {
    let _store = no_accounts("resume-door-agrees");
    let scene = at_the_limit_as(cx, "resume-door-agrees", CLAUDE_ALL);
    // The line and the row ask the same question: the row is listed where the button is drawn, and nowhere else.
    let agree = |cx: &mut TestAppContext| {
        let drawn = controls(cx, &scene).contains("chat-limit-resume:");
        let listed = row(cx, &scene.ws, Command::ResumeAtReset);
        assert_eq!(listed.is_some(), drawn, "the row stands where the button is drawn, and only there: {listed:?}");
        if let Some((show, why)) = listed {
            assert_eq!((show, why), (Show::Nothing, None), "listed, it is a row like any other");
        }
        drawn
    };
    assert!(!agree(cx), "an agent that answers every ask for itself is never gone on alone");

    let terminal = cx.update(|cx| scene.ws.read(cx).panes[&PANE].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.started_as(CLAUDE)));
    assert!(agree(cx), "an agent that asks before it acts is offered");

    cx.update(|cx| scene.ws.update(cx, |ws, _| ws.config.limit_go_on = true));
    assert!(!agree(cx), "with the page's switch on every Thread goes on by itself already");
    cx.update(|cx| scene.ws.update(cx, |ws, _| ws.config.limit_go_on = false));
    assert!(agree(cx), "and with it off again, it is offered again");
}

#[gpui_kit::test]
fn the_row_found_by_its_title_does_what_the_button_does_and_leaves_the_list_while_the_wait_stands(cx: &mut TestAppContext) {
    let _store = no_accounts("resume-door-keys");
    let _link = crate::terminal::pretend_link_up();
    let scene = at_the_limit_as(cx, "resume-door-keys", CLAUDE);
    assert!(controls(cx, &scene).contains("chat-limit-resume:"), "the line offers it");
    assert!(row(cx, &scene.ws, Command::ResumeAtReset).is_some(), "and the palette lists the row");
    keys_in_the_pane(cx, &scene);

    take_the_row(cx, scene.handle, Command::ResumeAtReset);
    assert!(armed(cx, &scene), "the window remembers that this Thread was asked for, as after a press on the button");
    let reset = reset_of_the_wait(cx, &scene);
    let seen = controls(cx, &scene);
    assert!(seen.contains("chat-limit-resuming:") && seen.contains("chat-limit-resume-cancel:"), "the line says it waits, and can be taken back\n{seen}");
    assert!(!seen.contains("chat-limit-resume:"), "in the place of the button\n{seen}");
    assert_eq!(row(cx, &scene.ws, Command::ResumeAtReset), None, "a Thread that waits for its reset has nothing more to be asked for");

    look(cx, &scene, reset - 1);
    assert_eq!(continued(), 0, "never before the limit has reset");
    look(cx, &scene, reset);
    assert_eq!(continued(), 1, "at the reset the unanswered turn is retried once");
    look(cx, &scene, reset + 86_400);
    assert_eq!(continued(), 1, "and not again a day later");
}

#[gpui_kit::test]
fn a_press_where_the_line_offers_nothing_says_why_and_asks_for_nothing(cx: &mut TestAppContext) {
    let _store = no_accounts("resume-door-says-no");
    let scene = at_the_limit_as(cx, "resume-door-says-no", CLAUDE_ALL);
    assert!(!controls(cx, &scene).contains("chat-limit-resume:"), "the line offers nothing");

    run(cx, scene.handle, &scene.ws, |ws, window, cx| ws.run_command(Command::ResumeAtReset, window, cx));
    assert_eq!(note_of(cx, &scene.ws, PANE).as_deref(), Some(Reason::NoResumeOffered.at(Spot::Notice)), "the pane says why");
    assert!(!armed(cx, &scene), "and nothing was asked for");
}

#[gpui_kit::test]
fn compact_is_listed_over_a_thread_of_an_agent_that_has_the_command_and_quiet_while_the_tray_would_wait(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window_of(cx, 1000.0, &[8301, 8302, 8303], None, None);
    // A Terminal has the keyboard: there is no agent to tell, and the row is not listed.
    assert_eq!(row(cx, &view, Command::CompactContext), None, "over a Terminal there is no row");

    hear(cx, handle, &view, 8302, &a_thread_of(8302, "Claude Code"));
    hear(cx, handle, &view, 8303, &a_thread_of(8303, "Gemini CLI"));
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(8302, window, cx));
    assert_eq!(row(cx, &view, Command::CompactContext), Some((Show::Nothing, None)), "an agent with the command, at rest: a row like any other");

    hear(cx, handle, &view, 8302, &a_turn_that_runs());
    let (show, why) = row(cx, &view, Command::CompactContext).expect("listed while the agent works");
    assert_eq!(show, Show::Off, "while the agent works the tray's button waits, and so the row is quiet");
    assert_eq!(why.as_deref(), Some(Reason::CompactNeedsIdleAgent.at(Spot::Notice)), "and says why, in the words of the table");

    hear(cx, handle, &view, 8302, &the_turn_ends());
    assert_eq!(row(cx, &view, Command::CompactContext), Some((Show::Nothing, None)), "the turn ends: a row like any other again");

    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(8303, window, cx));
    assert_eq!(row(cx, &view, Command::CompactContext), None, "an agent with no command that compacts has no row, as the tray has no button");
}

#[gpui_kit::test]
fn the_quiet_row_says_what_stands_in_the_way_in_each_case_and_waits_after_a_press_that_was_sent(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let (_guard, handle, view) = window_of(cx, 1000.0, &[8321, 8322, 8323], None, None);
    for pane in [8321, 8322, 8323] {
        hear(cx, handle, &view, pane, &a_thread_of(pane, "Claude Code"));
    }
    hear(cx, handle, &view, 8322, &[Event::Hello { who: "Claude Code".into(), cwd: "/w/8322".into(), ready: false, session: Some("doors-8322".into()) }]);
    hear(cx, handle, &view, 8323, &[Event::Started, Event::Working { doing: Some("Compacting context\u{2026}".into()), secs: 2 }]);
    for (pane, reason) in [(8322, Reason::CompactNeedsConnection), (8323, Reason::CompactUnderWay)] {
        run(cx, handle, &view, |ws, window, cx| ws.focus_pane(pane, window, cx));
        let (show, why) = row(cx, &view, Command::CompactContext).unwrap_or_else(|| panic!("pane {pane}: the row is listed"));
        assert_eq!(show, Show::Off, "pane {pane}: the row is quiet");
        assert_eq!(why.as_deref(), Some(reason.at(Spot::Notice)), "pane {pane}: and says what stands in the way, in the words of the table");
    }

    // A press that was sent and has not been answered: the row waits with its reason, and a second press tells the agent nothing.
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(8321, window, cx));
    ChatView::forget_told();
    take_the_row(cx, handle, Command::CompactContext);
    assert_eq!(compacts_told(), 1, "{:?}", ChatView::said_so());
    let (show, why) = row(cx, &view, Command::CompactContext).expect("listed while the press waits");
    assert_eq!((show, why.as_deref()), (Show::Off, Some(Reason::CompactUnderWay.at(Spot::Notice))), "the agent was told, and the row waits for it");
    run(cx, handle, &view, |ws, window, cx| ws.run_command(Command::CompactContext, window, cx));
    assert_eq!(note_of(cx, &view, 8321).as_deref(), Some(Reason::CompactUnderWay.at(Spot::Notice)), "a second press says so");
    assert_eq!(compacts_told(), 1, "and tells the agent nothing");
}

#[gpui_kit::test]
fn a_press_tells_the_agent_what_the_tray_tells_it_and_says_why_where_it_cannot(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let (_guard, handle, view) = window_of(cx, 1000.0, &[8311, 8312], None, None);
    hear(cx, handle, &view, 8312, &a_thread_of(8312, "Claude Code"));
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(8312, window, cx));
    ChatView::forget_told();

    // While a turn runs the tray's button waits: the press says what the row said and tells the agent nothing.
    hear(cx, handle, &view, 8312, &a_turn_that_runs());
    let (_, why) = row(cx, &view, Command::CompactContext).expect("listed while the agent works");
    run(cx, handle, &view, |ws, window, cx| ws.run_command(Command::CompactContext, window, cx));
    assert_eq!(note_of(cx, &view, 8312), why, "a press while the agent works says the reason that the row gave");
    assert_eq!(compacts_told(), 0, "and tells the agent nothing");

    // At rest, found by its title and taken with Enter: the agent is told once what the tray's button tells it.
    hear(cx, handle, &view, 8312, &the_turn_ends());
    take_the_row(cx, handle, Command::CompactContext);
    assert_eq!(compacts_told(), 1, "{:?}", ChatView::said_so());

    // The Terminal beside has the keyboard: there is no Thread to tell, and the pane says so.
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(8311, window, cx));
    run(cx, handle, &view, |ws, window, cx| ws.run_command(Command::CompactContext, window, cx));
    assert_eq!(note_of(cx, &view, 8311).as_deref(), Some(Reason::NoAgentToCompact.at(Spot::Notice)), "over a Terminal the press says there is nothing to compact");
    assert_eq!(compacts_told(), 1, "and tells no one");
}
