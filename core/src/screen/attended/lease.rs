//! The one lease of the desktop: whose it is, for which window, how far it reaches, how long it holds and why it is held back.
//!
//! There is one screen, so there is one lease, and it is a Thread's: the person gives it (a window, looking or working, for so long), and it ends when
//! they stop it, when the time is out, when the Thread ends or when the window goes. It is never written to disk and never given back after a restart.

use super::approval::Slate;
use super::budget::{Stats, Used};
use super::route::Event;
use super::{Authority, Code, LeaseFacts, MOST_STEPS, Refusal, Scope, Step};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Why a lease is held: after any of these only the person lets it go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pause {
    /// The person used the mouse or the keyboard.
    Manual,
    /// The person said something that is a question, not an order.
    Question,
    /// The window lost the keyboard, or another app came in front.
    Focus,
    /// The agent held itself back to ask.
    Agent,
    /// The person pressed Pause, or said it. Hands on the mouse or the keyboard are `Manual`.
    Person,
}

impl Pause {
    pub fn word(self) -> &'static str {
        match self {
            Pause::Manual => "manual",
            Pause::Question => "question",
            Pause::Focus => "focus",
            Pause::Agent => "agent",
            Pause::Person => "person",
        }
    }

    fn why(self) -> &'static str {
        match self {
            Pause::Manual => "held back because the person used the mouse or the keyboard",
            Pause::Question => "held back because the person asked something",
            Pause::Focus => "held back because the window is not in front",
            Pause::Agent => "held back at the agent's own request",
            Pause::Person => "held back because the person paused it",
        }
    }
}

/// Why a lease is over. `ThreadEnded` keeps the name of the word the person reads (`thread_ended`) and of what the Thread's strip matches on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)]
pub enum Ended {
    /// The person stopped it: the stop button, or the word.
    Stopped,
    Expired,
    /// The Thread it was for ended.
    ThreadEnded,
    /// The person gave the Thread another window.
    Replaced,
    /// The window closed, or is another one now.
    WindowGone,
    /// The person pressed Escape twice.
    Escape,
    /// The agent said it is done.
    Agent,
}

impl Ended {
    pub fn word(self) -> &'static str {
        match self {
            Ended::Stopped => "stopped",
            Ended::Expired => "expired",
            Ended::ThreadEnded => "thread_ended",
            Ended::Replaced => "replaced",
            Ended::WindowGone => "window_gone",
            Ended::Escape => "escape",
            Ended::Agent => "agent",
        }
    }

    /// What an agent that asks again with this lease is told.
    pub fn refusal(self) -> Refusal {
        match self {
            Ended::Stopped => Refusal::new(Code::Revoked, "the person stopped this: do not ask again, say in the Thread what is needed"),
            Ended::Expired => Refusal::new(Code::Expired, "the time of this lease is over: the person gives it again"),
            Ended::ThreadEnded => Refusal::new(Code::Revoked, "the Thread this was for has ended"),
            Ended::Replaced => Refusal::new(Code::Revoked, "the person chose another window: look again"),
            Ended::WindowGone => Refusal::new(Code::WindowGone, "the window is not there any more"),
            Ended::Escape => Refusal::new(Code::Revoked, "the person pressed Escape twice: do not ask again, say in the Thread what is needed"),
            Ended::Agent => Refusal::new(Code::Revoked, "the agent ended this itself: the person gives it again"),
        }
    }
}

/// What the agent was last given of the window: the frame, and the tree as the budget cut it. The spoken front looks for the error in this, so that a word of the
/// person's needs no look of its own and does not make the frame that the agent holds old.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Seen {
    pub frame: String,
    pub tree: Value,
}

/// One lease, as the controller holds it. The agent holds only its `id`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Lease {
    pub id: String,
    pub thread: String,
    pub window: String,
    pub scope: Scope,
    pub authority: Authority,
    pub block_risk: bool,
    pub generation: String,
    /// The last observation that was handed to the agent: an action carries this one or is stale.
    pub frame: Option<String>,
    /// The app of the window, for the log (never its title).
    pub app: String,
    pub bundle: Option<String>,
    /// One replay at a time. Only saved steps resume, and only under this grant.
    pub replaying: Option<u64>,
    pub replay_from: usize,
    pub replay_screen: Option<Vec<super::control::replay::Control>>,
    pub granted_ms: u64,
    pub expires_ms: u64,
    pub pause: Option<Pause>,
    /// When the hold that stands began, on the controller's clock: what was said before it is older than it and does not let the lease go on. Nothing while `pause` is none.
    pub held_ms: u64,
    /// When the person last let the lease go on, on the controller's clock. A talk that began before then is the one that they went on over: the rest of its words hold nothing again
    /// (`Controller::talk`), so that going on is not undone by the very sentence that held the lease back. A talk that begins after it is a new one. Nothing until the person goes on.
    pub went_on_ms: Option<u64>,
    /// How much of its looks and pictures the yes has used.
    pub used: Used,
    /// The last tree that was handed out, and the frame it was of.
    pub seen: Option<Seen>,
    /// The number (`Desk::blocks`) of the press that the platform refused (the element is covered, off the screen or cannot be pressed) when the person has not asked the agent anything new since.
    /// While it stands the agent works nothing, however it asks: the press that was refused is not tried again in another way, and nothing else is pressed in its place. Looking is not held by it,
    /// and the person is not asked about a step that is not made. It ends with the lease, and with the person's next request to the agent that came after it (`Desk::asked_again`).
    pub press_refused: Option<u64>,
}

