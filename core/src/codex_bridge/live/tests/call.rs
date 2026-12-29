//! The controller of one call: what it does with what the person asks, what the server says and what the machine under it reports, said as a list of effects and nothing else. It cannot name a turn,
//! a permission or a composer: an effect is a request to begin or end a call, something done to the audio, or what the call shows of itself. That is the whole of what a call may do to a Thread.

use super::negotiate::Ready;
use super::wire::{self, Heard, Item, Reason};
use serde_json::Value;

/// What the call shows of itself.
#[derive(Clone, Debug, PartialEq)]
pub enum Surface {
    Idle,
    Connecting,
    Listening,
    Ending,
    Failed(Fail),
}

/// Why a call is over, where it did not end because the person asked.
#[derive(Clone, Debug, PartialEq)]
pub enum Fail {
    /// The server refused the request outright.
    Refused(String),
    /// The server said that the call could not be made or broke.
    Error(String),
    /// The server closed it, for this reason.
    Closed(Reason),
    /// The line to the server dropped.
    Disconnected,
    /// Someone else is signed in now, or the sign-in changed.
    AccountChanged,
    /// The microphone was taken away.
    PermissionLost,
    /// The component that carries the audio failed.
    MediaFailed(String),
    /// A stop was sent and neither answered nor said closed in the time it was given: the call may still be open on the server.
    StopUnconfirmed,
    /// What was found by the negotiation is older than a change of account or of line.
    NeedsNewNegotiation,
}

/// What is done to the audio.
#[derive(Clone, Debug, PartialEq)]
pub enum Media {
    /// The server's answer to the offer.
    Answer(String),
    Play(String),
    /// What was queued to be played is dropped: the person spoke, or asked for quiet.
    DropQueued,
    /// The microphone and the speaker are let go of.
    Close,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// A request for the server, on the connection that already owns the Thread. Only a start and a stop are ever sent.
    Send(Value),
    Media(Media),
    Surface(Surface),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Loss {
    Permission,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    /// The person asked for a call. The audio is already open and its offer is given; `ready` is what a negotiation found.
    Start { ready: Ready, offer: String },
    /// The person ended the call.
    Stop,
    /// The person asked for quiet: what is being said is dropped, and the call and the task go on.
    StopSpeaking,
    /// A line from the server that is about a call.
    Heard(Value),
    MediaLost(Loss),
    /// The line to the server dropped.
    Disconnected,
    /// The sign-in changed.
    AccountChanged,
    /// The time that a stop is given to be answered has passed.
    Grace,
}

/// What ends a call that is being ended.
#[derive(Clone, Debug, PartialEq)]
enum Then {
    /// The person asked.
    Asked,
    Fail(Fail),
}

#[derive(Clone, Debug, PartialEq)]
enum State {
    Idle,
    Starting { session: String, start: Value },
    Live { muted: bool },
    Ending { stop: Value, then: Then },
}

pub struct Call {
    state: State,
    thread: String,
    epoch: u64,
    numbers: u64,
    sessions: u64,
    /// A start that was asked for while a call was ending: one, the latest, with its offer.
    pending: Option<(Ready, String)>,
    /// Whether the audio of the call that is in hand is open (it is closed once, whatever ends the call).
    media_open: bool,
    /// A stop that nothing answered: the next `Stop` sends it again, once.
    unconfirmed: bool,
    surface: Surface,
}

impl Call {
    pub fn new() -> Call {
        Call { state: State::Idle, thread: String::new(), epoch: 0, numbers: 1, sessions: 1, pending: None, media_open: false, unconfirmed: false, surface: Surface::Idle }
    }

    /// The count of changes of account and of line.
    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    /// The first of `count` request numbers that are not used by anything else of the call.
    pub fn take_numbers(&mut self, count: u64) -> u64 {
        let first = self.numbers;
        self.numbers += count;
        first
    }

    pub fn is_idle(&self) -> bool {
        self.state == State::Idle
    }

    fn show(&mut self, surface: Surface, effects: &mut Vec<Effect>) {
        if self.surface != surface {
            self.surface = surface.clone();
            effects.push(Effect::Surface(surface));
        }
    }

    fn close_media(&mut self, effects: &mut Vec<Effect>) {
        if self.media_open {
            self.media_open = false;
            effects.push(Effect::Media(Media::Close));
        }
    }

