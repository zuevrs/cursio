//! What a person is told when a git of a plugin failed (`failure_line`): the cause, and not the trailer that git ends a failure of its transport with.

use super::*;

/// How git ends a failure of ssh, after the line that says what went wrong.
const TRAILER: &str = "fatal: Could not read from remote repository.\n\nPlease make sure you have the correct access rights\nand the repository exists.\n";

#[test]
fn a_failure_over_ssh_says_its_cause_and_not_the_trailer_that_git_ends_it_with() {
    for (cause, label) in [
        ("git@github.com: Permission denied (publickey).", "a key that was refused"),
        ("ssh: connect to host github.com port 22: Operation timed out", "a network that did not answer"),
        ("ssh: Could not resolve hostname github.com: nodename nor servname provided, or not known", "a name that did not resolve"),
    ] {
        assert_eq!(failure_line(&format!("{cause}\n{TRAILER}"), ""), cause, "{label}");
    }
    // The trailer with no cause before it is all there is to say, and its first line is the one that says something.
    assert_eq!(failure_line(TRAILER, ""), "fatal: Could not read from remote repository.");
}

#[test]
fn any_other_failure_is_still_its_last_line_and_a_failure_that_said_nothing_says_that() {
    let https = "fatal: unable to access 'https://example.com/p.git/': Could not resolve host: example.com";
    assert_eq!(failure_line(&format!("Cloning into 'x'...\n{https}\n"), ""), https);
    let missing = "fatal: repository 'https://example.com/p.git/' not found";
    assert_eq!(failure_line(&format!("remote: Repository not found.\n{missing}\n"), ""), missing);
    assert_eq!(failure_line("\n  \n", "only on the other stream\n"), "only on the other stream");
    assert_eq!(failure_line("", ""), "git command failed");
}
