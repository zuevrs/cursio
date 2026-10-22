//! A Thread of dsh that did not open, or whose program stopped or was not found, and a turn of it that failed because it is not signed in:
//! `Open in Terminal` and `Sign in` go to the agent's own screen, so they are offered only where dsh has one (a `tui` profile in its home,
//! looked for on this computer only). The home of dsh is a folder made for the test (`vendors::dsh::TestHome`), never the home of the person
//! who runs it.

use super::ended::{DeadEnd, DeadEndButton, action_here, state_buttons, state_buttons_of};
use super::window_tests::{room_of, said, spots};
use super::*;
use crate::chat::Event;
use crate::vendors::dsh::TestHome;
use gpui_kit::TestAppContext;

const KINDS: [DeadEnd; 3] = [DeadEnd::DidNotOpen, DeadEnd::Stopped, DeadEnd::NotInstalled];

#[test]
fn a_dsh_thread_with_no_screen_has_no_open_in_terminal_on_any_dead_end() {
    let _home = TestHome::new("dead-end-none");
    for kind in KINDS {
        for held in [false, true] {
            let buttons = state_buttons_of(kind, "dsh", true, false, held, true);
            assert!(!buttons.contains(&DeadEndButton::OpenInTerminal), "{kind:?} held {held} without a screen: {buttons:?}");
        }
    }
    // What the card is for is still there: a way back into the Thread.
    assert_eq!(state_buttons(DeadEnd::DidNotOpen, "dsh", false, false, true), vec![DeadEndButton::TryAgain]);
    assert_eq!(state_buttons(DeadEnd::Stopped, "dsh", false, false, true), vec![DeadEndButton::ResumeThread]);
    assert_eq!(state_buttons(DeadEnd::NotInstalled, "dsh", true, false, true), vec![DeadEndButton::TryAgain, DeadEndButton::ShowInstall]);
}

#[test]
fn a_dsh_thread_with_the_tui_profile_offers_open_in_terminal_as_the_other_agents_do() {
    let home = TestHome::new("dead-end-tui");
    home.make_the_screen();
    assert_eq!(state_buttons(DeadEnd::DidNotOpen, "dsh", false, false, true), vec![DeadEndButton::TryAgain, DeadEndButton::OpenInTerminal]);
    assert_eq!(state_buttons(DeadEnd::Stopped, "dsh", false, false, true), vec![DeadEndButton::ResumeThread, DeadEndButton::OpenInTerminal]);
    assert_eq!(
        state_buttons(DeadEnd::NotInstalled, "dsh", true, false, true),
        vec![DeadEndButton::TryAgain, DeadEndButton::ShowInstall, DeadEndButton::OpenInTerminal]
    );
    // A program that is not there is no screen to open, with or without the profile.
    assert!(!state_buttons(DeadEnd::NotInstalled, "dsh", true, true, true).contains(&DeadEndButton::OpenInTerminal));
}

#[test]
fn a_dsh_thread_on_another_computer_has_none_whatever_this_computer_has() {
    let home = TestHome::new("dead-end-far");
    home.make_the_screen();
    for kind in KINDS {
        let buttons = state_buttons(kind, "dsh", true, false, false);
        assert!(!buttons.contains(&DeadEndButton::OpenInTerminal), "{kind:?} on another computer: {buttons:?}");
    }
}

#[test]
fn the_other_agents_keep_the_button_wherever_dsh_is_and_an_unknown_agent_has_none() {
    for profile in [false, true] {
        let home = TestHome::new("dead-end-others");
        if profile {
            home.make_the_screen();
        }
        for who in ["Claude Code", "Codex", "omp", "pi", "OpenCode", "Cursor Agent", "Gemini CLI"] {
            for local in [true, false] {
                for kind in KINDS {
                    let buttons = state_buttons(kind, who, true, false, local);
                    assert!(buttons.contains(&DeadEndButton::OpenInTerminal), "{who} {kind:?} local {local} profile {profile}: {buttons:?}");
                }
            }
        }
        for kind in KINDS {
            assert!(!state_buttons(kind, "Helper", true, false, true).contains(&DeadEndButton::OpenInTerminal));
        }
    }
}

