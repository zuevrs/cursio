//! Closing ONE port forward of a computer from the palette (`Close a port forward...`), every one of it (`Close all port forwards`), and the lines that the lists of the palette show.
//! A forward that is written in the file ends for now and is not made again by the syncs that any change of a setting makes, until the program starts again. The forwards here are
//! stand-ins put into the list by hand, with nobody to supervise them, under names of the test's own: no ssh runs and no port is taken (`stop_all_tests` does the same).

use super::*;

/// A forward made by hand: listening, as the test says it was started on demand (`auto`) or from the file.
fn standing(machine: &str, local: u16, remote: u16, auto: bool) -> Arc<Run> {
    let run = Arc::new(Run {
        destination: None,
        machine: machine.to_string(),
        local,
        remote,
        auto,
        state: Mutex::new(State::Listening),
        stop: AtomicBool::new(false),
        rung: Mutex::new(false),
        bell: Condvar::new(),
    });
    runs().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(run.clone());
    run
}

/// What a test left in the lists is taken out again, so that no other test of the process sees it.
fn let_go(machine: &str) {
    forget(machine);
}

fn written(machine: &str, local: u16, remote: u16, on: bool) -> ForwardConfig {
    ForwardConfig { name: format!("{machine}:{local}"), machine: machine.to_string(), local, remote, label: None, on }
}

fn computer(name: &str) -> MachineConfig {
    MachineConfig { name: name.to_string(), host: "me@devbox.example.com".to_string(), command: None, ssh_args: Vec::new(), watch: false }
}

#[test]
fn one_forward_is_closed_and_no_other_of_its_computer_or_of_another() {
    let (here, there) = ("close-one-here", "close-one-there");
    let saved = standing(here, 43_001, 8080, false);
    let asked = standing(here, 43_002, 8081, true);
    let other = standing(here, 43_003, 8082, true);
    let elsewhere = standing(there, 43_001, 8080, false);

    let closed_line = stop_one(here, 43_002, &[]).expect("a forward that is open is closed");
    assert_eq!((closed_line.local, closed_line.remote, closed_line.by_name), (43_002, 8081, false));
    assert!(asked.stopped(), "the one that was asked for is ended");
    assert!(!saved.stopped() && !other.stopped(), "the others of the computer stand");
    assert!(!elsewhere.stopped(), "a forward of another computer on the same port stands");
    let open: Vec<u16> = lines(here, &[]).iter().map(|line| line.local).collect();
    assert_eq!(open, vec![43_001, 43_003], "what is listed after it is what is still open");
    assert!(stop_one(here, 43_002, &[]).is_none(), "a forward that is closed is not there to close again");
    assert!(stop_one(here, 9, &[]).is_none(), "nor is one that never was");

    let_go(here);
    let_go(there);
}

#[test]
fn a_computer_is_the_same_in_any_case_and_with_spaces_round_it() {
    let machine = "close-one-case";
    let run = standing(machine, 43_011, 5173, true);
    assert_eq!(lines(" Close-One-CASE ", &[]).len(), 1);
    assert!(stop_one(" CLOSE-ONE-case", 43_011, &[]).is_some());
    assert!(run.stopped());
    let_go(machine);
}

#[test]
fn the_lines_go_by_the_port_there_and_tell_how_each_stands_and_which_are_written() {
    let machine = "close-one-lines";
    standing(machine, 43_021, 9000, true);
    standing(machine, 43_022, 3000, false);
    let failing = standing(machine, 43_023, 5173, true);
    failing.set(State::Failed("no route".to_string()));
    let kept_by_hand = standing(machine, 43_024, 4000, true);
    let file = [written(machine, 43_024, 4000, true), written("another-computer", 43_021, 9000, true)];

    let list = lines(machine, &file);
    let seen: Vec<(u16, u16, bool)> = list.iter().map(|line| (line.remote, line.local, line.by_name)).collect();
    assert_eq!(
        seen,
        vec![(3000, 43_022, true), (4000, 43_024, true), (5173, 43_023, false), (9000, 43_021, false)],
        "lowest port there first; one that came from the file is saved, and so is one that was made on demand and has been written since; a line for another computer saves nothing here"
    );
    assert_eq!(list[2].state, State::Failed("no route".to_string()), "how it stands is the forward's own");
    assert!(!kept_by_hand.stopped());

    let to_keep: Vec<u16> = to_keep(machine, &file).iter().map(|line| line.local).collect();
    assert_eq!(to_keep, vec![43_023, 43_021], "only what was made on demand and is not written can be kept");
    let_go(machine);
}

