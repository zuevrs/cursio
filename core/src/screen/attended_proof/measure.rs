//! What the first action costs, counted where it can be counted: at the boundary (what the agent asked), at the app (what the controller asked of it), in the
//! trees and pictures the agent was given, and in time.
//!
//! These are the numbers of the model behind the one controller, so the time in them is the controller's and the model's and nothing of a window's. What a real
//! window costs is measured by `tools/attended/measure.sh` on a test Mac, and is reported beside these and never added to them.

use super::agent::Agent;
use super::bench::{Bench, by};
use super::fixture::Build;
use crate::screen::attended::Authority;
use serde_json::json;
use std::time::{Duration, Instant};

/// What it took, from the person's yes to the answer of the first thing the agent did.
#[derive(Debug)]
pub struct Cost {
    /// Requests the agent made.
    pub requests: usize,
    /// Calls the controller made to the app for them.
    pub backend_calls: usize,
    /// Looks that gave the agent a tree.
    pub frames: usize,
    /// Answers that carried a picture of the window.
    pub pictures: usize,
    /// The size of the tree the agent read, as the text it is.
    pub tree_bytes: usize,
    /// From the first request to the answer of the first action.
    pub took: Duration,
}

/// The first action after the person's yes: a look, and a name typed into the Name field.
pub fn first_action(build: Build) -> Cost {
    let bench = Bench::new(build);
    let grant = bench.grant("thread-1", Authority::Do);
    let agent = Agent::new(&bench, "thread-1");
    let before = bench.fixture.ops().len();
    let begun = Instant::now();
    let look = agent.look(&grant).expect("the window is lent");
    let done = agent.act(&grant, &look, by("textfield", "Name", &[]), json!({ "kind": "type", "text": "Ada" }));
    let took = begun.elapsed();
    assert_eq!(done["ok"], true, "{done}");
    let calls = agent.calls();
    Cost {
        requests: calls.len(),
        backend_calls: bench.fixture.ops().len() - before,
        frames: calls.iter().filter(|call| call.op == "preview" && call.answer == "ok").count(),
        pictures: calls.iter().filter(|call| call.picture).count(),
        tree_bytes: look.tree.to_string().len(),
        took,
    }
}
