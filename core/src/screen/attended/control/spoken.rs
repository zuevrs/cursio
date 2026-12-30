//! The person's words, heard by the spoken front and carried to the controller as the person's own.
//!
//! The front (the voice's door) reads what was said and decides: the words are not for the screen (`pass`), mean nothing now (`ignore`), are refused, ask something of the
//! controller (`ask`, with a request of the boundary), or wait for something that only the person gives, on the screen and by hand (`ask` with no request, only the authority to
//! work a window or the yes to one step). It asks and never does. Here it is asked as the person, with the facts of the lease that only the controller holds, and what it asks
//! is carried out only as far as a word goes: to look, to point, to hold back, to go on and to stop. A word never works a window and never repeats steps, whatever the front says,
//! and what it asks is checked as an agent's request would be: the Thread, the lease and the frame against what the host holds. Words that are talk to the agent hold the lease
//! back, since the person is talking to it while it works; words that tell it to go on or to work leave the lease as it is. Two kinds of talk hold nothing, because nothing is in
//! motion to be spoken over: talk to an agent that the host says is at rest (`agent_works`: the first words of the person's order are what sets it to work), and the rest of the
//! talk that the person's own go on was said over (`went_on_ms`: going on is the person's newest word, and the sentence that held the lease back does not undo it).
//!
//! The recognizer gives the last words of a talk some time after they were said, and the person's yes to a window may come in between: after a stop, or to another window. Words that began before
//! the yes that stands (or is being made) were said to what stood before it. They look at nothing, point at nothing, hold nothing back and stop nothing of the window that was lent after them, and
//! go on to the agent as the order that they are (`began_before_the_yes`). They are tied to the yes that they were said to (the count of yes when they began) and not to the clock, which the first
//! words, the stop and the yes may all share. When they began is told by their first partial and not by when the microphone was opened, which a conversation that listens by itself does long before
//! it is spoken to: the first order after the person's yes works whenever the microphone was opened. A final that no partial came before cannot say that it began after the yes, and after one it is old,
//! unless the levels of the microphone said when the person's sound began (`talk_spoke`), which tells it as the first partial would, and sooner.

use super::{Adapter, Asker, Authority, Caller, Code, Controller, Host, Pause, Signal, Talk, Target};
use crate::unpoisoned::Locked as _;
use serde_json::{Map, Value, json};

/// What a word may ask for: to look, to point, to hold back, to go on and to stop. Never to work (`act`) and never to do it all again (`replay`).
const WORDS_MAY: [&str; 5] = ["preview", "show", "pause", "resume", "stop"];

/// What the front says (`why`) of words that are the agent's but are no talk to it: they tell it to go on or to work, or have nothing to do with the window, so the lease is left
/// as it is. Holding it back for them would stop the agent at the very word that sent it on. Any other word that is the agent's, and any `why` that is not known, is talk.
const NOT_TALK: [&str; 8] = ["repeat", "repeat_fresh", "nothing_to_repeat", "not_held", "nothing_pending", "no_error_seen", "not_shared", "nothing_to_stop"];

/// What the front says (`why`) of words that are plain talk to the agent, which are the only words that are a new request of it: a press that was refused is put down by them and by nothing else
/// (`Controller::hear`). Words that tell it to go on or to work (`NOT_TALK`), words that the front refuses or does not answer, and any `why` that is not known, are not a request that is known to be new.
const TALK: [&str; 2] = ["not_for_the_screen", "talking_over"];

/// The front is asked once for the words and once more when something had to be done first (a look at the window).
const ROUNDS: usize = 2;

/// The most of a word of an element that is told to the front: a name is the window's own and may be any length, and a selector of the boundary is bounded.
const MOST_PENDING_WORD: usize = 100;

/// How long after a person's sound began (`Controller::talk_spoke`) the words that come are still taken to be of it: the recognizer gives its first words well within this. A sound that came before
/// it was a cough or a knock, or a room, and the words that follow it begin themselves, so that it does not make a person's order after a yes look old.
const ONSET_WORDS_MS: u64 = 3_000;

/// The microphone's own facts, which only the host knows: the opening that is listened to now, and the place of the newest partial it has given.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mic {
    pub capture: String,
    pub latest: u32,
}

