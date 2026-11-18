//! The line that logs in to a Computer once by hand, which the Computers page types into a Terminal tab for a login that Cursio's own ssh cannot make because it
//! never asks (`BatchMode`): a password, the passphrase of a key, a yes to a host's key that was never trusted. Nothing runs here: the line is text, and so is the
//! word that says which of the failures are mended that way.

use super::computer;
use crate::config::MachineConfig;
use crate::remote::{self, Needs};

fn at(host: &str, ssh_args: &[&str]) -> MachineConfig {
    MachineConfig { host: host.into(), ssh_args: ssh_args.iter().map(|arg| arg.to_string()).collect(), ..computer(None) }
}

#[test]
fn the_line_is_ssh_the_options_of_the_computer_and_its_place_and_none_of_what_a_connection_that_nobody_is_at_adds() {
    assert_eq!(remote::setup_line(&at("me@denied", &[])).as_deref(), Some("ssh me@denied"));
    assert_eq!(
        remote::setup_line(&at("me@denied", &["-p", "2222", "-o", "ProxyJump=bastion"])).as_deref(),
        Some("ssh -p 2222 -o ProxyJump=bastion me@denied"),
        "the options of the computer come first, as they do for the connection of Cursio"
    );
    let line = remote::setup_line(&at("me@denied", &["-p", "2222"])).unwrap();
    for added in ["BatchMode", "ConnectTimeout", "ServerAlive", "LogLevel", "-T", "--", "stdio", "cursio"] {
        assert!(!line.contains(added), "{added} is for a connection that nobody is at, and the line is for a person: {line}");
    }
}

#[test]
fn a_word_that_a_shell_would_read_is_put_in_quotes_and_one_that_it_would_not_is_left_as_it_is() {
    let line = remote::setup_line(&at("me@denied", &["-i", "~/.ssh/work key", "-o", "ProxyCommand=nc %h %p", "-J", "it's@jump", "-o", "=odd", "-o", ""])).unwrap();
    assert_eq!(line, r#"ssh -i '~/.ssh/work key' -o 'ProxyCommand=nc %h %p' -J 'it'\''s@jump' -o '=odd' -o '' me@denied"#);
    // The marks that no shell reads stay as they are, so that the line reads as a person would have typed it.
    assert_eq!(remote::setup_line(&at("dev.example.com", &["-p", "2222", "-l", "me_2", "-o", "Port=22"])).as_deref(), Some("ssh -p 2222 -l me_2 -o Port=22 dev.example.com"));
}

#[test]
fn a_place_that_ssh_would_read_as_an_option_or_that_has_a_space_in_it_has_no_line() {
    for host in ["-oProxyCommand=x", "me@a b", "", "me@a\nb"] {
        assert_eq!(remote::setup_line(&at(host, &[])), None, "{host:?}");
    }
}

#[test]
fn only_a_login_that_is_asked_for_by_hand_is_set_up_in_a_terminal() {
    // What ssh asks a person: a password or the passphrase of a key (a login that is refused), a yes to a host's key that was never trusted.
    assert!(Needs::Login.asks_by_hand());
    assert!(Needs::HostKey { changed: false }.asks_by_hand());
    // A key that changed is looked into first, and the others are not about the login at all.
    for other in [Needs::HostKey { changed: true }, Needs::Cursio, Needs::Build] {
        assert!(!other.asks_by_hand(), "{other:?}");
    }
    // The failures as ssh words them are told apart in the same way.
    for (said, by_hand) in [
        ("me@h: Permission denied (publickey,password).", true),
        ("Host key verification failed.", true),
        ("@@@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @@@\nHost key verification failed.", false),
        ("ssh: connect to host h port 22: Operation timed out", false),
        ("sh: 1: exec: cursio: not found", false),
    ] {
        assert_eq!(remote::needs_of(said).is_some_and(Needs::asks_by_hand), by_hand, "{said}");
    }
}
