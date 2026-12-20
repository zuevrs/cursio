//! The relay of the tool: how a call that the agent of a Thread makes reaches the assembly that the person opened for that Thread, and who the call is taken to come from.
//!
//! The tool runs in a program that the agent started, in the pane of the Thread and away from the window. What it asks comes to the window's process over a private socket
//! (`relay_system`), and who asks is read from the one thing that cannot be said wrongly: the system's own word of which program is on the other end of that connection. That
//! program is followed up through the programs that started it until one is the program of a pane that a Thread of this window runs in (`Seats`), and that Thread is the sender.
//! Nothing that the call says is read for who sends it. A program that no such pane started has no sender, a connection that the system names nobody for has none, and a call with
//! no sender is refused before its words are looked at.

use super::station::Station;
use crate::screen::attended::Code;
use crate::screen::attended_agent::mcp::says_a_host_key;
use missed::Missed;
use serde_json::{Value, json};
use std::sync::Arc;

mod missed;

/// How far up the programs are followed: a tool of an agent is a handful of programs under the pane's own, and a chain longer than this is not one.
const MOST_UP: usize = 64;

/// What the system says of how programs came to run: the one that started `pid`. A test stands in for it.
pub trait Kin: Send + Sync {
    fn parent(&self, pid: u32) -> Option<u32>;
}

/// What the window knows of its Threads: the one whose pane has the program `pid`.
pub trait Seats: Send + Sync {
    fn thread_at(&self, pid: u32) -> Option<String>;
}

/// The Thread that the program on the other end of a connection belongs to: the nearest pane of a Thread above it, or the reason there is none. `peer` is what the system says of the
/// connection and nothing else.
pub fn sender_of(peer: Option<u32>, kin: &dyn Kin, seats: &dyn Seats) -> Result<String, &'static str> {
    let mut pid = peer.filter(|pid| *pid > 1).ok_or("the system does not say who is on the other end of this connection")?;
    for _ in 0..MOST_UP {
        if let Some(thread) = seats.thread_at(pid) {
            return Ok(thread);
        }
        pid = kin.parent(pid).filter(|parent| *parent > 1 && *parent != pid).ok_or("no pane of a Thread started the program that asks")?;
    }
    Err("no pane of a Thread started the program that asks")
}

/// The Threads of the station found by the program of their pane, as the session says each pane's program is (`shell_pid`: none for a pane it has not been told of).
pub struct Panes {
    station: Arc<Station>,
    shell_pid: Arc<dyn Fn(u32) -> Option<u32> + Send + Sync>,
}

impl Panes {
    pub fn new(station: Arc<Station>, shell_pid: Arc<dyn Fn(u32) -> Option<u32> + Send + Sync>) -> Panes {
        Panes { station, shell_pid }
    }
}

impl Seats for Panes {
    fn thread_at(&self, pid: u32) -> Option<String> {
        self.station.panes().into_iter().find(|(_, pane)| (self.shell_pid)(*pane) == Some(pid)).map(|(thread, _)| thread)
    }
}

/// The relay's answer to a call that is not carried out: as every refusal of the tool is told.
fn refused(code: Code, reason: &str) -> String {
    let answer = json!({ "ok": false, "reason": reason, "evidence": { "code": code.word() } });
    json!({ "content": [{ "type": "text", "text": answer.to_string() }], "isError": true }).to_string()
}

/// What answers the calls that come to the window's process.
pub struct Relay {
    station: Arc<Station>,
    kin: Arc<dyn Kin>,
    seats: Arc<dyn Seats>,
    /// What steps came to whose answer could not be written back, for the Thread whose they were (see `missed`).
    missed: Missed,
}

/// The answer to a call, with what is needed to tell what became of it: written back, or not.
pub struct Answered {
    /// The line to write back.
    pub text: String,
    /// The Thread that made the call and what it asked, where the call had a sender and was one.
    call: Option<(String, Value)>,
    /// The answer as the tool made it, and what earlier answers it carries.
    envelope: Value,
    carried: Vec<Value>,
}

impl Answered {
    /// A refusal of the relay's own: no Thread made the call, or its words were not read.
    fn refusal(text: String) -> Answered {
        Answered { envelope: serde_json::from_str(&text).unwrap_or(Value::Null), text, call: None, carried: Vec::new() }
    }
}

impl Relay {
    pub fn new(station: Arc<Station>, kin: Arc<dyn Kin>, seats: Arc<dyn Seats>) -> Arc<Relay> {
        Arc::new(Relay { station, kin, seats, missed: Missed::default() })
    }

    /// The answer, as one line, to the call that is `line` (one JSON object: the arguments of the tool) on a connection that the system says `peer` is on the other end of. The
    /// sender is told first, from the connection; a call that has none is refused and its words are not read.
    #[cfg(test)]
    pub fn answer(&self, peer: Option<u32>, line: &str) -> String {
        self.answer_for(peer, line).text
    }

    /// The same, with what is needed to say that the answer was never written back (`undelivered`). An answer that goes to a Thread that was missed earlier carries what it missed.
    pub fn answer_for(&self, peer: Option<u32>, line: &str) -> Answered {
        let thread = match sender_of(peer, self.kin.as_ref(), self.seats.as_ref()) {
            Ok(thread) => thread,
            Err(why) => return Answered::refusal(refused(Code::NotConnected, why)),
        };
        let Ok(arguments @ Value::Object(_)) = serde_json::from_str::<Value>(line.trim()) else {
            return Answered::refusal(refused(Code::BadRequest, "a call is one JSON object: the arguments of the tool"));
        };
        let mut envelope = self.station.relay(&thread, &arguments);
        // A server of tools asks whether a window is lent before it lists its tool and around each call (`attended_agent::mcp::PROBE`), and a call that says a word of the host's is refused whole:
        // neither is a call of the agent's, and what was missed waits for the agent's own next call, which would otherwise find it spent on an answer that nobody reads it from.
        let mut carried = if says_a_host_key(&arguments) { Vec::new() } else { self.missed.take(&thread) };
        if !carried.is_empty() && !missed::carry(&mut envelope, &carried) {
            // An answer that cannot take them is not the one to be told in: they wait for the next.
            self.missed.put_back(&thread, std::mem::take(&mut carried));
        }
        Answered { text: envelope.to_string(), call: Some((thread, arguments)), envelope, carried }
    }

    /// The answer `told` could not be written back: the program that asked was gone, or did not wait. What it carried, and what it says of a step that went out, are kept for the
    /// Thread whose call it was, so that the next answer to that Thread says what the step came to and the agent does not make it twice.
    pub fn undelivered(&self, told: Answered) {
        let Some((thread, arguments)) = &told.call else { return };
        self.missed.put_back(thread, told.carried.clone());
        self.missed.keep(thread, arguments, &told.envelope);
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod builds;
#[cfg(test)]
mod lost_tests;
#[cfg(test)]
mod new_build_tests;