/// What the person's words came to.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    /// Not for the screen: the words go on where they would have gone, to the agent or into the field (the host does not send partial words on). Where they are talk to the
    /// agent, a lease that the Thread holds is held back by them; where they tell it to go on or to work, it is left as it is.
    Pass,
    /// Nothing is done for the screen and the words mean nothing to it now: a partial, or words that are old. They go on as they would have.
    Ignore,
    /// The words asked something of the controller as the person's own, and this is its answer. With `consume` the words were that request and are not also a message to the
    /// agent. Where the words wait for something that only the person gives, nothing was done, and the answer says what is waited for in `reply.evidence.needs`: `authority`
    /// (`{scope, level}`: to work one window) and `approval` (`{kind}`: the yes to one step), each `given: "on_screen"`, and `within_ms`, how long the words may be heard again
    /// after it was given. The host shows the person what is asked on the screen and, once they have given it, hears the same words again.
    Asked { consume: bool, reply: Value },
    /// Not allowed, and why: the code and the words of the boundary. Nothing was done.
    Refused { code: String, reason: String },
}

impl Controller {
    /// What the person said to `thread`, put to `front` and carried out as far as a word may go. `utterance` is the words as the recognizer or the keyboard gave them (the
    /// front reads nothing of them but their letters); `mic` is the microphone's own facts, when it is a voice. A front that does not answer as it should, or panics, is no word
    /// for the screen: the words are the agent's, and talk. Words of a talk whose first word came before the person's newest yes to the Thread are not put to the front at all
    /// (`began_before_the_yes`). The last words of a talk that the front calls plain talk to the agent (`TALK`) are a new request of it, and a press that was refused is not held against them
    /// (`Desk::asked_again`), where they are not empty, are of the Thread that holds the lease and came after the press was refused (`refusal_before`); only the press, and the lease, that stood when
    /// they began are let go. Nothing else puts it down: not words that may still change, that are old or empty, that the front refuses or does not answer, that tell the agent to go on or to repeat, that
    /// only ask something of the screen, or that are of another Thread, another lease or an older microphone.
    pub fn hear(&self, front: &dyn Adapter, thread: &str, utterance: &Value, mic: Option<&Mic>) -> Heard {
        let refused = self.refusal_before(thread, utterance, mic);
        let mut asks = false;
        let heard = self.heard(front, thread, utterance, mic, &mut asks);
        if let (true, Some((lease, number))) = (asks, refused) {
            self.desk.locked().asked_again(thread, &lease, number);
        }
        if asks && mic.is_none() && utterance["source"] == "typed" {
            self.typed_turn(thread);
        }
        heard
    }

    /// The press that stands refused under the lease of `thread` that these words, if they are plain talk to the agent, are a new request after: where they are the person's last words (never partial)
    /// and say something, and are typed, which is made when it comes, or said in the opening that the Thread's ears listen to, by an utterance that began after the press was refused (`Talk::blocks`),
    /// and not before it or in another opening, which a microphone that is open for long and words that come late both are. A press is known by its lease and its number: what changes either while
    /// the words are heard is not what they were said to. Nothing where no press stands refused.
    fn refusal_before(&self, thread: &str, utterance: &Value, mic: Option<&Mic>) -> Option<(String, u64)> {
        let says_something = utterance["text"].as_str().is_some_and(|text| !text.trim().is_empty());
        if utterance["kind"].as_str() != Some("final") || !says_something {
            return None;
        }
        let desk = self.desk.locked();
        let (lease, number) = desk.refusal_of(thread)?;
        let newer = match (utterance["source"].as_str(), mic) {
            (Some("typed"), None) => true,
            (Some("voice") | None, Some(mic)) => desk.talks.get(thread).is_some_and(|talk| talk.capture == mic.capture && talk.blocks >= number),
            _ => false,
        };
        newer.then_some((lease, number))
    }

