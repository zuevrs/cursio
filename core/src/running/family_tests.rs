//! What `running` knows of a family of programs on Windows, which has no group of programs to ask after: the job that holds the programs of an agent (`os_process::guard_group`) is what lists the ones
//! whose parent has ended, as a Unix lists them by the agent's group, and a Stop of a program ends what it started with it, as ending a group does.
//!
//! The family is three programs of the system's own: a shell that stands for the agent and leads a group of its own, the shell that it started (a launcher) and `ping` under that, which waits for
//! half a minute and says nothing (a server that a launcher started). The agent has a second `ping` to run when the launcher is over, so that it is still there when a test ends the launcher.
//! A test ends what it started, whatever it came to.

use super::*;
use crate::os_process::{self, Pid};
use std::process::{Child, Command, Stdio};
use std::time::Instant;

/// A program that a test started, known by its number and by the moment it began. The system gives a number that is let go of to the next program that starts, whichever it is (the second `ping` of
/// the agent starts the moment the launcher ends, and can have the launcher's number), so the number of a program that ended says nothing of it: what has it may be another program, and that
/// is not the one that ended.
#[derive(Clone, Copy)]
struct Prog {
    pid: Pid,
    began: Option<u64>,
}

impl Prog {
    fn of(pid: Pid) -> Prog {
        Prog { pid, began: procinfo::started_ticks(pid) }
    }

    /// Whether it has ended: nobody has its number, or another program has it, or the program that started it holds it and it runs nothing.
    fn ended(&self) -> bool {
        procinfo::started_ticks(self.pid) != self.began || procinfo::is_zombie(self.pid)
    }

