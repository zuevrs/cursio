//! A Thread of dsh that did not open, or whose program stopped or was not found, and a turn of it that failed because it is not signed in:
//! `Open in Terminal` and `Sign in` go to the agent's own screen, so they are offered only where dsh has one (a `tui` profile in its home,
//! looked for on this computer only). The home of dsh is a folder made for the test (`vendors::dsh::TestHome`), never the home of the person
//! who runs it.

use super::ended::{DeadEnd, DeadEndButton, action_here, state_buttons, state_buttons_of};
use super::window_tests::{room_of, said, spots};
use super::*;
use crate::chat::Event;
use crate::testkit::vendors::dsh::TestHome;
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
    // Mended to the new fact (fix164, t8): `has_install` is given here as true, and then `Install in a terminal` follows `Show how to install`. Dsh's own
    // card had no install line then (`vendors::install_tests` pinned it), so a real dsh Thread never had `has_install` and drew neither; mended again to the new fact (the real look of 2026-11-21,
    // item 4): its card has the npm line of its package now, so a real dsh Thread that is not installed has `has_install` and draws both.
    // Mended again to the new fact: a program that is not there is put there first, so `Install in a terminal` is the first way, before `Try again`.
    assert_eq!(
        state_buttons(DeadEnd::NotInstalled, "dsh", true, false, true),
        vec![DeadEndButton::InstallInTerminal, DeadEndButton::TryAgain, DeadEndButton::ShowInstall]
    );
}

