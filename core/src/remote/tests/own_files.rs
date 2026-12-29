//! What a person is told to do about a file of ssh's own that others can reach (b5383): `chmod 600` is a command of a Unix, where a file has a mode. The ssh of Windows says the same
//! complaint of a file that has an owner and an access list, and `chmod` is nothing there: it is the list that is told.

use super::*;

const HOST: &str = "me@devbox.example.com";

/// What OpenSSH of Windows says of its config file and of a private key that others can reach (the backslashes of a path are twice in its own lines).
const OF_THE_CONFIG: &str = r"Bad owner or permissions on C:\\Users\\me/.ssh/config";
const OF_THE_KEY: &str = "Load key \"C:\\\\Users\\\\me\\\\.ssh\\\\id_ed25519\": bad permissions";

#[test]
fn a_file_of_ssh_that_others_can_reach_is_mended_by_its_mode_on_a_unix_and_by_its_access_list_on_windows() {
    for said in [OF_THE_CONFIG, OF_THE_KEY] {
        let unix = advice(said, HOST, false).expect("words for what to do");
        let windows = advice(said, HOST, true).expect("words for what to do");
        assert!(unix.contains("chmod 600") && !unix.contains("icacls"), "a Unix has a mode: {unix}");
        assert!(windows.contains("icacls") && !windows.contains("chmod"), "Windows has no `chmod`, it has an access list: {windows}");
        for told in [&unix, &windows] {
            assert!(told.contains(HOST), "the Computer is named: {told}");
        }
        // The command that is told is whole: what it is given (the file, the account) is said in words, so that a person fills it in.
        assert!(windows.contains("/inheritance:r") && windows.contains("/grant:r") && windows.contains("YOU") && windows.contains("FILE"), "{windows}");
    }
    // The words of a Unix are what they always were.
    assert_eq!(
        advice(OF_THE_CONFIG, HOST, false).as_deref(),
        Some(
            "me@devbox.example.com cannot be reached, because ssh does not trust a file of its settings that it names above: its owner or its permissions are wrong. \
             `chmod 600` the file, and keep it yours alone."
        )
    );
    assert!(advice(OF_THE_KEY, HOST, false).is_some_and(|told| told.contains("or can be read only by someone else (`chmod 600` it). Use the other file of the pair")));
}

#[test]
fn what_a_person_is_told_of_a_file_of_ssh_is_in_the_words_of_the_system_it_runs_on() {
    for said in [OF_THE_CONFIG, OF_THE_KEY] {
        let told = explain(said, HOST);
        assert_eq!(told.contains("icacls"), cfg!(windows), "{told}");
        assert_eq!(told.contains("chmod"), !cfg!(windows), "{told}");
    }
}
