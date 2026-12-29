//! Recordings used to check the application’s branching decisions across agent restarts.

use super::every_start;
use super::super::cassette::Cassette;
use crate::chat::Event;

/// The wires of the three agents that have tests of their own (`PRIMARY`), and omp over its own protocol, which is the agent that takes its session back.
const WIRES: [(&str, &str); 4] = [
    ("Claude Code 0.99.0", "claude-0.99.0-handshake"),
    ("Codex 2.3.0", "codex-2.3.0-handshake"),
    ("omp 18.13.3", "omp-18.13.3-acp-handshake"),
    ("omp 18.13.3 over its own protocol", "omp-18.13.3-rpc-pong"),
];

/// What a window is told of every start: the recorded ones of the registry and the approved wires, each under its own name (a start does not say which agent it is, and a Thread that went on with another
/// agent is told by the name that the new one comes up under).
pub(crate) fn every_told() -> Vec<(String, Vec<Event>)> {
    let mut all: Vec<(String, Vec<Event>)> = every_start().into_iter().map(|(label, card, started)| (label, named(&started.told, card.spec().display_name))).collect();
    all.extend(WIRES.iter().map(|(label, wire)| {
        // A wire may hold a whole turn (omp's own protocol does). What the agent said in it is left out: a start tells no rows, and the rows of the Thread are the test's own.
        let heard = Cassette::load(wire).heard();
        let before_the_turn = heard.iter().position(|event| matches!(event, Event::User { .. })).unwrap_or(heard.len());
        (label.to_string(), named(&heard[..before_the_turn], label))
    }));
    all
}

/// What the program told, with the agent that came up under `name`.
fn named(told: &[Event], name: &str) -> Vec<Event> {
    told.iter()
        // A telling that begins again (`Reset`) makes the rows of the Thread again: what a start tells of itself is what the Thread goes on with.
        .filter(|event| !matches!(event, Event::Reset))
        .map(|event| match event {
            Event::Hello { cwd, ready, session, .. } => Event::Hello { who: name.to_string(), cwd: cwd.clone(), ready: *ready, session: session.clone() },
            other => other.clone(),
        })
        .collect()
}
