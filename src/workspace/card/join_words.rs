//! What `Join a session...` says (`build273_one_server_many_screens`, t4): the row of a session that runs, the line of a list with none in it, and the one line for each way a
//! press can fail. Plain functions of what they are handed, so a line is tested without a window and the words lint (`src/words_test.rs`) reads this file.
//!
//! A line is ONE line. It names the agent and, where it is about a session, the session by the name it has in the list; it says what is the matter and, where there is something to
//! do, what to do. A line about a door that needs a token names the agent and where the token goes (the variable's name) and never has a token in it: Cursio asks whether the variable
//! is set and never reads what is in it, so there is no token to say.

use super::*;
use crate::sessions::join::Asked;
use crate::sessions::{Doing, Running};
use crate::vendors::join::{Door, Holder};
use std::time::UNIX_EPOCH;

/// The most letters of a session's name that a line keeps.
const NAME_MOST: usize = 40;

/// What is said while the readers are asked and are slow.
pub(super) const READING: &str = tr_const!("Reading what runs\u{2026}");

/// What the row of a session says of what it is doing: `waiting` where it asks something of the person, and `running` for the rest.
pub(super) fn state_word(doing: Option<Doing>) -> &'static str {
    if doing.is_some_and(Doing::asks) { "waiting" } else { "running" }
}

/// When the session began, as far as anything says: what the source said, else the time of its last write, and none where neither is a time.
fn began(running: &Running) -> Option<SystemTime> {
    running.since.or((running.at > UNIX_EPOCH).then_some(running.at))
}

/// The name of a session in a row and in a line: the name the person gave it, else what the agent calls it, else the agent's own name.
pub(super) fn name_of(running: &Running, given: Option<&str>) -> String {
    tabs::first_non_empty([given, Some(running.title.as_str())], running.product.name())
}

/// The name as a line keeps it: its words with one space between them, and not longer than `NAME_MOST`, so that a line stays a line.
fn short(name: &str) -> String {
    let one = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut = crate::graphemes::head(&one, NAME_MOST);
    if cut.len() < one.len() { format!("{cut}\u{2026}") } else { cut.to_string() }
}

/// The quiet line under the name of a row: whose it is, whether it works or waits for the person, and how long ago it began (`since 12m`).
pub(super) fn row_detail(running: &Running, now: SystemTime) -> String {
    let mut line = format!("{} \u{b7} {}", running.product.name(), state_word(running.doing));
    if let Some(since) = began(running) {
        line.push_str(&format!(" \u{b7} {}", super::running_group::since_words(now, Some(since))));
    }
    line
}

/// What the list says when no session is in it, and, when an agent could not be read, that it could not be (a list that left one out must not look like a list that
/// has nothing to leave out).
pub(super) fn nothing(unreadable: &[&str]) -> String {
    let base = tr!("No other session is running on this computer");
    if unreadable.is_empty() { base.to_string() } else { format!("{base}. {}", super::running_group::unreadable_words(unreadable)) }
}

/// What a window on another computer says: the sessions that run there are for the Cursio that runs there to join.
pub(super) fn far(computer: &str) -> String {
    tr_f!("This window is on {computer}: the sessions that run there are joined from the Cursio on it", computer = computer)
}

/// What is said while a door is slow to answer.
pub(super) fn asking(agent: &str, name: &str) -> String {
    tr_f!("Asking {agent} about {session}\u{2026}", agent = agent, session = short(name))
}

/// An agent whose card has no door: why it has none, in the words of its card.
pub(super) fn no_door(agent: &str, why: &str) -> String {
    tr_f!("{agent} has no second screen: {why}", agent = agent, why = why)
}

/// The session ended after the list was read.
fn ended(name: &str) -> String {
    tr_f!("{session} is not running any more, so there is nothing to join", session = short(name))
}

/// The server that holds the agent's sessions is not running: a screen asked for the session would begin another program on it.
fn no_server(agent: &str, name: &str) -> String {
    tr_f!("{agent} has no shared server running, so a second screen for {session} would start another {agent} on it", agent = agent, session = short(name))
}

/// The way to the session is not on this system.
fn not_here(agent: &str, door: Door) -> String {
    match door {
        Door::Held(Holder::Tmux) => tr_f!("{agent} keeps its sessions in tmux, which Cursio did not find on this computer", agent = agent),
        Door::Held(Holder::SharedServer) => tr_f!("{agent}\u{2019}s shared server is not available on Windows yet", agent = agent),
        _ => tr_f!("{agent} has no way to its sessions on this computer", agent = agent),
    }
}

/// The server's address is not known: only the line that started it says where it is.
fn no_address(agent: &str) -> String {
    tr_f!("Cursio does not know where {agent}\u{2019}s server is: only the line that started it says", agent = agent)
}

/// The server asks for a password that the person has not given: which agent, and the name of the variable that it goes in. Never the password.
fn token(agent: &str, variable: &str) -> String {
    tr_f!("{agent} asks for a password to join: set {variable} before Cursio starts, then join again", agent = agent, variable = variable)
}

/// The door could not be asked, in the words of the system or of the program that was asked.
fn unsaid(agent: &str, name: &str, why: &str) -> String {
    tr_f!("{agent} did not say whether {session} still runs: {why}", agent = agent, session = short(name), why = why)
}

/// The line for what a press came to, when it did not come to a screen: none for a screen.
pub(super) fn refusal(running: &Running, name: &str, asked: &Asked) -> Option<String> {
    let agent = running.product.name();
    Some(match asked {
        Asked::Screen(_) => return None,
        Asked::Ended => ended(name),
        Asked::NoServer => no_server(agent, name),
        Asked::NotHere => not_here(agent, running.product.spec().join_here()),
        Asked::NoAddress => no_address(agent),
        Asked::Token(variable) => token(agent, variable),
        Asked::Unsaid(why) => unsaid(agent, name, why),
    })
}

#[cfg(test)]
#[path = "join_words_tests.rs"]
mod join_words_tests;
