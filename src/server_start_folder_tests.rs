//! A start by name in a folder that is not there is refused, and nothing is started (b436, `fix146`). `pty::spawn` leaves out a folder that is
//! no directory and starts the program where the server is. That is the way for a pane that a window brings back (its folder may be gone and
//! the pane must come all the same: `server_restart_tests.rs`), and the wrong one for a person's own word: `cursio spawn --cwd typo --run
//! 'make clean'` ran in whatever folder the server was in, and nothing said so. The doors that name a folder (`launch`: `spawn`, `agent start`, a
//! plugin's spawn, a helper that is brought back; `open_tab_with`: `tab new`) look at it first, and a tab looks at all its panes before the
//! first of them starts, so that a tab is never half made.
//!
//! The tests of `launch` are given the name of a pane that is there: a start that is not refused goes on to make a helper and ends on that name,
//! before a terminal is opened (`server_idem_pane_tests.rs`), so none of these opens one, before the mend or after it. A tab is given a starter
//! that opens nothing.

use super::*;
use crate::testkit::scratch::Scratch;

/// The pane whose name the starts are given, and the folder that is not there.
const NAMED: u32 = 4410;
const GONE: &str = "/nonexistent/cursio-b436/work";

fn start(cwd: Option<&str>) -> Launch {
    Launch { cwd: cwd.map(str::to_string), name: Some(format!("pane-{NAMED}")), input: Some("claude --print\r".into()), parent_pane: None, idem: None }
}

/// A server with the pane that the starts are named after (its keyboard is kept, so that no pane's input is closed while a test runs).
fn world() -> (Arc<Server>, mpsc::Receiver<Vec<u8>>) {
    let server = Server::new_test_server();
    let keyboard = server.add_test_pane(NAMED, None, "claude", None);
    (server, keyboard)
}

/// That a refusal is the words of the folder: what was asked, `is not a folder`, why, and nothing of the system's number.
fn says_folder(refused: &str, folder: &str) {
    assert!(refused.starts_with(&format!("{folder} is not a folder")), "the refusal names the folder first: {refused}");
    assert!(!refused.contains("os error") && !refused.contains("No such file") && !refused.ends_with('.'), "{refused}");
}

#[test]
fn a_start_in_a_folder_that_is_not_there_is_refused_in_the_words_of_the_folder() {
    let (server, _keyboard) = world();
    let refused = server.launch(start(Some(GONE))).unwrap_err();
    says_folder(&refused, GONE);
    assert!(refused.ends_with(": it is not there"), "and says why, as every failed folder does (`io_words`): {refused}");
}

#[test]
fn a_start_in_a_file_is_refused_and_so_is_a_path_that_runs_through_one() {
    let (server, _keyboard) = world();
    let scratch = Scratch::new("b436-file");
    let file = scratch.create().join("notes.txt");
    std::fs::write(&file, "a file").expect("a file");
    let file = file.to_string_lossy().into_owned();
    let refused = server.launch(start(Some(&file))).unwrap_err();
    says_folder(&refused, &file);
    let under = format!("{file}/inside");
    let refused = server.launch(start(Some(&under))).unwrap_err();
    says_folder(&refused, &under);
}

#[test]
fn a_folder_with_a_tilde_is_looked_for_in_the_home_of_this_computer_and_named_as_it_was_given() {
    let (server, _keyboard) = world();
    let asked = "~/cursio-b436-no-such-folder";
    let refused = server.launch(start(Some(asked))).unwrap_err();
    says_folder(&refused, asked);
}

#[test]
fn a_start_in_a_folder_that_is_there_or_in_none_is_not_refused_for_it() {
    let (server, _keyboard) = world();
    let scratch = Scratch::new("b436-there");
    let folder = scratch.create().to_string_lossy().into_owned();
    // Past the folder, the start ends on the name (and opens nothing): the folder was not what refused it.
    for cwd in [Some(folder.as_str()), None] {
        let said = server.launch(start(cwd)).unwrap_err();
        assert!(said.contains(&format!("a pane is already called pane-{NAMED}")), "{cwd:?}: {said}");
    }
}

fn pane(cwd: Option<&str>) -> Launch {
    Launch { cwd: cwd.map(str::to_string), name: None, input: None, parent_pane: None, idem: None }
}

fn tab(panes: Vec<Launch>) -> wire::TabSpec {
    wire::TabSpec { name: None, layout: None, panes, focus: false, idem: None, ratio: None }
}

#[test]
fn a_tab_with_a_pane_in_a_folder_that_is_not_there_starts_no_pane_at_all() {
    let (server, _keyboard) = world();
    let scratch = Scratch::new("b436-tab");
    let there = scratch.create().to_string_lossy().into_owned();
    let mut started: Vec<u32> = Vec::new();
    // The first pane's folder is there and the last's is not: a tab that began would leave its first pane running in a tab that never was.
    let result = server.open_tab_with(tab(vec![pane(Some(&there)), pane(Some(GONE))]), &config::Config::default(), |spawn, _name| {
        started.push(spawn.pane);
        Ok(())
    });
    let refused = result.expect_err("a tab with a folder that is not there is refused");
    says_folder(&refused, GONE);
    assert!(started.is_empty(), "no pane of the tab was started, and {} were", started.len());
}

#[test]
fn a_tab_whose_folders_are_there_starts_each_pane_where_it_was_asked() {
    let (server, _keyboard) = world();
    let scratch = Scratch::new("b436-tab-there");
    let there = scratch.create().to_string_lossy().into_owned();
    let mut started: Vec<Option<String>> = Vec::new();
    // The starter makes no pane, so the call ends on that (`the tab has no panes`) once every pane was asked for: the folders were not refused.
    let result = server.open_tab_with(tab(vec![pane(Some(&there)), pane(None)]), &config::Config::default(), |spawn, _name| {
        started.push(spawn.cwd.clone());
        Ok(())
    });
    assert_eq!(result.expect_err("no pane was made"), "the tab has no panes");
    assert_eq!(started, vec![Some(there), None], "each pane was started where it was asked, and the one that named none where it always is");
}
