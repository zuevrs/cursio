//! What each agent that attended actions are offered to can take, read from what it said at its start.
//!
//! Cursio keeps one table of what an agent can do in a Thread (`vendors::thread_caps`): its card says what was seen, and what the agent says
//! in its answer to `initialize` wins over the card. Pictures are read from there, so a window and this adapter never disagree about them.
//! What the table does not hold and an attended action needs is read from the same answer: the doors for a tool server that the agent says
//! it takes, and whether it takes a word in the middle of a turn (the way to tell it that the window was paused or taken back).

use crate::vendors::thread_caps::{Cap, Run, Which};
use crate::vendors::{ToolsDoor, VendorId};
use serde_json::{Value, json};

/// The agents that attended actions are offered to: the three that a Thread is mostly run with, whose recorded starts are in `src/acp/tests/wires`.
pub(crate) const OFFERED_TO: [VendorId; 3] = [VendorId::Claude, VendorId::Codex, VendorId::Omp];

/// Whether `agent` is told in its Thread that the person may lend it a window (`briefing::Fact::Window`): the agents of `OFFERED_TO`, on the computers where this program has a window to lend, which is
/// the Mac (the station and the tool's command are Unix, and only the Mac has a platform to answer them). It adds no agent to the list and lends nothing: what the agent is told is that nothing is lent
/// before the person says yes in its Thread.
pub(crate) fn offered_here(agent: VendorId) -> bool {
    cfg!(target_os = "macos") && OFFERED_TO.contains(&agent)
}

/// What the agent of a Thread said at its start, as the answer to `initialize` that `discover` reads, made from what a window is told of it (`session_actions::Said`: the agent's own program keeps the
/// answer itself). A window that passed no word at all would have the agent read as one that takes no picture, for `discover` takes a word that is not there for a no: so the window says what it was told,
/// and an agent that has not said yet says nothing, which is the same thing.
pub(crate) fn initialize_of(said: &crate::vendors::session_actions::Said) -> Value {
    if !said.spoke {
        return json!({});
    }
    json!({
        "agentCapabilities": { "promptCapabilities": { "image": said.image } },
        "_meta": { "steering": { "supported": said.steering } },
    })
}

/// What one agent can take, for the things an attended action asks of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Capabilities {
    /// The key of its card (`claude`, `codex`, `omp`).
    pub agent: &'static str,
    /// A picture can go to it in a message: without it a frame can be described by its tree and not shown.
    pub images: bool,
    /// It takes a tool server at an address (`mcpCapabilities.http`). A program is taken by every agent, and that is the protocol's baseline.
    pub http: bool,
    /// It takes one by server-sent events (`mcpCapabilities.sse`).
    pub sse: bool,
    /// It takes a word in the middle of a turn.
    pub steering: bool,
    /// How Cursio's tools reach it, as its card says: `stdio`, `http` or `file`.
    pub door: &'static str,
}

impl Capabilities {
    /// What an agent lacks of what a request needs: `images` where a picture was asked for and the agent takes none.
    pub(super) fn lacks(&self, wants_picture: bool) -> Vec<&'static str> {
        let mut lacks = Vec::new();
        if wants_picture && !self.images {
            lacks.push("images");
        }
        lacks
    }

    /// What the agent lacks of what attended actions would use, each with what is left without it: a word for each, to be counted and to be reported.
    pub(crate) fn gaps(&self) -> Vec<&'static str> {
        let mut gaps = Vec::new();
        if !self.images {
            gaps.push("images");
        }
        if !self.steering {
            gaps.push("steering");
        }
        let door_open = match self.door {
            "stdio" => true,
            "http" => self.http,
            _ => false,
        };
        if !door_open {
            gaps.push("tool_door");
        }
        gaps
    }

    pub(crate) fn to_json(&self) -> Value {
        json!({
            "agent": self.agent,
            "images": self.images,
            "http": self.http,
            "sse": self.sse,
            "steering": self.steering,
            "door": self.door,
            "gaps": self.gaps(),
        })
    }
}

/// What the agent of a card can take, from the card and from the result of its `initialize` (`{"protocolVersion": .., "agentCapabilities": {..}, ..}`).
/// An agent that attended actions are not offered to is refused with a sentence: its card may say what it takes, but nothing has shown that these tools are safe in its hands.
pub(crate) fn discover(id: VendorId, initialize: &Value) -> Result<Capabilities, String> {
    let spec = id.spec();
    if !OFFERED_TO.contains(&id) {
        return Err(format!("{} is not an agent that attended actions are offered to", spec.display_name));
    }
    let mut run = Run::of_card(Some(id));
    run.at_initialize(initialize);
    let images = matches!(run.get(Which::Images), Cap::Yes(_));
    let can = initialize.get("agentCapabilities").unwrap_or(&Value::Null);
    let door = |name: &str| can.get("mcpCapabilities").and_then(|doors| doors.get(name)).and_then(Value::as_bool).unwrap_or(false);
    Ok(Capabilities {
        agent: spec.key,
        images,
        http: door("http"),
        sse: door("sse"),
        steering: initialize.pointer("/_meta/steering/supported").and_then(Value::as_bool).unwrap_or(false),
        door: match spec.tools_door {
            ToolsDoor::Stdio => "stdio",
            ToolsDoor::Http => "http",
            ToolsDoor::File => "file",
        },
    })
}