#[test]
fn a_forward_that_was_ended_is_not_listed() {
    let machine = "close-one-ended";
    let run = standing(machine, 43_031, 8080, true);
    run.end();
    assert!(lines(machine, &[]).is_empty());
    assert!(to_keep(machine, &[]).is_empty());
    assert!(stop_one(machine, 43_031, &[]).is_none());
    let_go(machine);
}

#[test]
fn closing_all_ends_each_forward_of_the_computer_and_says_which_were_written() {
    let (here, there) = ("close-one-every", "close-one-other");
    let first = standing(here, 43_041, 8080, false);
    let second = standing(here, 43_042, 8081, true);
    let elsewhere = standing(there, 43_043, 8082, true);

    let closed_now = stop_each(here, &[]);
    assert_eq!(closed_now.len(), 2);
    assert_eq!(closed_now.iter().filter(|line| line.by_name).count(), 1, "one of the two is from the file");
    assert!(first.stopped() && second.stopped());
    assert!(!elsewhere.stopped(), "another computer's forward stands");
    assert!(lines(here, &[]).is_empty());
    assert!(stop_each(here, &[]).is_empty(), "nothing is left to close");
    let_go(here);
    let_go(there);
}

#[test]
fn only_a_forward_that_is_written_is_held_closed() {
    let machine = "close-one-held";
    standing(machine, 43_051, 8080, false);
    standing(machine, 43_052, 8081, true);
    stop_one(machine, 43_051, &[written(machine, 43_051, 8080, true)]);
    stop_one(machine, 43_052, &[]);
    assert!(is_closed(machine, 43_051), "a forward that the file writes returns at the next start, so it is held until then");
    assert!(!is_closed(machine, 43_052), "one that was made on demand is made again when it is asked for, and is held by nothing");
    assert!(!is_closed("close-one-another", 43_051), "the hold is of the computer");
    let_go(machine);
}

#[test]
fn a_forward_made_on_demand_is_saved_only_while_the_file_has_it_on() {
    let machine = "close-one-written";
    let began_on_demand = standing(machine, 43_061, 8080, true);
    let on = [written(machine, 43_061, 8080, true)];
    sync_with("never-started", UNIT, &computer(machine), &on);
    assert!(!began_on_demand.stopped(), "the file names it on: it stays, and no second one is made beside it");
    let list = lines(machine, &on);
    assert_eq!(list.len(), 1);
    assert!(list[0].by_name, "and it comes back at the next start, which is what saved says");

    // A mapping that the file has off starts nothing at the next start: a forward made through it on demand (the tunnel of a page of the Browser) is not saved, and the sync leaves it standing.
    let off = [written(machine, 43_061, 8080, false)];
    sync_with("never-started", UNIT, &computer(machine), &off);
    assert!(!began_on_demand.stopped(), "a sync does not end a tunnel that the Browser asked for");
    assert!(!lines(machine, &off)[0].by_name);
    assert!(!is_closed(machine, 43_061));
    stop_one(machine, 43_061, &off);
    assert!(!is_closed(machine, 43_061), "closed, it is not held: nothing of the file would bring it back");
    let_go(machine);
}

/// A computer that is opened again, or any setting that is changed, syncs its forwards: a forward that was closed must not be made again by that, which is what the line in the settings promises.
#[test]
fn a_forward_by_name_that_was_closed_is_not_made_again_by_a_sync_until_it_is_turned_off_and_on() {
    let machine = "close-one-sync";
    let on = [written(machine, 43_071, 8080, true)];
    standing(machine, 43_071, 8080, false);
    assert!(stop_one(machine, 43_071, &on).is_some_and(|line| line.by_name));

    sync_with("never-started", UNIT, &computer(machine), &on);
    sync_with("never-started", UNIT, &computer(machine), &on);
    assert!(lines(machine, &on).is_empty(), "two syncs, and the forward the person closed is not made again");
    assert!(is_closed(machine, 43_071));

    let off = [written(machine, 43_071, 8080, false)];
    sync_with("never-started", UNIT, &computer(machine), &off);
    assert!(!is_closed(machine, 43_071), "turned off in the file, it is let go of");

    sync_with("never-started", UNIT, &computer(machine), &on);
    assert_eq!(lines(machine, &on).len(), 1, "turned on again, it is made");
    stop_machine(machine);
    let_go(machine);
}
