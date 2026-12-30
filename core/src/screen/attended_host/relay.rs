//! The relay of the tool: how a call that the agent of a Thread makes reaches the assembly that the person opened for that Thread, and who the call is taken to come from.
//!
//! The tool runs in a program that the agent started, in the pane of the Thread and away from the window. What it asks comes to the window's process over a private socket
//! (`relay_system`), and who asks is read from the one thing that cannot be said wrongly: the system's own word of which program is on the other end of that connection. That
//! program is followed up through the programs that started it until one is the program of a pane that a Thread of this window runs in (`Seats`), and that Thread is the sender.
//! Nothing that the call says is read for who sends it. A program that no such pane started has no sender, a connection that the system names nobody for has none, and a call with
//! no sender is refused before its words are looked at. What else the walk refuses instead of guessing (a pane that two Threads claim, a program of an agent that its engine has
//! replaced) is in `identity`.

use super::station::Station;
use crate::screen::attended::{self, Code};
use crate::screen::attended_agent::mcp::{listed_of, says_a_host_key};
use missed::Missed;
use serde_json::{Value, json};
use std::sync::Arc;

mod identity;
mod missed;
mod offered;
mod seen;

pub(super) fn successor_frame(reply: &Value) -> Option<crate::screen::attended_ui::Frame> {
    seen::frame_of(reply)
}

/// Keep the same host checks and masks without offering a picture to MCP.
pub(super) fn local_picture(live: &attended::Live, owner: &str, frame: &str) -> Value {
    crate::screen::attended_agent::mcp::local_read(|| {
        let mut reply = live.call(owner, &json!({"op":"preview","frame":frame,"image":{"max_bytes":1048576}}));
        if let Some(parts) = reply["content"].as_array_mut() { parts.truncate(1); }
        reply
    })
}

pub use offered::Noting;

pub use identity::{Facts, Kin, Kind, Seat, Seats, seat_among, sender_of};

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
    /// The one Thread whose pane has the program; none where there is none and where more than one claims it (a call from it has no sender).
    fn thread_at(&self, pid: u32) -> Option<String> {
        match self.seat_at(pid) {
            Seat::Thread(thread) => Some(thread),
            Seat::Nobody | Seat::Several => None,
        }
    }

    fn seat_at(&self, pid: u32) -> Seat {
        seat_among(pid, &self.station.panes(), &*self.shell_pid)
    }
}

/// The relay's answer to a call that is not carried out: as every refusal of the tool is told.
fn refused(code: Code, reason: &str) -> String {
    refusal(code, reason).to_string()
}

fn refusal(code: Code, reason: &str) -> Value {
    let answer = json!({ "ok": false, "reason": reason, "evidence": { "code": code.word() } });
    json!({ "content": [{ "type": "text", "text": answer.to_string() }], "isError": true })
}

/// The yes of the person that `thread` holds now, by the id of its lease: none where it holds none, and none where no assembly is open. A lease is of one yes and its id is never made
/// again, so what is kept under it is for that yes alone. After a stop, a replaced agent, a lapse or a new yes the Thread holds another lease, or none.
fn grant_of(thread: &str) -> Option<String> {
    attended::live()?.controller().lease_of(thread)
}

/// Only one preview can own the window snapshot. Replacing the waiting
/// sender wakes the superseded caller without touching the active read.
#[derive(Default)]
struct Reads(std::sync::Mutex<Queue>);

#[derive(Default)]
struct Queue {
    active: bool,
    waiting: Option<std::sync::mpsc::Sender<()>>,
}

struct Reading<'a>(&'a Reads);

impl Queue {
    fn replace_pending(&mut self) -> std::sync::mpsc::Receiver<()> {
        let (send, receive) = std::sync::mpsc::channel();
        self.waiting = Some(send);
        receive
    }
}

#[test]
fn the_active_preview_hands_off_to_only_the_newest_waiter() {
    let reads = Reads::default();
    let active = reads.enter().unwrap();
    let first = reads.0.lock().unwrap().replace_pending();
    let latest = reads.0.lock().unwrap().replace_pending();
    assert_eq!(first.try_recv(), Err(std::sync::mpsc::TryRecvError::Disconnected));
    assert_eq!(latest.try_recv(), Err(std::sync::mpsc::TryRecvError::Empty));
    drop(active);
    assert_eq!(latest.try_recv(), Ok(()));
    assert!(reads.0.lock().unwrap().active);
    drop(Reading(&reads));
    assert!(!reads.0.lock().unwrap().active);
}

