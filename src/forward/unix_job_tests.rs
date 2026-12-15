//! What the ssh of a forward leaves of the programs that it started on a Unix, when the forward ends and when the window is killed outright: nothing. The same as `job_tests` says of Windows,
//! where ssh is held in a job. The ssh of a forward is the one program that a window starts and keeps for as long as the forward is on, and a `ProxyCommand` that jumps through another
//! computer is a program of its own that holds its connection; without a group to end with it, it was left behind with nobody to end it, and so was ssh itself when the window was killed
//! (it holds the port of the forward, so that the next window is told that the port is taken).
//!
//! The window that is killed is this test program started again (`CURSIO_FORWARD_WINDOW`), which makes the forward as the window does.

use super::*;
use crate::os_process::{self, Pid};
use std::net::{Ipv4Addr, TcpListener};
use std::path::PathBuf;

/// Set in the child that is to be the window: the stand-in for ssh and the port, told apart by a tab.
const WINDOW: &str = "CURSIO_FORWARD_WINDOW";
const WINDOW_TEST: &str = "forward::unix_job_tests::a_child_makes_the_forward_when_the_test_that_started_it_asks";

/// A stand-in for ssh in a folder of its own: it writes its own number to `leader`, starts a program that waits (what a `ProxyCommand` is) and writes its number to `told`, and waits for
/// it. It is no ssh: it takes what it is given and says nothing.
struct Standin {
    dir: PathBuf,
    program: String,
}

impl Standin {
    fn new(name: &str) -> Standin {
        let dir = crate::testkit::scratch::fresh(name);
        let text = format!("#!/bin/sh\n[ -n \"$STAND_IN_FIRST_RUN\" ] && exit 0\necho $$ > '{d}/leader'\nsleep 600 &\necho $! > '{d}/told'\nwait\n", d = dir.display());
        let program = crate::testkit::stage::executable(&dir.join("ssh"), text);
        crate::testkit::stage::first_run_with(&program, |command| {
            command.env("STAND_IN_FIRST_RUN", "1");
        });
        Standin { program: program.to_string_lossy().into_owned(), dir }
    }

    /// The number that the stand-in wrote in `file`, once it has.
    fn number(&self, file: &str) -> Option<Pid> {
        std::fs::read_to_string(self.dir.join(file)).ok().and_then(|text| text.trim().parse().ok())
    }

    /// Both of its programs, once it has written them.
    fn both(&self) -> Option<[Program; 2]> {
        Some([Program::of(self.number("leader")?), Program::of(self.number("told")?)])
    }
}

/// A program that a stand-in wrote the number of, with the second that it began in, which says that the number is still its own.
#[derive(Clone, Copy)]
struct Program {
    pid: Pid,
    began: Option<u64>,
}

impl Program {
    fn of(pid: Pid) -> Program {
        Program { pid, began: crate::procinfo::started_secs(pid) }
    }

    /// Gone is: nobody has its number, or a program that began later has it, or it has ended and nobody waited for it.
    fn is_gone(&self) -> bool {
        crate::procinfo::started_secs(self.pid) != self.began || crate::procinfo::is_zombie(self.pid)
    }
}

/// Ends what a test started, whatever it came to: only a number that is still the program that it was.
struct Ends(Vec<Program>);

impl Drop for Ends {
    fn drop(&mut self) {
        for program in &self.0 {
            if program.began.is_some() && !program.is_gone() {
                let _ = os_process::kill_hard(program.pid);
            }
        }
    }
}

fn until(what: &str, limit: Duration, mut so: impl FnMut() -> bool) {
    let end = Instant::now() + crate::testkit::slack_for(limit);
    while !so() {
        assert!(Instant::now() < end, "waited for {what}");
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// A port of this computer that nothing has now (the stand-in never holds it).
fn a_port() -> u16 {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap().local_addr().unwrap().port()
}

fn the_machine(name: &str) -> MachineConfig {
    MachineConfig { name: name.into(), host: "me@devbox.example.com".into(), command: None, ssh_args: Vec::new(), watch: false }
}

fn the_forward(name: &str, local: u16) -> ForwardConfig {
    ForwardConfig { name: format!("{name}:{local}"), machine: name.into(), local, remote: 8080, label: None, on: true }
}

/// What a child that is this test program does when `CURSIO_FORWARD_WINDOW` is set: makes the forward through the stand-in as a window does, and waits to be killed. It does nothing in a plain
/// run of the tests.
#[test]
fn a_child_makes_the_forward_when_the_test_that_started_it_asks() {
    let Ok(told) = std::env::var(WINDOW) else { return };
    let (program, port) = told.split_once('\t').expect("the program and the port");
    let port: u16 = port.parse().expect("a port");
    sync_with(program, UNIT, &the_machine("fwd-killed"), &[the_forward("fwd-killed", port)]);
    std::thread::sleep(Duration::from_secs(600));
}

#[test]
fn what_the_ssh_of_a_forward_started_goes_with_it_when_the_forward_ends() {
    let standin = Standin::new("forward-ends");
    let (name, local) = ("fwd-ends", a_port());
    sync_with(&standin.program, UNIT, &the_machine(name), &[the_forward(name, local)]);
    until("the program that ssh started to say its number", Duration::from_secs(60), || standin.both().is_some());
    let both = standin.both().unwrap();
    let _ends = Ends(both.to_vec());
    assert!(both.iter().all(|program| !program.is_gone()), "ssh and what it started run while the forward is on");

    stop_machine(name);
    until("ssh and what it started to be gone with the forward", Duration::from_secs(20), || both.iter().all(Program::is_gone));
}

#[test]
fn what_the_ssh_of_a_forward_started_goes_with_the_window_when_the_window_is_killed_outright() {
    let standin = Standin::new("forward-killed");
    let local = a_port();
    let mut window = std::process::Command::new(std::env::current_exe().expect("this program has a path"))
        .args(["--exact", WINDOW_TEST, "--nocapture", "--test-threads=1"])
        .env(WINDOW, format!("{}\t{local}", standin.program))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("this test program starts again as the window");
    until("the program that ssh started to say its number", Duration::from_secs(60), || standin.both().is_some());
    let both = standin.both().unwrap();
    let _ends = Ends(both.to_vec());
    assert!(both.iter().all(|program| !program.is_gone()), "ssh and what it started run while the window lives");

    window.kill().expect("the window is killed");
    let _ = window.wait();
    until("ssh and what it started to be gone with the window", Duration::from_secs(10), || both.iter().all(Program::is_gone));
}
