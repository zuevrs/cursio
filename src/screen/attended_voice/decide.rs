//! What a screen does with words: the decision, made from the words and the host's facts and from nothing else.
//!
//! It is a function and keeps nothing. What a request is asked for is the controller's to take or refuse; what comes of the words that are not for the screen is for the
//! window's speech to go on with. Whatever it is not sure of is `Pass` (the words go where they would have gone) or a refusal, never a request: an utterance that is not
//! plainly one of the few phrases of the grammar is not a word for the screen. A request that comes out of here is a request of the boundary, in the Thread's own name,
//! made of what the host said the lease is and of nothing that was said: no target is taken from words, and no action is ever asked for.

use super::context::{Context, Kind, Lease, Op, Said, Scope, State};
use super::find;
use super::grammar::{self, Intent};
use serde_json::{Map, Value, json};

/// A partial that is older than this, on the host's clock, was held up and is no longer what is being said now.
const MOST_PARTIAL_AGE_MS: u64 = 1_500;
/// The last words of a talk that come later than this are not acted on: a command that arrives half a minute late is not the one that was said.
const MOST_FINAL_AGE_MS: u64 = 6_000;

/// Why something was decided: a word that never changes (`token`), the words for a person, and for a refusal the code of the boundary that goes with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Why {
    pub token: &'static str,
    pub words: &'static str,
    pub code: Option<&'static str>,
}

impl Why {
    pub(crate) const fn yes(token: &'static str, words: &'static str) -> Why {
        Why { token, words, code: None }
    }

    pub(crate) const fn no(code: &'static str, token: &'static str, words: &'static str) -> Why {
        Why { token, words, code: Some(code) }
    }
}

/// The reasons that say what was decided.
pub(crate) mod why {
    use super::Why;

    pub(crate) const NOT_SHARED: Why = Why::yes("not_shared", "nothing is lent to this Thread, so the words are the agent's");
    pub(crate) const NOT_FOR_THE_SCREEN: Why = Why::yes("not_for_the_screen", "not a word for the screen");
    pub(crate) const STALE: Why = Why::yes("stale", "words of an older moment are not acted on");
    pub(crate) const PARTIAL: Why = Why::yes("partial_words", "words that may still change are not a command");
    pub(crate) const NOTHING_TO_STOP: Why = Why::yes("nothing_to_stop", "nothing is lent to this Thread, so there is nothing to stop");
    pub(crate) const STOP: Why = Why::yes("stop", "stop, and take the lease back");
    pub(crate) const LOOK_FIRST: Why = Why::yes("look_first", "look at the window first: the tree, before anything is pointed at");
    pub(crate) const SHOW_ERROR: Why = Why::yes("show_error", "point at the error: looking only, with no input");
    pub(crate) const NO_ERROR_SEEN: Why = Why::yes("no_error_seen", "no error is to be seen in the window, so the words are the agent's");
    pub(crate) const VIEW_ONLY: Why = Why::no("view_only", "view_only", "a display is looked at, and nothing else is done to it");
    pub(crate) const HELD: Why = Why::no("paused", "held", "held back: only the person lets it go on");
}

/// What a screen is to do with words.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Decision {
    /// Not for the screen: the words go where they would have gone, as a message to the agent or into the field.
    Pass(Why),
    /// Nothing is done, and the words are not taken for anything: a partial, or words that are no longer current.
    Ignore(Why),
    /// The controller is asked.
    Ask(Ask),
    /// Not allowed, and why. Nothing is asked.
    Refuse(Why),
}

/// A request for the controller, and what goes with it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ask {
    pub why: Why,
    /// The request of the boundary, in the Thread's name. Without one, only what is in `authority` is asked of the person first.
    pub request: Option<Value>,
    /// The words are this request and nothing besides: they are not also a message to the agent.
    pub consume: bool,
    /// What the host does when this has been done, and the words are what it asks with again.
    pub next: Option<&'static str>,
    /// What was found out and what is promised: for the strip to say, never for a request to carry.
    pub evidence: Option<Value>,
}

impl Ask {
    /// A request that the words are, and that nothing is promised of beyond the heard words themselves.
    fn of(why: Why, request: Map<String, Value>, said: &Said) -> Ask {
        Ask { why, request: Some(Value::Object(request)), consume: true, next: None, evidence: Some(json!({"heard": said.source.word()})) }
    }
}