#[test]
fn signing_in_is_offered_only_where_the_agent_has_a_screen_to_do_it_in_and_the_retry_that_every_line_has_is_what_is_left() {
    let none = TestHome::new("sign-in-none");
    // No `tui` profile: dsh has no screen, so the sign-in line offers what every line offers, in the words that are there.
    assert_eq!(action_here(Action::SignIn, "dsh", true), Action::TryAgain);
    assert_eq!(Action::TryAgain.label(), "Try again");
    drop(none);
    let home = TestHome::new("sign-in-tui");
    home.make_the_screen();
    assert_eq!(action_here(Action::SignIn, "dsh", true), Action::SignIn, "with the profile it is gone to, as for the others");
    assert_eq!(action_here(Action::SignIn, "dsh", false), Action::TryAgain, "a dsh on another computer has no screen from here");
    // The others are as they were, here and there; an agent that Cursio does not know has no screen to go to.
    for who in ["Claude Code", "Codex", "omp", "pi", "OpenCode", "Cursor Agent", "Gemini CLI"] {
        for local in [true, false] {
            assert_eq!(action_here(Action::SignIn, who, local), Action::SignIn, "{who} local {local}");
        }
    }
    assert_eq!(action_here(Action::SignIn, "Helper", true), Action::TryAgain);
    // What is not signing in is left as it is, for every agent and place.
    let again = Action::SwitchAccount { profile: "work".into() };
    for action in [Action::TryAgain, Action::SwitchModel, again] {
        for (who, local) in [("dsh", true), ("dsh", false), ("Helper", true), ("Claude Code", true)] {
            assert_eq!(action_here(action.clone(), who, local), action, "{who} local {local}");
        }
    }
}

/// The room of a Thread of dsh that is told `events` after it said hello, on this computer or on another one.
fn room_of_dsh(cx: &mut TestAppContext, ready: bool, local: bool, mut told: Vec<Event>) -> super::window_tests::Room {
    let mut events = vec![Event::Reset, Event::Hello { who: "dsh".into(), cwd: "/tmp/proj".into(), ready, session: Some("dsh-s1".into()) }];
    events.append(&mut told);
    let room = room_of(cx, true, events);
    cx.update(|cx| {
        room.states.update(cx, |states, cx| {
            states.local = local;
            cx.notify();
        })
    });
    room
}

/// What the card of a Thread that did not open and the band of one whose program stopped draw: `(open in terminal, the way back)`.
fn doors_of(cx: &mut TestAppContext, ready: bool, local: bool, told: Vec<Event>, terminal: &str, back: &str) -> (bool, bool) {
    let room = room_of_dsh(cx, ready, local, told);
    let seen = spots(cx, room.handle);
    (seen.contains_key(terminal), seen.contains_key(back))
}

#[gpui_kit::test]
fn the_card_and_the_band_of_a_dsh_thread_draw_open_in_terminal_only_where_dsh_has_a_screen(cx: &mut TestAppContext) {
    let failed = || vec![Event::Note { text: "no session: Internal error (the session is gone)".into(), bad: true }, Event::Over];
    let stopped = || vec![said("hello"), Event::Note { text: "the agent ended (exit code 1)".into(), bad: true }, Event::Over];
    let card = |cx: &mut TestAppContext, local| doors_of(cx, false, local, failed(), "chat-state-terminal", "chat-state-retry");
    let band = |cx: &mut TestAppContext, local| doors_of(cx, true, local, stopped(), "chat-ended-terminal", "chat-ended-resume");

    // Five profiles and none is the screen: the way back is there and the door to a screen is not.
    let home = TestHome::new("dead-end-window");
    assert_eq!(card(cx, true), (false, true), "a Thread that did not open");
    assert_eq!(band(cx, true), (false, true), "a Thread whose program stopped");
    // The profile is made: both have the door, as the other agents' do.
    home.make_the_screen();
    assert_eq!(card(cx, true), (true, true));
    assert_eq!(band(cx, true), (true, true));
    // On another computer the window cannot look into dsh's home, whatever this one has.
    assert_eq!(card(cx, false), (false, true));
    assert_eq!(band(cx, false), (false, true));
}
