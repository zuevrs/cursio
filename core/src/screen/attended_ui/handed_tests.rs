//! A screen that the person handed to the app of the shared window (`Event::Handed`): what the strip says of it, what ends it, and the words of a press that was turned away. A hand-over is a state of the
//! strip and nothing more: it lets no step through, goes on for nothing and gives the agent nothing. What is heard for the agent from it is the shell's to decide (`shell/call/handed.rs`) from
//! `Ui::handed_to`, which is true only while the screen is handed, the share is that Thread's and the strip is up.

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

fn going(scope: Scope) -> Ui {
    let mut ui = Ui::new();
    ui.choose(THREAD, agent(), scope, Asked::Person).expect("the card comes");
    ui.intend(Intent::Share).expect("the yes is asked for");
    ui.apply(Event::Granted { frame: None });
    ui
}

fn live(ui: &Ui) -> Live {
    ui.live().cloned().expect("the share goes on")
}

#[test]
fn a_screen_is_handed_only_by_the_word_of_the_host_and_only_for_a_window() {
    let mut ui = going(notes());
    assert!(!live(&ui).handed, "a share begins with the screen in Cursio's hands");
    ui.apply(Event::Handed(true));
    assert!(live(&ui).handed);

    // A whole screen has no app to be handed to, whatever is said.
    let mut display = going(screen());
    display.apply(Event::Handed(true));
    assert!(!live(&display).handed);
    // Nothing is handed where nothing is shared.
    let mut idle = Ui::new();
    idle.apply(Event::Handed(true));
    assert_eq!(idle.step(), &Step::Idle);
}

#[test]
fn handing_back_darkens_the_microphone_and_goes_on_for_nothing() {
    let mut ui = going(notes());
    ui.apply(Event::Handed(true));
    ui.apply(Event::Listening(true));
    ui.apply(Event::Paused(PauseWhy::Typing));
    let paused = live(&ui);
    assert!(paused.listening && paused.handed);

    ui.apply(Event::Handed(false));
    let after = live(&ui);
    assert!(!after.handed && !after.listening, "a microphone is never left lit for a hand-over that is over");
    assert_eq!(after.paused, Some(PauseWhy::Typing), "and the share is as it was: held back, and left only by the person's go on");
}

#[test]
fn the_strip_is_what_a_conversation_is_listened_to_by_and_only_while_it_is_up_for_the_share_of_that_thread() {
    let mut ui = going(notes());
    ui.apply(Event::Handed(true));
    assert!(!ui.handed_to(THREAD), "no strip is up as far as anybody was told");
    ui.strip_is(true);
    assert!(ui.handed_to(THREAD));
    assert!(!ui.handed_to("pane-2"), "the share is the Thread's that holds it");
    ui.strip_is(false);
    assert!(!ui.handed_to(THREAD), "a strip that is gone is no strip to listen by");
    assert!(ui.handed_without_strip(), "and a hand-over that stands on none is to be handed back");

    ui.strip_is(true);
    assert!(!ui.handed_without_strip());
    ui.apply(Event::Handed(false));
    assert!(!ui.handed_to(THREAD) && !ui.handed_without_strip());
    // A share that is not handed over has nothing to hand back, with the strip up or not.
    ui.strip_is(false);
    assert!(!ui.handed_without_strip());
}

#[test]
fn a_hand_over_ends_with_the_share() {
    let mut ui = going(notes());
    ui.strip_is(true);
    ui.apply(Event::Handed(true));
    assert!(ui.handed_to(THREAD));
    assert_eq!(ui.intend(Intent::Stop), Some(Request::Stop(EndWhy::Person)));
    assert!(!ui.handed_to(THREAD), "a share that is over is handed to nobody");
    assert!(!ui.handed_without_strip());
}

#[test]
fn a_press_that_hands_the_screen_back_ends_the_hand_over_holds_the_lease_back_and_is_never_a_go_on() {
    let mut ui = going(notes());
    ui.strip_is(true);
    ui.apply(Event::Handed(true));
    ui.apply(Event::Listening(true));
    assert_eq!(ui.intend(Intent::Back), Some(Request::Back));
    let after = live(&ui);
    assert!(!after.handed && !after.listening);
    assert_eq!(after.paused, Some(PauseWhy::Person), "the lease is held back as the person's own pause");
    assert_eq!(ui.intend(Intent::Back), None, "there is nothing handed to hand back twice");

    // It is the same for a lease that was held back for another reason: that reason is not taken from it.
    let mut ui = going(notes());
    ui.apply(Event::Handed(true));
    ui.apply(Event::Paused(PauseWhy::Away));
    assert_eq!(ui.intend(Intent::Back), Some(Request::Back));
    assert_eq!(live(&ui).paused, Some(PauseWhy::Away));

    // A share that was never handed over has nothing to take back, and a screen never is.
    assert_eq!(going(notes()).intend(Intent::Back), None);
    assert_eq!(going(screen()).intend(Intent::Back), None);
    assert_eq!(Ui::new().intend(Intent::Back), None);
}

#[test]
fn a_press_that_was_turned_away_is_told_until_the_person_presses_anything_else() {
    let mut ui = going(notes());
    ui.apply(Event::Turned(Turned::Front("Notes would not come to the front".to_string())));
    assert_eq!(live(&ui).turned, Some(Turned::Front("Notes would not come to the front".to_string())));
    assert_eq!(ui.intend(Intent::Front), Some(Request::Front), "the press is made again and is not held back for it");
    assert_eq!(live(&ui).turned, None, "the next press clears what the last was turned away for");

    ui.apply(Event::Turned(Turned::Resume("the time that was given is over".to_string())));
    assert!(live(&ui).turned.is_some());
    ui.apply(Event::Resumed);
    assert_eq!(live(&ui).turned, None, "a go on that was let through leaves nothing to be told");

    // A hand-over that begins is a press that came to something.
    ui.apply(Event::Turned(Turned::Front("not yet".to_string())));
    ui.apply(Event::Handed(true));
    assert_eq!(live(&ui).turned, None);

    // Nothing is told for a share that is not going on.
    let mut idle = Ui::new();
    idle.apply(Event::Turned(Turned::Front("late".to_string())));
    assert_eq!(idle.step(), &Step::Idle);
}

#[test]
fn what_was_turned_away_changes_nothing_that_the_agent_may_do() {
    let mut ui = going(notes());
    let before = ui.voice(THREAD).expect("a share");
    ui.apply(Event::Turned(Turned::Front("it would not".to_string())));
    assert_eq!(ui.voice(THREAD), Some(before), "the Thread's own screen reads the same share: the words are the strip's");
}