/// What to do with `said` in the screen of `ctx`.
pub(crate) fn decide(ctx: &Context, said: &Said) -> Decision {
    if is_stale(ctx, said) {
        return Decision::Ignore(why::STALE);
    }
    // What may still change is never a command.
    if said.kind == Kind::Partial {
        return Decision::Ignore(why::PARTIAL);
    }
    match grammar::classify(&grammar::words(&said.text)) {
        None => Decision::Pass(why::NOT_FOR_THE_SCREEN),
        Some(Intent::Stop) => stop(ctx, said),
        Some(Intent::ShowError) => show_error(ctx, said),
    }
}

/// Whether words of the microphone are no longer what is being said: they are of another opening of it, or of an older place than the newest the host has, or they were held up.
fn is_stale(ctx: &Context, said: &Said) -> bool {
    if !said.capture.is_empty() && !ctx.capture.is_empty() && said.capture != ctx.capture {
        return true;
    }
    if said.kind == Kind::Partial && said.seq != 0 && ctx.latest != 0 && said.seq < ctx.latest {
        return true;
    }
    if let Some(at) = said.at_ms {
        let most = if said.kind == Kind::Partial { MOST_PARTIAL_AGE_MS } else { MOST_FINAL_AGE_MS };
        return ctx.now_ms.saturating_sub(at) > most;
    }
    false
}

/// A request of the boundary for the lease of the Thread: its own words and the lease's, and no other.
fn request(ctx: &Context, lease: &Lease, op: Op) -> Map<String, Value> {
    let mut out = Map::new();
    out.insert("v".into(), json!(1));
    out.insert("op".into(), json!(op.word()));
    out.insert("thread".into(), json!(ctx.thread));
    out.insert("lease".into(), json!(lease.id));
    if op != Op::Stop {
        out.insert("window".into(), json!(lease.window));
        out.insert("generation".into(), json!(lease.generation));
    }
    if lease.scope == Scope::Display {
        out.insert("scope".into(), json!(lease.scope.word()));
    }
    out
}

/// `stop` ends the control and takes the lease back, whatever it was doing. Where nothing is lent, the word is the agent's, which may well be told to stop.
fn stop(ctx: &Context, said: &Said) -> Decision {
    let Some(lease) = &ctx.lease else { return Decision::Pass(why::NOTHING_TO_STOP) };
    Decision::Ask(Ask::of(why::STOP, request(ctx, lease, Op::Stop), said))
}

/// «Покажи ошибку»: the error on the window is pointed at, and nothing else is done. It is the tree that finds it (a look first when there is none, or it is not the
/// frame the lease holds), and it is the element's `ref` that is pointed at, so no word of the window and no place on the screen is ever sent. A display is looked at and not
/// pointed at, and a lease that is held back waits for the person.
fn show_error(ctx: &Context, said: &Said) -> Decision {
    let lease = match (ctx.state(), &ctx.lease) {
        (State::Off, _) | (_, None) => return Decision::Pass(why::NOT_SHARED),
        (State::Paused, _) => return Decision::Refuse(why::HELD),
        (_, Some(lease)) => lease,
    };
    if lease.scope == Scope::Display {
        return Decision::Refuse(why::VIEW_ONLY);
    }
    let current = ctx.seen.as_ref().filter(|seen| lease.frame.as_deref() == Some(seen.frame.as_str()));
    let Some(seen) = current else {
        let mut ask = Ask::of(why::LOOK_FIRST, request(ctx, lease, Op::Preview), said);
        ask.next = Some("ask_again");
        return Decision::Ask(ask);
    };
    let Some(found) = find::error_in(&seen.tree) else { return Decision::Pass(why::NO_ERROR_SEEN) };
    let mut show = request(ctx, lease, Op::Show);
    show.insert("frame".into(), json!(seen.frame));
    show.insert("selector".into(), json!({ "ref": found.reference }));
    let mut ask = Ask::of(why::SHOW_ERROR, show, said);
    ask.evidence = Some(json!({"heard": said.source.word(), "intent": "error", "candidates": found.candidates, "input": "none"}));
    Decision::Ask(ask)
}
