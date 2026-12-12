//! What picking a row of the lists of port forwards does (`closing`, `keeping`, `closing_all`): the forward that is open on that port is closed, or written in the settings as a forward of the
//! Computer. The forwards are stand-ins that nothing supervises (`forward::StandIn`): no ssh runs and no port is taken.

use super::*;
use crate::config::ForwardConfig;
use crate::forward::StandIn;

fn written(machine: &str, local: u16, remote: u16) -> ForwardConfig {
    ForwardConfig { name: format!("{machine}:{local}"), machine: machine.to_string(), local, remote, label: None, on: true }
}

#[test]
fn keeping_an_automatic_forward_writes_it_as_a_forward_of_the_computer() {
    let machine = "keep-one";
    let _open = StandIn::open(machine, 44_001, 8080, true);
    let (pick, said) = keeping(machine, 44_001, &[]).expect("a forward that was made on demand can be kept");
    assert_eq!(pick, Pick::AddForward { machine: machine.to_string(), local: 44_001, remote: 8080, label: None });
    assert!(said.contains("44001") && said.contains("8080"), "what is said names the two ports: {said:?}");
}

#[test]
fn a_forward_that_is_written_already_is_not_written_again() {
    let machine = "keep-two";
    let _open = StandIn::open(machine, 44_011, 8080, false);
    let file = [written(machine, 44_011, 8080)];
    assert!(keeping(machine, 44_011, &file).is_err(), "it is not among those that can be kept");
    assert!(keeping(machine, 44_099, &file).is_err(), "nor is a port that is not open");
}

#[test]
fn a_port_that_another_forward_has_is_not_taken_over() {
    let machine = "keep-three";
    let _open = StandIn::open(machine, 44_021, 8080, true);
    // The file has the port for another computer's forward: written beside it, the two would fight for the port at the next start.
    let file = [written("another-computer", 44_021, 3000)];
    let why = keeping(machine, 44_021, &file).expect_err("a port that is another forward's is not written again");
    assert!(why.contains("another-computer"), "it says whose it is: {why:?}");
}

#[test]
fn closing_a_forward_ends_that_one_and_says_whether_it_comes_back() {
    let machine = "close-two";
    let _saved = StandIn::open(machine, 44_031, 8080, false);
    let _asked = StandIn::open(machine, 44_032, 8081, true);
    let _other = StandIn::open(machine, 44_033, 8082, true);

    let on_demand = closing(machine, 44_032, &[]);
    assert!(on_demand.contains("44032"), "what is said names the forward: {on_demand:?}");
    let from_the_file = closing(machine, 44_031, &[written(machine, 44_031, 8080)]);
    assert!(from_the_file.contains("44031"));
    assert_ne!(on_demand.replace("44032", "").replace("8081", ""), from_the_file.replace("44031", "").replace("8080", ""), "a forward that comes back says so, and one that does not says nothing of it");
    assert!(forward::is_closed(machine, 44_031), "the one that comes back is held until then");
    assert!(!forward::is_closed(machine, 44_032));
    let gone = closing(machine, 44_032, &[]);
    assert!(!gone.contains("44032"), "a second close finds nothing to close: {gone:?}");
    let remaining: Vec<u16> = forward::lines(machine, &[]).iter().map(|line| line.local).collect();
    assert_eq!(remaining, vec![44_033], "only the two that were asked for were closed");
}

#[test]
fn closing_all_ends_every_forward_of_the_computer_and_says_so_when_there_is_none() {
    let machine = "close-three";
    let none = closing_all(machine, &[]);
    let (_first, _second) = (StandIn::open(machine, 44_041, 8080, false), StandIn::open(machine, 44_042, 8081, true));
    let all = closing_all(machine, &[written(machine, 44_041, 8080)]);
    assert!(forward::lines(machine, &[]).is_empty());
    assert_ne!(none, all, "nothing to close is not told as a close");
    let again = closing_all(machine, &[]);
    assert_eq!(again, none, "with nothing open it says so again");
}
