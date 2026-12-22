//! Which host a forward goes to. A forward is made for the host and the port that its computer had when it was made (`Destination`), and a name that the file gives to another host or port since is not
//! that computer: what was made for the old one is ended by the next look at the name, whether the forward came from the file or was made on demand for the Browser, and what was made for the same
//! host and port is left as it is. The forwards here are stand-ins put into the list by hand, with nobody to supervise them, under names of the test's own: no ssh runs, no port is taken, and the
//! one sync that has a forward to make is given no thread to make it with.

use super::*;

fn computer(name: &str, host: &str, options: &[&str]) -> MachineConfig {
    MachineConfig { name: name.to_string(), host: host.to_string(), command: None, ssh_args: options.iter().map(|option| option.to_string()).collect(), watch: false }
}

/// The ports here of the forwards of `machine` that are not ended, lowest first.
fn standing(machine: &str) -> Vec<u16> {
    let mut ports: Vec<u16> = runs()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .iter()
        .filter(|run| same(&run.machine, machine) && !run.stopped())
        .map(|run| run.local)
        .collect();
    ports.sort_unstable();
    ports
}

#[test]
fn a_name_that_has_another_host_or_port_now_ends_the_forwards_made_for_the_old_one_and_those_alone() {
    let (name, other) = ("destination-box", "destination-other");
    let held = computer(name, "me@one.example.org", &[]);
    let _up = StandIn::made_for(&held, 4901, 3000, true, State::Listening);
    let _cut = StandIn::made_for(&held, 4902, 8080, true, State::Lost("connection reset".into()));
    let _elsewhere = StandIn::made_for(&computer(other, "me@one.example.org", &[]), 4903, 3000, true, State::Listening);
    assert_eq!(standing(name), [4901, 4902]);

    // The same host written another way, with the program somewhere else, a key, a jump host and the watch on, is the computer that the forwards were made for.
    let mended = MachineConfig { command: Some("/opt/cursio".to_string()), watch: true, ..computer(name, " me@one.example.org ", &["-i", "key", "-J", "jump"]) };
    assert!(same_destination(&held, &mended));
    retire_previous(&mended);
    assert_eq!(standing(name), [4901, 4902], "nothing that goes to the same host and port is ended");

    // Another host has the name: both of its forwards, the one that is up and the one that waits out a pause, were made for the old one. A computer of another name at the old host is none of its business.
    let moved = computer(name, "me@two.example.org", &[]);
    assert!(!same_destination(&held, &moved));
    retire_previous(&moved);
    assert!(standing(name).is_empty(), "what went to the old host is ended");
    assert_eq!(standing(other), [4903], "and a forward of another name is not");

    // The same host at another port is another computer too; the port that is written one way or the other is the same port, and a computer with none of its own is at the port that ssh has.
    let _second = StandIn::made_for(&computer(name, "me@two.example.org", &["-p", "2222"]), 4904, 3000, true, State::Listening);
    retire_previous(&computer(name, "me@two.example.org", &["-p2222"]));
    assert_eq!(standing(name), [4904], "the port written as one word is the same port");
    retire_previous(&moved);
    assert!(standing(name).is_empty(), "a host at its own port is not the host at another");
}

#[test]
fn a_forward_that_the_file_writes_is_not_kept_for_the_host_that_has_the_name_now_and_stays_for_the_same_one() {
    let name = "destination-written";
    let held = computer(name, "me@one.example.org", &[]);
    let _saved = StandIn::made_for(&held, 4921, 3000, false, State::Listening);
    let wanted = ForwardConfig { name: format!("{name}:4921"), machine: name.to_string(), local: 4921, remote: 3000, label: None, on: true };
    {
        // The system has no thread to give, so that the forward that a sync makes for the new host is taken back at once and nothing is started.
        let _refused = crate::testkit::server::threads::refuse("forward");
        sync_with("stand-in-for-ssh", UNIT, &computer(name, "me@one.example.org", &["-i", "key"]), std::slice::from_ref(&wanted));
        assert_eq!(standing(name), [4921], "the same host: the line of the file that it was made for stands, and no second one is made beside it");
        sync_with("stand-in-for-ssh", UNIT, &computer(name, "me@two.example.org", &[]), std::slice::from_ref(&wanted));
    }
    assert!(standing(name).is_empty(), "another host: the same line of the file is not served by the forward that went to the old one");
}
