//! A start by name in a folder that is not there is refused, and nothing is started (b436, `fix146`). `pty::spawn` leaves out a folder that is
//! no directory and starts the program where the server is. That is the way for a pane that a window brings back (its folder may be gone and
//! the pane must come all the same: `server_restart_tests.rs`), and the wrong one for a person's own word: `cursio spawn --cwd typo --run
//! 'make clean'` ran in whatever folder the server was in, and nothing said so. The doors that name a folder (`launch`: `spawn`, `agent start`, a
//! plugin's spawn, a helper that is brought back; `open_tab_with`: `tab new`) look at it first, and a tab looks at all its panes before the
//! first of them starts, so that a tab is never half made.
//!
//! The tests of `launch` are given the name of a pane that is there: a start that is not refused goes on to make a helper and ends on that name,
//! before a terminal is opened (`server_idem_pane_tests.rs`), so none of these opens one, before the mend or after it. A tab is given a starter
//! that opens nothing, or one that makes a test pane.
//!
//! A tab is whole or not at all in its names too (b4539): the name that every pane asks is looked at before the first pane starts, two panes of the
//! tab cannot ask one name, and a start that fails after other panes did start takes those panes back, newest first, and the windows hear it as they
//! hear a pane that was closed.

use super::light_tests::{heard, window};
use super::*;
use crate::testkit::scratch::Scratch;

/// The pane whose name the starts are given, and the folder that is not there.
const NAMED: u32 = 4410;
const GONE: &str = "/nonexistent/cursio-b436/work";