    /// What the words came to, as far as a word goes, before it is told whether they are a new request of the agent: `asks` is set where they are plain talk to it, and only there.
    fn heard(&self, front: &dyn Adapter, thread: &str, utterance: &Value, mic: Option<&Mic>, asks: &mut bool) -> Heard {
        let person = Asker::new(thread, Caller::Person);
        let mut looked: Option<Value> = None;
        if let Some(mic) = mic && self.began_before_the_yes(thread, mic, utterance["kind"].as_str()) {
            return Heard::Ignore;
        }
        for round in 0..ROUNDS {
            let Some(said) = self.ask_front(front, thread, utterance, mic, looked.as_ref()) else { return self.talk(thread, mic) };
            let ok = said["ok"].as_bool() == Some(true);
            match (said["route"].as_str().unwrap_or_default(), ok) {
                ("ignore", true) => return Heard::Ignore,
                ("refuse", false) if matches!(said["why"].as_str(), Some("which_target" | "missing_target")) => {
                    // A question about a target is the whole turn. Forwarding the
                    // same correction to the agent could run a superseded step.
                    let reason = if said["why"] == "which_target" {
                        tr!("Which item? Say its role and name or position, for example the second button.")
                    } else {
                        tr!("I couldn't find that item. Which visible control do you mean?")
                    };
                    return Heard::Asked { consume: true, reply: json!({"v": 1, "ok": true, "reason": reason}) };
                }
                ("refuse", false) => return refused(&said),
                ("pass", true) if NOT_TALK.contains(&said["why"].as_str().unwrap_or_default()) => {
                    if said["why"].as_str() == Some("nothing_to_stop") {
                        // Nothing stands to be stopped, but the stop word may be for a yes to this Thread that is being made: no lease is made for it.
                        self.desk.locked().stop_the_making(Some(thread));
                    }
                    return Heard::Pass;
                }
                ("pass", true) if TALK.contains(&said["why"].as_str().unwrap_or_default()) => {
                    *asks = true;
                    return self.talk(thread, mic);
                }
                ("ask", true) => {}
                _ => return self.talk(thread, mic),
            }
            let Some(request) = said.get("request").filter(|request| request.is_object()) else { return needs(&said) };
            let op = request["op"].as_str().unwrap_or_default();
            if !WORDS_MAY.contains(&op) {
                let reason = "a word looks, points, holds back, goes on or stops: it does not work a window";
                return Heard::Refused { code: Code::Denied.word().to_string(), reason: reason.to_string() };
            }
            if op == "resume" && !self.is_newer_than_the_hold(thread, utterance, mic) {
                // Said before the hold began, or with nothing to say when: the hold stands, and the words are no word for the screen.
                return Heard::Ignore;
            }
            let reply = self.handle(&person, request);
            if said["next"].as_str() == Some("ask_again") && round + 1 < ROUNDS && reply["ok"] == true {
                // What was done had to come first: what it showed is what the words are found in, when it showed a tree.
                if let (Some(frame), Some(tree)) = (reply.get("frame"), reply.get("tree").filter(|tree| tree.is_object())) {
                    looked = Some(json!({ "frame": frame, "tree": tree }));
                }
                continue;
            }
            return Heard::Asked { consume: said["consume"].as_bool() == Some(true), reply };
        }
        Heard::Ignore
    }

    /// The front's answer to the words, with the facts that only the host has beside them: the Thread, the person, the clock, the lease the controller holds for the Thread, the
    /// microphone, whether steps are kept to be repeated, the one step that waits for the person's yes, and the last tree the agent was given (or the one that was just looked at
    /// for these words). A front that refuses these facts as no good is asked once more with the plain ones, so that a word of the person's, a stop above all, is never lost to
    /// a fact that is only a help.
    fn ask_front(&self, front: &dyn Adapter, thread: &str, utterance: &Value, mic: Option<&Mic>, looked: Option<&Value>) -> Option<Value> {
        let now = self.now();
        let (full, plain) = {
            let mut desk = self.desk.locked();
            desk.expire(now);
            let kept = desk.recipes.get(thread).is_some_and(|recipe| !recipe.broken && !recipe.steps.is_empty());
            let lease = desk.lease.as_ref().filter(|lease| lease.thread == thread);
            let host = Host { thread: thread.to_string(), caller: Caller::Person, now_ms: now, lease: lease.map(|lease| lease.facts(now)), target: None };
            let mut plain = host.to_value();
            let mut voice = Map::new();
            if let Some(mic) = mic {
                voice.insert("capture".to_string(), json!(mic.capture));
                voice.insert("latest".to_string(), json!(mic.latest));
                plain["voice"] = Value::Object(voice.clone());
            }
            voice.insert("can_replay".to_string(), json!(kept));
            // Distinguish outstanding input from an unknown activity report.
            if lease.is_some() && (desk.acting == Some(desk.epoch)
                || desk.voice_press.is_some_and(|(epoch, _)| epoch == desk.epoch)
                || desk.slate.pending.as_ref().is_some_and(|ask| now < ask.expires_ms)
                || desk.slate.ticket.as_ref().is_some_and(|ticket| now < ticket.expires_ms))
            {
                voice.insert("working".to_string(), json!(true));
            } else if desk.is_at_rest(thread, now) {
                // Nothing is in motion: the front does not take the first words of an order for a person who speaks over the agent at work. What the host did not say is not said here either.
                voice.insert("working".to_string(), json!(false));
            }
            let mut full = plain.clone();
            if let Some(lease) = lease {
                let asking = desk.slate.pending.as_ref().filter(|pending| pending.lease == lease.id && pending.expires_ms > now);
                if let Some((pending, selector)) = asking.and_then(|pending| Some((pending, pending_selector(&pending.asking.target)?))) {
                    // The question is on the screen, with its element shown beside it: nothing is left to be pointed at first.
                    voice.insert("pending".to_string(), json!({ "selector": selector, "action": pending.asking.kind, "previewed": true }));
                }
                if let Some(seen) = looked.cloned().or_else(|| lease.seen.as_ref().map(|seen| json!({ "frame": seen.frame, "tree": seen.tree }))) {
                    full["seen"] = seen;
                }
            }
            full["voice"] = Value::Object(voice);
            (full, plain)
        };
        self.flush();
        let said = self.try_front(front, utterance, full)?;
        if said["ok"].as_bool() == Some(false) && said["code"].as_str() == Some(Code::BadRequest.word()) {
            return self.try_front(front, utterance, plain);
        }
        Some(said)
    }