impl Reads {
    fn enter(&self) -> Option<Reading<'_>> {
        let mut state = self.0.lock().ok()?;
        if state.active {
            let receive = state.replace_pending();
            drop(state);
            receive.recv().ok()?;
        } else {
            state.active = true;
        }
        Some(Reading(self))
    }
}

impl Drop for Reading<'_> {
    fn drop(&mut self) {
        let mut state = self.0.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        state.active = state.waiting.take().is_some_and(|next| next.send(()).is_ok());
    }
}

/// What answers the calls that come to the window's process.
pub struct Relay {
    station: Arc<Station>,
    kin: Arc<dyn Kin>,
    seats: Arc<dyn Seats>,
    /// What steps came to whose answer could not be written back, for the Thread and the yes whose they were (see `missed`).
    missed: Missed,
    reads: Reads,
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
    /// The yes of the person that the call was answered under (the id of the Thread's lease): the one that the Thread held when the call came and still held when it was answered. None
    /// where it held none, where the call was no call of the agent's, or where the yes changed while the call was made: such an answer is nobody's to tell what was missed, and it keeps nothing.
    grant: Option<String>,
    /// The ids of the pictures that the controller offered for the call (see `offered`): they are in the answer, and were given to nobody until the answer is written.
    pictures: Vec<String>,
}

impl Answered {
    /// A refusal of the relay's own: no Thread made the call, or its words were not read.
    fn refusal(text: String) -> Answered {
        Answered { envelope: serde_json::from_str(&text).unwrap_or(Value::Null), text, call: None, carried: Vec::new(), grant: None, pictures: Vec::new() }
    }
}

impl Relay {
    pub fn new(station: Arc<Station>, kin: Arc<dyn Kin>, seats: Arc<dyn Seats>) -> Arc<Relay> {
        Arc::new(Relay { station, kin, seats, missed: Missed::default(), reads: Reads::default() })
    }

    /// The answer, as one line, to the call that is `line` (one JSON object: the arguments of the tool) on a connection that the system says `peer` is on the other end of. The
    /// sender is told first, from the connection; a call that has none is refused and its words are not read.
    #[cfg(any(test, test_support))]
    pub fn answer(&self, peer: Option<u32>, line: &str) -> String {
        self.answer_for(peer, line).text
    }

