//! Which writers wait for the disk (b38): what `cursio statusline` keeps does NOT, on purpose. Claude Code starts that command after
//! each reply, no more often than every 300 ms by its own account, and waits for what it prints to draw its status line: up to three
//! full flushes a second (tens of milliseconds each on a Mac) would be held against the agent's screen for a file that the next run
//! makes again. A change of this is a decision to be made anew with that number in front of it, and this test is where it is seen.

use super::*;
use crate::atomic_file::kit;

#[test]
fn what_the_status_line_keeps_is_written_without_a_wait_for_the_disk() {
    let dir = kit::folder("limits-sync");
    let usage = dir.join("usage");
    let told = Limits { pools: Vec::new(), five_hour: Some(Window { used: 40.0, resets_at: 1_800_003_600 }), week: None, month: None, seen_at: 1_800_000_000, plan: None };
    let before = kit::synced_here();
    save_claude(&usage, &told, 1_800_000_000).unwrap();
    save_claude(&usage, &told, 1_800_000_001).unwrap();
    assert_eq!(kit::synced_here() - before, 0, "the file of the status line waits for the disk");
    // The list of accounts and the saved status line come through the same function, and the list is written from a click (the switch
    // of a profile; what else writes the list waits, and `accounts::sync_tests` says which).
    write_private(&dir.join("accounts.json"), "{}\n").unwrap();
    assert_eq!(kit::synced_here() - before, 0);
    let _ = std::fs::remove_dir_all(&dir);
}