    /// One asking of the front. A front that panics has no answer.
    fn try_front(&self, front: &dyn Adapter, utterance: &Value, host: Value) -> Option<Value> {
        let request = json!({ "v": 1, "utterance": utterance, "host": host });
        crate::window_log::catch_quietly(std::panic::AssertUnwindSafe(|| front.handle(&request))).ok()
    }

    /// The host opened the microphone for `capture` to listen for `thread`, and the sound that it takes began `ago_ms` before now (a talk that began by speaking over the voice has some
    /// from before it was opened). It is the opening that the Thread's ears listen to from now on, and what the controller knows of when its words began: words are never newer than it.
    /// It also keeps the count of yes that stands, and of presses that were refused (`Talk::blocks`), for a final that no word comes before; the first word, when it comes, says more
    /// (`began_before_the_yes`). Nothing is kept for a Thread that is not open.
    pub fn talk_began(&self, thread: &str, capture: &str, ago_ms: u64) {
        let opened_ms = self.now().saturating_sub(ago_ms);
        let mut desk = self.desk.locked();
        if desk.threads.contains(thread) {
            let (yes, blocks) = (desk.yes, desk.blocks);
            desk.talks.insert(thread.to_string(), Talk { capture: capture.to_string(), opened_ms, partial: false, crossed: false, yes, blocks, onset_ms: None });
        }
    }

    /// A person's sound began in the talk that `capture` is, as the levels of its microphone say it, before the recognizer could give a word. It begins the utterance as its first partial would, and
    /// sooner: the recognizer is slow, so a first word may come after a change of the share that the sound began before, and a last word with no word before it says nothing of when it began. A
    /// sound that no word follows within `ONSET_WORDS_MS` was something else (`began_before_the_yes`). While the agent is working, hold input at onset: even a partial stop may be
    /// waiting for the recognizer when the agent is about to press. Silence never releases a hold.
    pub fn talk_spoke(&self, thread: &str, capture: &str) {
        let now = self.now();
        let mut desk = self.desk.locked();
        let (yes, blocks) = (desk.yes, desk.blocks);
        let opened_ms = if let Some(talk) = desk.talks.get_mut(thread) {
            if talk.capture != capture {
                return;
            }
            if !talk.partial {
                talk.partial = true;
                talk.crossed = false;
                talk.yes = yes;
                talk.blocks = blocks;
                talk.onset_ms = Some(now);
            }
            if talk.crossed {
                return;
            }
            Some(talk.opened_ms)
        } else {
            // The call can predate the Thread's registration. Its current sound can hold work,
            // but never invent an opening time that could authorize a spoken resume.
            None
        };
        if desk.interrupt_resume(Some(thread), now) {
            return;
        }
        let moving = desk.lease.as_ref().is_some_and(|lease| {
            lease.thread == thread && lease.authority == Authority::Do && lease.pause.is_none()
                && lease.went_on_ms.is_none_or(|resumed| opened_ms.is_some_and(|opened| opened >= resumed))
        });
        if moving && desk.conversational {
            desk.expire(now);
            if desk.discard_plan(thread) { crate::screen::attended_guard::controls::local_input(true, false); }
            drop(desk);
            self.flush();
        } else if moving && !desk.is_at_rest(thread, now) {
            // Invalidate a step already being checked under the same lock as the capture and lease checks.
            desk.expire(now);
            let held = desk.hold(Pause::Question, now);
            drop(desk);
            if held {
                self.tell_adapter("pause", &Asker::new(thread.to_string(), Caller::Person));
            }
            self.flush();
        }
    }

