//! The list of recent paths as the panes of the tab in front change: the folders that the panes are in now come first, the pane that has the keyboard before the rest, and then, run by run from the last, what the
//! commands named and the folder each was run in. A change of the pane that has the keyboard reorders the panes and nothing after them; a pane that goes to another folder leaves the one it was in to the commands
//! that were run there; a pane that closes does the same; and the record is ordered by itself (the last run in it is the newest), whatever the clocks of its rows say.

use super::fixture_logs_tests::shown;
use super::*;
use crate::testkit::whole;

fn ran(at: u64, folder: &str, line: &str) -> Run {
    Run { at, folder: whole(folder), line: line.to_string(), exit: Some(0) }
}

fn panes(folders: &[&str]) -> Vec<PathBuf> {
    folders.iter().map(|folder| PathBuf::from(whole(folder))).collect()
}

/// What was run, the oldest first: two folders, a file in each, and then the last command in `/w/b`, which names a third.
fn history() -> Vec<Run> {
    vec![
        ran(1, "/w/a", "vim a1.txt"),
        ran(2, "/w/b", "vim b1.txt"),
        ran(3, "/w/a", "vim a2.txt"),
        ran(4, "/w/b", &format!("cd {}", whole("/w/c"))),
    ]
}

/// The list for panes in these folders (the pane that has the keyboard first) when everything is there.
fn list(panes_in: &[&str], runs: &[Run]) -> Vec<String> {
    shown(&recent(&Sources { panes: &panes(panes_in), runs, home: None }, &|_| true))
}

const WHOLE_LIST: [&str; 6] = ["/w/a", "/w/b", "/w/c", "/w/a/a2.txt", "/w/b/b1.txt", "/w/a/a1.txt"];

#[test]
fn the_panes_come_first_the_one_with_the_keyboard_before_the_rest_and_a_change_of_focus_reorders_nothing_after_them() {
    let runs = history();
    assert_eq!(list(&["/w/a", "/w/b"], &runs), WHOLE_LIST, "the keyboard is in the pane in `/w/a`");
    assert_eq!(
        list(&["/w/b", "/w/a"], &runs),
        ["/w/b", "/w/a", "/w/c", "/w/a/a2.txt", "/w/b/b1.txt", "/w/a/a1.txt"],
        "the keyboard goes to the other pane: the two folders change places, and the runs go on as they were"
    );
    assert_eq!(list(&["/w/c", "/w/b", "/w/a"], &runs), ["/w/c", "/w/b", "/w/a", "/w/a/a2.txt", "/w/b/b1.txt", "/w/a/a1.txt"], "a third pane, in a folder that a command named");
}

#[test]
fn a_pane_that_goes_to_another_folder_leaves_the_one_it_was_in_after_the_panes_where_its_commands_put_it() {
    let mut runs = history();
    // The pane in `/w/a` goes into `sub` (the shell says where it is now), and the line names no path: `sub` is a bare name.
    runs.push(ran(5, "/w/a", "cd sub"));
    assert_eq!(
        list(&["/w/a/sub", "/w/b"], &runs),
        ["/w/a/sub", "/w/b", "/w/a", "/w/c", "/w/a/a2.txt", "/w/b/b1.txt", "/w/a/a1.txt"],
        "the panes as they are now, then the folder that the last command was run in, then the rest of the record"
    );
    // The same move said by a line that names its folder: the folder that the pane is in now is the pane's, once.
    runs.push(ran(6, "/w/a/sub", "cd .."));
    assert_eq!(
        list(&["/w/a", "/w/b"], &runs),
        ["/w/a", "/w/b", "/w/a/sub", "/w/c", "/w/a/a2.txt", "/w/b/b1.txt", "/w/a/a1.txt"],
        "back where it was: the pane's folder first, the folder that was left after the panes, and each once"
    );
}

#[test]
fn a_pane_that_closes_leaves_its_folder_to_the_runs_and_a_pane_that_says_no_folder_is_not_listed() {
    let runs = history();
    assert_eq!(
        list(&["/w/b"], &runs),
        ["/w/b", "/w/c", "/w/a/a2.txt", "/w/a", "/w/b/b1.txt", "/w/a/a1.txt"],
        "the closed pane's folder is now where its newest command put it: after that command's own file"
    );
    assert_eq!(list(&[], &runs), ["/w/c", "/w/b", "/w/a/a2.txt", "/w/a", "/w/b/b1.txt", "/w/a/a1.txt"], "no pane says a folder: the record alone");
    assert!(list(&["/w/a"], &[]).len() == 1 && list(&[], &[]).is_empty(), "no record: the panes alone, or nothing");
}

#[test]
fn two_panes_in_one_folder_list_it_once_and_a_folder_that_is_gone_is_dropped_whichever_pane_it_is_of() {
    let runs = history();
    assert_eq!(list(&["/w/a", "/w/a", "/w/b", "/w/a"], &runs), WHOLE_LIST, "a folder that more than one pane is in is listed once, where the first of them puts it");
    let without_b = |path: &Path| path != Path::new(&whole("/w/b"));
    let found = recent(&Sources { panes: &panes(&["/w/b", "/w/a"]), runs: &runs, home: None }, &without_b);
    assert_eq!(shown(&found), ["/w/a", "/w/c", "/w/a/a2.txt", "/w/b/b1.txt", "/w/a/a1.txt"], "the folder is gone, and what was named in it is judged on its own");
}

#[test]
fn the_last_run_of_the_record_is_the_newest_whatever_the_clocks_of_its_rows_say() {
    // The record is written in the order that the commands were sent, and a clock that was put back is no reason to read a line as an older one.
    let runs = [ran(100, "/w/a", "vim x1.txt"), ran(5, "/w/b", "vim y1.txt"), ran(5, "/w/c", "vim z1.txt")];
    assert_eq!(list(&[], &runs), ["/w/c/z1.txt", "/w/c", "/w/b/y1.txt", "/w/b", "/w/a/x1.txt", "/w/a"], "by the place in the record: equal clocks and a clock that is older are no matter");
}

#[test]
fn the_candidates_are_asked_in_the_order_of_the_list_for_each_arrangement_of_the_panes() {
    let mut runs = history();
    runs.push(ran(5, "/w/a", "cd sub"));
    for arrangement in [&["/w/a", "/w/b"][..], &["/w/b", "/w/a"], &["/w/b"], &[], &["/w/a/sub", "/w/b"], &["/w/a", "/w/a", "/w/b"]] {
        let panes = panes(arrangement);
        let sources = Sources { panes: &panes, runs: &runs, home: None };
        assert_eq!(candidates(&sources), recent(&sources, &|_| true), "{arrangement:?}");
    }
}