impl Lease {
    pub fn facts(&self, now_ms: u64) -> LeaseFacts {
        LeaseFacts {
            id: self.id.clone(),
            thread: self.thread.clone(),
            window: self.window.clone(),
            generation: self.generation.clone(),
            frame: self.frame.clone(),
            scope: self.scope,
            authority: self.authority,
            left_ms: self.expires_ms.saturating_sub(now_ms),
            paused: self.pause.is_some(),
        }
    }

    pub fn paused_refusal(pause: Pause) -> Refusal {
        Refusal::new(Code::Paused, pause.why())
    }
}

/// What a Thread has worked so far, as steps that name their elements by what they are: kept in memory for as long as the Thread is open, to be done again
/// against a fresh build. What was typed is in it, and `Debug` does not show it.
#[derive(Clone, Default)]
pub(super) struct Recipe {
    pub origin: Option<(String, Option<String>)>,
    pub steps: Vec<Step>,
    pub effects: BTreeMap<usize, (super::control::replay::Control, super::control::replay::Control)>,
    /// Too long to keep, or a step whose element has no name to find it by: it is not offered for a replay.
    pub broken: bool,
}

impl std::fmt::Debug for Recipe {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "Recipe({} steps{})", self.steps.len(), if self.broken { ", broken" } else { "" })
    }
}

impl Recipe {
    /// Keeps one more step, or notes that the recipe cannot be kept whole.
    pub fn keep(&mut self, step: Option<Step>) {
        match step {
            Some(step) if self.steps.len() < MOST_STEPS => self.steps.push(step),
            _ => self.broken = true,
        }
    }
}

/// The opening of the microphone that a Thread's ears listen to now, as the host told it: its name, and when the sound it takes began, on the controller's clock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Talk {
    pub capture: String,
    pub opened_ms: u64,
    /// Has the current utterance begun: the recognizer gave a word of it, or the levels of the microphone said that a person's sound began (`onset_ms`)?
    pub partial: bool,
    /// A yes began or was given since the words of the current utterance began (or since the microphone was opened, for a final that no partial came before): a final alone cannot say that
    /// it began after it.
    pub crossed: bool,
    /// The count of yes (`Desk::yes`) when the words of the current utterance began, or when the microphone was opened for words that have no earlier partial: the yes that they were said to.
    /// Words are old only where `crossed` and the count is another now, or a yes is being made; a yes that was begun and made no lease changes nothing for them.
    pub yes: u64,
    /// The count of refused presses (`Desk::blocks`) when the words of the current utterance began, or when the microphone was opened, or the last words ended, for words that have no earlier
    /// partial: the words are a new request of the agent only where the press that stands refused is not newer than this count. A talk that was under way when a press was refused is old to it.
    pub blocks: u64,
    /// When a person's sound began in the talk, on the controller's clock, as the levels of its microphone said it before any word came (`Controller::talk_spoke`): none where a word began the
    /// utterance. It stands for the start of the utterance only for the words that come soon after it; a sound that no word follows was something else.
    pub onset_ms: Option<u64>,
}

/// A yes that is being made for a Thread, from the pick of its window to the lease that it makes. What the person says or presses in that time finds no lease of this yes to act on (after a take-back
/// none stands at all), so it is kept here and met once, when the lease is made: a stop ends the yes, and the person's words to the Thread or the Pause of the strip begin the lease held back, as the
/// person's own pause. It can only make the lease wait or not begin, and gives it nothing. What came before the pick was the lease before's and is not carried, and a go on is never kept for the next.
#[derive(Clone, Debug)]
pub(super) struct Making {
    /// The Thread that the yes is for.
    pub thread: String,
    /// The person spoke to the Thread, or pressed Pause, since the pick.
    pub held: bool,
    /// The person stopped since the pick: the stop word, the stop button, or Esc twice.
    pub stopped: bool,
}