fn start(cwd: Option<&str>) -> Launch {
    Launch { cwd: cwd.map(str::to_string), name: Some(format!("pane-{NAMED}")), input: Some("claude --print\r".into()), parent_pane: None, idem: None, tab: false }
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
    Launch { cwd: cwd.map(str::to_string), name: None, input: None, parent_pane: None, idem: None, tab: false }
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

// ---- a tab is made whole or not at all, in its names and in its starts (b4539) -----------------------------------------------------------------------------

/// A pane of a tab that asks to be called `name`.
fn called(name: &str) -> Launch {
    Launch { cwd: None, name: Some(name.to_string()), input: None, parent_pane: None, idem: None, tab: false }
}

/// The refusal that a tab of panes with these names came to, and the panes that its starter was asked to start.
fn refused_with(server: &Arc<Server>, panes: Vec<Launch>) -> (String, Vec<u32>) {
    let mut started: Vec<u32> = Vec::new();
    let result = server.open_tab_with(tab(panes), &config::Config::default(), |spawn, _name| {
        started.push(spawn.pane);
        Ok(())
    });
    (result.expect_err("a tab with a name that cannot be given is refused"), started)
}

#[test]
fn a_tab_whose_third_pane_asks_a_name_that_a_pane_has_starts_no_pane_at_all() {
    let (server, _keyboard) = world();
    // The pane that the world has is called `pane-4410`: the first two panes are free to start, and the third is refused for its name, as a start by name is.
    let (refused, started) = refused_with(&server, vec![called("one"), called("two"), called(&format!("pane-{NAMED}"))]);
    assert_eq!(refused, format!("a pane is already called pane-{NAMED}"), "the words of a start by name");
    assert!(started.is_empty(), "no pane of the tab was started, and {} were", started.len());
}

#[test]
fn a_tab_whose_panes_ask_one_name_between_them_is_refused_before_the_first_of_them_starts() {
    let (server, _keyboard) = world();
    // Two panes of the tab cannot be called alike (the case of a letter is no difference, as it is none to a pane that is there): the second would have been refused only after the first was running.
    let (refused, started) = refused_with(&server, vec![called("Review"), called("Other"), called("review")]);
    assert_eq!(refused, "a pane is already called review");
    assert!(started.is_empty(), "no pane of the tab was started, and {} were", started.len());
}

#[test]
fn a_tab_whose_last_pane_asks_for_no_name_that_can_be_given_starts_no_pane_at_all() {
    let (server, _keyboard) = world();
    // A number is a pane's number and asks for the pane, and a name of blanks is none.
    for bad in ["4410", "   "] {
        let (refused, started) = refused_with(&server, vec![called("one"), called("two"), called(bad)]);
        assert_eq!(refused, "that is not a name", "{bad:?}");
        assert!(started.is_empty(), "{bad:?}: no pane of the tab was started, and {} were", started.len());
    }
}

#[test]
fn a_tab_whose_names_are_free_and_all_different_is_started_pane_by_pane_as_it_was() {
    let (server, _keyboard) = world();
    let mut asked: Vec<Option<String>> = Vec::new();
    // The starter makes no pane, so the call ends on that (`the tab has no panes`) once every pane was asked for: the names were not refused.
    let result = server.open_tab_with(tab(vec![called("Review"), pane(None), called("Other")]), &config::Config::default(), |_spawn, name| {
        asked.push(name);
        Ok(())
    });
    assert_eq!(result.expect_err("no pane was made"), "the tab has no panes");
    assert_eq!(asked, vec![Some("Review".to_string()), None, Some("Other".to_string())], "each pane was started with the name that it asked");
}

/// A tab of four panes whose `fail_at`th start fails (the system has no room for another): what the call answered, the panes that did start, and what a window that was connected heard.
fn started_up_to(server: &Arc<Server>, fail_at: usize) -> (Result<Reply, String>, Vec<u32>, Vec<Reply>) {
    let (watching, queue) = window(1);
    lock(&server.clients).push(watching);
    let mut started: Vec<u32> = Vec::new();
    // The keyboards are kept, so that no pane's input is closed while the call runs.
    let mut keyboards: Vec<mpsc::Receiver<Vec<u8>>> = Vec::new();
    let mut asked = 0;
    let result = server.open_tab_with(tab(vec![pane(None), pane(None), pane(None), pane(None)]), &config::Config::default(), |spawn, _name| {
        asked += 1;
        if asked == fail_at {
            return Err("pane could not be started: there is no room for another".to_string());
        }
        keyboards.push(server.add_test_pane(spawn.pane, None, "sh", None));
        started.push(spawn.pane);
        Ok(())
    });
    (result, started, heard(&queue))
}

#[test]
fn a_tab_whose_second_pane_cannot_be_started_leaves_no_pane_running_and_the_windows_are_told_that_it_is_gone() {
    let (server, _keyboard) = world();
    let (result, started, told) = started_up_to(&server, 2);
    assert_eq!(result.expect_err("a start that fails is the tab's"), "pane could not be started: there is no room for another");
    assert_eq!(started.len(), 1, "the third and the fourth were never asked for");
    assert!(server.pane(started[0]).is_none(), "the pane that did start is taken back: a tab that is not made leaves no pane running");
    assert!(server.pane(NAMED).is_some(), "and the pane that was there before is as it was");
    assert!(lock(&server.tabs).is_empty(), "no tab is kept of a pane that is gone");
    assert!(told.iter().any(|reply| matches!(reply, Reply::Gone { pane } if *pane == started[0])), "the windows hear it as a closed pane is heard: {told:?}");
    assert!(!told.iter().any(|reply| matches!(reply, Reply::TabOpened { .. })), "and are told of no tab: {told:?}");
}

#[test]
fn the_panes_of_a_tab_that_is_not_made_are_taken_back_newest_first() {
    let (server, _keyboard) = world();
    let (result, started, told) = started_up_to(&server, 4);
    assert!(result.is_err());
    assert_eq!(started.len(), 3);
    for pane in &started {
        assert!(server.pane(*pane).is_none(), "the pane {pane} that did start is taken back");
    }
    let at = |pane: u32| {
        told.iter()
            .position(|reply| matches!(reply, Reply::Gone { pane: gone } if *gone == pane))
            .unwrap_or_else(|| panic!("the pane {pane} is told gone: {told:?}"))
    };
    assert!(at(started[2]) < at(started[1]) && at(started[1]) < at(started[0]), "the newest goes first: {told:?}");
}

#[test]
fn a_tab_whose_first_pane_cannot_be_started_has_nothing_to_take_back_and_says_why() {
    let (server, _keyboard) = world();
    let (result, started, told) = started_up_to(&server, 1);
    assert_eq!(result.expect_err("the start failed"), "pane could not be started: there is no room for another");
    assert!(started.is_empty());
    assert!(told.is_empty(), "no pane was started, so no window is told that one is gone: {told:?}");
    assert!(server.pane(NAMED).is_some());
}
