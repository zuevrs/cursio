//! The walk of a hook up to the agent above it, on Windows, over programs that really run (G22 of the count of the Windows laptop). `cursio doctor` listed `parent of a program` as
//! not on Windows yet, and said that a hook cannot walk up to its agent. It can: the list of the programs that the system gives says who started each (`program_list`), a hook finds
//! its own parent in it (`os_process::parent_id`) and `outside::find_agent` climbs through the shells that stand between the hook and the agent. A chain of three programs that
//! really run is what shows it: `cmd /c` inside `cmd /c`, the way an agent's shell starts the line of a hook, and a program that waits at the bottom of it.

use super::*;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The numbers of the two shells and the program that waits, once the system lists all three, or what was listed when the time was over.
fn listed(outer: u32) -> Result<(u32, u32), String> {
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        let list = program_list();
        let inner = list.iter().find(|(_, parent, name)| *parent == outer && name == "cmd").map(|(pid, ..)| *pid);
        let waiting = inner.and_then(|inner| list.iter().find(|(_, parent, name)| *parent == inner && name == "ping").map(|(pid, ..)| *pid));
        if let (Some(inner), Some(waiting)) = (inner, waiting) {
            return Ok((inner, waiting));
        }
        if Instant::now() > until {
            let under: Vec<_> = list.iter().filter(|(_, parent, _)| *parent == outer).collect();
            return Err(format!("the chain below {outer} was not listed in time: {under:?}"));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_hook_climbs_through_the_shells_above_it_to_the_program_that_started_them_with_the_list_that_windows_gives() {
    let mut chain = Command::new("cmd.exe")
        .args(["/c", "cmd.exe", "/c", "ping.exe", "-n", "20", "127.0.0.1"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("a chain of programs starts");
    let outer = chain.id();
    let found = listed(outer);
    // Whatever happens next, the three are ended together: the shell that was started and what it started.
    let walked = found.as_ref().ok().map(|(inner, _)| crate::outside::find_agent(*inner, crate::outside::processes()));
    let parents = found.as_ref().ok().map(|(inner, waiting)| (parent_of(*waiting as Pid), parent_of(*inner as Pid), parent_of(outer as Pid)));
    let _ = Command::new("taskkill.exe").args(["/PID", &outer.to_string(), "/T", "/F"]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    let _ = chain.wait();

    let (inner, waiting) = found.expect("the three programs are in the list");
    assert_eq!(parents, Some((Some(inner as Pid), Some(outer as Pid), Some(std::process::id() as Pid))), "each program of the chain is told who started it");
    // The hook is the program at the bottom; its parent is the shell that runs its line. Both shells are launchers, so the walk goes past them to the program of this test, which is no launcher.
    assert_eq!(walked, Some(Some((std::process::id(), "??".to_string()))), "the walk from the shell at {inner} (the program {waiting} waits below it) climbs through both shells to the program above");
}
