//! Where the page points in the four steps, and what a look changes against the one before (`walk.rs`): decided from the states of the steps, with no window and no Windows.

use super::walk::{Action, Change, action_of, changes, first_incomplete, states};
use crate::pc_setup::{self, Facts, State, Step, Which};

/// A PC that is right in every step.
const RIGHT: &str = "pc=DESK-4F2K\nuser=alice\nsid=S-1-5-21-1-2-3-1001\naccount=administrator\nelevated=1\n\
    cursio=C:\\Users\\alice\\AppData\\Local\\Programs\\Cursio\\cursio.cmd\ncursio_launcher=1\n\
    sshd=4\nsshd_start=2\nport=ssh:SSH-2.0-OpenSSH_for_Windows_9.5\n\
    rule=present\nrule_enabled=1\nrule_profile=3\nnet=12|1|1|Home\nnets=done\naddr=192.168.1.20|12\n\
    key_path=C:\\ProgramData\\ssh\\administrators_authorized_keys\nkey_shared=1\nkey=readable\nkey_count=1\nacl=\n";

fn stopped(text: &str) -> String {
    text.replace("sshd=4\nsshd_start=2\nport=ssh:SSH-2.0-OpenSSH_for_Windows_9.5\n", "sshd=1\n")
}

fn keyless(text: &str) -> String {
    text.replace("key=readable\nkey_count=1\n", "key=missing\n")
}

fn steps_of(text: &str) -> Vec<Step> {
    pc_setup::steps(&Facts::parse(text))
}

#[test]
fn the_page_points_to_the_first_step_that_is_not_ready_and_to_none_when_all_are() {
    assert_eq!(first_incomplete(&steps_of(RIGHT)), None, "a PC that is right has nowhere to point");
    assert_eq!(first_incomplete(&steps_of(&stopped(RIGHT))), Some(Which::OpenSsh));
    // Two steps are to be done: the one that comes first in the order a Mac reaches the PC is the one in the way.
    assert_eq!(first_incomplete(&steps_of(&keyless(&stopped(RIGHT)))), Some(Which::OpenSsh));
    assert_eq!(first_incomplete(&steps_of(&keyless(RIGHT))), Some(Which::Key));
    assert_eq!(first_incomplete(&pc_setup::looking()), None, "before the first look is in nothing is judged, so nothing is pointed to");
}

#[test]
fn a_step_that_the_look_could_not_judge_is_pointed_to_too_and_the_step_that_waits_never_is_before_those_above_it() {
    // No Cursio found: the first step is not sure, and it is the first that is not ready.
    let blind = RIGHT.replace("cursio=C:\\Users\\alice\\AppData\\Local\\Programs\\Cursio\\cursio.cmd\ncursio_launcher=1\n", "");
    let steps = steps_of(&blind);
    assert_eq!(steps[0].state, State::Unsure);
    assert_eq!(first_incomplete(&steps), Some(Which::Cursio));
    // The step of the Mac waits while another is to be done, and is never the first that is not ready then.
    let steps = steps_of(&stopped(RIGHT));
    assert_eq!(steps[3].state, State::Waits);
    assert_ne!(first_incomplete(&steps), Some(Which::Mac));
}

#[test]
fn what_each_step_asks_of_a_person_follows_how_it_stands() {
    let steps = steps_of(&keyless(&stopped(RIGHT)));
    assert_eq!(action_of(&steps[0]), None, "a step that is ready asks nothing");
    assert_eq!(action_of(&steps[1]), Some(Action::Paste), "a step that has commands to paste asks for them");
    assert_eq!(action_of(&steps[3]), None, "a step that waits behind the ones above asks nothing yet");
    let blind = steps_of(&RIGHT.replace("sshd=4\nsshd_start=2\n", ""));
    let unsure = blind.iter().find(|step| step.state == State::Unsure).expect("a service that was not read is not sure");
    assert_eq!(action_of(unsure), Some(Action::Look));
    // A PC with no network is not mended by a line of PowerShell: the step says what to put right, with nothing to paste.
    let offline = steps_of(&RIGHT.replace("net=12|1|1|Home\nnets=done\n", "nets=done\n"));
    let step = offline.iter().find(|step| step.which == Which::OpenSsh).expect("the step is there");
    assert!(step.state == State::Todo && step.commands.is_none(), "{:?}", step.state);
    assert_eq!(action_of(step), Some(Action::Mend));
}

