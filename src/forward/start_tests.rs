//! The thread that sees to a forward (`supervise_on_a_thread`): where it cannot be made, the forward is not left behind as one that is starting for ever.

use super::*;

/// A computer with a forward that is on, and a stand-in for the program that would make the tunnel: it is never started where the thread is refused.
fn computer(name: &str) -> MachineConfig {
    MachineConfig { name: name.into(), host: "me@devbox.example.com".into(), command: None, ssh_args: Vec::new(), watch: false }
}

#[test]
fn a_forward_whose_thread_cannot_be_made_is_not_left_starting_for_ever() {
    let name = "fwd-no-thread-sync";
    let wanted = ForwardConfig { name: format!("{name}:5001"), machine: name.into(), local: 5001, remote: 5001, label: None, on: true };
    {
        // The system has no thread to give.
        let _refused = crate::testkit::server::threads::refuse("forward");
        sync_with("stand-in-for-ssh", UNIT, &computer(name), &[wanted]);
    }
    assert_eq!(state(name, 5001), None, "a run that no thread sees to would say `Starting` for ever");
    assert_eq!(describe(name), "");
}

#[test]
fn a_port_that_is_opened_for_the_browser_is_not_left_starting_for_ever_when_its_thread_cannot_be_made() {
    let name = "fwd-no-thread-ensure";
    {
        let _refused = crate::testkit::server::threads::refuse("forward");
        let _ = ensure_remote_port_with("stand-in-for-ssh", UNIT, &computer(name), 5002, &[]);
    }
    assert!(active_for_machine(name).is_empty(), "nothing is at work for a forward that has no thread");
}
