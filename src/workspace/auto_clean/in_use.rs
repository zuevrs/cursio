//! What runs outside this window and works in a Worktree (b4711): the folders that a clean-up must not take a Worktree from under.
//!
//! The window knows the panes that it holds, and a Worktree that one of them is in stays (`Why::Open`). An agent that works in the same folder from another window, from a trial
//! window or from a terminal that is not Cursio's is no pane of this window, so a merged Task that was due was cleaned away from under it, by its days and its merge alone. What is
//! asked here is what is THERE now, once for the pass and not for each Worktree: the working folder of every program that runs on this computer (read from the system, as the poll
//! of a pane's program reads its own) and the folder of every pane that the session server lists, which are the panes of every window that is connected to it. The three rules of
//! the pass (merged, unused, over a cap) are handed the one list. Nothing of it is shown, printed or kept.

use crate::wire::{PaneInfo, Reply, Request};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// `own`, the folders of the panes of this window, with the folders that the rest of the computer works in. It reads the system and asks the session server, so it is for a thread that
/// may wait, which the pass is on.
pub(super) fn with_outside(own: Vec<PathBuf>) -> Vec<PathBuf> {
    joined(own, &programs(), &server_panes())
}

/// The lists as one, each folder once, the window's own first. A path with nothing in it names no folder.
fn joined(own: Vec<PathBuf>, programs: &[PathBuf], panes: &[PaneInfo]) -> Vec<PathBuf> {
    let listed = panes.iter().filter_map(|pane| pane.cwd.as_deref()).map(PathBuf::from);
    let mut seen: BTreeSet<PathBuf> = BTreeSet::new();
    own.into_iter().chain(programs.iter().cloned()).chain(listed).filter(|folder| !folder.as_os_str().is_empty() && seen.insert(folder.clone())).collect()
}

/// The panes that the session server of this data folder lists, those of every window that is connected to it: none when it does not answer (a window with no server of its own has
/// its panes in `own`).
fn server_panes() -> Vec<PaneInfo> {
    match crate::server::ask(Request::List) {
        Ok(Some(Reply::Panes(panes))) => panes,
        _ => Vec::new(),
    }
}

/// The working folder of every program on this computer that this person may ask after, as the system tells it (none for a program of another user, and for one that ended while the
/// list was read).
#[cfg(unix)]
fn programs() -> Vec<PathBuf> {
    let folders: BTreeSet<PathBuf> = all_pids().into_iter().filter_map(crate::procinfo::cwd_of).collect();
    folders.into_iter().collect()
}

/// A program's folder on Windows is read out of the program's own memory, and doing that for every program of a person's computer every half hour is a sweep that a security product
/// is right to wonder at: there the panes that the session server lists are what is asked.
#[cfg(windows)]
fn programs() -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(target_os = "macos")]
fn all_pids() -> Vec<i32> {
    // SAFETY: a call with no buffer only says how many programs there are.
    let count = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
    if count <= 0 {
        return Vec::new();
    }
    // Room for a few that start while the list is read.
    let mut pids = vec![0i32; count as usize + 64];
    // SAFETY: the buffer is as large as the size that is passed with it.
    let filled = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), (pids.len() * std::mem::size_of::<i32>()) as i32) };
    pids.truncate(filled.max(0) as usize);
    pids.retain(|pid| *pid > 0);
    pids
}

#[cfg(all(unix, not(target_os = "macos")))]
fn all_pids() -> Vec<i32> {
    let Ok(listing) = std::fs::read_dir("/proc") else { return Vec::new() };
    listing.filter_map(Result::ok).filter_map(|entry| entry.file_name().to_str()?.parse::<i32>().ok()).filter(|pid| *pid > 0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::wire::pane_info_for_test;

    fn pane_in(folder: Option<&str>) -> PaneInfo {
        PaneInfo { cwd: folder.map(str::to_string), ..pane_info_for_test(1) }
    }

    #[test]
    fn the_folders_of_the_window_the_programs_and_the_listed_panes_are_one_list_with_each_folder_once_and_the_window_s_own_first() {
        let own = vec![PathBuf::from("/w/app"), PathBuf::from("/w/app-worktrees/fix")];
        let programs = [PathBuf::from("/w/other"), PathBuf::from("/w/app")];
        let panes = [pane_in(Some("/w/third")), pane_in(None), pane_in(Some("")), pane_in(Some("/w/other"))];
        let held = joined(own, &programs, &panes);
        let held: Vec<&str> = held.iter().map(|folder| folder.to_str().unwrap()).collect();
        assert_eq!(held, ["/w/app", "/w/app-worktrees/fix", "/w/other", "/w/third"], "a pane with no folder and a folder of no letters say nothing");
    }

    #[cfg(unix)]
    #[test]
    fn the_folder_that_a_program_of_this_computer_works_in_is_held_whoever_started_it() {
        use crate::testkit::scratch::Scratch;
        let base = Scratch::new("in-use-programs");
        let folder = crate::os_fs::canonical(base.create()).expect("the folder of the test");
        let mut program = std::process::Command::new("sleep").arg("30").current_dir(&folder).spawn().expect("a program that sleeps");
        let held = with_outside(Vec::new());
        let _ = program.kill();
        let _ = program.wait();
        assert!(held.iter().any(|at| crate::os_fs::canonical(at).is_ok_and(|real| real == folder)), "the folder of the program is held: {} folders in all", held.len());
    }
}
