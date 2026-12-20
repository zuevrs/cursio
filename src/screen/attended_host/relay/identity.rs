//! Who a call comes from: the Thread whose pane started the program that asks, read from the system's own word of which program started which, and never from anything the call says.
//!
//! The walk goes up from the program on the other end of a connection until one is the program of a pane that a Thread of this window runs in (`Seats`). Two things that the pane alone
//! cannot tell are refused here instead of being guessed:
//!
//! * A pane that two Threads claim (the window's list may hold a Thread that was replaced beside the one that took its place, for as long as it takes to be told) names no sender. The first of
//!   them found is no more the sender than the other, and a call must not go to whichever the list happened to put first.
//! * A program of an agent that the Thread's engine has since replaced. The engine (`cursio acp`) runs one agent at a time and ends the one it lets go of, but a program of that one can be
//!   there for a moment more, and the pane and the Thread are the same for it and for the agent that came after. Where the walk passes through the engine, the program just under it that the
//!   call came from (the agent) is set beside the other programs that the engine started and that are of its own kind: leaders of a group of their own, with the same name. If one of them
//!   began after it, or in the same second, the one that asks cannot be told from the agent that runs now and is refused. The later one is never refused for an earlier one, so the agent that
//!   runs is served as soon as the other is gone. Where the system says too little (`Kin::facts`) or no engine is found on the way (a tool in the engine's own process), nothing is told apart.
//!
//! What this rests on: every program that an engine starts in a group of its own is an agent's (a command that an agent asks the engine's terminal to run would be one too, but no real
//! agent is offered it: `acp::engine::client_terminal`), and any other the engine starts has another name or leads no group. What it cannot reach: an agent that a Thread took ready from
//! a holder (`acp::warm`) runs under the holder, which the window started, so its programs reach no pane through their parents and are refused as programs that no pane started.

/// How far up the programs are followed: a tool of an agent is a handful of programs under the pane's own, and a chain longer than this is not one.
const MOST_UP: usize = 64;

const NOBODY_SAID: &str = "the system does not say who is on the other end of this connection";
const NO_PANE: &str = "no pane of a Thread started the program that asks";
pub(super) const SEVERAL: &str = "more than one Thread claims the pane that started the program that asks";
pub(super) const LATER: &str = "an agent program of this Thread that began after the one that asks is running: the one that asks is of an earlier start";
pub(super) const TOGETHER: &str = "two agent programs of this Thread began together: the one that asks cannot be told from the other";

/// What the system says of how programs came to run. A test stands in for it.
pub trait Kin: Send + Sync {
    /// The program that started `pid`.
    fn parent(&self, pid: u32) -> Option<u32>;

    /// What the system says of the program `pid` for telling the programs of one agent's start from another's, or nothing where it does not say (a program that is gone, one that ended and is
    /// not taken yet, one that is not ours to ask after). Where nothing is said of a program nothing is told apart by it.
    fn facts(&self, _pid: u32) -> Option<Facts> {
        None
    }

    /// The programs that `pid` started and that run.
    fn started_by(&self, _pid: u32) -> Vec<u32> {
        Vec::new()
    }
}

/// What the system says of one program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    /// When it began, in whole seconds since 1970. Two programs that began in the same second are not told apart by it.
    pub began: u64,
    /// It leads a process group of its own, as every agent that an engine starts does (a helper that the engine runs for a moment does not).
    pub leads_a_group: bool,
    pub kind: Kind,
}

/// What a program is, as far as telling an agent's programs apart goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The program that speaks an agent's protocol in the pane of a Thread (`cursio acp`).
    Engine,
    /// Another program of Cursio's own (`cursio mcp`, `cursio screen`): never an agent's.
    Cursio,
    /// Any other program, by the name that the system gives it.
    Program(String),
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
            Seat::Thread(thread) => return earlier_than_another(kin, &path).map_or(Ok(thread), Err),
            Seat::Several => return Err(SEVERAL),
            Seat::Nobody => {}
        }
        pid = kin.parent(pid).filter(|parent| *parent > 1 && *parent != pid).ok_or(NO_PANE)?;
    }
    Err(NO_PANE)
}

/// Why the program at the start of `path` (the programs from the one that asks up to the pane's) is not served, where it is of an agent that the Thread's engine has replaced or cannot be
/// told from the one that runs now; none where it is served. The engine is the nearest program on the way up that the system says is one, and the one that asks is not the engine itself (a
/// tool in the engine's own process has no agent under it).
fn earlier_than_another(kin: &dyn Kin, path: &[u32]) -> Option<&'static str> {
    let (engine, under) = path.iter().enumerate().skip(1).find_map(|(at, pid)| (kin.facts(*pid)?.kind == Kind::Engine).then(|| (*pid, path[at - 1])))?;
    let mine = kin.facts(under)?;
    if !mine.leads_a_group || !matches!(mine.kind, Kind::Program(_)) {
        return None;
    }
    for other in kin.started_by(engine) {
        if other == under {
            continue;
        }
        let Some(theirs) = kin.facts(other) else { continue };
        if theirs.leads_a_group && theirs.kind == mine.kind && theirs.began >= mine.began {
            return Some(if theirs.began == mine.began { TOGETHER } else { LATER });
        }
    }
    None
}
