//! The spoken front of attended window control: what a person says to the Thread (or types where the microphone would have been), read as a word for the screen or as
//! the ordinary words of a Thread that they are.
//!
//! It asks, and never does. It does not work a window, it does not take an authority and it does not hold one: the person gives the authority on the screen, once and for
//! the window that they were shown, and nothing that is said, sent or named here is that. A word never grants anything; the most a word can do is ask for something that the
//! controller of the boundary (`attended`) then checks against what it holds. There is one controller, and this door is not another: it keeps no lease, no pause and no
//! approval, and what it asks is asked in the Thread's name and in the person's own (`caller: person`), which it takes from the host and never from the words.
//!
//! The door is `handle`: one request in, one answer out, version 1 of the boundary. A request has two kinds of fact that never mix. The HOST's (`host`: the Thread, who is
//! speaking, the clock, the lease the controller holds, the microphone's opening, the last look at the window) are put in by the code that owns the Thread's screen and are
//! trusted as far as that code is; the WORDS (`utterance`) are what a recognizer wrote or a person typed, and nothing of them is believed but their letters. A request that
//! carries anything else (a grant, an agent's name, a target, a thing to do) is refused whole, and the answer says which kind of thing was wrong.
//!
//! The grammar is closed (`grammar`): a whole short utterance that is one of its phrases is for the screen, and all the rest goes on to the agent as it always did. What the
//! words ask for is decided from the words and the host's facts and nothing else (`decide`), and what comes out is a request of the boundary for the host to give the
//! controller, or a word that the words are not for the screen. The tree is read first (`find`), and a thing is pointed at by its `ref` and never by a name or a place.
//!
//! What the voice can ask for is this and no more: to look, to point at the error, to point at the step that waits (never to do it: the person's yes is a hand on the screen),
//! to go on after being held back, and to stop. It asks for no action and for no repeat: the controller refuses a word that works a window, so a repeat is the agent's, under its own
//! lease. What it does for the rest is to say what the words are. Words that are no word for the screen are talk to the agent (`not_for_the_screen`), and the controller holds a
//! lease back for talk and for nothing else: the answers that send the agent on or to work, or that have nothing to do with the window (`repeat`, `repeat_fresh`, `nothing_to_repeat`,
//! `not_held`, `nothing_pending`, `no_error_seen`, `not_shared` and `nothing_to_stop`), leave it as it is, and it knows them by these tokens, which never change. A person who speaks
//! over the agent at work holds it back at once: the first partial words that cannot become a command are answered `pass` as `talking_over`. «Повтори сам» and a repeat in a build
//! made after a fix ask for the authority to work one window first (waited for on the screen and never taken from the answer), and then the words are the agent's, which finds each
//! step's element again by what it is. After a fix the old lease ended with the old window, and nothing of that window is carried over.
//!
//! The controller calls `handle` through `Controller::hear`, and carries out what it asks as far as a word goes. The window's speech asks it through `attended::Ears`: the conversation
//! in `voice` (`Turns::overhear`) and the dictation of a Thread hear each word before the Thread does, and words that the screen took (`consume`) are not also sent to the agent. Until the
//! host installs the controller (`attended::install`) there are no ears, and a screen that nothing is wired to listens to nobody.

// Until the window's speech calls the controller's `hear`, only the tests read this door, and a door that nothing opens does nothing.
#![cfg_attr(
    not(test),
    expect(dead_code, unused_imports, reason = "the Thread's screen control calls this door when it is wired in; until then its tests read it")
)]

mod choice;
mod context;
mod decide;
mod directives;
mod find;
mod grammar;
mod progress;
pub(crate) use progress::Progress;
mod wire;

/// Only consulted after the controller took the words. An interruption also
/// silences the pending spoken answer, without affecting the Thread's record.
pub(crate) fn interrupts_reply(text: &str) -> bool {
    matches!(grammar::classify(&grammar::words(text)), Some(grammar::Intent::Pause | grammar::Intent::Stop))
}

#[cfg(test)]
mod tests;

pub(crate) use context::{Authority, Context, Lease, Said, Scope};
pub(crate) use decide::{ASK_AGAIN_WITHIN_MS, Decision, decide};

/// The door of the boundary, version 1: a request in, an answer out.
///
/// Request: `{"v": 1, "utterance": {...}, "host": {...}}`. The `utterance` is `{"kind": "partial" | "final", "text": ..., "source": "voice" | "typed", "capture", "seq",
/// "at_ms"}`. The `host` is `{"thread", "caller": "person", "now_ms", "lease"?, "voice"?, "seen"?}` where `lease` is the controller's `LeaseFacts` (`id`, `thread`, `window`,
/// `generation`, `frame`, `scope`, `authority`, `left_ms`, `paused`; none: nothing is lent), `voice` is `{"capture", "latest", "working"?, "can_replay"?, "pending"?}` (the
/// microphone's opening that is listened to now and the place of its newest partial; and what the host knows besides, each of it left out when it does not: whether the agent is
/// working the window right now (not known is taken as working), whether the Thread has kept steps to repeat (not known is taken as yes), and the one step that waits for the
/// person's yes: `{"selector", "action", "previewed"}`, by what the element is and the kind of its action) and `seen` is `{"frame", "tree"}` (the last look at the window).
///
/// Answer: always `v`, `ok` (a bool), `reason` (words for a person), `route`, `why` (a word that never changes) and `consume`, and `code` when not `ok`. The route is `pass` (not for
/// the screen: the words go where they would have gone), `ignore` (a partial or stale words: nothing is done for the screen, and the words go on as they would have, as `consume: false`
/// says of both), `ask` (a `request` of the boundary for the controller, which the host gives it with `caller: person`; `consume`: the words are that request and not also a
/// message to the agent; `next: "ask_again"` and `within_ms`: when what is needed has been done, ask again with the same words and what was seen, for as long as that;
/// `authority` (`{"needed", "scope", "level", "given": "on_screen"}`) and `approval` (`{"needed", "kind", "given": "on_screen"}`): what the person gives first, by hand, on the
/// screen; `evidence`: what was found, for the strip to say) or `refuse` (`ok: false`, with the `code` of the boundary).
pub(crate) fn handle(request: &serde_json::Value) -> serde_json::Value {
    wire::handle(request)
}
