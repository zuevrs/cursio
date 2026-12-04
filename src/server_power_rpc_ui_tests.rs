//! The mode that omp's own protocol is started in is no power at the server's door either (fix187, t4, backlog b772). omp has `--mode rpc` and
//! `--mode rpc-ui` (`acp/omp_mode.rs`); `vendors/power_rpc_ui_tests.rs` says that the card reads the two lines alike, and this file asks the door that
//! reads them (`Server::check_power`, as `handle` does) with the requests that `agent start` and `tab new` send: a Manager started in either mode may
//! start a helper that asks no more, in either mode, and is refused one that asks for more, in either mode, in the cap's own words.
//!
//! Only `Server::check_power` is asked: it reads a request as `handle` does and makes no pane, so nothing here can open a terminal, and no real
//! agent can start. The panes are the server's test panes and what the Manager was started with is said by `set_test_words`, as in the other files.

use super::power_cap::set_test_words;
use super::*;

/// The Manager's pane. The number is unusual: a pane's number is the key of stores that every test of the binary shares (the other files of this
/// cap use 3010, 3030 to 3033 and 3050).
const MANAGER: u32 = 3070;

fn server_with(words: &[&str]) -> Arc<Server> {
    let server = Server::new_test_server();
    let _manager = server.add_test_pane(MANAGER, None, "claude", None);
    set_test_words(MANAGER, words);
    server
}

/// What `agent start` sends from a Manager's pane: a line and the Return that runs it, naming a pane that is there, so that it ends at the name
/// if the cap lets it through.
fn start(line: &str) -> Request {
    Request::Launch(Launch { cwd: None, name: Some(format!("pane-{MANAGER}")), input: Some(format!("{line}\r")), parent_pane: Some(MANAGER), idem: None, tab: false })
}

fn refusal(asked: &str) -> String {
    format!("refused: a helper does not get more power than its Manager: it asked {asked} and pane-{MANAGER} has less; ask the user to start it")
}

const FULL: &str = "for full access";
const EDITS: &str = "to change files without asking";

/// The two modes, each in both of the ways to say it.
const MODES: &[&str] = &["--mode rpc", "--mode=rpc", "--mode rpc-ui", "--mode=rpc-ui"];

#[test]
fn a_manager_in_either_mode_has_the_same_power_and_a_helper_in_either_mode_asks_for_the_same() {
    for manager_mode in MODES {
        let manager = format!("omp {manager_mode}");
        let words: Vec<&str> = manager.split_whitespace().collect();
        let server = server_with(&words);
        for helper_mode in MODES {
            // What asks for nothing is let through, whatever either mode is.
            assert_eq!(server.check_power(&start(&format!("omp {helper_mode}"))), Ok(()), "`{manager}` and a plain helper `omp {helper_mode}`");
            assert_eq!(server.check_power(&start(&format!("omp {helper_mode} --no-tools --no-extensions"))), Ok(()), "{manager}, a side `{helper_mode}`");
            // What asks for more is refused, with the same words, by the mode of neither.
            assert_eq!(
                server.check_power(&start(&format!("omp {helper_mode} --approval-mode write"))),
                Err(refusal(EDITS)),
                "`{manager}` and a helper `omp {helper_mode} --approval-mode write`"
            );
            assert_eq!(
                server.check_power(&start(&format!("omp {helper_mode} --auto-approve"))),
                Err(refusal(FULL)),
                "`{manager}` and a helper `omp {helper_mode} --auto-approve`"
            );
        }
    }
}

#[test]
fn a_manager_that_was_started_wide_in_either_mode_may_start_a_helper_that_is_as_wide_in_the_other() {
    for manager_mode in MODES {
        let manager = format!("omp {manager_mode} --auto-approve");
        let words: Vec<&str> = manager.split_whitespace().collect();
        let server = server_with(&words);
        for helper_mode in MODES {
            assert_eq!(server.check_power(&start(&format!("omp {helper_mode} --auto-approve"))), Ok(()), "`{manager}` and `omp {helper_mode} --auto-approve`");
            assert_eq!(server.check_power(&start(&format!("omp {helper_mode} --approval-mode write"))), Ok(()), "`{manager}` and the step between in `{helper_mode}`");
        }
    }
}