#[test]
fn a_dsh_thread_with_the_tui_profile_offers_open_in_terminal_as_the_other_agents_do() {
    let home = TestHome::new("dead-end-tui");
    home.make_the_screen();
    assert_eq!(state_buttons(DeadEnd::DidNotOpen, "dsh", false, false, true), vec![DeadEndButton::TryAgain, DeadEndButton::OpenInTerminal]);
    assert_eq!(state_buttons(DeadEnd::Stopped, "dsh", false, false, true), vec![DeadEndButton::ResumeThread, DeadEndButton::OpenInTerminal]);
    // Mended to the new fact (fix164, t8): see the first test of this file: with `has_install` given, `Install in a terminal` stands before `Open in Terminal`.
    // Mended again to the new fact: `Install in a terminal` is the first way.
    assert_eq!(
        state_buttons(DeadEnd::NotInstalled, "dsh", true, false, true),
        vec![DeadEndButton::InstallInTerminal, DeadEndButton::TryAgain, DeadEndButton::ShowInstall, DeadEndButton::OpenInTerminal]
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
fn signing_in_is_offered_only_where_the_agent_has_a_screen_to_do_it_in_and_dsh_here_is_sent_to_its_page_in_settings_instead() {
    let none = TestHome::new("sign-in-none");
    // No `tui` profile: dsh has no screen. Mended to the new fact (b5339): the line no longer offers the retry that every line has, which cannot pass before the person has signed in; it offers the page of dsh in Settings, Agents,
    // which has the `Sign in` that runs dsh in a tab.
    assert_eq!(action_here(Action::SignIn, "dsh", true), Action::AgentSettings(crate::vendors::VendorId::Dsh));
    assert_eq!(Action::AgentSettings(crate::vendors::VendorId::Dsh).label(), "Open Settings, Agents");
    assert_eq!(Action::TryAgain.label(), "Try again");
    drop(none);
    let home = TestHome::new("sign-in-tui");
    home.make_the_screen();
    assert_eq!(action_here(Action::SignIn, "dsh", true), Action::SignIn, "with the profile it is gone to, as for the others");
    assert_eq!(action_here(Action::SignIn, "dsh", false), Action::TryAgain, "a dsh on another computer has no screen from here, and its page in Settings is this computer's");
    // The others are as they were, here and there; an agent that Cursio does not know has no screen to go to, and no page to send the person to.
    for who in ["Claude Code", "Codex", "omp", "pi", "OpenCode", "Cursor Agent", "Gemini CLI"] {
        for local in [true, false] {
            assert_eq!(action_here(Action::SignIn, who, local), Action::SignIn, "{who} local {local}");
        }
    }
    assert_eq!(action_here(Action::SignIn, "Helper", true), Action::TryAgain);
    // What is neither signing in nor switching the account is left as it is, for every agent and place.
    for action in [Action::TryAgain, Action::SwitchModel] {
        for (who, local) in [("dsh", true), ("dsh", false), ("Helper", true), ("Claude Code", true), ("Claude Code", false)] {
            assert_eq!(action_here(action.clone(), who, local), action, "{who} local {local}");
        }
    }
    // Switching the account was left as it is there too, and is not any more where the Thread is on another computer: it was a button
    // that changed this computer's store for an agent that never reads it (`fix114`, q6; `switch_account_here_tests`).
    let again = Action::SwitchAccount { profile: "work".into() };
    for (who, local) in [("dsh", true), ("Helper", true), ("Claude Code", true)] {
        assert_eq!(action_here(again.clone(), who, local), again, "{who} local {local}");
    }
    for who in ["dsh", "Helper", "Claude Code"] {
        assert_eq!(action_here(again.clone(), who, false), Action::TryAgain, "{who} on another computer");
    }
}

#[test]
fn a_failure_that_wants_a_sign_in_says_why_dsh_has_no_door_for_it_and_no_other_agent_or_place_says_it() {
    let unsigned = || plain_error("HTTP 401 Unauthorized");
    // Mended to the new fact: a sign-in that is wanted names the agent in its line (`{name} is not signed in`, `bad_days_tests`), so the line of a named agent is no more the table's own. What this
    // pin holds is the rest of the failure (its action, its details and its note); the line is compared with itself, here and there.
    let apart_from_the_line = |mut plain: Plain| {
        plain.line.clear();
        plain
    };
    assert_eq!(unsigned().action, Some(Action::SignIn), "the failure of these tests wants a sign-in");
    let none = TestHome::new("no-screen-words-none");
    assert_eq!(unsigned().note, None, "the table of failures has no note of its own");
    // No `tui` profile in dsh's home: the card carries a note of its own that says where to sign in to dsh first (the page of dsh in Settings has its `Sign in`, so the note never says that Cursio knows no way) and by which profile
    // a Thread opens the screen of dsh after it. The line is the title it was: the note was once put on the end of it (b4743), ran on with no stop and was cut off by the one line of the head.
    let here = plain_here(unsigned(), "dsh", true);
    let far = plain_here(unsigned(), "dsh", false);
    let (here_note, far_note) = (here.note.clone().unwrap_or_default(), far.note.clone().unwrap_or_default());
    assert!(here_note.contains(crate::vendors::dsh::SCREEN_PROFILE), "{here_note}");
    assert!(!far_note.is_empty() && far_note != here_note, "{far_note}");
    assert_eq!(here.line, far.line, "the line is the same here and there");
    // Nothing else of the failure is changed, and no other agent says it, here or there, with a screen or without one.
    assert_eq!((here.action.clone(), here.details.clone()), (unsigned().action, unsigned().details));
    for who in ["Claude Code", "Codex", "omp", "pi", "OpenCode", "Cursor Agent", "Gemini CLI", "Helper"] {
        for local in [true, false] {
            assert_eq!(apart_from_the_line(plain_here(unsigned(), who, local)), apart_from_the_line(unsigned()), "{who} local {local}");
        }
    }
    // A failure that does not want a sign-in is not given it.
    let other = plain_error("HTTP 429 Too Many Requests");
    assert_eq!(plain_here(other.clone(), "dsh", true), other);
    drop(none);
    // With the profile the line offers `Sign in` and has nothing to explain; another computer has no screen from here whatever this one has.
    let home = TestHome::new("no-screen-words-tui");
    home.make_the_screen();
    assert_eq!(apart_from_the_line(plain_here(unsigned(), "dsh", true)), apart_from_the_line(unsigned()));
    assert_eq!(plain_here(unsigned(), "dsh", false), far);
}

/// The room of a Thread of `who` that is told `events` after it said hello, on this computer or on another one.
fn room_of_who(cx: &mut TestAppContext, who: &str, ready: bool, local: bool, mut told: Vec<Event>) -> super::window_tests::Room {
    let mut events = vec![Event::Reset, Event::Hello { who: who.into(), cwd: "/tmp/proj".into(), ready, session: Some("dsh-s1".into()) }];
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

/// What the card of a Thread that did not open, the band of one whose program stopped and the card of one that shows nothing of its session
/// draw: `(open in terminal, the way back or the card itself)`.
fn doors_of(cx: &mut TestAppContext, who: &str, ready: bool, local: bool, told: Vec<Event>, terminal: &str, back: &str) -> (bool, bool) {
    let room = room_of_who(cx, who, ready, local, told);
    let seen = spots(cx, room.handle);
    (seen.contains_key(terminal), seen.contains_key(back))
}

#[gpui_kit::test]
fn the_card_and_the_band_of_a_dsh_thread_draw_open_in_terminal_only_where_dsh_has_a_screen(cx: &mut TestAppContext) {
    let failed = || vec![Event::Note { text: "no session: Internal error (the session is gone)".into(), bad: true }, Event::Over];
    let stopped = || vec![said("hello"), Event::Note { text: "the agent ended (exit code 1)".into(), bad: true }, Event::Over];
    let card = |cx: &mut TestAppContext, local| doors_of(cx, "dsh", false, local, failed(), "chat-state-terminal", "chat-state-retry");
    let band = |cx: &mut TestAppContext, local| doors_of(cx, "dsh", true, local, stopped(), "chat-ended-terminal", "chat-ended-resume");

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

#[gpui_kit::test]
fn the_card_of_a_session_that_shows_nothing_draws_open_in_terminal_only_where_its_agent_has_a_screen(cx: &mut TestAppContext) {
    let resumed = || vec![Event::Resumed { loaded: false, told: 0 }];
    let card = |cx: &mut TestAppContext, who, local| doors_of(cx, who, true, local, resumed(), "chat-state-terminal", "chat-state-silent");

    // Five profiles and none is the screen: the card says what it says, and has nowhere to send the person.
    let home = TestHome::new("silent-window");
    assert_eq!(card(cx, "dsh", true), (false, true));
    // The profile is made: the door is there, as it is for the other agents.
    home.make_the_screen();
    assert_eq!(card(cx, "dsh", true), (true, true));
    // On another computer the window cannot look into dsh's home, whatever this one has.
    assert_eq!(card(cx, "dsh", false), (false, true));
    // The others, and an agent that Cursio does not know, keep the door wherever they are and whatever dsh has.
    for who in ["Claude Code", "Codex", "Helper"] {
        for local in [true, false] {
            assert_eq!(card(cx, who, local), (true, true), "{who} local {local}");
        }
    }
}
