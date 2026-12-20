//! The press that asks for the app of the shared window to come in front: it is asked only for a window that is being shared, and it changes nothing that the strip shows or that the agent may do
//! (the share is paused or going on as it was, and going on is still the press of its own). A screen has no app, so it has no such press.

use super::*;

const THREAD: &str = "pane-1";

fn agent() -> Recipient {
    Recipient { agent: "Codex".to_string(), computer: None }
}

fn notes() -> Scope {
    Scope::Window { id: 102, app: "Notes".to_string(), title: "Shopping list".to_string() }
}

fn screen() -> Scope {
    Scope::Display { id: 1, name: "Main display".to_string() }
}

/// A share of `scope` that goes on, for the Thread of these tests.
fn going(scope: Scope) -> Ui {
    let mut ui = Ui::new();
    ui.choose(THREAD, agent(), scope, Asked::Person).expect("the card comes");
    ui.intend(Intent::Share).expect("the yes is asked for");
    ui.apply(Event::Granted { frame: None });
    ui
}

fn voice_of(ui: &Ui) -> Voice {
    ui.voice(THREAD).expect("the Thread holds a share")
}

#[test]
fn the_press_asks_for_the_app_of_a_window_that_is_shared_and_changes_nothing_that_is_shown() {
    let mut ui = going(notes());
    let before = voice_of(&ui);
    assert_eq!(ui.intend(Intent::Front), Some(Request::Front));
    assert_eq!(voice_of(&ui), before, "the share is as it was: not paused, not gone on with, no more allowed");

    // While it is paused too: that is when the person who talks to the agent in Cursio needs it, and it does not let the pause go.
    assert_eq!(ui.intend(Intent::Pause), Some(Request::Pause));
    let paused = voice_of(&ui);
    assert_eq!(paused.paused, Some(PauseWhy::Person));
    assert_eq!(ui.intend(Intent::Front), Some(Request::Front));
    assert_eq!(voice_of(&ui), paused, "a press of Switch to is not a press of Resume");
    assert_eq!(ui.intend(Intent::Resume), Some(Request::Resume), "going on is still the press of its own");
}

#[test]
fn a_screen_a_share_that_is_not_going_on_and_a_share_that_is_over_have_no_app_to_bring() {
    assert_eq!(going(screen()).intend(Intent::Front), None, "a screen is only looked at: it has no app");
    assert_eq!(Ui::new().intend(Intent::Front), None, "nothing is shared");

    let mut asking = Ui::new();
    asking.choose(THREAD, agent(), notes(), Asked::Person).expect("the card comes");
    assert_eq!(asking.intend(Intent::Front), None, "the yes was not said: nothing is lent to bring");

    let mut over = going(notes());
    assert_eq!(over.intend(Intent::Stop), Some(Request::Stop(EndWhy::Person)));
    assert_eq!(over.intend(Intent::Front), None, "a share that is over has nothing to bring");
}

#[test]
fn the_command_of_a_thread_goes_the_same_way_and_a_thread_that_holds_no_share_asks_for_nothing() {
    let mut ui = going(notes());
    assert_eq!(ui.command(THREAD, Command::Front), Ok(Some(Request::Front)));
    assert_eq!(ui.command("pane-2", Command::Front), Ok(None), "the share is the Thread's that holds it");
    assert_eq!(going(screen()).command(THREAD, Command::Front), Ok(None));
}

#[test]
fn a_go_on_that_was_turned_away_for_the_person_being_elsewhere_can_be_pressed_again() {
    let mut ui = going(notes());
    assert_eq!(ui.intend(Intent::Pause), Some(Request::Pause));
    assert_eq!(ui.intend(Intent::Resume), Some(Request::Resume));
    // The host's word that the go on was not let through, because the window's app did not have the keyboard: the share stands held back, and says why.
    ui.apply(Event::Paused(PauseWhy::Away));
    assert_eq!(voice_of(&ui).paused, Some(PauseWhy::Away));
    assert_eq!(ui.intend(Intent::Front), Some(Request::Front), "the way to it is still one press");
    assert_eq!(ui.intend(Intent::Resume), Some(Request::Resume), "and so is the go on, once the app is in front");
}