    /// The same, with what is needed to say that the answer was never written back (`undelivered`). An answer to a Thread that missed a step earlier carries what it missed, when it is made
    /// under the same yes of the person that the step was: the Thread that was stopped and lent a window again, or whose agent was replaced, is another recipient and is told none of it.
    pub fn answer_for(&self, peer: Option<u32>, line: &str) -> Answered {
        let thread = match sender_of(peer, self.kin.as_ref(), self.seats.as_ref()) {
            Ok(thread) => thread,
            Err(why) => return Answered::refusal(refused(Code::NotConnected, why)),
        };
        let Ok(arguments @ Value::Object(_)) = serde_json::from_str::<Value>(line.trim()) else {
            return Answered::refusal(refused(Code::BadRequest, "a call is one JSON object: the arguments of the tool"));
        };
        if arguments.get("visual_available").is_some() || arguments.get("visual_request").is_some() {
            let grant = grant_of(&thread).filter(|id| self.station.visual_tool(&thread, id).is_some());
            if arguments == json!({"visual_available":true}) {
                return Answered::refusal(grant.is_some().to_string());
            }
            let request = &arguments["visual_request"];
            if let Some(id) = grant && matches!(request["op"].as_str(), Some("status" | "annotate" | "zoom" | "propose"))
                && arguments.as_object().is_some_and(|o| o.len() == 1)
            {
                let (result, mut pictures) = offered::watching(|| self.station.visual_call(&thread, &id, request));
                let current = grant_of(&thread).as_deref() == Some(id.as_str());
                // Only a delivered successor may become the next visual anchor.
                if !pictures.is_empty() && (!current || result["isError"] != false) {
                    if let Some(open) = attended::live() { offered::refuse(open.controller(), &thread, &pictures); }
                    pictures.clear();
                }
                if current {
                    return Answered { text: result.to_string(), call: Some((thread, arguments)), envelope: result,
                        carried: Vec::new(), grant: Some(id), pictures };
                }
            }
            return Answered::refusal(refused(Code::BadRequest, "visual control unavailable"));
        }
        // The server says that it listed the tool for its client (`Lent::client_listed`). It is noted for the yes that the Thread holds now, when the name is that yes's and no other, and for the sender that
        // the connection names; the word is answered as the question whether a window is lent is, which is all that the server reads of it, and nothing of it is a call of the agent's.
        let arguments = match listed_of(&arguments) {
            Some(name) => {
                self.station.client_listed(&thread, &name, grant_of(&thread).as_deref());
                json!({ "v": 1 })
            }
            None => arguments,
        };
        // A server of tools asks whether a window is lent before it lists its tool and around each call (`attended_agent::mcp::PROBE`), and a call that says a word of the host's is refused whole:
        // neither is a call of the agent's, and what was missed waits for the agent's own next call, which would otherwise find it spent on an answer that nobody reads it from.
        let agents_own = !says_a_host_key(&arguments);
        let before = if agents_own { grant_of(&thread) } else { None };
        // The call is served as it is watched for the pictures that the controller offers it (`offered`), so that an answer that is never written can say that they were never given.
        let preview = arguments["op"] == "preview" && before.is_some();
        let _read = if preview {
            let Some(read) = self.reads.enter() else {
                return Answered::refusal(refused(Code::Busy, "A newer preview replaced this request."));
            };
            if grant_of(&thread) != before { return Answered::refusal(refused(Code::Stale, "The share changed.")) }
            Some(read)
        } else { None };
        let surface = before.as_deref().filter(|_| preview).and_then(|lease| self.station.preview_surface(&thread, lease));
        let (mut envelope, mut pictures) = crate::screen::attended_agent::mcp::with_surface(surface.as_ref(),
            || offered::watching(|| self.station.relay(&thread, &arguments)));
        // The answer is of the yes that the Thread held when the call came and holds still. A call that lived through a stop, a replaced agent, a lapse or a new yes is of no one yes: what was
        // missed under the one that went is over with it and is let go of, and none of it goes into an answer that another yes is given.
        let grant = before.filter(|before| grant_of(&thread).as_deref() == Some(before.as_str()));
        if agents_own && grant.is_none() {
            self.missed.forget(&thread);
        }
        // A stopped share or a superseded preview cannot deliver a picture
        // or a tree. Release even an automatic offer that fell back to text.
        if arguments["op"] == "preview" && envelope["isError"] == false {
            let frame = envelope["content"][0]["text"].as_str()
                .and_then(|s| serde_json::from_str::<Value>(s).ok())
                .and_then(|data| data["tree"]["frame"].as_str().map(str::to_owned));
            if let Some(frame) = frame && !attended::live().and_then(|live| live.controller().lease_facts(&thread))
                .is_some_and(|f| !f.paused && Some(&f.id) == grant.as_ref() && f.frame.as_ref() == Some(&frame))
            {
                envelope = refusal(Code::Stale, "The window changed. Request a new preview.");
            }
        }
        if preview && let Some(id) = &grant && envelope["isError"] == false {
            if surface != self.station.preview_surface(&thread, id) {
                envelope = refusal(Code::Stale, "The window moved. Request a new preview.");
            } else if let Some(mut data) = envelope["content"][0]["text"].as_str()
                .and_then(|s| serde_json::from_str::<Value>(s).ok()) {
                let visual = self.station.visual_tool(&thread, id).is_some();
                let can_act = attended::live().and_then(|live| live.controller().lease_facts(&thread))
                    .is_some_and(|f| f.id == *id && !f.paused && f.authority == attended::Authority::Do);
                let image = envelope["content"][1]["type"] == "image";
                let (_, safe) = crate::screen::attended_agent::context::controls(&data["tree"]["root"]);
                let safe = safe && data["evidence"]["protected_regions"] != true;
                let next = if !can_act { "request_control" } else if !safe { "leave_protected_input_to_person" }
                    else if !visual { "request_visual_access_then_preview" }
                    else if image { "screen_visual.propose" }
                    else if data["unchanged"] == true { "screen_visual.status" }
                    else { "screen_attended.preview_with_image" };
                data["capabilities"] = json!({"act":can_act,"visual":visual,"image_in_response":image,
                    "missing_target":next,"coordinates":"normalized_window","requires_review":true});
                if next == "screen_attended.preview_with_image" && data["tree"]["frame"].is_string() {
                    data["capabilities"]["request"] = json!({"op":"preview","frame":data["tree"]["frame"],"image":{"max_bytes":1048576}});
                }
                if let Some(surface) = surface { data["surface"] = surface; }
                envelope["content"][0]["text"] = data.to_string().into();
            }
        }
        if !pictures.is_empty() && (grant.is_none() || envelope["isError"] != false || envelope["content"][1]["type"] != "image") {
            if let Some(open) = attended::live() { offered::refuse(open.controller(), &thread, &pictures); }
            pictures.clear();
        }
        let mut carried = Vec::new();
        // A call that the window did not serve (nothing is open for the Thread, or the task is about to end) is answered with none of it: it waits for an answer that the yes itself gives.
        if let Some(grant) = grant.as_deref().filter(|_| !missed::unserved(&envelope)) {
            carried = self.missed.take(&thread, grant);
            if !carried.is_empty() && !missed::carry(&mut envelope, &carried) {
                // An answer that cannot take them is not the one to be told in: they wait for the next.
                self.missed.put_back(&thread, grant, std::mem::take(&mut carried));
            }
        }
        Answered { text: envelope.to_string(), call: Some((thread, arguments)), envelope, carried, grant, pictures }
    }

