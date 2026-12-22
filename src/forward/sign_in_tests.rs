//! The end of a sign-in that was begun for ONE forward. A forward that was refused a login waits for a person (`State::Failed`), and the Browser and the Computers page offer a sign-in beside it; when the
//! command of that sign-in ends, only that forward is asked to try now, and only if it is still the one that the sign-in was for: the same two ports, the same host, and still waiting for a login. The
//! forwards here are stand-ins put into the list by hand under names of the test's own, with nobody to supervise them: no ssh runs and no port is taken, and a bell that was rung is seen in
//! `was_asked_to_try_again`.

use super::*;

const SAID: &str = "me@one.example.org: Permission denied (publickey).";

fn computer(name: &str, host: &str, options: &[&str]) -> MachineConfig {
    MachineConfig { name: name.to_string(), host: host.to_string(), command: None, ssh_args: options.iter().map(|option| option.to_string()).collect(), watch: false }
}

fn refused() -> State {
    State::Failed(SAID.to_string())
}

#[test]
fn a_forward_asks_for_a_sign_in_only_when_it_gave_up_for_a_login_that_a_person_makes() {
    for said in [SAID, "Host key verification failed.", "me@one.example.org: Permission denied (publickey).\n\nAdd your key to me@one.example.org so that it can be used."] {
        assert!(State::Failed(said.to_string()).asks_a_login(), "{said}");
    }
    // A key that changed is looked into first (a yes typed in a terminal would trust the new one), and a port here that is taken is not a login: a sign-in mends neither.
    for said in ["@@@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @@@\nHost key verification failed.", "bind [127.0.0.1]:43901: Address already in use", ""] {
        assert!(!State::Failed(said.to_string()).asks_a_login(), "{said}");
    }
    // What is being made, what waits out a pause and asks again by itself (even with the same words), what is up and what ended is not waiting for a person.
    for state in [State::Starting, State::Listening, State::Lost(SAID.to_string()), State::Ended] {
        assert!(!state.asks_a_login(), "{state:?}");
    }
}

#[test]
fn the_end_of_a_sign_in_asks_the_forward_it_was_for_and_no_other_forward_of_any_computer() {
    let name = "sign-in-one";
    let held = computer(name, "me@one.example.org", &[]);
    let _target = StandIn::made_for(&held, 43_911, 3000, true, refused());
    let _sibling = StandIn::made_for(&held, 43_912, 8080, true, refused());
    let _up = StandIn::made_for(&held, 43_913, 5173, true, State::Listening);
    let _namesake = StandIn::made_for(&computer("sign-in-one-other", "me@one.example.org", &[]), 43_911, 3000, true, refused());

    assert!(retry_after_sign_in(&held, 43_911, 3000), "the forward that the sign-in was for is asked");
    assert!(was_asked_to_try_again(name, 43_911));
    assert!(!was_asked_to_try_again(name, 43_912), "another forward of the same computer that also waits for a login is not the one that the sign-in was for");
    assert!(!was_asked_to_try_again(name, 43_913), "and one that is up is not touched");
    assert!(!was_asked_to_try_again("sign-in-one-other", 43_911), "nor is the forward of another computer that has the same ports");
}

#[test]
fn the_same_host_written_another_way_is_where_the_sign_in_went() {
    let name = "sign-in-spelled";
    let _target = StandIn::made_for(&computer(name, "me@one.example.org", &[]), 43_921, 3000, true, refused());
    // The spaces round the address, another program, a key, a jump host and the watch are not what a forward goes by (`Destination`).
    let spelled = MachineConfig { command: Some("/opt/cursio".to_string()), watch: true, ..computer(name, " me@one.example.org ", &["-i", "key", "-J", "jump"]) };
    assert!(retry_after_sign_in(&spelled, 43_921, 3000));
    assert!(was_asked_to_try_again(name, 43_921));
}

#[test]
fn a_name_that_has_another_host_or_port_now_is_not_where_the_sign_in_went_and_rings_nothing() {
    let name = "sign-in-moved";
    let _target = StandIn::made_for(&computer(name, "me@one.example.org", &[]), 43_931, 3000, true, refused());
    assert!(!retry_after_sign_in(&computer(name, "me@two.example.org", &[]), 43_931, 3000), "another host has the name now");
    assert!(!retry_after_sign_in(&computer(name, "me@one.example.org", &["-p", "2222"]), 43_931, 3000), "the same host at another port is another computer");
    assert!(!was_asked_to_try_again(name, 43_931), "no bell is left set for the next pause of that forward to find");
}

#[test]
fn a_forward_that_is_not_what_the_sign_in_was_for_any_more_rings_nothing() {
    let name = "sign-in-stale";
    let held = computer(name, "me@one.example.org", &[]);
    // The same port here that goes to another port there now.
    let _again = StandIn::made_for(&held, 43_941, 9000, true, refused());
    assert!(!retry_after_sign_in(&held, 43_941, 3000));
    assert!(!was_asked_to_try_again(name, 43_941));
    // No forward of that port at all: it was closed, or never was.
    assert!(!retry_after_sign_in(&held, 43_942, 3000));
    assert!(!retry_after_sign_in(&computer("sign-in-nobody", "me@one.example.org", &[]), 43_941, 9000), "nor does a name that has no forward ask the forward of another");
    assert!(!was_asked_to_try_again(name, 43_941));
}

#[test]
fn a_forward_that_went_on_by_itself_or_waits_for_something_else_is_not_rung() {
    let name = "sign-in-went-on";
    let held = computer(name, "me@one.example.org", &[]);
    let _starting = StandIn::made_for(&held, 43_951, 3000, true, State::Starting);
    let _listening = StandIn::made_for(&held, 43_952, 3001, true, State::Listening);
    let _lost = StandIn::made_for(&held, 43_953, 3002, true, State::Lost(SAID.to_string()));
    let _taken = StandIn::made_for(&held, 43_954, 3003, true, State::Failed("Port 43954 could not be listened on.".to_string()));
    let _changed = StandIn::made_for(&held, 43_955, 3004, true, State::Failed("@@@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @@@".to_string()));
    for (local, remote) in [(43_951, 3000), (43_952, 3001), (43_953, 3002), (43_954, 3003), (43_955, 3004)] {
        assert!(!retry_after_sign_in(&held, local, remote), "{local}");
        assert!(!was_asked_to_try_again(name, local), "a bell rung at a forward that is not waiting for a login would be left set, and would cut a pause short later: {local}");
    }
}

#[test]
fn a_forward_that_was_closed_while_the_person_signed_in_is_not_made_again_by_the_end() {
    let name = "sign-in-closed";
    let held = computer(name, "me@one.example.org", &[]);
    let _target = StandIn::made_for(&held, 43_961, 3000, true, refused());
    assert!(stop_one(name, 43_961, &[]).is_some(), "the person closed it in the meantime");
    assert!(!retry_after_sign_in(&held, 43_961, 3000));
    assert!(!was_asked_to_try_again(name, 43_961));
}
