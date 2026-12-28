//! What a screen does with words: the decision, made from the words and the host's facts and from nothing else.
//!
//! It is a function and keeps nothing. What a request is asked for is the controller's to take or refuse; what comes of the words that are not for the screen is for the
//! window's speech to go on with. Whatever it is not sure of is `Pass` (the words go where they would have gone, and the controller holds a lease back for the words that are
//! talk to the agent, `not_for_the_screen` and `talking_over`, while those that send it on or to work, or have nothing to do with the window, leave it as it is) or a refusal,
//! never a request: an utterance that is not plainly one of the few phrases of the grammar is not a word for the screen. A request that comes out of
//! here is a request of the boundary, in the Thread's own name, made of what the host said the lease is and of nothing that was said: no target is taken from words, and no
//! action and no repeat is ever asked for (the agent works, and repeats, under the lease). What a person must give first (an authority to work a window, a yes to one step) is
//! asked for and never taken: it is given on the screen, once, by the person's hand, and a word is not that.

use super::context::{Authority, Context, Kind, Lease, Op, Said, Scope, Seen, State};
use super::find;
use super::grammar::{self, Intent};
use serde_json::{Map, Value, json};

/// A partial that is older than this, on the host's clock, was held up and is no longer what is being said now.
const MOST_PARTIAL_AGE_MS: u64 = 1_500;
/// The last words of a talk that come later than this are not acted on: a command that arrives half a minute late is not the one that was said.
const MOST_FINAL_AGE_MS: u64 = 6_000;
/// How long an order stands while what it needs is done on the screen (`ask_again`): after this the words are no longer the person's order of now.
pub(crate) const ASK_AGAIN_WITHIN_MS: u64 = 60_000;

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
    pub(crate) const PAUSE: Why = Why::yes("pause", "hold window actions without ending the conversation");
    pub(crate) const STOP: Why = Why::yes("stop", "stop, and take the lease back");
    pub(crate) const DESCRIBE: Why = Why::yes("describe", "describe the current window from a fresh observation");
    pub(crate) const LOOK_FIRST: Why = Why::yes("look_first", "look at the window first: the tree, before anything is pointed at");
    pub(crate) const SHOW_ERROR: Why = Why::yes("show_error", "point at the error: looking only, with no input");
    pub(crate) const TALKING_OVER: Why = Why::yes("talking_over", "the person is speaking over the agent at work: the window is held back until they say to go on");
    pub(crate) const RESUME: Why = Why::yes("resume", "the person says to go on: the window is looked at again first");
    pub(crate) const NOT_HELD: Why = Why::yes("not_held", "nothing is held back, so the words are the agent's");
    pub(crate) const NEEDS_AUTHORITY: Why = Why::yes("needs_authority", "to work the window the person must give the authority on the screen, for this window only");
    pub(crate) const REPEAT: Why = Why::yes("repeat", "the agent repeats the kept steps itself, finding each element again by what it is");
    pub(crate) const REPEAT_FRESH: Why = Why::yes("repeat_fresh", "the agent repeats the kept steps in the new build, on the window that is lent now, finding each element by what it is");
    pub(crate) const NOTHING_TO_REPEAT: Why = Why::yes("nothing_to_repeat", "no steps are kept for this Thread, so the words are the agent's");
    pub(crate) const NOTHING_PENDING: Why = Why::yes("nothing_pending", "no step waits for a yes, so the words are the agent's");
    pub(crate) const PREVIEW_TARGET: Why = Why::yes("preview_target", "point at the element first: nothing is done until the person says yes on the screen");
    pub(crate) const APPROVE_ON_SCREEN: Why = Why::yes("approve_on_screen", "the person says yes to this one step on the screen, with their hand");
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
    /// The controller is asked, or the person is.
    Ask(Ask),
    /// Not allowed, and why. Nothing is asked.
    Refuse(Why),
}

/// What the person must give first, on the screen and by hand: an authority to work one window. It is asked for here and only ever given there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Need {
    pub scope: Scope,
    pub level: Authority,
}

/// A request for the controller, or for the person, and what goes with it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ask {
    pub why: Why,
    /// The request of the boundary, in the Thread's name. Without one, what is asked is the person's: an authority, or a yes to one step.
    pub request: Option<Value>,
    /// What the host does when this has been done, and the words are what it asks with again (for as long as `ASK_AGAIN_WITHIN_MS`).
    pub next: Option<&'static str>,
    /// The authority that the person has to give first.
    pub authority: Option<Need>,
    /// The kind of the one step that waits for the person's yes on the screen. Never what would be typed.
    pub approval: Option<&'static str>,
    /// What was found out and what is promised: for the strip to say, never for a request to carry.
    pub evidence: Option<Value>,
}

