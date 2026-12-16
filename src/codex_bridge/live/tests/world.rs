//! One window's worth of a Thread and a call on it, run against the synthetic server: the connection of the adapter with the relay's own bookkeeping on it, the refusal door that ships, the router, the
//! controller of the call, the audio and what the person has in the composer. The person's actions and the server's words are fed in one at a time, so that a test puts a late word between any two.

use super::attach::{tap_after_start, Tap};
use super::call::{observed, route, Call, Effect, Input, Media, Route, Surface};
use super::negotiate::{run, Mode, Negotiation, Ready, Why, ALL_SHOWN, OUR_NAME};
use super::stand_in::{Profile, StandIn, ADAPTER};
use super::wire;
use crate::codex_bridge::live::shut;
use serde_json::{json, Value};

pub const THREAD: &str = "chat-thread";

/// What the person has in the window and has not sent. A call is made without a way to reach it, and is checked to leave it as it was.
#[derive(Clone, Debug, PartialEq)]
pub struct Composer {
    pub draft: String,
    pub attachments: Vec<String>,
    pub mode: &'static str,
    pub model: &'static str,
}

pub struct World {
    pub server: StandIn,
    pub call: Call,
    pub tap: Tap,
    pub mode: Mode,
    pub composer: Composer,
    /// Every line that went on to the adapter, in order: what the server said that is not the call's.
    pub to_adapter: Vec<Value>,
    /// What the relay's door answered to the adapter in the place of the server.
    pub door_replies: Vec<Value>,
    /// How many lines the server said and were taken off its outbox while the line was up.
    pub delivered: usize,
    /// Every line that the call consumed.
    pub consumed: Vec<Value>,
    /// Every request that the call put to the server.
    pub sent: Vec<Value>,
    /// What was done to the audio, in order.
    pub media: Vec<Media>,
    pub opened: u32,
    pub closed: u32,
    pub surfaces: Vec<Surface>,
    /// Every time a call was turned off before it began.
    pub turned_off: Vec<Why>,
    pub connected: bool,
}

impl World {
    pub fn new(profile: Profile) -> World {
        let mut server = StandIn::new(profile, THREAD);
        let tap = tap_after_start(&mut server, true, OUR_NAME);
        World {
            server,
            call: Call::new(),
            tap,
            mode: Mode::Private,
            composer: Composer { draft: "a half-written follow-up".into(), attachments: vec!["notes.md".into()], mode: "agent", model: "gpt-synthetic" },
            to_adapter: Vec::new(),
            door_replies: Vec::new(),
            delivered: 0,
            consumed: Vec::new(),
            sent: Vec::new(),
            media: Vec::new(),
            opened: 0,
            closed: 0,
            surfaces: Vec::new(),
            turned_off: Vec::new(),
            connected: true,
        }
    }

    pub fn good() -> World {
        World::new(Profile::good())
    }

    // The person.

    /// The window asks what a call needs of the server; the free reads are made and nothing else.
    pub fn negotiate(&mut self) -> Result<Ready, Why> {
        if !self.connected {
            self.turned_off.push(Why::NoThread);
            return Err(Why::NoThread);
        }
        let first = self.call.take_numbers(super::negotiate::READS);
        let negotiation = Negotiation::begin(&ALL_SHOWN, "macos", self.mode, self.tap.thread().as_deref(), &self.tap.seen, self.call.epoch(), first);
        let ready = run(&mut self.server, negotiation);
        if let Err(why) = &ready {
            self.turned_off.push(why.clone());
        }
        ready
    }

    /// The person asks for a call: if the negotiation allows it, the audio opens and the call is started.
    pub fn press_call(&mut self) -> Result<(), Why> {
        let ready = self.negotiate()?;
        self.start_with(ready);
        Ok(())
    }

    /// A start on a negotiation that was made before (it may be out of date).
    pub fn start_with(&mut self, ready: Ready) {
        self.opened += 1;
        let offer = format!("v=0 offer {}", self.opened);
        self.feed(Input::Start { ready, offer });
    }

    pub fn press_stop(&mut self) {
        self.feed(Input::Stop);
    }

    pub fn press_stop_speaking(&mut self) {
        self.feed(Input::StopSpeaking);
    }

    pub fn type_in_composer(&mut self, text: &str) {
        self.composer.draft.push_str(text);
    }

    /// The person sends what is in the composer: the adapter asks the server for a turn, or steers the one that runs, and the composer is emptied, as it is when anything is sent.
    pub fn send_follow_up(&mut self) {
        let text = std::mem::take(&mut self.composer.draft);
        self.composer.attachments.clear();
        let id = 100 + self.server.received.len() as u64;
        let line = if self.tap.turn().is_some() {
            json!({"jsonrpc": "2.0", "id": id, "method": "turn/steer", "params": {"input": [{"type": "text", "text": text}]}})
        } else {
            json!({"jsonrpc": "2.0", "id": id, "method": "turn/start", "params": {"threadId": THREAD, "input": [{"type": "text", "text": text}]}})
        };
        self.adapter_sends(line);
    }

    /// The person answers a permission that the server asked.
    pub fn answer_permission(&mut self, id: u64, decision: &str) {
        self.adapter_sends(json!({"jsonrpc": "2.0", "id": id, "result": {"decision": decision}}));
    }

    // The relay.

