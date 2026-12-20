//! Who a call comes from: the Thread whose pane started the program that asks, read from the system's own word of which program started which, and never from anything the call says.
//!
//! The walk goes up from the program on the other end of a connection until one is the program of a pane that a Thread of this window runs in (`Seats`). Two things that the pane alone
//! cannot tell are refused here instead of being guessed:
//!
//! * A pane that two Threads claim (the window's list may hold a Thread that was replaced beside the one that took its place, for as long as it takes to be told) names no sender. The first of
//!   them found is no more the sender than the other, and a call must not go to whichever the list happened to put first.
//! * A program that is not shown to be of the agent that the Thread's engine runs now. The engine (`cursio acp`) runs one agent at a time and ends the one it lets go of, but a program of that one can be
//!   there for a moment more, and the pane and the Thread are the same for it and for the agent that came after. Where the walk passes through the engine, the program just under it (the agent that the
//!   call came from) has to be an agent that the engine holds, and the last of them to begin. The engine holds the group of each agent that it starts with a holder, a shell in the group that says which
//!   group it holds (`Kind::Holder`), so agents are known by that and never by their names (the next agent may be another program), and a tool server that the engine runs for an omp Thread, which leads a
//!   group of its own and began after the agent, is not taken for one.
//!
//! It fails closed: where the program that asks cannot be shown to be the agent that runs now, it is refused, and the reason says which. `NOT_HELD`: the program under the engine is not a group that a
//! holder holds (a program of the engine's own, or an agent whose holder did not start). `LATER` and `TOGETHER`: another agent that is held and still there began after it, or in the same second.
//! `UNCLEAR`: a program on the way, or one that the engine started, runs and the system does not say what it is; or the engine's list of what it started does not have the program that asks; or a start is
//! not said. A call from the engine's own process (its door, its bridge) has no agent under it, and the lifetime of the grant that it holds protects it (`mcp::window::Held`); a program with no engine on
//! its way is the program of a pane's own terminal. The agent that began last is never refused for another, so it is served as soon as the others are gone, and a call is judged by what runs when it is read.
//!
//! What this rests on: the system's word of who started whom, of when (in whole seconds, so two starts in one second are a tie and both are refused until one is gone), and of what a program is by its file
//! and its arguments (the engine is a file of Cursio's with `acp`; a holder is the shell that `os_process::is_holder` knows); and that the groups that an engine holds are its agents' (`acp::cli::start_agent_logged`;
//! a command that an agent asks the engine's terminal to run would be held too, and no real agent is offered it, `acp::engine::client_terminal`: while one ran, the agent's own calls would be refused, which
//! is the safe side). What it cannot reach: an agent that a Thread took ready from a holder (`acp::warm`) runs under the holder, which the window started, so its programs reach no pane through their parents
//! and are refused as programs that no pane started.

/// How far up the programs are followed: a tool of an agent is a handful of programs under the pane's own, and a chain longer than this is not one.
const MOST_UP: usize = 64;

const NOBODY_SAID: &str = "the system does not say who is on the other end of this connection";
const NO_PANE: &str = "no pane of a Thread started the program that asks";
pub(super) const SEVERAL: &str = "more than one Thread claims the pane that started the program that asks";
pub(super) const LATER: &str = "an agent program of this Thread that began after the one that asks is running: the one that asks is of an earlier start";
pub(super) const TOGETHER: &str = "two agent programs of this Thread began together: the one that asks cannot be told from the other";
pub(super) const NOT_HELD: &str = "the program that asks is not of an agent that the engine of its Thread holds";
pub(super) const UNCLEAR: &str = "the system does not say enough of the programs of this Thread's engine to tell that the program that asks is of the agent that runs now";

/// What the system says of how programs came to run. A test stands in for it.
pub trait Kin: Send + Sync {
    /// The program that started `pid`.
    fn parent(&self, pid: u32) -> Option<u32>;

    /// What the system says of the program `pid` for telling an agent's programs from another's: none where it is gone (ended, or ended and not taken yet), and `Kind::Unsaid` where it runs and the
    /// system does not say what it is. A table that knows only who started whom says every program is a plain one, and no engine is then found on the way.
    fn facts(&self, _pid: u32) -> Option<Facts> {
        Some(Facts { began: None, kind: Kind::Plain })
    }

    /// The programs that `pid` started and that run, as far as the system lists them. A list that may have been cut (the system gives a few at a time) is not given, and what looks for a program in it
    /// and does not find it refuses.
    fn started_by(&self, _pid: u32) -> Vec<u32> {
        Vec::new()
    }
}

/// What the system says of one program that runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    /// When it began, in whole seconds since 1970, where the system says. Two programs that began in the same second are not told apart by it.
    pub began: Option<u64>,
    pub kind: Kind,
}

/// What a program is, as far as telling an agent's programs apart goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The program that speaks an agent's protocol in the pane of a Thread (`cursio acp`).
    Engine,
    /// The shell that an engine starts beside each agent to hold the group of the agent, with the number of the group (`os_process::is_holder`): the engine's own word of which programs are its agents.
    Holder(u32),
    /// Any other program that the system says the words of.
    Plain,
    /// A program that runs and whose words the system does not say.
    Unsaid,
}