    /// Whether it has ended within `limit` (stretched on a busy machine).
    fn ends_within(&self, limit: Duration) -> bool {
        let until = Instant::now() + crate::testkit::slack_for(limit);
        while Instant::now() < until {
            if self.ended() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        self.ended()
    }
}

struct Family {
    agent: Child,
}

impl Family {
    /// The family, once all three are there and have been for a while: a console program that is still starting when the program that started it is ended ends itself a few milliseconds after
    /// (one that has run for 30 ms does not), so what a test ends one of and expects the others to go on is given the time that it takes to start, which a loaded machine makes long.
    fn start() -> (Family, [Prog; 3]) {
        let mut command = Command::new("cmd.exe");
        // The agent has something more to run after the launcher, as one that goes on when a helper ends: it does not end by itself when the launcher is ended.
        command.args(["/d", "/c", "cmd /d /c ping -n 30 127.0.0.1 > nul & ping -n 30 127.0.0.1 > nul"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let agent = os_process::own_group(&mut command).spawn().expect("cmd starts");
        let leader = agent.id();
        let family = Family { agent };
        let launcher = wait_under(leader, "cmd", &[]);
        let server = wait_under(leader, "ping", &[]);
        std::thread::sleep(crate::testkit::slack_for(Duration::from_millis(400)));
        (family, [Prog::of(leader as Pid), Prog::of(launcher), Prog::of(server)])
    }
}

impl Drop for Family {
    fn drop(&mut self) {
        let _ = os_process::kill_hard_group(self.agent.id() as Pid);
        let _ = self.agent.kill();
        let _ = self.agent.wait();
    }
}

/// A program of this name that runs under the program `leader` and is none of `but`, once there is one.
fn wait_under(leader: u32, name: &str, but: &[Pid]) -> Pid {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
    loop {
        let found = procinfo::descendants(leader)
            .into_iter()
            .map(|(pid, _)| pid as Pid)
            .find(|pid| !but.contains(pid) && procinfo::comm_of(*pid).as_deref() == Some(name));
        if let Some(found) = found {
            return found;
        }
        assert!(Instant::now() < until, "no {name} runs under {leader}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A Stop of the program that is listed.
fn stop(pid: Pid, hard: bool) -> Result<(), String> {
    let started = procinfo::started_secs(pid).expect("the program runs");
    end(&Do { pid, started, hard, also: Vec::new() })
}

/// The program that started a server has ended, and the server goes on with a parent that is not there: the list of the parents does not reach it from the agent, and what holds the agent's
/// programs does. It is listed with the group, and a look at what runs under the agent (`scan`) gives it as a row.
#[test]
fn a_program_of_a_held_group_whose_parent_has_ended_is_listed_with_the_group_and_is_a_row() {
    let (family, [agent, launcher, server]) = Family::start();
    // The program that runs the agent holds its group, as `acp::cli` does: one job has what runs under it now and whatever any of it starts.
    let guard = os_process::guard_group(agent.pid).expect("the group is held");

    os_process::kill_hard(launcher.pid).expect("the launcher is ended");
    assert!(launcher.ends_within(Duration::from_secs(5)), "the launcher is still there");
    assert!(!server.ended(), "what the launcher started goes on when it ends");

    // The parents are asked while nobody has the launcher's number: a program that has it (the agent's second `ping`, when it came first) is the server's parent by that number, and they do reach it.
    let reached = procinfo::child_tree(agent.pid).contains(&(server.pid as u32));
    if procinfo::started_ticks(launcher.pid).is_none() {
        assert!(!reached, "the parents do not reach it: the program that started it is gone");
    }
    let listed = procinfo::group_members(agent.pid);
    assert!(listed.contains(&server.pid), "the job has it: {listed:?}");
    assert!(listed.iter().all(|pid| *pid != launcher.pid || procinfo::started_ticks(*pid) != launcher.began), "and does not have what ended: {listed:?}");
    let rows = scan(agent.pid);
    let row = rows.iter().find(|seen| seen.pid == server.pid).unwrap_or_else(|| panic!("a row for the server: {rows:?}"));
    assert_eq!(row.name, "ping");

    drop(guard);
    assert!(server.ends_within(Duration::from_secs(5)), "a guard that is dropped ends the group");
    drop(family);
}

/// What nobody holds is not listed by a group: there is none to ask, and what runs under the agent is found by its parents (the way it was).
#[test]
fn a_group_that_nobody_holds_lists_none() {
    let (_family, [agent, ..]) = Family::start();
    assert_eq!(procinfo::group_members(agent.pid), Vec::<Pid>::new());
    assert_eq!(procinfo::group_members(0), Vec::<Pid>::new());
    assert_eq!(procinfo::group_members(-1), Vec::<Pid>::new());
}

/// A Stop of a program ends the program and what it started: the launcher of a server is stopped and the server goes with it. Both ways of stopping: with no asking, and the asking, which
/// ends a program that no console event can be sent to (these share none with this program) at once.
#[test]
fn a_stop_that_does_not_ask_ends_what_the_program_started_with_it() {
    let (family, [agent, launcher, server]) = Family::start();
    stop(launcher.pid, true).expect("the launcher is stopped");
    assert!(launcher.ends_within(Duration::from_secs(5)), "the launcher is still there");
    assert!(server.ends_within(Duration::from_secs(5)), "what the launcher started outlived it");
    assert!(!agent.ended(), "and what is above it is let be");
    drop(family);
}

#[test]
fn a_stop_that_asks_ends_what_the_program_started_with_it() {
    let (family, [agent, launcher, server]) = Family::start();
    stop(launcher.pid, false).expect("the launcher is asked to end");
    assert!(launcher.ends_within(Duration::from_secs(5)), "the launcher is still there");
    assert!(server.ends_within(Duration::from_secs(5)), "what the launcher started outlived it");
    assert!(!agent.ended(), "and what is above it is let be");
    drop(family);
}

/// A Stop of a program that began at another second than the one that was listed touches nothing, and so does one of a program that is gone: nothing of its family either.
#[test]
fn a_stop_of_a_number_that_is_not_the_program_listed_touches_no_family() {
    let (family, [_, launcher, server]) = Family::start();
    let started = procinfo::started_secs(launcher.pid).expect("the launcher runs");
    end(&Do { pid: launcher.pid, started: started + 100, hard: true, also: Vec::new() }).expect("nothing to do is no fault");
    assert!(!launcher.ended() && !server.ended(), "nothing was ended: the number is another program's now");
    drop(family);
}
