//! What each agent that attended actions are offered to can take, read from what it said at its start.
//!
//! Cursio keeps one table of what an agent can do in a Thread (`vendors::thread_caps`): its card says what was seen, and what the agent says
//! in its answer to `initialize` wins over the card. Pictures are read from there, so a window and this adapter never disagree about them.
//! What the table does not hold and an attended action needs is read from the same answer: the doors for a tool server that the agent says
//! it takes, and whether it takes a word in the middle of a turn (the way to tell it that the window was paused or taken back).

use crate::vendors::thread_caps::{Cap, Run, Which};
use crate::vendors::{ToolsDoor, VendorId};
use serde_json::{Value, json};

/// Recorded initialization fixtures. Eligibility is independent of fixture coverage.
#[cfg(any(test, test_support))]
pub const OFFERED_TO: [VendorId; 3] = [VendorId::Claude, VendorId::Codex, VendorId::Omp];

pub fn offered_here(_agent: VendorId) -> bool {
    cfg!(target_os = "macos") || cfg!(all(target_os = "windows", feature = "windows-automation"))
}

/// What the agent of a Thread said at its start, as the answer to `initialize` that `discover` reads, made from what a window is told of it (`session_actions::Said`: the agent's own program keeps the
/// answer itself). A window that passed no word at all would have the agent read as one that takes no picture, for `discover` takes a word that is not there for a no: so the window says what it was told,
/// and an agent that has not said yet says nothing, which is the same thing.
pub fn initialize_of(said: &crate::vendors::session_actions::Said) -> Value {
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
pub struct Capabilities {
    /// The key of its card (`claude`, `codex`, `omp`).
    pub agent: &'static str,
    /// A picture can go to it in a message: without it a frame can be described by its tree and not shown.
    pub images: bool,
    /// The host can read text locally from an approved window picture.
    pub ocr: bool,
    /// It takes a tool server at an address (`mcpCapabilities.http`). A program is taken by every agent, and that is the protocol's baseline.
    pub http: bool,
    /// It takes one by server-sent events (`mcpCapabilities.sse`).
    pub sse: bool,
    /// It takes a word in the middle of a turn.
    pub steering: bool,
    /// How Cursio's tools reach it, as its card says: `stdio`, `http` or `file`.
    pub door: &'static str,
}

#[path = "grounding.rs"]
mod grounding;

impl super::Thread {
    fn ocr_nodes(&self, request: &super::Request, id: &str, ticket: u64) -> Option<&[super::Node]> {
        if self.ticket != ticket || !self.caps.ocr { return None }
        let frames = self.frames_for(request).ok()?;
        let frame = frames.of(id, request.window.as_deref(), request.generation.as_deref()).ok()?;
        if frame.scope != super::Scope::Window || frame.superseded || !grounding::needs_ocr(&frame.nodes) { return None }
        Some(&frame.nodes)
    }
}

impl super::Attended {
    /// Called only on a checked picture. The caller also checks the recipient
    /// and mask at handover, but older frames can still have the same mask.
    pub(super) fn enrich_ocr(&self, request: &super::Request, id: &str, ticket: u64, image: &Value, out: &mut Value) {
        if image["mime"] != "image/png" { return; }
        let Some(data) = image["data"].as_str() else { return };
        self.with_ocr(request, id, ticket, out, || crate::screen::attended_host::station::Station::ocr_hits(data));
    }

    fn with_ocr(&self, request: &super::Request, id: &str, ticket: u64, out: &mut Value, read: impl FnOnce() -> Option<Value>) {
        let nodes = {
            let threads = self.threads();
            let Some(nodes) = threads.get(&request.thread).and_then(|held| held.ocr_nodes(request, id, ticket)) else { return };
            nodes.to_vec()
        };
        // A preview can supersede this frame while the native recognizer runs.
        // Leave the lock free throughout recognition and secret filtering.
        let Some(hits) = read() else { return };
        let lines: Vec<_> = hits.as_array().into_iter().flatten().filter_map(grounding::line).collect();
        let targets = json!(grounding::merge(&nodes, &lines));
        let threads = self.threads();
        let current = threads.get(&request.thread).and_then(|held| held.ocr_nodes(request, id, ticket));
        if current == Some(nodes.as_slice()) {
            out["evidence"]["grounding"] = targets;
            out["evidence"]["ocr_hits"] = hits;
        }
    }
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
    pub fn gaps(&self) -> Vec<&'static str> {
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

    pub fn to_json(&self) -> Value {
        json!({
            "agent": self.agent,
            "images": self.images,
            "ocr": self.ocr,
            "http": self.http,
            "sse": self.sse,
            "steering": self.steering,
            "door": self.door,
            "gaps": self.gaps(),
        })
    }
}

/// What the agent of a card can take, from the card and from the result of its `initialize` (`{"protocolVersion": .., "agentCapabilities": {..}, ..}`).
pub fn discover(id: VendorId, initialize: &Value) -> Result<Capabilities, String> {
    let spec = id.spec();
    let mut run = Run::of_card(Some(id));
    run.at_initialize(initialize);
    let images = matches!(run.get(Which::Images), Cap::Yes(_));
    let can = initialize.get("agentCapabilities").unwrap_or(&Value::Null);
    let door = |name: &str| can.get("mcpCapabilities").and_then(|doors| doors.get(name)).and_then(Value::as_bool).unwrap_or(false);
    Ok(Capabilities {
        agent: spec.key,
        images,
        ocr: crate::screen::ocr::available(),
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

#[cfg(any(test, test_support))]
#[test]
fn all_cards_can_discover_their_own_capabilities_before_sharing() {
    for id in VendorId::ALL {
        assert_eq!(discover(id, &json!({})).unwrap().agent, id.spec().key);
    }
}

#[cfg(test)]
#[test]
fn ocr_never_publishes_a_password_or_a_replaced_frame() {
    use super::{Attended, Origin, Scope, request, scoped};
    let host = Attended::new();
    host.bind("t", "codex", &json!({}), Origin::Person).unwrap();
    let request = request::read(&json!({
        "v":1, "op":"preview", "thread":"t", "lease":"l", "window":"w", "generation":"g", "frame":"f", "image":{}
    })).unwrap();
    let remember = |id: &str, role: &str| {
        let raw = json!({"frame":id,"window":"w","generation":"g","root":{"id":"a","role":role}});
        let (frame, _) = scoped::scope(&raw, Some("w"), "g", Scope::Window).unwrap();
        let mut threads = host.threads();
        let held = threads.get_mut("t").unwrap();
        held.caps.ocr = true;
        held.frames.remember(frame);
        held.ticket
    };
    let mut out = json!({"evidence":{}});
    let hits = || Some(json!([{"text":"Open","x":0.1,"y":0.2,"width":0.3,"height":0.4,"confidence":0.0}]));
    for role in ["PasswordBox", "AXSecureTextField"] {
        let ticket = remember("f", role);
        host.with_ocr(&request, "f", ticket, &mut out, || panic!("protected frame reached OCR"));
    }
    let ticket = remember("f", "Canvas");
    host.with_ocr(&request, "f", ticket, &mut out, || {
        remember("next", "Canvas");
        hits()
    });
    host.with_ocr(&request, "f", ticket, &mut out, || panic!("superseded frame reached OCR"));
    assert_eq!(out["evidence"], json!({}));
    remember("f", "Canvas");
    host.with_ocr(&request, "f", ticket, &mut out, || None);
    assert_eq!(out["evidence"], json!({}));
    host.with_ocr(&request, "f", ticket, &mut out, hits);
    assert_eq!(out["evidence"]["ocr_hits"], hits().unwrap());
    assert_eq!(out["evidence"]["grounding"][0]["text"], "Open");
}