    pub fn step(&mut self, input: Input) -> Vec<Effect> {
        let mut effects = Vec::new();
        match input {
            Input::Start { ready, offer } => self.start(ready, offer, &mut effects),
            Input::Stop => self.stop(&mut effects),
            Input::StopSpeaking => {
                if let State::Live { muted } = &mut self.state {
                    *muted = true;
                    effects.push(Effect::Media(Media::DropQueued));
                }
            }
            Input::Heard(line) => self.heard(&line, &mut effects),
            Input::MediaLost(loss) => {
                let fail = match loss {
                    Loss::Permission => Fail::PermissionLost,
                    Loss::Failed(why) => Fail::MediaFailed(why),
                };
                if matches!(self.state, State::Starting { .. } | State::Live { .. }) {
                    self.end(Then::Fail(fail), &mut effects);
                }
            }
            Input::Disconnected => self.disconnected(&mut effects),
            Input::AccountChanged => self.account_changed(&mut effects),
            Input::Grace => self.grace(&mut effects),
        }
        effects
    }

    fn start(&mut self, ready: Ready, offer: String, effects: &mut Vec<Effect>) {
        // The audio came with the start, and is closed by the call whatever comes of it.
        match self.state {
            State::Idle => {}
            State::Starting { .. } | State::Live { .. } => {
                // A second press: the call that is there goes on, and the second audio is let go of.
                effects.push(Effect::Media(Media::Close));
                return;
            }
            State::Ending { .. } => {
                // One start waits, the latest; the audio of one that it replaces is let go of.
                if self.pending.replace((ready, offer)).is_some() {
                    effects.push(Effect::Media(Media::Close));
                }
                return;
            }
        }
        self.media_open = true;
        if ready.epoch != self.epoch {
            self.close_media(effects);
            return self.show(Surface::Failed(Fail::NeedsNewNegotiation), effects);
        }
        let session = format!("cursio-session-{}", self.sessions);
        let number = self.take_numbers(1);
        match wire::start_request(number, &ready.thread, &session, &offer) {
            Err(why) => {
                self.close_media(effects);
                self.show(Surface::Failed(Fail::MediaFailed(why.to_string())), effects);
            }
            Ok(request) => {
                self.sessions += 1;
                self.thread = ready.thread;
                self.unconfirmed = false;
                self.state = State::Starting { session, start: request["id"].clone() };
                effects.push(Effect::Send(request));
                self.show(Surface::Connecting, effects);
            }
        }
    }

    fn stop(&mut self, effects: &mut Vec<Effect>) {
        match self.state {
            State::Starting { .. } | State::Live { .. } => self.end(Then::Asked, effects),
            // Nothing answered the last stop: it is sent again, once, because the person asked again.
            State::Idle if self.unconfirmed => {
                self.unconfirmed = false;
                self.send_stop(Then::Asked, effects);
            }
            State::Idle | State::Ending { .. } => {}
        }
    }

    /// Ends a call that is up or being made: the audio is let go of at once, whatever the server is slow to say, and the server is told.
    fn end(&mut self, then: Then, effects: &mut Vec<Effect>) {
        self.close_media(effects);
        self.send_stop(then, effects);
    }

    fn send_stop(&mut self, then: Then, effects: &mut Vec<Effect>) {
        let number = self.take_numbers(1);
        let request = wire::stop_request(number, &self.thread);
        self.state = State::Ending { stop: request["id"].clone(), then };
        effects.push(Effect::Send(request));
        self.show(Surface::Ending, effects);
    }

    /// The call is over: what it shows, and the start that waited for it.
    fn finish(&mut self, then: Then, effects: &mut Vec<Effect>) {
        self.state = State::Idle;
        self.close_media(effects);
        match then {
            Then::Asked => self.show(Surface::Idle, effects),
            Then::Fail(fail) => self.show(Surface::Failed(fail), effects),
        }
        if let Some((ready, offer)) = self.pending.take() {
            self.start(ready, offer, effects);
        }
    }

