//! What the person chose in the list is told to the controller that is connected, as it was at the press and with the program that the list showed and when it began, and to nobody where none is.
//! Nothing is given by it: a press that only asks leaves the strip at its card, and a controller that cannot tell windows apart is asked for nothing.

use super::*;
use std::sync::{Arc, Mutex};

/// A controller that writes down what it is told was chosen, and does nothing else.
#[derive(Default)]
struct Told(Mutex<Vec<(String, Scope, Option<Program>)>>);

impl Controller for Told {
    fn request(&self, _: Request) {}

    fn chosen(&self, owner: &str, scope: &Scope, listed: Option<Program>) {
        self.0.lock().unwrap().push((owner.to_string(), scope.clone(), listed));
    }
}

/// The program that a made-up list showed behind the window of Notes, and when it began.
fn behind_notes() -> Option<Program> {
    Some(Program { pid: 4101, started: Some(1_700_000_000_000_000) })
}

/// A controller that does not tell windows apart: it has what every controller has, and no word for a choice.
struct Deaf;

impl Controller for Deaf {
    fn request(&self, _: Request) {}
}

fn notes() -> Scope {
    Scope::Window { id: 102, app: "Notes".to_string(), title: "Shopping list".to_string() }
}

fn screen() -> Scope {
    Scope::Display { id: 2, name: "Screen 2".to_string() }
}

#[test]
fn the_controller_that_is_connected_is_told_what_was_chosen_as_it_was_and_none_is_asked_where_none_is_connected() {
    chosen("pane-1", &notes(), behind_notes());
    assert!(!connected(), "nothing is connected, and nothing happened");

    let told = Arc::new(Told::default());
    connect(told.clone());
    chosen("pane-1", &notes(), behind_notes());
    chosen("pane-2", &screen(), None);
    assert_eq!(
        *told.0.lock().unwrap(),
        vec![("pane-1".to_string(), notes(), behind_notes()), ("pane-2".to_string(), screen(), None)],
        "the Thread, what was chosen and the program that the list showed behind it, with when it began, in the order of the presses"
    );

    disconnect();
    chosen("pane-1", &notes(), behind_notes());
    assert_eq!(told.0.lock().unwrap().len(), 2, "a controller that is gone is not told");
}

#[test]
fn a_controller_that_cannot_tell_windows_apart_is_asked_for_nothing_and_the_choice_still_only_asks() {
    connect(Arc::new(Deaf));
    let recipient = Recipient { agent: "Claude".to_string(), computer: None };
    with(|ui| ui.choose("pane-1", recipient, notes(), Asked::Person)).expect("the preview comes");
    chosen("pane-1", &notes(), behind_notes());
    assert!(with(|ui| matches!(ui.step(), Step::Preview(_))), "a choice gives nothing: {:?}", with(|ui| ui.step().clone()));
    disconnect();
}
