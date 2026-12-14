//! `Stop the agent` by name (`stop_door.rs`): a row of the palette and a line of the Edit menu that press the very Stop of the button at the field. The row is listed over a Thread whether
//! or not it runs and is quiet with its reason while nothing does; the menu line is heard (so the system draws it enabled) only while there is something to stop; a press where nothing
//! runs says why and sends nothing; where a turn runs it sends the one stop the button sends, and a second press while that stop is on its way sends none; it is about the Thread beside
//! a Terminal that has the keyboard, and it is listed where no Thread is in the tab. A real window of GPUI's test platform; the Thread is
//! a stand-in pane whose program tells what an agent tells (nothing real is started), and what the window says to the agent is read from the one place that records it.

use super::chrome_window_tests::{a_thread, hear, scene};
use super::float_window_tests::run;
use super::*;
use crate::actions::StopAgent;
use crate::chat::{Event, Input};
use crate::chat_ui::ChatView;
use crate::palette::{Choice, Show};
use gpui_kit::{AnyWindowHandle, TestAppContext};

fn ask(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, command: Command) {
    run(cx, handle, view, |ws, window, cx| ws.run_command(command, window, cx));
}

/// What the palette lists for `Stop the agent` now: how its row ends and the line under its title; none when it is not listed.
fn row(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<(Show, Option<String>)> {
    cx.update(|cx| {
        view.read(cx).palette_entries(cx).into_iter().find(|entry| entry.choice == Choice::Command(Command::StopAgent)).map(|entry| (entry.show, entry.detail))
    })
}

/// Whether the window hears the line of the Edit menu, as the system asks it before it draws the line.
fn heard(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    cx.update_window(handle, |_, window, cx| window.is_action_available(&StopAgent, cx)).expect("the window is open")
}

/// How many stops were said to the agents since the test began.
fn stops() -> usize {
    ChatView::said_by_threads().iter().filter(|(_, said)| *said == Input::Cancel).count()
}

/// A turn that runs: his message, the start, and what the agent does.
fn a_turn_that_runs() -> Vec<Event> {
    vec![Event::User { text: "tidy the notes".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: Some("thinking".into()), secs: 3 }]
}

#[gpui_kit::test]
fn the_row_stands_over_a_thread_quiet_while_nothing_runs_and_the_menu_line_is_heard_only_while_something_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, 1000.0, &[8101, 8102], None, None);
    // A Terminal has the keyboard: there is no agent to stop, and the row is not listed.
    assert_eq!(row(cx, &view), None, "over a Terminal there is no row");
    assert!(!heard(cx, handle), "and nothing hears the menu line");

    // A Thread that has answered and is idle: the row is listed, quiet, and says why in its second line; the menu line is not heard.
    hear(cx, handle, &view, 8102, &a_thread(8102, "Done."));
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(8102, window, cx));
    let (show, why) = row(cx, &view).expect("over a Thread the row is listed whether or not it runs");
    assert_eq!(show, Show::Off, "while nothing runs the row is quiet");
    assert!(why.as_deref().is_some_and(|words| !words.is_empty()), "and its second line says why: {why:?}");
    assert!(!heard(cx, handle), "nothing runs, so nothing hears the line of the menu");

    // A turn begins: the row is as any other and the menu line is heard.
    hear(cx, handle, &view, 8102, &a_turn_that_runs());
    assert_eq!(row(cx, &view), Some((Show::Nothing, None)), "while a turn runs the row is a row like any other");
    assert!(heard(cx, handle), "a turn runs, so the window hears the line of the menu");

    // The keyboard goes to the Terminal beside the Thread: the door is still about the Thread beside it, as `Ask agent` finds its agent.
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(8101, window, cx));
    assert_eq!(row(cx, &view), Some((Show::Nothing, None)), "the Thread beside the Terminal is the one that the row is about");
    assert!(heard(cx, handle), "and the menu line is heard from the Terminal too");
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(8102, window, cx));

    // The turn ends: back to quiet.
    hear(cx, handle, &view, 8102, &[Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 }]);
    assert_eq!(row(cx, &view).map(|(show, _)| show), Some(Show::Off));
    assert!(!heard(cx, handle));
}

