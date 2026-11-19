//! What a pane leaves behind on Windows when it is closed: nothing. A console is made with its program, the job that holds what the program starts, the pipes
//! that keys go in at and the screen comes out of, and three threads (one reads the screen, one waits for the program, one closes the console); a group that a
//! caller holds to itself is a job. Every one of them is let go of when the pane is, or the group, and what the program holds comes back to what it was: a handle or
//! a thread that stays for each pane is thousands in a day of panes opened and closed. The work is done in a process of its own (`--ignored --exact`), so that the
//! counts, which only say how many (`testkit::process_counts`), are the work's.

use super::win_tests::{ended_within, start};
use crate::testkit::process_counts::counts;
use std::process::{Command, Stdio};
use std::time::Duration;

/// How many of each kind of pane the work opens and closes: a handle or a thread left for each of them is far more than the few that a process keeps for itself.
const ROUNDS: usize = 8;

/// How many more than before the counts may be once the work is over: what the system and the allocator keep for themselves.
const ROOM: usize = 4;

/// A pane whose program ends by itself, and one that is closed while its program is at the prompt.
fn consoles_that_end_and_consoles_that_are_closed() {
    for _ in 0..ROUNDS {
        let (mut process, handle) = start(&["/c", "exit 0"]);
        assert!(ended_within(&mut process, crate::testkit::slack_for(Duration::from_secs(20))).is_some(), "a program that is told to end ends");
        drop(handle);
        drop(process);
        let (mut process, handle) = start(&["/k", "echo hi"]);
        drop(handle);
        assert!(ended_within(&mut process, crate::testkit::slack_for(Duration::from_secs(20))).is_some(), "the program of a pane that is closed is ended with it");
    }
}

/// A group that is held by a job and ended by its guard, and one that its guard lets go of and that is then ended by its leader.
fn groups_that_are_held_and_let_go_of() {
    for round in 0..ROUNDS {
        let mut command = Command::new("cmd.exe");
        command.args(["/d", "/c", "ping -n 30 127.0.0.1 > nul"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let mut leader = crate::os_process::own_group(&mut command).spawn().expect("cmd starts");
        let group = crate::os_process::guard_group(leader.id() as crate::os_process::Pid).expect("a group that is there is held");
        if round % 2 == 0 {
            drop(group);
        } else {
            group.stand_down();
            let _ = leader.kill();
        }
        let _ = leader.wait();
    }
}

/// The counts once the threads that the work started have had their moment to end: the turns that are waited are stretched with the machine's slack.
fn settled(files: usize, threads: usize) -> (usize, usize) {
    for _ in 0..150 * crate::testkit::slack() {
        let now = counts();
        if now.0 <= files + ROOM && now.1 <= threads + ROOM {
            return now;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    counts()
}

/// The work of the tests below, in a process of its own: it says `COUNTS files before after threads before after` for the work that it did.
#[test]
#[ignore = "run by the tests that ask for the counts, in a process of its own"]
fn consoles_and_groups_child() {
    // One of each kind first, so that what a process keeps for good (the first of everything, the threads of the system's pool) is counted before and not after.
    for work in [consoles_that_end_and_consoles_that_are_closed, groups_that_are_held_and_let_go_of] {
        work();
    }
    std::thread::sleep(Duration::from_millis(300));
    let (files_before, threads_before) = counts();
    consoles_that_end_and_consoles_that_are_closed();
    let (files_between, threads_between) = settled(files_before, threads_before);
    groups_that_are_held_and_let_go_of();
    let (files_after, threads_after) = settled(files_before, threads_before);
    println!("COUNTS consoles {files_before} {files_between} {threads_before} {threads_between} groups {files_before} {files_after} {threads_before} {threads_after}");
}

#[test]
fn consoles_and_groups_that_are_let_go_of_leave_no_handle_and_no_thread() {
    let module = module_path!().split_once("::").map_or(module_path!(), |(_, rest)| rest);
    let program = std::env::current_exe().expect("the test program's own path");
    let output = Command::new(program)
        .args(["--exact", &format!("{module}::consoles_and_groups_child"), "--ignored", "--nocapture", "--test-threads=1"])
        .output()
        .expect("the test program runs itself");
    let said = String::from_utf8_lossy(&output.stdout).to_string();
    assert!(output.status.success(), "the child failed:\n{said}\n{}", String::from_utf8_lossy(&output.stderr));
    let line = said.lines().find_map(|line| line.find("COUNTS ").map(|at| &line[at..])).unwrap_or_else(|| panic!("no counts in:\n{said}"));
    println!("{line}");
    let numbers: Vec<usize> = line.split_whitespace().filter_map(|word| word.parse().ok()).collect();
    let [files_before, files_consoles, threads_before, threads_consoles, _, files_groups, _, threads_groups] = numbers[..] else { panic!("{line}") };
    assert!(files_consoles <= files_before + ROOM, "{line}: handles were left by the consoles of {ROUNDS} panes that ended and {ROUNDS} that were closed");
    assert!(threads_consoles <= threads_before + ROOM, "{line}: threads were left by the consoles");
    // The first look at a group holds its leader open for a minute, up to 64 of them (`LEADERS` of `os_process`): that is one handle for each group that was held, and
    // the room is what is more than that, which would be a second handle left by each group.
    assert!(files_groups <= files_before + ROUNDS + ROOM, "{line}: handles were left by {ROUNDS} groups that were held, more than the leader of each");
    assert!(threads_groups <= threads_before + ROOM, "{line}: threads were left by the groups");
}
