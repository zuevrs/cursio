//! What runs under the program of a pane on Windows (`pane_process_stats`), which the card of a pane's programs and the Stop of a runaway one are made from. It read `/proc` and found nothing there,
//! so that a pane with a dev server in it listed no program, and Stop said that the program was not a child of the shell.

use super::*;

/// A program that waits for a while and does nothing else: `ping` of this computer, which every Windows has. Its number, and the child to end it with.
#[cfg(windows)]
fn a_program_that_waits() -> std::process::Child {
    let root = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    crate::os_exec::command(root.join("System32").join("ping.exe"))
        .args(["-n", "30", "127.0.0.1"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("ping starts")
}

#[cfg(windows)]
#[test]
fn a_program_that_a_pane_started_is_listed_with_its_name_and_its_memory() {
    // This test stands for the pane's program, and the one that it started is a `ping` that waits.
    let mut child = a_program_that_waits();
    let started = child.id();
    let mut listed = Vec::new();
    for _ in 0..50 * crate::testkit::slack() {
        listed = pane_process_stats(std::process::id());
        if listed.iter().any(|stat| stat.pid == started) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let stat = listed.iter().find(|stat| stat.pid == started).cloned();
    let _ = child.kill();
    let _ = child.wait();
    let stat = stat.expect("the program that the pane started is among what runs under it");
    assert_eq!(stat.name, "ping");
    assert_eq!(stat.ppid, std::process::id());
    assert!(stat.rss_bytes > 0, "the memory it holds is told: {stat:?}");
}

#[cfg(windows)]
#[test]
fn a_program_that_a_pane_started_can_be_stopped_from_the_list_and_nothing_else_can() {
    let mut child = a_program_that_waits();
    let started = child.id();
    // Only a program that is in the tree of the shell is stopped: another program's number is refused, as it is on a Mac.
    let refused = stop_processes(std::process::id(), &[std::process::id().wrapping_add(7_777_777)], false).unwrap_err();
    assert!(refused.contains("is not an active child"), "{refused}");
    let mut stopped = Err("not tried".to_string());
    for _ in 0..50 * crate::testkit::slack() {
        stopped = stop_processes(std::process::id(), &[started], true);
        if stopped.is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let ended = child.wait().is_ok();
    let _ = child.kill();
    assert!(stopped.is_ok() && ended, "the program was stopped: {stopped:?}");
}

#[cfg(windows)]
#[test]
fn whether_a_program_still_runs_is_asked_of_the_program_and_not_of_the_list_of_every_program() {
    // The window asks this five times a second, on its own thread, for as long as a program that it told to stop is still there.
    let mut child = a_program_that_waits();
    let started = child.id();
    let before = crate::procinfo::lists_taken_on_this_thread();
    let runs = (0..5).all(|_| is_running(started));
    let lists = crate::procinfo::lists_taken_on_this_thread() - before;
    let _ = child.kill();
    let _ = child.wait();
    drop(child);
    assert!(runs, "the program that waits runs");
    assert_eq!(lists, 0, "five looks at a program that runs read the list of every program on the computer {lists} times");
    // Once it has ended and nothing holds it, the system has no task for it.
    let until = std::time::Instant::now() + crate::testkit::slack_for(std::time::Duration::from_secs(10));
    while is_running(started) && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(!is_running(started), "and a program that has ended is not said to run");
    assert!(!is_running(0), "the number 0 is no program");
}

#[test]
fn the_programs_that_a_number_started_are_read_from_the_list_of_programs_and_none_is_its_own_child() {
    let rows = |list: &[(u32, u32, &str)]| list.iter().map(|(pid, parent, name)| (*pid, *parent, name.to_string())).collect::<Vec<_>>();
    let list = rows(&[(10, 4, "cmd"), (11, 10, "node"), (12, 10, "conhost"), (13, 11, "esbuild"), (10, 10, "odd"), (0, 10, "idle")]);
    assert_eq!(children_in(&list, 10), vec![11, 12], "what 10 started, and neither itself nor the number 0");
    assert_eq!(children_in(&list, 11), vec![13]);
    assert!(children_in(&list, 0).is_empty(), "the number 0 is nobody's parent");
    assert!(children_in(&list, 99).is_empty(), "a number that started nothing");
}