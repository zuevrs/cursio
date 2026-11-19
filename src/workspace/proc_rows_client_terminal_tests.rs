//! A command that the engine of a Thread runs for its agent through the client's terminal (`terminal/create`: a Thread begun with `cursio acp --client-terminal`, which
//! the card of Devin is meant to be one day) is a child of `cursio acp` beside the agent, and no part of the agent. The pane's Processes read it as they read anything
//! the agent started: a row of its own that a person sees and stops, while the agent, which is the pane, has none. The table is the tree of a Thread of Devin; the test
//! after it stops a real command the way the row's Stop does.

use super::proc_rows::{RowKind, RowState, rows_of};
use super::proc_rows_tests::{facts, proc, thread_facts};
use crate::project::ProcStat;
use crate::vendors::VendorId;

/// The shell of the pane is not in a sample. It runs `cursio acp`, which runs `devin acp` and, for the agent, the command through a shell of its own: a child of the
/// engine and not of the agent, which started `sleep`.
fn devin_with_a_command() -> Vec<ProcStat> {
    vec![
        proc(200, 100, 18, &["cursio", "acp", "--name", "Devin", "--client-terminal", "--", "devin", "acp"]),
        proc(300, 200, 120, &["devin", "acp"]),
        proc(310, 200, 2, &["sh", "-c", "echo hi-from-devin && pwd; sleep 30"]),
        proc(311, 310, 1, &["sleep", "30"]),
    ]
}

#[test]
fn a_command_run_for_devin_through_the_client_is_a_row_of_the_pane_and_devin_itself_is_not() {
    let facts = super::proc_rows::PaneFacts { agent: Some(VendorId::Devin), ..thread_facts() };
    let rows = rows_of(&devin_with_a_command(), &facts);
    let [command] = rows.as_slice() else { panic!("one row, the command: {rows:?}") };
    assert_eq!((command.kind, command.state, command.pid), (RowKind::Program, RowState::Running, 310));
    assert_eq!(command.members, [310, 311], "Stop ends the command and what it started, the command first");
    assert!(!command.helper && !command.is_agent(), "it is no part of the agent: {command:?}");
    assert!(command.name.contains("hi-from-devin"), "a person reads it under the words that started it: {:?}", command.name);
    assert!(rows.iter().all(|row| row.kind != RowKind::Agent(VendorId::Devin)), "the agent is the Thread, which has its own Stop");
    // Without the engine's word of which agent it works for, the Thread's agent is a row as any program that no card knows is.
    let unknown = rows_of(&devin_with_a_command(), &thread_facts());
    assert!(unknown.iter().any(|row| row.pid == 310), "{unknown:?}");
}

#[test]
fn in_a_terminal_pane_the_agent_and_the_command_it_asked_for_are_two_rows() {
    // The agent in its own screen has no engine and asks nobody to run anything for it; a command that stands beside it in a pane is a row of its own as ever.
    let procs = vec![proc(300, 100, 120, &["devin"]), proc(310, 100, 2, &["sh", "-c", "sleep 30"]), proc(311, 310, 1, &["sleep", "30"])];
    let rows = rows_of(&procs, &facts());
    assert_eq!(rows.iter().map(|row| (row.kind, row.pid)).collect::<Vec<_>>(), [(RowKind::Agent(VendorId::Devin), 300), (RowKind::Program, 310)]);
}

#[cfg(unix)]
#[test]
fn stop_on_the_row_of_a_command_ends_the_command_and_what_it_started() {
    use std::os::unix::process::ExitStatusExt;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    // A command as `terminal/create` makes one: a program in a group of its own, here `sh` that starts a `sleep` and waits for it. This test is the pane's shell.
    let mut run = Command::new("sh");
    run.args(["-c", "sleep 600 & wait"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    crate::os_process::own_group(&mut run);
    let mut child = run.spawn().expect("sh starts");
    let shell = std::process::id();
    let command = child.id();
    // What this test runs under `sh`, as the pane's sample lists it: `sh`, and its `sleep` once it is begun.
    let tree = || -> Vec<ProcStat> {
        let all = crate::project::pane_process_stats(shell);
        let mut mine: Vec<u32> = vec![command];
        loop {
            let more: Vec<u32> = all.iter().filter(|proc| mine.contains(&proc.ppid) && !mine.contains(&proc.pid)).map(|proc| proc.pid).collect();
            if more.is_empty() {
                break;
            }
            mine.extend(more);
        }
        all.into_iter().filter(|proc| mine.contains(&proc.pid)).collect()
    };
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
    while tree().len() < 2 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    let sample = tree();
    if sample.len() < 2 {
        eprintln!("SKIPPED: this system does not list the children of a program");
        let _ = child.kill();
        let _ = child.wait();
        return;
    }
    let rows = rows_of(&sample, &facts());
    let [row] = rows.as_slice() else { panic!("one row: {rows:?}") };
    assert_eq!((row.pid, row.kind, row.members.len()), (command, RowKind::Program, 2), "{row:?}");
    // What the press of Stop on that row does (`proc_card::stop_row`).
    crate::project::stop_processes(shell, &row.members, false).expect("the command is told to end");
    let status = child.wait().expect("it ends");
    assert_eq!(status.signal(), Some(libc::SIGTERM), "the command was ended by the signal that asks");
    let started = row.members[1];
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
    while crate::project::is_running(started) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!crate::project::is_running(started), "and so was what it started");
}