    fn heard(&mut self, line: &Value, effects: &mut Vec<Effect>) {
        let heard = wire::hear(line);
        // What is about another Thread is not about this call.
        let about = match &heard {
            Heard::Started { thread, .. } | Heard::Sdp { thread, .. } | Heard::Audio { thread, .. } | Heard::Closed { thread, .. } | Heard::Error { thread, .. } | Heard::Item { thread, .. } | Heard::Words { thread } => {
                Some(thread.as_str())
            }
            Heard::Reply { .. } | Heard::Other => None,
        };
        if about.is_some_and(|thread| thread != self.thread) {
            return;
        }
        match (&mut self.state, heard) {
            (State::Starting { start, .. }, Heard::Reply { id, outcome: Err(why) }) if id == *start => {
                // Refused outright: there is no call and nothing to stop.
                self.finish(Then::Fail(Fail::Refused(why)), effects);
            }
            (State::Starting { session, .. }, Heard::Started { session: said, .. }) => {
                if said.as_deref() == Some(session.as_str()) {
                    self.state = State::Live { muted: false };
                    self.show(Surface::Listening, effects);
                }
            }
            (State::Starting { .. } | State::Live { .. }, Heard::Sdp { sdp, .. }) => effects.push(Effect::Media(Media::Answer(sdp))),
            (State::Live { muted: false }, Heard::Audio { chunk, .. }) => effects.push(Effect::Media(Media::Play(chunk))),
            (State::Live { muted }, Heard::Item { item, .. }) => match item {
                Item::SpeechStarted | Item::ResponseCancelled => {
                    *muted = true;
                    effects.push(Effect::Media(Media::DropQueued));
                }
                Item::ResponseCreated => *muted = false,
                Item::Other => {}
            },
            (State::Starting { .. } | State::Live { .. }, Heard::Error { message, .. }) => self.end(Then::Fail(Fail::Error(message)), effects),
            // A close that says it was asked for is the close of a call that was stopped before this one began: not this call's.
            (State::Starting { .. }, Heard::Closed { reason: Reason::Requested, .. }) => {}
            (State::Starting { .. } | State::Live { .. }, Heard::Closed { reason, .. }) => {
                let then = if reason == Reason::Requested { Then::Asked } else { Then::Fail(Fail::Closed(reason)) };
                self.finish(then, effects);
            }
            (State::Ending { stop, then }, Heard::Reply { id, .. }) if id == *stop => {
                let then = then.clone();
                self.finish(then, effects);
            }
            (State::Ending { then, .. }, Heard::Closed { .. }) => {
                let then = then.clone();
                self.finish(then, effects);
            }
            // Everything else is late or is not about the call: audio and words after the end, a second `started`, an answer to something that is over.
            _ => {}
        }
    }

    fn disconnected(&mut self, effects: &mut Vec<Effect>) {
        self.epoch += 1;
        if let Some(_dropped) = self.pending.take() {
            effects.push(Effect::Media(Media::Close));
        }
        let asked = matches!(self.state, State::Ending { then: Then::Asked, .. });
        if self.state != State::Idle {
            // Nothing is sent: there is no line, and what was in flight is not sent again.
            self.state = State::Idle;
            self.close_media(effects);
            self.show(if asked { Surface::Idle } else { Surface::Failed(Fail::Disconnected) }, effects);
        }
    }

    fn account_changed(&mut self, effects: &mut Vec<Effect>) {
        self.epoch += 1;
        if let Some(_stale) = self.pending.take() {
            effects.push(Effect::Media(Media::Close));
        }
        match &mut self.state {
            State::Starting { .. } | State::Live { .. } => self.end(Then::Fail(Fail::AccountChanged), effects),
            State::Ending { then, .. } => *then = Then::Fail(Fail::AccountChanged),
            State::Idle => {}
        }
    }

    fn grace(&mut self, effects: &mut Vec<Effect>) {
        if matches!(self.state, State::Ending { .. }) {
            self.state = State::Idle;
            self.close_media(effects);
            self.unconfirmed = true;
            self.show(Surface::Failed(Fail::StopUnconfirmed), effects);
            // A start that waited is not made on a call that may still be open: its audio is let go of, and the person asks again knowing.
            if self.pending.take().is_some() {
                effects.push(Effect::Media(Media::Close));
            }
        }
    }
}

/// Where a line from the server goes: to the call, or on to the adapter as it always went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Ours,
    Forward,
}

/// An answer to a request of ours, and a notification of the family that is about the Thread that the call is on, are the call's. Everything else is the adapter's, as it was before there was a call:
/// the turn and its items, a permission that the server asks, a question of a tool, a title. The call does not see them and never answers them.
pub fn route(line: &Value, thread: &str) -> Route {
    let Some(method) = line.get("method").and_then(Value::as_str) else {
        return if line.get("id").is_some_and(wire::is_live_id) { Route::Ours } else { Route::Forward };
    };
    let about_this_thread = line.pointer("/params/threadId").and_then(Value::as_str) == Some(thread);
    // A line with a number is a request that expects an answer, and the call answers nothing: it is the adapter's whatever it is called.
    if line.get("id").is_none() && wire::NOTIFICATIONS.contains(&method) && about_this_thread {
        Route::Ours
    } else {
        Route::Forward
    }
}

/// What a line that goes on to the adapter also tells the call.
pub fn observed(line: &Value) -> Option<Input> {
    match line.get("method").and_then(Value::as_str)? {
        "account/updated" => Some(Input::AccountChanged),
        "account/login/completed" if line.pointer("/params/success").and_then(Value::as_bool) == Some(true) => Some(Input::AccountChanged),
        _ => None,
    }
}