/// What the controller holds of leases: the live one, and how the last one ended, so that an agent that comes back with it is told why.
#[derive(Debug, Default)]
pub(super) struct Desk {
    pub conversational: bool,
    pub lease: Option<Lease>,
    /// The yes that is being made now, if one is.
    pub making: Option<Making>,
    pub last_end: Option<(String, Ended, String)>,
    /// Counts every change of who holds the screen or whether it is held back, so that a request that began before the change is not carried out after it.
    pub epoch: u64,
    /// The epoch of a direct spoken press still looking for or pressing its target. No model turn runs for it.
    pub voice_press: Option<(u64, std::thread::ThreadId)>,
    /// A closed voice turn stays fenced until the next host message, even across a replacement lease.
    pub delegated: BTreeMap<String, super::control::Delegation>,
    /// An action is being checked or delivered under this epoch, even if the Thread still reports idle.
    pub acting: Option<u64>,
    /// Counts the yes that were given, one for each lease that is made. What a talk's words were said to is told by it (`Talk::yes`), and not by the clock: the first words, the stop and the yes of
    /// another window may all come in one tick.
    pub yes: u64,
    /// Counts the presses that the platform refused, one for each, whichever lease they were made under. A refusal is told from the one before it, and from the words that were said before it
    /// (`Talk::blocks`), by its number and not by the clock, which the press and the words may share.
    pub blocks: u64,
    /// The Threads the host says are open: a Thread that is not in it is lent nothing and heard in nothing.
    pub threads: BTreeSet<String>,
    /// What happened, in order, and has not been told yet: every change of the lease writes its own event here, under the same lock.
    pub outbox: Vec<Event>,
    /// What the person has been asked, has said yes to and has said no to, for the lease that is live.
    pub slate: Slate,
    /// Counts of what each open Thread asked and was given; never what was on the screen.
    pub stats: BTreeMap<String, Stats>,
    /// When the person last pressed Escape, while there was a lease: a second one soon after takes it away.
    pub last_escape: Option<u64>,
    /// What each open Thread has worked, to be done again.
    pub recipes: BTreeMap<String, Recipe>,
    /// The newest opening of the microphone that each open Thread's ears listen to.
    pub talks: BTreeMap<String, Talk>,
    /// When the host last said that the agent of each open Thread is at rest: no turn at work and no message waiting for one (`Controller::agent_works`). A Thread that is not here, or whose word
    /// is old (`AT_REST_FRESH_MS`), is taken as at work, which is the careful way: the person's words hold a lease back from an agent that may be in motion.
    pub at_rest: BTreeMap<String, u64>,
}

/// How long the host's word that an agent is at rest is believed. The window says it at every look it makes at the Thread, which is more often than this while a conversation goes on, so a word that
/// is older than this is from a window that stopped looking, and what it said is not known any more.
pub const AT_REST_FRESH_MS: u64 = 3_000;

impl Desk {
    /// A yes began for `thread` (its window is being picked), or is given without a pick: the words of its talk that came before are marked, under the same lock as the grant, so that they are
    /// told from the ones that come after it even when both have the same timestamp. Whether they are old is told by `Desk::yes` as well (`Controller::hear`), so that a yes that made no lease does not
    /// make them so.
    pub fn new_target(&mut self, thread: &str) {
        if let Some(talk) = self.talks.get_mut(thread) {
            talk.crossed = true;
        }
    }

    /// A Thread is over: it is not open any more, and the lease that was for it ends with it.
    pub fn close(&mut self, thread: &str) -> Option<Lease> {
        self.delegated.remove(thread);
        self.threads.remove(thread);
        self.stats.remove(thread);
        self.recipes.remove(thread);
        self.talks.remove(thread);
        self.at_rest.remove(thread);
        if self.lease.as_ref().is_some_and(|lease| lease.thread == thread) { self.end(Ended::ThreadEnded) } else { None }
    }

    /// Whether the host said, within `AT_REST_FRESH_MS` before `now_ms`, that the agent of `thread` is at rest: nothing is in motion that the person's words could be spoken over.
    pub fn is_at_rest(&self, thread: &str, now_ms: u64) -> bool {
        // The last idle report can precede a tool call. A pending question or unused permission
        // belongs to that action too, and a clarification must invalidate it before it can be used.
        if self.lease.as_ref().is_some_and(|lease| lease.thread == thread)
            && (self.voice_press.is_some_and(|(epoch, _)| epoch == self.epoch)
                || self.acting == Some(self.epoch)
                || self.slate.pending.as_ref().is_some_and(|ask| now_ms < ask.expires_ms)
                || self.slate.ticket.as_ref().is_some_and(|yes| now_ms < yes.expires_ms))
        {
            return false;
        }
        // A clock that was turned back makes a word look newer than now: it is not believed, as a lease that was given in the future is not.
        self.at_rest.get(thread).is_some_and(|said| now_ms >= *said && now_ms - *said <= AT_REST_FRESH_MS)
    }