#[test]
fn a_look_that_finds_a_step_ready_that_was_not_says_it_was_done() {
    let before = states(&steps_of(&keyless(&stopped(RIGHT))));
    let now = steps_of(&keyless(RIGHT));
    assert_eq!(changes(&before, &now), vec![Change::Done(Which::OpenSsh)]);
    // The step of the Mac coming to be ready is the three above it being ready, which is not told as a thing that was done.
    let all = steps_of(RIGHT);
    assert_eq!(changes(&states(&steps_of(&keyless(RIGHT))), &all), vec![Change::Done(Which::Key)], "the key was the one thing done; the Mac's step followed");
}

#[test]
fn a_step_that_was_ready_and_is_not_any_more_is_told_once_and_for_the_earliest_step_only() {
    let before = states(&steps_of(RIGHT));
    // The service stopped again and the key file went: two steps are not ready any more, and the one that is in the way first is told (and the Mac's step, which waits for both).
    let now = steps_of(&keyless(&stopped(RIGHT)));
    assert_eq!(changes(&before, &now), vec![Change::Undone(Which::OpenSsh, State::Todo)]);
    let alone = steps_of(&keyless(RIGHT));
    assert_eq!(changes(&before, &alone), vec![Change::Undone(Which::Key, State::Todo)], "one step is told, not the Mac's that waits for it");
}

/// One person's way through the four steps, look by look, as the page takes the looks (`pc_setup_took`): blocked at the service, a retry that finds nothing mended, the service done and the key
/// next, the service stopping again on the way, all four ready, and the service stopped once more after that. The page points to the step that is in the way each time, and says what changed only once.
#[test]
fn a_way_through_the_four_steps_is_followed_look_by_look_to_the_end_and_back_to_the_step_that_fails_again() {
    let mut known = states(&pc_setup::looking());
    let mut look = |text: &str| {
        let steps = steps_of(text);
        let news = changes(&known, &steps);
        known = states(&steps);
        (news, first_incomplete(&steps), steps.iter().map(action_of).collect::<Vec<_>>())
    };
    // Blocked: the service is stopped, the key is missing and the Mac's step waits for both. The first look has nothing before it to be compared with, so it tells nothing.
    let (news, pointed, asks) = look(&keyless(&stopped(RIGHT)));
    assert_eq!((news, pointed), (vec![], Some(Which::OpenSsh)));
    assert_eq!((asks[0], asks[1], asks[3]), (None, Some(Action::Paste), None));
    // A retry that finds nothing mended says nothing new and points where it did.
    let (news, pointed, _) = look(&keyless(&stopped(RIGHT)));
    assert_eq!((news, pointed), (vec![], Some(Which::OpenSsh)));
    // Incomplete: the service is done, the key is next.
    let (news, pointed, _) = look(&keyless(RIGHT));
    assert_eq!((news, pointed), (vec![Change::Done(Which::OpenSsh)], Some(Which::Key)));
    // The service fails again before the key is put in: the page goes back to it, and says it is not ready any more, once.
    let (news, pointed, _) = look(&keyless(&stopped(RIGHT)));
    assert_eq!((news, pointed), (vec![Change::Undone(Which::OpenSsh, State::Todo)], Some(Which::OpenSsh)));
    let (news, pointed, _) = look(&keyless(&stopped(RIGHT)));
    assert_eq!((news, pointed), (vec![], Some(Which::OpenSsh)), "what was told is not told again by the next look");
    // The service is done again, then the key: every step is ready, and there is nothing to ask of anybody.
    look(&keyless(RIGHT));
    let (news, pointed, asks) = look(RIGHT);
    assert_eq!((news, pointed), (vec![Change::Done(Which::Key)], None));
    assert!(asks.iter().all(Option::is_none), "{asks:?}");
    // Completed, a retry says nothing; and a service that stops after that is the step that is in the way again.
    let (news, pointed, _) = look(RIGHT);
    assert_eq!((news, pointed), (vec![], None));
    let (news, pointed, _) = look(&stopped(RIGHT));
    assert_eq!((news, pointed), (vec![Change::Undone(Which::OpenSsh, State::Todo)], Some(Which::OpenSsh)));
}

#[test]
fn a_look_that_changes_nothing_says_nothing_and_a_look_that_is_not_in_yet_counts_for_nothing() {
    let same = steps_of(&stopped(RIGHT));
    assert!(changes(&states(&same), &same).is_empty());
    assert!(changes(&[], &same).is_empty(), "the first look has nothing to be compared with");
    assert!(changes(&states(&pc_setup::looking()), &same).is_empty(), "a step that was not judged yet has not changed");
    assert!(changes(&states(&same), &pc_setup::looking()).is_empty());
}
