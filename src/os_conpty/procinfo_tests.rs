//! What runs in front of a pane, on a real console (t5 of `build178`): a shell is started on a console, a program is started under it, and `procinfo` is
//! asked what is in front, as the server asks it of a pane (the number of the pane's program stands where a Unix has a descriptor). The programs are
//! `cmd.exe` and `ping.exe`, which every Windows has. Every wait has a limit and the limit is a failure with what was found.

use super::win_tests::{gone_within, patience, send, start, wait_for_a_child};
use crate::os_process::Pid;
use crate::procinfo::{child_tree, foreground, foreground_group, is_shell, Looked};
use std::time::{Duration, Instant};

/// What `foreground` says of the pane of `shell` until it says `name`, or what it said last when the patience ran out.
fn front_named(shell: u32, looked: &mut Looked, name: &str) -> Result<(), Option<String>> {
    let deadline = Instant::now() + patience();
    loop {
        let said = foreground(shell as i32, looked).map(|(name, _folder)| name);
        if said.as_deref() == Some(name) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(said);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn the_program_in_front_of_a_pane_is_named_by_its_file_while_it_runs_the_shell_is_in_front_when_it_does_not_and_the_tree_goes_with_the_pane() {
    // A shell that stays (`/k`) and runs a program that prints nothing for a few seconds: the shell is the pane's program, ping is in front.
    let (process, handle) = start(&["/d", "/q", "/k", "ping -n 6 127.0.0.1 >nul"]);
    let shell = process.id();
    let ping = wait_for_a_child(shell, "ping.exe").expect("the shell started ping");
    let mut looked = Looked::default();
    front_named(shell, &mut looked, "ping").unwrap_or_else(|said| panic!("ping is in front, and the pane says {said:?}"));
    assert_eq!(foreground_group(shell as i32), Some(ping as i32), "the program in front has the number of ping");
    assert!(child_tree(shell as Pid).contains(&ping), "ping is among what runs under the shell");
    assert!(!is_shell("ping"));

    // Ping is over: the shell is in front again, by its own name and its own number, and is a shell.
    assert!(gone_within(ping, Duration::from_secs(30)), "ping did not end");
    front_named(shell, &mut looked, "cmd").unwrap_or_else(|said| panic!("the shell is in front, and the pane says {said:?}"));
    assert_eq!(foreground_group(shell as i32), Some(shell as i32));
    assert!(is_shell("cmd"), "the program in front of a pane that is at its prompt is a shell");

    // A program that runs a long time is in front again, and goes with the pane at once, with what it started.
    send(&handle, "ping -n 30 127.0.0.1 >nul\r");
    let again = wait_for_a_child(shell, "ping.exe").expect("the shell started ping again");
    front_named(shell, &mut looked, "ping").unwrap_or_else(|said| panic!("ping is in front again, and the pane says {said:?}"));
    handle.kill();
    assert!(gone_within(again, Duration::from_secs(3)), "the program in front went on after the pane was ended");
    let until = Instant::now() + patience();
    while foreground_group(shell as i32).is_some() {
        assert!(Instant::now() < until, "a pane whose program is gone has one in front still");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(foreground(shell as i32, &mut Looked::default()), None);
}