    /// The answer `told` was written back to the program that asked. The picture that it handed over is the one the person is shown of what the agent saw (`Station::looked_at`), and only while the
    /// Thread still holds the yes that the call was answered under: an answer that lived through a stop, a new yes or a new window is of no yes that goes on, and shows nothing.
    pub fn delivered(&self, told: &Answered) {
        let Some((thread, _)) = &told.call else { return };
        let Some(grant) = told.grant.as_deref() else { return };
        let Some(frame) = seen::frame_of(&told.envelope) else { return };
        if grant_of(thread).as_deref() == Some(grant) {
            if let Some(data) = told.envelope["content"][0]["text"].as_str().and_then(|s| serde_json::from_str::<Value>(s).ok()) {
                if let Some(surface) = data.get("surface") && self.station.preview_surface(thread, grant).as_ref() != Some(surface) {
                    return;
                }
                if let Some(id) = data["observation_id"].as_str() {
                    crate::screen::attended_agent::mcp::acknowledge_picture(id, &crate::sha256::hex(&frame.png));
                }
            }
            self.station.looked_at(thread, frame);
        }
    }

    /// The answer `told` could not be written back: the program that asked was gone, or did not wait. What it carried, and what it says of a step that went out, are kept for the Thread
    /// whose call it was and for the yes that it was made under, so that the next answer under that yes says what the step came to and the agent does not make it twice. Where that yes is
    /// not the Thread's any more (it was stopped, replaced or run out before this was found out), there is no agent left to tell, and the one that came after must not be told what another missed.
    /// A picture that it carried was never given either, and the controller is told so (`offered::refuse`); nothing is asked of the window again.
    pub fn undelivered(&self, told: Answered) {
        let Some((thread, arguments)) = &told.call else { return };
        // A picture in an answer that nobody read was never given, whatever became of the yes that it was offered under: the controller is told so and gives it back to that yes if it is the Thread's
        // still, and no step is made again by it. It is said before anything below, which may return early.
        if !told.pictures.is_empty()
            && let Some(open) = attended::live()
        {
            offered::refuse(open.controller(), thread, &told.pictures);
        }
        let Some(grant) = told.grant.as_deref().filter(|grant| grant_of(thread).as_deref() == Some(*grant)) else { return };
        self.missed.put_back(thread, grant, told.carried.clone());
        self.missed.keep(thread, grant, arguments, &told.envelope);
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod identity_tests;
#[cfg(test)]
mod builds;
#[cfg(test)]
mod lost_tests;
#[cfg(test)]
mod new_build_tests;
#[cfg(test)]
mod offered_tests;
#[cfg(test)]
mod seen_tests;
#[cfg(test)]
mod session_tests;