#[gpui_kit::test]
fn a_press_where_nothing_runs_says_why_and_sends_nothing_and_where_a_turn_runs_it_sends_the_stop_of_the_button(cx: &mut TestAppContext) {
    // The link to the agent is up, as the person's is when a stop goes through: a stop that was not sent (`ChatView::tell` says no) is not on its way and leaves the row as it was.
    let _link = crate::terminal::pretend_link_up();
    let (_guard, handle, view) = scene(cx, 1000.0, &[8103], None, None);
    hear(cx, handle, &view, 8103, &a_thread(8103, "Done."));
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(8103, window, cx));
    ChatView::forget_told();

    // Idle: the pane says what the row says under its title, and nothing is sent.
    let (_, why) = row(cx, &view).expect("listed");
    ask(cx, handle, &view, Command::StopAgent);
    let said = cx.update(|cx| view.read(cx).panes[&8103].note.as_ref().map(|note| note.text.clone()));
    assert_eq!(said, why, "a press where nothing runs says the reason that the row gave");
    assert_eq!(stops(), 0, "and sends no stop");

    // A turn runs: one press is the one stop that the button at the field sends.
    hear(cx, handle, &view, 8103, &a_turn_that_runs());
    ask(cx, handle, &view, Command::StopAgent);
    assert_eq!(stops(), 1, "the press is the stop of the button: {:?}", ChatView::said_by_threads());

    // The stop is on its way: the button takes no second press, and neither does the row. It is quiet with a reason of its own, and a press says it and sends no second stop.
    let (show, on_its_way) = row(cx, &view).expect("still listed");
    assert_eq!(show, Show::Off, "a stop that is on its way leaves nothing to ask");
    assert!(on_its_way.as_deref().is_some_and(|words| !words.is_empty()) && on_its_way != why, "and the reason is not the idle one: {on_its_way:?} against {why:?}");
    ask(cx, handle, &view, Command::StopAgent);
    assert_eq!(stops(), 1, "a second press sends no second stop: {:?}", ChatView::said_by_threads());
    let said = cx.update(|cx| view.read(cx).panes[&8103].note.as_ref().map(|note| note.text.clone()));
    assert_eq!(said, on_its_way, "and says that the stop is on its way");
}

/// A question that the agent waits on: the card of two ways to answer, or, with `sign_in`, the card that asks to sign in to the agent.
fn a_question(id: u64, sign_in: bool) -> Vec<Event> {
    vec![Event::Ask {
        id,
        what: crate::chat::AskKind::Question,
        title: "Which license?".into(),
        details: vec![],
        offers: vec!["MIT".into(), "Apache".into()],
        shape: crate::chat::Shape { sign_in, ..crate::chat::Shape::default() },
    }]
}

#[gpui_kit::test]
fn a_question_that_waits_can_be_stopped_as_the_button_stops_it_and_a_sign_in_card_has_nothing_to_stop(cx: &mut TestAppContext) {
    // The button at the field is Stop while a question waits (the agent is held up on the answer and its turn is not over), but not while the card asks to sign in: the row follows the button.
    let (_guard, handle, view) = scene(cx, 1000.0, &[8104], None, None);
    hear(cx, handle, &view, 8104, &a_thread(8104, "Done."));
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(8104, window, cx));
    hear(cx, handle, &view, 8104, &a_question(41, true));
    assert_eq!(row(cx, &view).map(|(show, _)| show), Some(Show::Off), "a card that asks to sign in is no turn to stop");
    hear(cx, handle, &view, 8104, &[Event::Answered { id: 41, label: None, ok: true }]);
    hear(cx, handle, &view, 8104, &a_question(42, false));
    assert_eq!(row(cx, &view), Some((Show::Nothing, None)), "a question that waits is something to stop");
    ChatView::forget_told();
    ask(cx, handle, &view, Command::StopAgent);
    assert_eq!(stops(), 1, "and the press is the stop of the button");
}

#[test]
fn the_command_has_no_key_of_its_own_and_is_in_the_list_once() {
    let command = Command::StopAgent;
    assert_eq!(Command::ALL.iter().filter(|each| **each == command).count(), 1, "it is in the table of commands once");
    assert_eq!(command.key_id(), None, "no row of the table of keys is written for it");
    assert_eq!(command.shortcut(), None, "and Cursio gives it no key: Escape is the field's");
}
