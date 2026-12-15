//! What git and ssh print (`LC_ALL=C`) when a push, a pull or a fetch could not make its connection, and what is NOT that. A person on a network that shuts the port of ssh reads
//! `ssh: connect to host ... Operation timed out`; it is the network, and the sentence for it says what to do. A server that answered badly, a certificate that was not accepted
//! and the person's own words (a branch, a commit subject) are not a network that is down, and are never said as one.

use super::super::{Error, known};
use super::git_could_not_connect;

#[test]
fn a_connection_that_ssh_or_https_could_not_make_is_said_as_the_network_whatever_the_wording_of_the_system() {
    let down = [
        (
            "ssh timed out, as macOS words it",
            "ssh: connect to host github.com port 22: Operation timed out\nfatal: Could not read from remote repository.\n\nPlease make sure you have the correct access rights\nand the repository exists.",
        ),
        ("ssh timed out, as Linux words it", "ssh: connect to host github.com port 22: Connection timed out\nfatal: Could not read from remote repository."),
        ("ssh refused", "ssh: connect to host git.example port 22: Connection refused\nfatal: Could not read from remote repository."),
        ("ssh with no route", "ssh: connect to host 10.0.0.9 port 22: No route to host\nfatal: Could not read from remote repository."),
        ("ssh behind a line of progress", "Pushing to git.example:x/y.git\nssh: connect to host git.example port 22: Operation timed out\nfatal: Could not read from remote repository."),
        ("https refused", "fatal: unable to access 'https://git.example/x/y.git/': Failed to connect to git.example port 443 after 7 ms: Connection refused"),
        ("https timed out", "fatal: unable to access 'https://git.example/x/y.git/': Operation timed out after 30001 milliseconds with 0 bytes received"),
        ("https reset", "fatal: unable to access 'https://git.example/x/y.git/': Recv failure: Connection reset by peer"),
        ("https with an empty reply", "fatal: unable to access 'https://git.example/x/y.git/': Empty reply from server"),
    ];
    for (label, said) in down {
        assert!(git_could_not_connect(said), "{label}");
        assert!(matches!(known(said, Some(128)), Some(Error::Offline { .. })), "{label}: said as a network that is down");
    }
}

#[test]
fn a_server_that_answered_badly_and_the_words_of_a_person_are_not_a_network_that_is_down() {
    let not_down = [
        ("a server that answered 503", "fatal: unable to access 'https://git.example/x/y.git/': The requested URL returned error: 503"),
        ("a certificate that was not accepted", "fatal: unable to access 'https://git.example/x/y.git/': SSL certificate problem: certificate has expired"),
        ("a repository that is not there", "remote: Repository not found.\nfatal: repository 'https://git.example/x/y.git/' not found"),
        ("a key that was refused", "git@git.example: Permission denied (publickey).\nfatal: Could not read from remote repository."),
        ("a branch that is named as a refusal", "error: src refspec connection refused does not match any\nerror: failed to push some refs to 'git.example:x/y.git'"),
        ("a line that the far end sent", "remote: ssh: connect to host mirror port 22: Connection refused\nremote: fatal: the mirror is down"),
        ("a commit subject", "[main 1a2b3c4] fix: connection refused after a timeout in the cache\n 1 file changed, 2 insertions(+)"),
    ];
    for (label, said) in not_down {
        assert!(!git_could_not_connect(said), "{label}");
        assert!(!matches!(known(said, Some(1)), Some(Error::Offline { .. })), "{label}: not said as a network that is down");
    }
}
