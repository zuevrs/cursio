//! The status command of an agent that ends 0 whether the person is signed in or not (Cursor Agent's `status`, Devin's `auth status`) is read by its WORDS
//! (`first_hour::Reads`): what the card says how to read, what a command that ended 1 says (nothing), and that a stand-in program asked the way the page asks says what
//! its text says. The stand-ins are shell scripts of the test's own, never an agent.

use super::*;
use crate::vendors::first_hour::Reads;
use crate::vendors::VendorId;

fn ended(code: Option<i32>) -> Ran {
    Ran::Ended { code, first_line: String::new() }
}

#[test]
fn a_status_that_ends_0_either_way_is_read_by_its_words_and_by_nothing_else() {
    let cursor = check_of(Agent::from(VendorId::Cursor));
    let (none_set, none_there) = (|_: &str| false, |_: &str| false);
    let said = |code: Option<i32>, words: &'static str| signed_in_said(&cursor, &none_set, &none_there, Some((&ended(code), words)));
    assert_eq!(said(Some(0), "\u{2713} Logged in as you@example.com\n"), Some(true));
    // The exit code of this command is 0 for a person who is not signed in, so it can say nothing by itself.
    assert_eq!(said(Some(0), "Not logged in\n"), Some(false));
    assert_eq!(said(Some(0), "{\"isAuthenticated\":false}"), Some(false));
    // Words that the reader does not know say nothing, and so does a command that did not end 0 (a crash that printed the usual words) or ran out of time.
    assert_eq!(said(Some(0), "Status OK\n"), None);
    assert_eq!(said(Some(1), "Logged in as you@example.com\n"), None);
    assert_eq!(said(Some(2), "Not logged in\n"), None);
    assert_eq!(said(None, "Logged in\n"), None);
    assert_eq!(signed_in_said(&cursor, &none_set, &none_there, Some((&Ran::TimedOut, "Logged in"))), None);
    assert_eq!(signed_in_said(&cursor, &none_set, &none_there, Some((&Ran::Failed, ""))), None);
    assert_eq!(signed_in_said(&cursor, &none_set, &none_there, None), None);
    // The key in the environment is a way to be signed in whatever the words say, as it is for every card.
    assert_eq!(signed_in_said(&cursor, &|name| name == "CURSOR_API_KEY", &none_there, Some((&ended(Some(0)), "Not logged in"))), Some(true));

    let devin = check_of(Agent::from(VendorId::Devin));
    let devin_said = |words: &'static str| signed_in_said(&devin, &none_set, &none_there, Some((&ended(Some(0)), words)));
    assert_eq!(devin_said("Logged in (via Devin)\n"), Some(true));
    assert_eq!(devin_said("Auth mode: SSO (issuer: https://sso.example.com)\nStatus: not logged in ()\n"), Some(false));
    assert_eq!(devin_said("devin 3000.14.30821\n"), None);
    assert_eq!(signed_in_said(&devin, &none_set, &|file| file == ".local/share/devin/credentials.toml", Some((&ended(Some(0)), "Not logged in"))), Some(true), "its file wins as it does for every card");
}

#[test]
fn a_card_that_names_no_words_is_read_by_the_exit_code_as_it_always_was() {
    for card in [VendorId::Claude, VendorId::Codex] {
        let check = check_of(Agent::from(card));
        assert_eq!(check.reads, Reads::ExitCode, "{card:?}: its command ends 1 when nobody is signed in");
        let (none_set, none_there) = (|_: &str| false, |_: &str| false);
        for (ran, says) in [(ended(Some(0)), Some(true)), (ended(Some(1)), Some(false)), (ended(Some(2)), None), (Ran::TimedOut, None)] {
            // Whatever it printed, the words are not looked at.
            assert_eq!(signed_in_said(&check, &none_set, &none_there, Some((&ran, "Not logged in"))), says, "{card:?} {ran:?}");
            assert_eq!(signed_in_said(&check, &none_set, &none_there, Some((&ran, "Logged in"))), signed_in_from(&check, &none_set, &none_there, Some(&ran)), "{card:?} {ran:?}");
        }
    }
    // A reader of words belongs to a card that has a command to read.
    for card in VendorId::ALL {
        let check = check_of(Agent::from(card));
        assert!(check.reads == Reads::ExitCode || check.command.is_some(), "{card:?} names a reader of words and no command that says them");
    }
}

