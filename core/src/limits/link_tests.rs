//! The files that Cursio keeps of what an agent told (the limits that Claude Code gave its status line, the account list, the status line
//! that the person had), when the person keeps their dotfiles in a repository and the file is a link into it: it is a link after
//! the file is written again, and the file that it points at has what was written.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::atomic_file::kit;

#[cfg(unix)]
const NOW: i64 = 1_800_000_000;

#[cfg(unix)]
fn told(used: f32) -> Limits {
    Limits { pools: Vec::new(), five_hour: Some(Window { used, resets_at: NOW + 3_600 }), week: None, month: None, seen_at: NOW, plan: None }
}

#[cfg(unix)]
#[test]
fn the_file_that_the_status_line_keeps_what_claude_code_told_in_stays_a_link_when_it_is_written_again() {
    let dir = kit::folder("limits-links");
    let usage = dir.join("usage");
    let before = saved_text(&told(10.0), None);
    kit::links_stay_links(&usage.join(CLAUDE_FILE), before.as_bytes(), || {
        let _ = save_claude(&usage, &told(40.0), NOW);
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_file_that_is_written_private_stays_a_link_where_it_is_one() {
    let dir = kit::folder("limits-private-links");
    // The list of accounts and the status line that the person had are kept through this one.
    let file = dir.join("accounts").join("state.json");
    kit::links_stay_links(&file, b"{}", || {
        let _ = write_private(&file, "{\"saved\": true}\n");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn what_the_status_line_keeps_is_read_back_through_a_link_and_is_the_persons_alone() {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt as _;
    let dir = kit::folder("limits-links-read");
    let usage = dir.join("usage");
    std::fs::create_dir_all(&usage).unwrap();
    let theirs = dir.join("dotfiles").join("claude-limits.json");
    std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&theirs, usage.join(CLAUDE_FILE)).unwrap();
    save_claude(&usage, &told(25.0), NOW).unwrap();
    assert_eq!(read_saved(&usage.join(CLAUDE_FILE)).and_then(|limits| limits.five_hour).map(|window| window.used), Some(25.0));
    assert_eq!(std::fs::metadata(&theirs).unwrap().permissions().mode() & 0o777, 0o600);
    let _ = std::fs::remove_dir_all(&dir);
}