impl Ask {
    /// A request that the words are, and that nothing is promised of beyond the heard words themselves.
    fn of(why: Why, request: Map<String, Value>, said: &Said) -> Ask {
        Ask {
            why,
            request: Some(Value::Object(request)),
            next: None,
            authority: None,
            approval: None,
            evidence: Some(json!({"heard": said.source.word()})),
        }
    }

    /// The person is asked for something, and the words wait for it.
    fn needing(why: Why, said: &Said) -> Ask {
        Ask { why, request: None, ..Ask::of(why, Map::new(), said) }
    }
}

/// What to do with `said` in the screen of `ctx`.
pub(crate) fn decide(ctx: &Context, said: &Said) -> Decision {
    if is_stale(ctx, said) {
        return Decision::Ignore(why::STALE);
    }
    // What may still change is never a command. It may hold the window back, because a person who starts to speak is not to be worked over.
    if said.kind == Kind::Partial {
        return partial(ctx, said);
    }
    match grammar::classify(&grammar::words(&said.text)) {
        None => follow_up(ctx, said),
        Some(Intent::Pause) => match &ctx.lease {
            Some(lease) => Decision::Ask(Ask::of(why::PAUSE, request(ctx, lease, Op::Pause), said)),
            None => Decision::Pass(why::NOT_SHARED),
        },
        Some(Intent::Stop) => stop(ctx, said),
        Some(intent @ (Intent::Inspect | Intent::Describe)) => {
            let lease = match for_pointing(ctx, said, why::NOT_SHARED) {
                Ok(lease) => lease,
                Err(decision) => return decision,
            };
            let why = if intent == Intent::Describe {
                why::DESCRIBE
            } else {
                Why::yes("inspect", "inspect the current window without input")
            };
            Decision::Ask(Ask::of(why, request(ctx, lease, Op::Preview), said))
        }
        Some(Intent::ShowError) => show_error(ctx, said),
        Some(Intent::Resume) => resume(ctx, said),
        Some(Intent::DoIt) => do_it(ctx, said),
        Some(Intent::ReplayAlone) => replay(ctx, said, false),
        Some(Intent::ReplayFresh) => replay(ctx, said, true),
    }
}

/// Whether words of the microphone are no longer what is being said: they are of another opening of it, or of an older place than the newest the host has, or they were held up.
fn is_stale(ctx: &Context, said: &Said) -> bool {
    if !said.capture.is_empty() && !ctx.capture.is_empty() && said.capture != ctx.capture {
        return true;
    }
    if said.seq != 0 && said.seq < ctx.latest {
        return true;
    }
    if let Some(at) = said.at_ms {
        let most = if said.kind == Kind::Partial { MOST_PARTIAL_AGE_MS } else { MOST_FINAL_AGE_MS };
        return ctx.now_ms.saturating_sub(at) > most;
    }
    false
}

/// A request of the boundary for the lease of the Thread: its own words and the lease's, and no other. Stopping, holding and letting go on name the lease alone.
fn request(ctx: &Context, lease: &Lease, op: Op) -> Map<String, Value> {
    let mut out = Map::new();
    out.insert("v".into(), json!(1));
    out.insert("op".into(), json!(op.word()));
    out.insert("thread".into(), json!(ctx.thread));
    out.insert("lease".into(), json!(lease.id));
    if !matches!(op, Op::Pause | Op::Stop | Op::Resume) {
        out.insert("window".into(), json!(lease.window));
        out.insert("generation".into(), json!(lease.generation));
    }
    if lease.scope == Scope::Display {
        out.insert("scope".into(), json!(lease.scope.word()));
    }
    out
}

/// The lease that words about the window are about, or what is decided where there is none to be about: nothing lent is the agent's (`nothing`), held back waits for the
/// person, and a display is looked at and nothing else.
fn lent(ctx: &Context, nothing: Why) -> Result<&Lease, Decision> {
    match (ctx.state(), &ctx.lease) {
        (State::Off, _) | (_, None) => Err(Decision::Pass(nothing)),
        (State::Paused, _) => Err(Decision::Refuse(why::HELD)),
        (_, Some(lease)) if lease.scope == Scope::Display => Err(Decision::Refuse(why::VIEW_ONLY)),
        (_, Some(lease)) => Ok(lease),
    }
}