#[cfg(unix)]
mod asked {
    use super::*;

    /// A program of the test's own that answers `status` with `words` and ends with `code`, and that leaves a mark where it is when it is run.
    fn program(dir: &Path, words: &str, code: i32) -> PathBuf {
        let mark = dir.join("was-run");
        stand_in(dir, "agent", &format!("case \"$1\" in\nstatus) : > '{}'; printf '%s\\n' '{words}'; exit {code};;\n--version) echo 'agent 1.2.3'; exit 0;;\nesac\nexit 3", mark.display()))
    }

    fn check_for_the_stand_in(files: &'static [&'static str]) -> Check {
        Check { files, vars: &[], command: Some(&["status"]), reads: Reads::Cursor }
    }

    #[test]
    fn a_stand_in_asked_its_status_says_what_its_words_say() {
        let dir = temp("status-words");
        for (words, code, says) in [
            ("\u{2713} Logged in as you@example.com", 0, Some(true)),
            ("Not logged in", 0, Some(false)),
            // Not a word it knows, and a command that failed.
            ("Status OK", 0, None),
            ("Logged in as you@example.com", 1, None),
        ] {
            let program = program(&dir, words, code);
            assert_eq!(ask_signed_in(&check_for_the_stand_in(&[]), &program, Some(&dir)), says, "{words:?} {code}");
            assert!(dir.join("was-run").exists(), "the status command was asked");
            let _ = std::fs::remove_file(dir.join("was-run"));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_is_there_says_signed_in_and_the_program_is_not_run() {
        let dir = temp("status-file");
        let program = program(&dir, "Not logged in", 0);
        std::fs::create_dir_all(dir.join(".agent")).unwrap();
        std::fs::write(dir.join(".agent/session"), "{\"a\":1}").unwrap();
        assert_eq!(ask_signed_in(&check_for_the_stand_in(&[".agent/session"]), &program, Some(&dir)), Some(true));
        assert!(!dir.join("was-run").exists(), "nothing is asked of a program for what a file already says");
        // A file that is not there says nothing, and the program is asked.
        assert_eq!(ask_signed_in(&check_for_the_stand_in(&[".agent/other"]), &program, Some(&dir)), Some(false));
        assert!(dir.join("was-run").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_card_with_no_command_asks_no_program_and_says_nothing_it_cannot_know() {
        let dir = temp("status-none");
        let program = program(&dir, "Logged in as you@example.com", 0);
        let check = Check { files: &[".agent/session"], vars: &[], command: None, reads: Reads::ExitCode };
        assert_eq!(ask_signed_in(&check, &program, Some(&dir)), None, "no file, no variable and no command: nothing says");
        assert!(!dir.join("was-run").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_first_screen_probe_of_cursor_agent_and_devin_asks_their_status_and_reads_its_words() {
        for (card, words, says) in [
            (VendorId::Cursor, "Not logged in", Some(false)),
            (VendorId::Cursor, "\u{2713} Logged in as you@example.com", Some(true)),
            (VendorId::Devin, "Not logged in", Some(false)),
            (VendorId::Devin, "Logged in (via Devin)", Some(true)),
        ] {
            // No key in the environment of the test that would say yes before the command is asked.
            if check_of(Agent::from(card)).vars.iter().any(|name| std::env::var_os(name).is_some()) {
                continue;
            }
            // A home with no file of theirs in it.
            let dir = temp("status-probe");
            let program = stand_in(
                &dir,
                "agent",
                &format!("case \"$1\" in\n--version) echo 'agent 1.2.3'; exit 0;;\nstatus) printf '%s\\n' '{words}'; exit 0;;\nauth) printf '%s\\n' '{words}'; exit 0;;\nesac\nexit 3"),
            );
            assert_eq!(
                probe(Agent::from(card), &program, Some(&dir)),
                Probe::Answered { version: Some("agent 1.2.3".to_string()), signed_in: says },
                "{card:?} {words:?}"
            );
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
