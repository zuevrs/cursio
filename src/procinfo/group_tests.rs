//! The group that a program is in is told by its number on a Unix, which is how what an agent's commands run in is told from the agent's own group
//! (`acp::engine::command_groups`): a program that leads a group of its own is in the group that its number names, one that does not is in its parent's, and a number
//! that is nobody's is in none. Windows names no group by a number and says so for every program.

use super::*;

#[cfg(unix)]
#[test]
fn the_group_that_a_program_is_in_is_told_and_a_number_that_is_nobodys_is_in_none() {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    let waiting = |seconds: &str, own_group: bool| {
        let mut command = Command::new("sleep");
        command.arg(seconds).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        if own_group {
            command.process_group(0);
        }
        command.spawn().expect("a program that waits starts")
    };
    let (mut leads, mut shares) = (waiting("30", true), waiting("31", false));
    let (leader, sharer) = (leads.id() as Pid, shares.id() as Pid);
    let (leader_in, sharer_in, own_in) = (group_of(leader), group_of(sharer), group_of(std::process::id() as Pid));
    let _ = (leads.kill(), shares.kill());
    let _ = (leads.wait(), shares.wait());
    // SAFETY: `getpgrp` only reads the group of the caller.
    let own = unsafe { libc::getpgrp() };
    assert_eq!(leader_in, Some(leader), "a program that leads a group of its own is in the group that its number names");
    assert_eq!(sharer_in, Some(own), "a program that was not given a group of its own is in the group of the one that started it");
    assert_eq!(own_in, Some(own), "the program of this test is in its own group");
    assert_eq!(group_of(0x7fff_fff0), None, "a number that is nobody's is in no group");
}

#[cfg(windows)]
#[test]
fn a_windows_program_is_in_no_group_that_a_number_names() {
    assert_eq!(group_of(std::process::id() as Pid), None, "Windows holds a group together with a job, which a number does not name");
}