    /// Ends the lease if its time is out, or if the clock was turned back to before it was given: a lease does not hold longer for that.
    pub fn expire(&mut self, now_ms: u64) {
        if self.lease.as_ref().is_some_and(|lease| now_ms >= lease.expires_ms || now_ms < lease.granted_ms) {
            self.end(Ended::Expired);
        } else if let Some(lease) = &self.lease {
            self.slate.expire(now_ms, &lease.thread, &mut self.outbox);
        }
    }

    /// Ends the live lease for `why`; what it was is remembered, and nothing else of it.
    pub fn end(&mut self, why: Ended) -> Option<Lease> {
        let lease = self.lease.take()?;
        if let Some(plan) = self.delegated.get_mut(&lease.thread) {
            plan.refuse();
        }
        self.last_end = Some((lease.id.clone(), why, lease.thread.clone()));
        self.epoch += 1;
        self.slate.clear(&lease.thread, &mut self.outbox);
        self.outbox.push(Event::Ended { thread: lease.thread.clone(), why });
        Some(lease)
    }

    /// Drop every capability derived from the previous observation. A
    /// clarification may still read this window under the original consent.
    pub fn discard_plan(&mut self, thread: &str) -> bool {
        let Some(lease) = self.lease.as_mut().filter(|l| l.thread == thread && l.pause.is_none()) else { return false };
        lease.frame = None;
        lease.seen = None;
        lease.replaying = None;
        self.epoch += 1;
        self.slate.clear(thread, &mut self.outbox);
        if let Some(plan) = self.delegated.get_mut(thread) { plan.refuse(); }
        true
    }

    /// Holds the lease back, the first reason standing: a second does not hide the first, and the hold is as old as the first.
    pub fn hold(&mut self, why: Pause, now_ms: u64) -> bool {
        match self.lease.as_mut() {
            Some(lease) => {
                if let Some(plan) = self.delegated.get_mut(&lease.thread) {
                    plan.refuse();
                }
                if lease.pause.is_none() {
                    lease.frame = None;
                    lease.seen = None;
                    lease.replaying = None;
                    lease.pause = Some(why);
                    lease.held_ms = now_ms;
                    self.slate.clear(&lease.thread, &mut self.outbox);
                    self.outbox.push(Event::Held { thread: lease.thread.clone(), why });
                }
                self.epoch += 1;
                true
            }
            None => false,
        }
    }

    /// The platform refused a press made under lease `lease`: the agent works nothing in it until the person asks the agent something new (`Lease::press_refused`). The refusal is numbered, so that
    /// what is said later is told from what was said before it. Nothing happens where the lease is not the live one any more.
    pub fn refuse_presses(&mut self, lease: &str) {
        if let Some(live) = self.lease.as_mut().filter(|live| live.id == lease) {
            self.blocks += 1;
            live.press_refused = Some(self.blocks);
        }
    }

    /// The press that stands refused under the lease that `thread` holds: the lease's id and the press's number. What is said to the Thread is a new request of the agent only for this one.
    pub fn refusal_of(&self, thread: &str) -> Option<(String, u64)> {
        let live = self.lease.as_ref().filter(|live| live.thread == thread)?;
        live.press_refused.map(|number| (live.id.clone(), number))
    }

    /// The person asked the agent of `thread` something new, in words or in a message, after press `number` of lease `lease` was refused: it is not held against what they ask now. Nothing happens
    /// unless that very press still stands under that very lease, so that words that were heard while the lease was changing, or while another press was refused, put down nothing of the new ones.
    pub fn asked_again(&mut self, thread: &str, lease: &str, number: u64) {
        if let Some(live) = self.lease.as_mut().filter(|live| live.thread == thread && live.id == lease && live.press_refused == Some(number)) {
            live.press_refused = None;
        }
    }

    /// The person spoke to `thread`, or pressed its Pause, while a yes for it is being made: the lease that the yes makes begins held back. Nothing happens where no such yes is being made.
    pub fn hold_the_making(&mut self, thread: &str) {
        if let Some(making) = self.making.as_mut().filter(|making| making.thread == thread) {
            making.held = true;
        }
    }

    /// The person stopped while a yes is being made: no lease is made for it. A stop is the person's whichever Thread it was said to, since it ends whatever lease stands, except where `only`
    /// names the Thread that a word was said to and the yes is for another.
    pub fn stop_the_making(&mut self, only: Option<&str>) {
        if let Some(making) = self.making.as_mut().filter(|making| only.is_none_or(|thread| making.thread == thread)) {
            making.stopped = true;
        }
    }

    /// Why a lease that is not live was, if `claimed` is the one that ended last.
    pub fn ended_for(&self, claimed: Option<&str>) -> Option<Ended> {
        match (&self.last_end, claimed) {
            (Some((id, why, _)), Some(claimed)) if id == claimed => Some(*why),
            _ => None,
        }
    }
}