    /// Whether the words of the talk that `mic` listens to were said to a yes that is not the one they are heard by. The recognizer gives the last words of a talk some time after they were said,
    /// and a stop, or a yes to another window, may come in between. The words are tied to the count of yes that stood when they began (`Talk::yes`: their first partial, or the opening of the
    /// microphone for a final that no partial came before), and not to the clock, since the first words, the stop and the yes may all come in one tick. They are old where a yes began or was given
    /// since (`Talk::crossed`) and the count is another now, or a yes is being made; a yes that was begun and made no lease changes nothing for the lease that stands, so that what was said to it,
    /// a stop above all, is still its own. The microphone can be open before a window is picked: a first partial after the pick belongs to the new window, and a continued partial, or a final
    /// that no partial came before, from before the pick does not. The last words of a talk end it: the next utterance of the same opening begins afresh. The count of refused presses is kept the
    /// same way (`Talk::blocks`), for the words that are to put a refused press down (`refusal_before`): it is told before the last words are heard, which end the utterance and set it anew.
    fn began_before_the_yes(&self, thread: &str, mic: &Mic, kind: Option<&str>) -> bool {
        let now = self.now();
        let mut desk = self.desk.locked();
        let (yes, blocks) = (desk.yes, desk.blocks);
        let picking = desk.making.as_ref().is_some_and(|making| making.thread == thread);
        let Some(talk) = desk.talks.get_mut(thread).filter(|talk| talk.capture == mic.capture) else { return false };
        // The first words after a sound say whether it was their start: one that came long before them was something else, and the words begin themselves.
        if let Some(heard) = talk.onset_ms.take()
            && now.saturating_sub(heard) > ONSET_WORDS_MS
        {
            talk.partial = false;
        }
        if kind == Some("partial") && !talk.partial {
            talk.partial = true;
            talk.crossed = false;
            talk.yes = yes;
            talk.blocks = blocks;
        }
        let old = talk.crossed && (picking || talk.yes != yes);
        if kind == Some("final") {
            talk.partial = false;
            talk.crossed = false;
            talk.yes = yes;
            talk.blocks = blocks;
        }
        old
    }

    /// Whether words may let go of the hold that the Thread's lease is under: only words that began after the hold did. A hold is the person's newest word to the window, and what they said
    /// before it, in a talk that was open when it began, is older than it however late the recognizer gives it. Typed words are made when they come. Voice is known to be newer only by the
    /// opening that the host told (`talk_began`): words with no such opening, or of another opening than the one listened to, or with no microphone to say it, have no age and are taken as old.
    /// Where nothing is held there is nothing to let go of, and the request is let through to say so.
    fn is_newer_than_the_hold(&self, thread: &str, utterance: &Value, mic: Option<&Mic>) -> bool {
        let desk = self.desk.locked();
        let held = desk.lease.as_ref().filter(|lease| lease.thread == thread && lease.pause.is_some());
        let Some(held_ms) = held.map(|lease| lease.held_ms) else { return true };
        match (utterance["source"].as_str(), mic) {
            (Some("typed"), None) => true,
            (Some("voice") | None, Some(mic)) => desk.talks.get(thread).is_some_and(|talk| talk.capture == mic.capture && talk.opened_ms > held_ms),
            _ => false,
        }
    }

