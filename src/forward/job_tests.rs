//! Where the ssh of a forward runs on Windows: in a job of its own (`os_process::guard_group`), which ends everything that ssh started when the forward ends, and ends it
//! with this program too, however this program went (the system closes the handles of a program that crashed, and of one that was killed). Without one, the forward
//! ended the one program that it started, and what that started (a `ProxyCommand` that jumps through another computer) went on, holding its connection, with no one to end it.
//!
//! A Unix has a group to signal and no job; what it does with the ssh of a forward is the tests of `tests`, which stand in for ssh with a shell script.

use super::*;
use crate::os_process::{self, Pid};

/// A stand-in for ssh in a folder of its own: a batch file (a program that any Windows runs without being told how) that runs PowerShell, which writes its own number
/// to `told` and waits. It is no ssh: it takes what it is given and says nothing, and the program that it starts is the one that a `ProxyCommand` is.
struct Standin {
    dir: std::path::PathBuf,
    program: String,
}

impl Standin {
    fn new(name: &str) -> Standin {
        let dir = crate::testkit::scratch::fresh(name);
        let words = crate::testkit::agent_program::staged_powershell(&dir, "proxy", &format!("Set-Line {} ([string]$PID)\nStart-Sleep -Seconds 120\n", crate::testkit::agent_program::quoted(&dir.join("told").display().to_string())));
        let line = words.iter().map(|word| format!("\"{word}\"")).collect::<Vec<_>>().join(" ");
        let program = dir.join("ssh.cmd");
        std::fs::write(&program, format!("@echo off\r\n{line}\r\n")).unwrap();
        Standin { program: program.to_string_lossy().into_owned(), dir }
    }

    /// The number of the program that ssh started, once it has written it.
    fn started(&self) -> Option<Pid> {
        std::fs::read_to_string(self.dir.join("told")).ok().and_then(|text| text.trim().parse().ok())
    }
}

fn until(what: &str, limit: Duration, mut so: impl FnMut() -> bool) {
    let until = Instant::now() + crate::testkit::slack_for(limit);
    while !so() {
        assert!(Instant::now() < until, "waited for {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A port of this computer that nothing has now (the stand-in never holds it).
fn a_port() -> u16 {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap().local_addr().unwrap().port()
}

/// Ends what a test started, whatever it came to: the program that began when it was noted, and not another that has its number by then (the system gives a number that is let go of to the next
/// program that starts, in whatever test that is, and that program is not this test's to end).
struct Ends(Option<(Pid, Option<u64>)>);

impl Ends {
    fn of(pid: Pid) -> Ends {
        Ends(Some((pid, crate::testkit::procinfo::started_ticks(pid))))
    }
}

impl Drop for Ends {
    fn drop(&mut self) {
        let Some((pid, began)) = self.0 else { return };
        if began.is_some() && crate::testkit::procinfo::started_ticks(pid) == began {
            let _ = os_process::kill_hard(pid);
        }
    }
}

#[test]
fn what_the_ssh_of_a_forward_started_goes_with_it_when_the_forward_ends() {
    let standin = Standin::new("forward-job");
    let (name, local) = ("fwd-job", a_port());
    let machine = MachineConfig { name: name.into(), host: "me@devbox.example.com".into(), command: None, ssh_args: Vec::new(), watch: false };
    let forward = ForwardConfig { name: format!("{name}:{local}"), machine: name.into(), local, remote: 8080, label: None, on: true };
    sync_with(&standin.program, UNIT, &machine, &[forward]);

    until("the program that ssh started to say its number", Duration::from_secs(60), || standin.started().is_some());
    let proxy = standin.started().unwrap();
    let _ends = Ends::of(proxy);
    let began = crate::testkit::procinfo::started_ticks(proxy);
    assert!(os_process::is_alive(proxy), "the program that ssh started runs while the forward is on");

    stop_machine(name);
    // Gone is: nobody has its number, or a program that began later has it, or it has ended and is still held open by another.
    until("what ssh started to be gone with it", Duration::from_secs(20), || crate::testkit::procinfo::started_ticks(proxy) != began || crate::procinfo::is_zombie(proxy));
}