/// Some recognizers deliver only a final. Hold outstanding input before
/// resolving a new target, even when the target needs clarification. Never
/// retry that utterance against the frame after the hold.
fn for_pointing<'a>(ctx: &'a Context, said: &Said, nothing: Why) -> Result<&'a Lease, Decision> {
    let lease = lent(ctx, nothing)?;
    if ctx.state() == State::Acting && ctx.working == Some(true) && (ctx.pending.is_some() || current(ctx, lease).is_some()) {
        return Err(Decision::Ask(Ask::of(why::PAUSE, request(ctx, lease, Op::Pause), said)));
    }
    Ok(lease)
}

/// The last look, when it is the one the lease holds: the frame that a pointing has to carry.
fn current<'a>(ctx: &'a Context, lease: &Lease) -> Option<&'a Seen> {
    ctx.seen.as_ref().filter(|seen| lease.frame.as_deref() == Some(seen.frame.as_str()))
}

/// The tree comes first: the window is looked at, and the words are asked again with what was seen.
fn look_first(ctx: &Context, lease: &Lease, said: &Said) -> Decision {
    let mut ask = Ask::of(why::LOOK_FIRST, request(ctx, lease, Op::Preview), said);
    ask.next = Some("ask_again");
    Decision::Ask(ask)
}

/// What the person is asked for first when the lease only looks and the words are about working: the authority to do, for a window.
fn needs_authority(said: &Said) -> Decision {
    let mut ask = Ask::needing(why::NEEDS_AUTHORITY, said);
    ask.authority = Some(Need { scope: Scope::Window, level: Authority::Do });
    ask.next = Some("ask_again");
    Decision::Ask(ask)
}

/// Words that may still change: nothing is asked of the screen by them. But a person who starts to speak over an agent that works the window holds it back at once, so that nobody
/// is worked over, and does not wait for the end of the sentence: unless what is said may still turn into a command, it is for the agent (`Pass`, which is what holds a lease back
/// for a question, as the whole words would). The host does not send partial words on. A window that is not worked, or that is only looked at, or held already, has nothing to hold.
fn partial(ctx: &Context, said: &Said) -> Decision {
    match (ctx.state(), &ctx.lease) {
        (State::Acting, Some(lease)) if ctx.working != Some(false) && lease.scope == Scope::Window && grammar::should_hold(&grammar::words(&said.text), ctx.working == Some(true) || ctx.pending.is_some()) => {
            Decision::Pass(why::TALKING_OVER)
        }
        _ => Decision::Ignore(why::PARTIAL),
    }
}

/// `stop` ends the control and takes the lease back, whatever it was doing. Where nothing is lent, the word is the agent's, which may well be told to stop.
fn stop(ctx: &Context, said: &Said) -> Decision {
    let Some(lease) = &ctx.lease else { return Decision::Pass(why::NOTHING_TO_STOP) };
    Decision::Ask(Ask::of(why::STOP, request(ctx, lease, Op::Stop), said))
}

/// The person's word to go on, after the lease was held back: only a held lease goes on, and only by this. The controller looks at the window again first, and the agent has to
/// look again before it does anything. Where nothing is held, the word is the agent's.
fn resume(ctx: &Context, said: &Said) -> Decision {
    match (ctx.state(), &ctx.lease) {
        (State::Paused, Some(lease)) => Decision::Ask(Ask::of(why::RESUME, request(ctx, lease, Op::Resume), said)),
        _ => Decision::Pass(why::NOT_HELD),
    }
}

/// «Покажи ошибку»: the error on the window is pointed at, and nothing else is done. It is the tree that finds it (a look first when there is none, or it is not the
/// frame the lease holds), and it is the element's `ref` that is pointed at, so no word of the window and no place on the screen is ever sent. A display is looked at and not
/// pointed at, and a lease that is held back waits for the person.
fn show_error(ctx: &Context, said: &Said) -> Decision {
    let lease = match for_pointing(ctx, said, why::NOT_SHARED) {
        Ok(lease) => lease,
        Err(decision) => return decision,
    };
    let Some(seen) = current(ctx, lease) else { return look_first(ctx, lease, said) };
    let Some(found) = find::error_in(&seen.tree) else { return Decision::Refuse(MISSING) };
    let mut show = request(ctx, lease, Op::Show);
    show.insert("frame".into(), json!(seen.frame));
    show.insert("selector".into(), json!({ "ref": found.reference }));
    let mut ask = Ask::of(why::SHOW_ERROR, show, said);
    ask.evidence = Some(json!({"heard": said.source.word(), "intent": "error", "candidates": found.candidates, "input": "none"}));
    Decision::Ask(ask)
}

