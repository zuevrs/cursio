//! How the window holds a computer (`presence.rs`, b4147): the table of what the two verbs do to a computer by how it is held, what makes a computer's presence from its link and from the
//! file's list, and the list of the disconnected read and written the way the order of the computers is.

use super::Status;
use super::presence::*;
use crate::config::MachineConfig;

const ALL: [Presence; 5] = [Presence::Disconnected, Presence::Idle, Presence::Connecting, Presence::Connected, Presence::Failed];

fn machine(name: &str) -> MachineConfig {
    MachineConfig { name: name.into(), host: format!("me@{name}.example"), command: None, ssh_args: Vec::new(), watch: false }
}

#[test]
fn a_computer_is_held_by_the_list_first_and_by_its_link_after() {
    assert_eq!(Presence::of(None, false), Presence::Idle, "in the list and not open");
    assert_eq!(Presence::of(None, true), Presence::Disconnected);
    assert_eq!(Presence::of(Some(Status::Ready), false), Presence::Connected);
    assert_eq!(Presence::of(Some(Status::Connecting), false), Presence::Connecting);
    assert_eq!(Presence::of(Some(Status::Reconnecting(3)), false), Presence::Connecting, "a link that dropped and is picked up again is being reached");
    assert_eq!(Presence::of(Some(Status::Failed), false), Presence::Failed);
    assert_eq!(Presence::of(Some(Status::Stuck("Login refused")), false), Presence::Failed, "one that waits for a person has not got through");
    for status in [Status::Ready, Status::Connecting, Status::Failed, Status::Reconnecting(1), Status::Stuck("Login refused")] {
        assert_eq!(Presence::of(Some(status), true), Presence::Disconnected, "{status:?}: the person's word comes first");
    }
}

#[test]
fn the_table_of_what_a_press_does_to_a_computer_by_how_it_is_held() {
    use Presence::*;
    use Verb::{Connect, Disconnect};
    let table = [
        (Disconnected, Disconnect, None),
        (Disconnected, Connect, Some(Connecting)),
        (Idle, Disconnect, Some(Disconnected)),
        (Idle, Connect, Some(Connecting)),
        (Connecting, Disconnect, Some(Disconnected)),
        (Connecting, Connect, None),
        (Connected, Disconnect, Some(Disconnected)),
        (Connected, Connect, None),
        (Failed, Disconnect, Some(Disconnected)),
        (Failed, Connect, Some(Connecting)),
    ];
    assert_eq!(table.len(), ALL.len() * 2, "every way a computer is held has both verbs in the table");
    for (held, verb, next) in table {
        assert_eq!(held.after(verb), next, "{held:?} {verb:?}");
        assert_eq!(held.can(verb), next.is_some(), "{held:?} {verb:?}");
    }
}

#[test]
fn only_a_computer_that_is_not_disconnected_can_be_disconnected() {
    for held in ALL {
        assert_eq!(held.can(Verb::Disconnect), held != Presence::Disconnected, "{held:?}");
    }
    assert!(Presence::Disconnected.can(Verb::Connect), "the one thing a disconnected computer is asked is to connect");
    assert!(!Presence::Connected.can(Verb::Connect) && !Presence::Connecting.can(Verb::Connect), "a computer that is held has nothing to connect");
}

#[test]
fn a_press_never_makes_a_computer_that_is_held_into_one_that_is_idle() {
    for held in ALL {
        for verb in [Verb::Disconnect, Verb::Connect] {
            assert_ne!(held.after(verb), Some(Presence::Idle), "{held:?} {verb:?}: nothing a person presses makes a computer unasked again");
        }
    }
}

#[test]
fn the_list_is_written_with_a_name_added_once_and_taken_off_whatever_blanks_and_capitals_it_has() {
    let none: Vec<String> = Vec::new();
    let one = with(&none, " studio ");
    assert_eq!(one, ["studio"], "the blanks round a name are cut off");
    let two = with(&one, "lab");
    assert_eq!(two, ["studio", "lab"], "a new name goes after the others");
    assert_eq!(with(&two, "STUDIO"), ["studio", "lab"], "a name that is in the list already stays where it stood, in whatever capitals");
    assert_eq!(with(&two, "  "), ["studio", "lab"], "a blank is no name");
    assert_eq!(without(&two, "Studio"), ["lab"]);
    assert_eq!(without(&two, " lab "), ["studio"]);
    assert_eq!(without(&two, "nothing"), ["studio", "lab"]);
    assert!(without(&one, "studio").is_empty());
    assert!(is_in(&two, " lab ") && is_in(&two, "LAB") && !is_in(&two, "labs") && !is_in(&none, "lab"));
}

#[test]
fn each_verb_writes_the_list_it_means() {
    let list = vec!["studio".to_string()];
    assert_eq!(list_after(&list, "lab", Verb::Disconnect), ["studio", "lab"]);
    assert_eq!(list_after(&list, "Studio", Verb::Disconnect), ["studio"], "a computer that is on the list stays as it is");
    assert!(list_after(&list, "STUDIO", Verb::Connect).is_empty());
    assert_eq!(list_after(&list, "lab", Verb::Connect), ["studio"], "a computer that is not on the list has nothing to take off");
}

#[test]
fn the_listed_computers_are_the_ones_of_the_file_that_the_list_names_in_the_order_of_the_file() {
    let machines = [machine("alpha"), machine("beta"), machine("gamma")];
    let list = vec!["gamma".to_string(), "alpha".to_string(), "gone".to_string()];
    let names: Vec<&str> = listed(&list, &machines).iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["alpha", "gamma"], "the order of the file; a name that no computer has is passed over");
    assert!(listed(&[], &machines).is_empty());
}
