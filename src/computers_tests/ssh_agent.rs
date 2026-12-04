//! The choice of an agent (`ssh_agent`, his A1065, b3513) reaches the ssh that Cursio starts for a computer: a stand-in ssh says the `SSH_AUTH_SOCK` that it was started with. Nothing real is started and no agent is asked.
#![cfg(unix)]

use super::{Stand, computer};
use crate::ssh_agent::Choice;
use crate::testkit::ssh_agent::{choice_in_test, say_mac_in_test};

#[test]
fn the_ssh_that_is_started_for_a_computer_has_the_agent_that_the_choice_names() {
    let stand = Stand::new("agent-choice");
    let ssh = stand.ssh_looked_at("ssh", "printf '%s' \"$SSH_AUTH_SOCK\"");
    let said = |choice: Choice, custom: &str| {
        let _chosen = choice_in_test(choice, custom);
        crate::remote::exec_with(&ssh, &computer(None), &[], false).expect("the stand-in ran").stdout
    };
    let own = std::env::var("SSH_AUTH_SOCK").unwrap_or_default();
    assert_eq!(said(Choice::System, "/run/ignored/agent.sock"), own, "the system's: the environment as it came, whatever a path says");
    assert_eq!(said(Choice::Custom, "  /run/me/agent.sock "), "/run/me/agent.sock", "the typed socket, without the spaces round it");
    assert_eq!(said(Choice::Custom, ""), own, "with no path typed the environment stays");
    say_mac_in_test(Some("/private/tmp/launch/Listeners"));
    let mac = said(Choice::Mac, "/run/ignored/agent.sock");
    assert_eq!(mac, if cfg!(target_os = "macos") { "/private/tmp/launch/Listeners".to_string() } else { own.clone() }, "the Mac's agent, on a Mac");
    say_mac_in_test(None);
    assert_eq!(said(Choice::Mac, ""), own, "a Mac with no agent to give leaves the environment as it came");
}