/// What the window's list says of the program `pid`: whether a Thread of this window runs in a pane that it is the program of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seat {
    Nobody,
    Thread(String),
    /// Two or more Threads claim the pane: none of them is the one.
    Several,
}

/// What the window knows of its Threads: the one whose pane has the program `pid`.
pub trait Seats: Send + Sync {
    fn thread_at(&self, pid: u32) -> Option<String>;

    /// The same, told apart from a pane that more than one Thread claims. A list that only knows `thread_at` is as it was: the Thread it names, or nobody.
    fn seat_at(&self, pid: u32) -> Seat {
        self.thread_at(pid).map_or(Seat::Nobody, Seat::Thread)
    }
}

/// The Thread of `panes` (each Thread with its pane) whose pane has the program `pid`, as `shell_pid` says each pane's program is: nobody where none does, and `Several` where more than
/// one Thread does. The same Thread told twice is one.
pub fn seat_among(pid: u32, panes: &[(String, u32)], shell_pid: &dyn Fn(u32) -> Option<u32>) -> Seat {
    let mut found: Option<&String> = None;
    for (thread, pane) in panes {
        if shell_pid(*pane) != Some(pid) {
            continue;
        }
        match found {
            None => found = Some(thread),
            Some(first) if first == thread => {}
            Some(_) => return Seat::Several,
        }
    }
    found.map_or(Seat::Nobody, |thread| Seat::Thread(thread.clone()))
}

/// The Thread that the program on the other end of a connection belongs to: the nearest pane of a Thread above it, or the reason there is none. `peer` is what the system says of the
/// connection and nothing else.
pub fn sender_of(peer: Option<u32>, kin: &dyn Kin, seats: &dyn Seats) -> Result<String, &'static str> {
    let mut pid = peer.filter(|pid| *pid > 1).ok_or(NOBODY_SAID)?;
    let mut path = Vec::new();
    for _ in 0..MOST_UP {
        path.push(pid);
        match seats.seat_at(pid) {
            Seat::Thread(thread) => return not_the_agent_that_runs(kin, &path).map_or(Ok(thread), Err),
            Seat::Several => return Err(SEVERAL),
            Seat::Nobody => {}
        }
        pid = kin.parent(pid).filter(|parent| *parent > 1 && *parent != pid).ok_or(NO_PANE)?;
    }
    Err(NO_PANE)
}

/// Why the program at the start of `path` (the programs from the one that asks up to the pane's) is refused although a pane of a Thread started it: where the Thread's engine is on the way and the
/// program just under it is not shown to be the agent that the engine runs now. None where it is served: no engine on the way (a pane's own terminal), or the program that asks is the engine itself
/// (its door, its bridge: no agent is under it).
fn not_the_agent_that_runs(kin: &dyn Kin, path: &[u32]) -> Option<&'static str> {
    // The engine is the nearest program on the way that the system says is one. Every program up to it is looked at, so that one whose words the system does not say is not taken for no engine.
    let mut engine_at = None;
    for (at, pid) in path.iter().enumerate() {
        match kin.facts(*pid) {
            Some(Facts { kind: Kind::Engine, .. }) => {
                engine_at = Some(at);
                break;
            }
            Some(Facts { kind: Kind::Plain | Kind::Holder(_), .. }) => {}
            Some(Facts { kind: Kind::Unsaid, .. }) | None => return Some(UNCLEAR),
        }
    }
    let at = engine_at.filter(|at| *at > 0)?;
    let (engine, under) = (path[at], path[at - 1]);
    let started = kin.started_by(engine);
    if !started.contains(&under) {
        return Some(UNCLEAR);
    }
    // The groups that the engine holds: one for each agent that it started and has not yet let go of. A program that the engine started and that the system does not say the words of may be the holder of
    // another agent, and what it is is not guessed.
    let mut held = Vec::new();
    for pid in &started {
        match kin.facts(*pid) {
            Some(Facts { kind: Kind::Holder(group), .. }) => held.push(group),
            Some(Facts { kind: Kind::Unsaid, .. }) => return Some(UNCLEAR),
            Some(_) | None => {}
        }
    }
    if !held.contains(&under) {
        return Some(NOT_HELD);
    }
    let Some(began) = kin.facts(under).and_then(|facts| facts.began) else { return Some(UNCLEAR) };
    // The agents that the engine holds beside this one. A holder stays for a moment after its agent is gone, and the leader of the group it names is then no program of the engine's: only a leader that
    // the engine started and that runs is another agent.
    for group in held.iter().filter(|group| **group != under && started.contains(group)) {
        match kin.facts(*group) {
            None => {}
            Some(Facts { began: Some(other), .. }) if other < began => {}
            Some(Facts { began: Some(other), .. }) => return Some(if other == began { TOGETHER } else { LATER }),
            Some(Facts { began: None, .. }) => return Some(UNCLEAR),
        }
    }
    None
}