/// «Сделай»: the step that the agent proposed is shown first, by its element, and then the person is asked for their yes on the screen. The word is never the yes, and this
/// door never asks for the step to be done: only the person's hand on the screen does that.
fn do_it(ctx: &Context, said: &Said) -> Decision {
    let Some(pending) = &ctx.pending else { return Decision::Pass(why::NOTHING_PENDING) };
    let lease = match lent(ctx, why::NOT_SHARED) {
        Ok(lease) => lease,
        Err(decision) => return decision,
    };
    if lease.authority != Authority::Do {
        return needs_authority(said);
    }
    let Some(frame) = &lease.frame else { return look_first(ctx, lease, said) };
    // A pending selector belongs to the proposal. Never rebind it to
    // another observation, even for a read-only preview.
    if ctx.seen.is_some() && current(ctx, lease).is_none() {
        return Decision::Refuse(MISSING);
    }
    if pending.previewed {
        let mut ask = Ask::needing(why::APPROVE_ON_SCREEN, said);
        ask.next = None;
        ask.approval = Some(pending.kind);
        return Decision::Ask(ask);
    }
    let mut show = request(ctx, lease, Op::Show);
    show.insert("frame".into(), json!(frame));
    show.insert("selector".into(), pending.selector.clone());
    let mut ask = Ask::of(why::PREVIEW_TARGET, show, said);
    ask.next = Some("ask_again");
    ask.evidence = Some(json!({"heard": said.source.word(), "intent": "do", "kind": pending.kind, "input": "none"}));
    Decision::Ask(ask)
}

/// «Повтори сам» and «повтори в новой сборке»: the agent is told to repeat the kept steps with no hand on the window, which is work, so the authority to do is asked for first, on
/// the screen, for one window and never a display, and the words wait for it (`ask_again`). With it the words are the agent's: it repeats under its own lease, which finds each
/// step's element again by what it is, and is the lease of the window that is lent now: after a fix the window is another one, nothing of the old window is carried over (this
/// door asks for no repeat, and sends no id of any window), and the authority is asked for again, because the old lease ended with the old window.
fn replay(ctx: &Context, said: &Said, fresh: bool) -> Decision {
    if ctx.can_replay == Some(false) {
        return Decision::Pass(why::NOTHING_TO_REPEAT);
    }
    let lease = match lent(ctx, why::NOT_SHARED) {
        Ok(lease) => lease,
        // Nothing is lent to this Thread: that is what is asked for.
        Err(Decision::Pass(_)) => return needs_authority(said),
        Err(decision) => return decision,
    };
    if lease.authority != Authority::Do {
        return needs_authority(said);
    }
    Decision::Pass(if fresh { why::REPEAT_FRESH } else { why::REPEAT })
}

const MISSING: Why = Why::no("not_found", "missing_target", "I couldn't find that item. Which visible control do you mean?");

fn follow_up(ctx: &Context, said: &Said) -> Decision {
    use super::choice::{self, Choice};
    const WHICH: Why = Why::no("ambiguous", "which_target", "Which item? Say its role and name or position, for example the second button.");
    let Some(lease) = &ctx.lease else { return Decision::Pass(why::NOT_FOR_THE_SCREEN) };
    let phrase = grammar::words(&said.text).join(" ");
    let Some(choice) = choice::parse(&phrase) else { return Decision::Pass(why::NOT_FOR_THE_SCREEN) };
    if let Err(decision) = for_pointing(ctx, said, why::NOT_SHARED) {
        return decision;
    }
    let (frame, selector) = match choice {
        Choice::Clarify => return Decision::Refuse(WHICH),
        Choice::Pending => {
            let (Some(pending), Some(frame)) = (&ctx.pending, &lease.frame) else { return Decision::Refuse(WHICH) };
            if ctx.seen.is_some() && current(ctx, lease).is_none() {
                return Decision::Refuse(MISSING);
            }
            (frame, pending.selector.clone())
        }
        Choice::Target { role, name, ordinal } => {
            let Some(seen) = current(ctx, lease) else {
                // A relative answer must never silently move to another frame.
                if ordinal.is_some() {
                    return Decision::Refuse(MISSING);
                }
                return look_first(ctx, lease, said);
            };
            match find::target(&seen.tree, role, &name, ordinal) {
                Ok(reference) => (&seen.frame, json!({"ref": reference})),
                Err(choice::Miss::Ambiguous) => return Decision::Refuse(WHICH),
                Err(choice::Miss::Missing) => return Decision::Refuse(MISSING),
            }
        }
    };
    let mut show = request(ctx, lease, Op::Show);
    show.insert("frame".into(), json!(frame));
    show.insert("selector".into(), selector);
    Decision::Ask(Ask::of(Why::yes("show_target", "Highlight the selected item without input."), show, said))
}
