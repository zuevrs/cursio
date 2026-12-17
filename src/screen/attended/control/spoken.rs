//! The person's words, heard by the spoken front and carried to the controller as the person's own.
//!
//! The front (the voice's door) reads what was said and decides: the words are not for the screen (`pass`), mean nothing now (`ignore`), are refused, or ask something of the
//! controller (`ask`), and then it hands back a request of the boundary. It asks and never does. Here it is asked as the person, with the facts of the lease that only the
//! controller holds, and what it asks is carried out only as far as a word may go: to look, to point, to hold back, to go on and to stop. A word never works a window, whatever the
//! front says, and what it asks is checked as an agent's request would be: the Thread, the lease and the frame against what the host holds. Words that are for the agent hold the
//! lease back, since the person is talking to it while it works.

use super::{Adapter, Asker, Caller, Code, Controller, Host, Signal};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};

/// What a word may ask for: to look, to point, to hold back, to go on and to stop. Never to work (`act`) and never to do it all again (`replay`).
const WORDS_MAY: [&str; 5] = ["preview", "show", "pause", "resume", "stop"];

/// The front is asked once for the words and once more when it had to have the window looked at first.
const ROUNDS: usize = 2;

/// The microphone's own facts, which only the host knows: the opening that is listened to now, and the place of the newest partial it has given.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mic {
    pub capture: String,
    pub latest: u32,
}

/// What the person's words came to.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    /// Not for the screen: the words go on where they would have gone, to the agent or into the field. A lease that the Thread holds is held back by them.
    Pass,
    /// Nothing was done and the words mean nothing now: a partial, or words that are old.
    Ignore,
    /// The words asked something of the controller as the person's own, and this is its answer. With `consume` the words were that request and are not also a message to the agent.
    Asked { consume: bool, reply: Value },
    /// Not allowed, and why: the code and the words of the boundary. Nothing was done.
    Refused { code: String, reason: String },
}

impl Controller {
    /// What the person said to `thread`, put to `front` and carried out as far as a word may go. `utterance` is the words as the recognizer or the keyboard gave them (the
    /// front reads nothing of them but their letters); `mic` is the microphone's own facts, when it is a voice. A front that does not answer as it should, or panics, is no word
    /// for the screen: the words are the agent's.
    pub fn hear(&self, front: &dyn Adapter, thread: &str, utterance: &Value, mic: Option<&Mic>) -> Heard {
        let person = Asker::new(thread, Caller::Person);
        let mut looked: Option<Value> = None;
        for round in 0..ROUNDS {
            let Some(said) = self.ask_front(front, thread, utterance, mic, looked.take()) else { return self.the_agents_words(thread) };
            let ok = said["ok"].as_bool() == Some(true);
            match (said["route"].as_str().unwrap_or_default(), ok) {
                ("ignore", true) => return Heard::Ignore,
                ("refuse", false) => {
                    let text = |key: &str, otherwise: &str| said[key].as_str().unwrap_or(otherwise).to_string();
                    return Heard::Refused { code: text("code", Code::Failed.word()), reason: text("reason", "the words were not taken") };
                }
                ("ask", true) => {}
                _ => return self.the_agents_words(thread),
            }
            let Some(request) = said.get("request").filter(|request| request.is_object()) else { return Heard::Ignore };
            if !WORDS_MAY.contains(&request["op"].as_str().unwrap_or_default()) {
                let reason = "a word looks, points, holds back, goes on or stops: it does not work a window";
                return Heard::Refused { code: Code::Denied.word().to_string(), reason: reason.to_string() };
            }
            let reply = self.handle(&person, request);
            let again = said["next"].as_str() == Some("ask_again") && round + 1 < ROUNDS && reply["ok"] == true;
            if again && let (Some(frame), Some(tree)) = (reply.get("frame"), reply.get("tree").filter(|tree| tree.is_object())) {
                looked = Some(json!({ "frame": frame, "tree": tree }));
                continue;
            }
            return Heard::Asked { consume: said["consume"].as_bool() == Some(true), reply };
        }
        Heard::Ignore
    }

    /// The front's answer to the words, with the facts that only the host has beside them: the Thread, the person, the clock, the lease the controller holds for the Thread, the
    /// microphone, and the last tree the agent was given (or the one that was just looked at for these words).
    fn ask_front(&self, front: &dyn Adapter, thread: &str, utterance: &Value, mic: Option<&Mic>, looked: Option<Value>) -> Option<Value> {
        let now = self.now();
        let (lease, seen) = {
            let mut desk = self.desk.locked();
            desk.expire(now);
            match desk.lease.as_ref().filter(|lease| lease.thread == thread) {
                Some(lease) => (Some(lease.facts(now)), lease.seen.clone()),
                None => (None, None),
            }
        };
        self.flush();
        let mut host = Host { thread: thread.to_string(), caller: Caller::Person, now_ms: now, lease, target: None }.to_value();
        if let Some(mic) = mic {
            host["voice"] = json!({ "capture": mic.capture, "latest": mic.latest });
        }
        if let Some(seen) = looked.or_else(|| seen.map(|seen| json!({ "frame": seen.frame, "tree": seen.tree }))) {
            host["seen"] = seen;
        }
        let request = json!({ "v": 1, "utterance": utterance, "host": host });
        crate::window_log::catch_quietly(std::panic::AssertUnwindSafe(|| front.handle(&request))).ok()
    }

    /// Words for the agent: the person is talking to it while it works the window, so the lease is held back until they say to go on.
    fn the_agents_words(&self, thread: &str) -> Heard {
        self.signal(Signal::Question { thread: thread.to_string() });
        Heard::Pass
    }
}