    /// A line that the adapter sends, as the relay carries it: the door first, then the bookkeeping, then the server.
    pub fn adapter_sends(&mut self, line: Value) {
        if let Some(refusal) = shut(&line.to_string()) {
            if let Some(reply) = refusal {
                self.door_replies.push(serde_json::from_str(&reply).expect("the door answers in JSON"));
            }
            return;
        }
        let carried = self.tap.client(&line);
        if !self.connected {
            return;
        }
        if carried.get("method").is_some() {
            self.server.handle(ADAPTER, &carried);
        } else {
            self.server.answered(ADAPTER, &carried);
        }
    }

    /// One line that the server said gets to its owner. Returns false when there was none.
    pub fn deliver_one(&mut self) -> bool {
        let Some(line) = self.server.outbox.pop_front() else { return false };
        if !self.connected {
            return true;
        }
        self.delivered += 1;
        match route(&line, THREAD) {
            Route::Ours => {
                self.consumed.push(line.clone());
                self.feed(Input::Heard(line));
            }
            Route::Forward => {
                self.tap.server(&line);
                self.to_adapter.push(line.clone());
                if let Some(input) = observed(&line) {
                    self.feed(input);
                }
            }
        }
        true
    }

    pub fn deliver(&mut self) {
        while self.deliver_one() {}
    }

    /// The line to the server drops, and the relay opens another: a connection that has initialized and resumed the Thread again, and a call that must be negotiated anew.
    pub fn disconnect(&mut self) {
        self.connected = false;
        self.server.listeners.clear();
        self.server.session = None;
        self.server.outbox.clear();
        self.feed(Input::Disconnected);
    }

    pub fn reconnect(&mut self) {
        self.tap = tap_after_start(&mut self.server, true, OUR_NAME);
        self.connected = true;
    }

    // The call.

    pub fn feed(&mut self, input: Input) {
        let effects = self.call.step(input);
        self.apply(effects);
    }

    fn apply(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Send(request) => {
                    check_request(&request);
                    self.sent.push(request.clone());
                    if self.connected {
                        self.server.handle(ADAPTER, &request);
                    }
                }
                Effect::Media(media) => {
                    match &media {
                        Media::Close => self.closed += 1,
                        Media::Answer(_) | Media::Play(_) => assert!(self.opened > self.closed, "{media:?} was done to audio that was already closed"),
                        Media::DropQueued => {}
                    }
                    assert!(self.closed <= self.opened, "audio was closed more often than it was opened");
                    self.media.push(media);
                }
                Effect::Surface(surface) => self.surfaces.push(surface),
            }
        }
    }

    // What a test asks.

    pub fn played(&self) -> Vec<&str> {
        self.media.iter().filter_map(|media| if let Media::Play(chunk) = media { Some(chunk.as_str()) } else { None }).collect()
    }

    /// The audio that is open now.
    pub fn open_audio(&self) -> u32 {
        self.opened - self.closed
    }

    pub fn last_surface(&self) -> &Surface {
        self.surfaces.last().unwrap_or(&Surface::Idle)
    }

    /// What the call asked of the server: only starts and stops, in order.
    pub fn methods_sent(&self) -> Vec<&str> {
        self.sent.iter().filter_map(|request| request["method"].as_str()).collect()
    }

    /// The things that must hold after any run: nothing but a start and a stop was sent, every request of the call was within what a start may say, no audio is open once the call is idle, no line of
    /// the family went on to the adapter, every line has one owner, and the call never answered a request or touched a turn.
    pub fn check_always(&self) {
        for method in self.methods_sent() {
            assert!(method == wire::START || method == wire::STOP, "the call sent `{method}`");
        }
        assert!(self.server.interrupts == 0, "a call interrupted the task");
        if self.call.is_idle() {
            assert_eq!(self.open_audio(), 0, "audio is open and there is no call");
        }
        for line in &self.to_adapter {
            let method = line.get("method").and_then(Value::as_str).unwrap_or_default();
            assert!(!wire::NOTIFICATIONS.contains(&method), "a line of the call went on to the adapter: {method}");
            assert!(line.get("method").is_some() || !wire::is_live_id(&line["id"]), "an answer to the call went on to the adapter: {line}");
        }
        assert!(!self.server.paid_path, "a call went down the path that is billed by the token");
        assert!(self.server.dropped.is_empty(), "a start named keys that the server drops: {:?}", self.server.dropped);
        assert_eq!(self.server.told_a_request(), if self.connected { vec![ADAPTER] } else { vec![] }, "someone else was made an owner of the Thread's questions");
    }
}

/// A request of the call is a start or a stop, numbered as the calls are, with only the keys that a start is allowed.
pub fn check_request(request: &Value) {
    let method = request["method"].as_str().unwrap_or_default();
    assert!(wire::is_live_id(&request["id"]), "a request of the call with a number that is not its own: {request}");
    match method {
        wire::START => {
            let params = &request["params"];
            assert!(wire::dropped_keys(params).is_empty(), "{:?}", wire::dropped_keys(params));
            for key in wire::NEVER_SENT.into_iter().chain(wire::LEFT_TO_THE_SERVER) {
                assert!(params.get(key).is_none(), "`{key}` in a start");
            }
            assert_eq!(params["transport"]["type"], "webrtc");
            assert_eq!(params["threadId"], THREAD);
        }
        wire::STOP => assert_eq!(request["params"], json!({"threadId": THREAD})),
        other => panic!("the call sent `{other}`"),
    }
}