    /// The host says whether the agent of `thread` is at work now: a turn is running, or a message waits for one. It is said at every look the window makes at the Thread, and a word that is
    /// not repeated is not believed for long (`AT_REST_FRESH_MS`). Only a Thread that is open is told of, and what is not said is taken as at work, which is the careful way. It holds nothing, lends
    /// nothing and tells nobody: it only says what the person's words are spoken over.
    pub fn agent_works(&self, thread: &str, working: bool) {
        let now = self.now();
        let mut desk = self.desk.locked();
        if !desk.threads.contains(thread) {
            return;
        }
        if working {
            desk.at_rest.remove(thread);
        } else {
            desk.at_rest.insert(thread.to_string(), now);
        }
    }

    /// A message that is no words for the screen to read, one with files in it, is the person talking to the agent as words are: the lease that the Thread holds is held back by it, unless
    /// nothing is in motion (`talk`). It says whether the lease was held. It is a new request of the agent, as the last words of a talk are: a press that was refused before under the lease that the
    /// Thread holds is not held against it. It is made when it is said, so that the press that stands now is the one that it came after.
    pub fn talked(&self, thread: &str) -> bool {
        self.typed_turn(thread);
        {
            let mut desk = self.desk.locked();
            if let Some((lease, number)) = desk.refusal_of(thread) {
                desk.asked_again(thread, &lease, number);
            }
        }
        if self.is_no_interruption(thread, None) {
            return false;
        }
        self.signal(Signal::Question { thread: thread.to_string() })
    }

    /// Words that are talk to the agent: the person is talking to it while it works the window, so the lease is held back until they say to go on.
    fn talk(&self, thread: &str, mic: Option<&Mic>) -> Heard {
        if !self.is_no_interruption(thread, mic) {
            self.signal(Signal::Question { thread: thread.to_string() });
        }
        Heard::Pass
    }

    /// Whether talk to `thread` interrupts nothing, so that it holds the lease back from nobody. It is when the host said a moment ago that the agent is at rest: the person is giving it its
    /// work, and a lease that waited for them to say go on to an order that they have just given would never let it do the order. And it is when the words are the rest of a talk that began
    /// before the person's go on: the go on is the newest word, and the sentence that held the lease back, said on, does not hold it back a second time. A talk that begins after the go on, and
    /// words typed after it, are new, and hold as they would have. Where the words are not known to be of the talk, or of the Thread, nothing is taken for granted.
    fn is_no_interruption(&self, thread: &str, mic: Option<&Mic>) -> bool {
        let now = self.now();
        let desk = self.desk.locked();
        if desk.is_at_rest(thread, now) {
            return true;
        }
        let went_on = desk.lease.as_ref().filter(|lease| lease.thread == thread).and_then(|lease| lease.went_on_ms);
        match (went_on, mic, desk.talks.get(thread)) {
            // A talk that opened in the very millisecond of the go on is a new one: when the order is not known, the person's words hold the lease back.
            (Some(went_on), Some(mic), Some(talk)) => talk.capture == mic.capture && talk.opened_ms < went_on,
            _ => false,
        }
    }
}

/// An element as the front is told of the one that waits for a yes: by what it is, with its words cut.
fn pending_selector(target: &Target) -> Option<Value> {
    let mut selector = Map::new();
    for (key, word) in [("role", &target.role), ("name", &target.name)] {
        if !word.is_empty() {
            selector.insert(key.to_string(), json!(crate::graphemes::head(word, MOST_PENDING_WORD)));
        }
    }
    (!selector.is_empty()).then_some(Value::Object(selector))
}

/// What the front refused, as it said it.
fn refused(said: &Value) -> Heard {
    let text = |key: &str, otherwise: &str| said[key].as_str().unwrap_or(otherwise).to_string();
    Heard::Refused { code: text("code", Code::Failed.word()), reason: text("reason", "the words were not taken") }
}

/// What the words wait for when they ask nothing of the controller: the answer says so in `evidence.needs`, as the front said it, and nothing was done. With nothing waited for,
/// the words are no word for the screen.
fn needs(said: &Value) -> Heard {
    let mut needs = Map::new();
    for key in ["authority", "approval", "within_ms"] {
        if let Some(value) = said.get(key).filter(|value| !value.is_null()) {
            needs.insert(key.to_string(), value.clone());
        }
    }
    if !needs.contains_key("authority") && !needs.contains_key("approval") {
        return Heard::Ignore;
    }
    let reason = said["reason"].as_str().unwrap_or("the person gives this on the screen");
    let reply = json!({ "v": 1, "ok": true, "reason": reason, "evidence": { "needs": needs } });
    Heard::Asked { consume: said["consume"].as_bool() == Some(true), reply }
}
