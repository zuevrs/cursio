//! The reply that a person has begun in the card of an agent and has not sent, kept apart from the field that shows it, so that a card that changes under the
//! person (another tile picked, the answer refreshed, the card shut for a moment) takes nothing with it. The rule is data, with no window and no clock of its
//! own: the card reads its field into a `Reply` before it turns and puts a `Reply` back after, and nothing in here sends a word to an agent.
//!
//! WHAT TELLS ONE AGENT FROM ANOTHER, as the rail's `Key` and the code that keys the Thread's own unsent draft (`chat_ui::view_draft`: the session, else the pane
//! of a computer) have it:
//! * the computer: the name it has in Settings, none for this one (`Key.0`). Pane 5 of one computer and pane 5 of another are two agents;
//! * the pane (`Key.1`): a number the server counts up and never gives twice while it lives, so two agents of a window never share one, whatever they are
//!   called. A server that is started again counts from the start, which is why the pane alone is not trusted once the Thread is known;
//! * the Thread: the session the agent has told (`Terminal::session`). A program that begins again says none for a moment, so an unknown session fits any, and
//!   one that is known is not forgotten on the way; two sessions that are known and differ are two Threads, and a reply is never carried from one to the other.
//!   A handoff to a composer reads it more strictly (`hand_over::transfer`): words for a Thread that is known go to a composer that tells that very Thread, and
//!   not to one that tells none, which may be the next Thread of the pane.
//!
//! The name an agent goes by (`Agent::title`) is none of these: two agents can be called alike, and one agent is called differently as it works. It is not
//! in a `Target` at all, so that nothing can lean on it.
//!
//! What this cannot tell: a pane number that a server that was started again gives to another agent, with no session said by either. The reply that was
//! begun for the first would then be offered to the second. A Thread that tells its session (every Thread does, once it has begun) closes this.
//!
//! HOW A CARD USES IT, in the order it happens: when the card turns, its field is read into a `Reply` (the words and the caret) before anything changes the
//! field, and `turn` says what the field is to hold; when the roster is read again `sweep` is told who is on the rail; when a reply is sent the field is empty
//! and `keep` lets go of it. The field is the reply's and nothing else: while it asks for a person's own answer to a question, or the card shows no field at
//! all (an approval is waiting), the card is none, both as `from` and as `to`, so that a reply is never shown as the answer to a question and an answer is
//! never kept as a reply.

use super::Agent;
use crate::graphemes;

/// How many replies are kept for agents that are not on the rail now (shut, gone, or in another Thread). Each is a line the person typed, so this is a few
/// lines of memory; it keeps the half-replies of a long day from piling up, and the one that was left longest goes first.
pub(super) const MOST_APART: usize = 16;

/// The agent a reply is for, as far as it can be told: the computer, the pane and, when it has said so, the Thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    host: Option<String>,
    pane: u32,
    thread: Option<String>,
}

impl Target {
    /// The pane `pane` of the computer `host` (none: this one). A name with nothing in it is this computer too, as it is for the Thread's own draft.
    pub fn new(host: Option<&str>, pane: u32) -> Target {
        Target { host: host.filter(|host| !host.is_empty()).map(str::to_string), pane, thread: None }
    }

    /// The target of the card of `agent`, whose Thread has the session `thread` where it is known. None for a card that has no reply to write in: an agent that
    /// runs outside Cursio, the entry of a computer that cannot be reached and the entries of the lists (the schedules' runs, what happened while away) have no pane to answer in, and what is typed
    /// for them goes nowhere. It is the rule of the card's own reply (`rail_ui::card_can_reply`), read from the agent alone.
    pub fn of(agent: &Agent, thread: Option<&str>) -> Option<Target> {
        if super::is_list(agent.key.1) || super::tools_of(agent).is_empty() {
            return None;
        }
        Some(Target::new(agent.machine(), agent.key.1).in_thread(thread))
    }

    /// The same target in the Thread that has the session `session`; none or an empty word is a session that is not known.
    pub fn in_thread(mut self, session: Option<&str>) -> Target {
        self.thread = session.filter(|session| !session.is_empty()).map(str::to_string);
        self
    }

    /// The session that the Thread has told, where it is known.
    pub fn session(&self) -> Option<&str> {
        self.thread.as_deref()
    }

    /// The same pane of the same computer, whatever Thread it is in now.
    pub fn same_agent(&self, other: &Target) -> bool {
        self.host == other.host && self.pane == other.pane
    }

    /// The same agent, and a Thread that is not told to be another: an unknown session fits any, and two that are known are the same only when they are equal.
    pub fn same_thread(&self, other: &Target) -> bool {
        self.same_agent(other)
            && match (&self.thread, &other.thread) {
                (Some(mine), Some(theirs)) => mine == theirs,
                _ => true,
            }
    }
}

/// The words of a reply and where the caret was in them, as a byte place that is always the edge of a cluster: a caret that was a number never ends up inside a
/// letter with its accent, or in the middle of an emoji that is several chars, whatever happened to the text on the way.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reply {
    /// A retry must not turn an answer into a new message when the card is rebuilt after its question was settled.
    pub(crate) question: Option<crate::waiting::Id>,
    /// How many times the agent of a computer that is not open had said anything when the words were begun (`rail::Stack::said`): the words are for that, and not for the question that the same
    /// agent asks in the same words after it has said more.
    pub(crate) said: Option<u64>,
    text: String,
    caret: usize,
}

impl Reply {
    /// The reply `text` with the caret at byte `caret`: past the end it is the end, and inside a cluster it is the edge before it.
    pub fn new(text: impl Into<String>, caret: usize) -> Reply {
        let text = text.into();
        let caret = graphemes::head_bytes(&text, caret.min(text.len())).len();
        Reply { text, caret, question: None, said: None }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The caret, as a byte place in `text`.
    pub fn caret(&self) -> usize {
        self.caret
    }

    /// Nothing that a person would call a reply: no words, or spaces and breaks only. It is kept as none.
    pub fn is_blank(&self) -> bool {
        self.text.trim().is_empty()
    }
}

/// What the field of the card is to hold after the card turned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Turn {
    /// The card is still the same agent's Thread (it was refreshed, or the card came to know its session): the field stays as it is.
    Stay,
    /// The reply that was begun for the agent the card shows now: its words, and the caret where it was left.
    Set(Reply),
    /// Nothing was begun for it, or there is no card: the field is empty.
    Clear,
}

/// One reply that is kept, and what is known of where it belongs.
#[derive(Clone, Debug)]
struct Entry {
    target: Target,
    reply: Reply,
    /// A number that is new whenever the words change (not the caret), so that a handoff can tell whether the person typed on after it was offered.
    revision: u64,
    /// When it was last kept or asked for, on the store's own count: what was left longest goes first when there are too many.
    touched: u64,
    /// Its agent was not on the rail at the last look (`Drafts::sweep`).
    apart: bool,
    /// A handoff of it is under way: it is not let go of until that is over, so that a handoff that fails has it still.
    pinned: bool,
}

/// The unsent replies of all the cards, one for each agent and Thread. The store is long-lived (the cards come and go over it), and it is only ever asked
/// by one hand at a time: the card that turns, the rail that has a new roster, a handoff.
#[derive(Debug, Default)]
pub struct Drafts {
    entries: Vec<Entry>,
    /// Counts what happens, for `revision` and `touched`. It has no relation to time.
    clock: u64,
}

impl Drafts {
    /// The card turns from the agent it showed (`from`, with what its field held: the person's own words, as they stand) to the agent it shows now (`to`; none
    /// when it shut). What was in the field is kept for the one it was for, and the answer says what the field is to hold for the one that comes. `from` is
    /// left out only when the field showed nothing of anyone's; a field that is not read before it is changed is how a reply is lost.
    pub fn turn(&mut self, from: Option<(&Target, Reply)>, to: Option<&Target>) -> Turn {
        let was = from.map(|(target, reply)| {
            let blank = reply.is_blank();
            self.keep(target, reply);
            // The words are for the Thread that the store has them under, which it can know better than the card says now: a program that begins again says
            // none for a moment, and a field that stayed through that moment must not stay on into another Thread.
            let held = if blank { None } else { self.here(target).map(|ix| self.entries[ix].target.clone()) };
            held.unwrap_or_else(|| target.clone())
        });
        let Some(to) = to else { return Turn::Clear };
        if was.as_ref().is_some_and(|was| was.same_thread(to)) {
            if let Some(ix) = self.here(to) {
                adopt(&mut self.entries[ix], to);
            }
            return Turn::Stay;
        }
        match self.recall(to) {
            Some(reply) => Turn::Set(reply),
            None => Turn::Clear,
        }
    }

    /// What the field of the card of `target` holds now. No words are no reply: what was kept for it is let go, which is how a reply that was sent (the field
    /// was emptied) or wiped by the person is forgotten.
    pub fn keep(&mut self, target: &Target, reply: Reply) {
        let found = self.here(target);
        if reply.is_blank() {
            if let Some(ix) = found {
                self.entries.remove(ix);
            }
            return;
        }
        let now = self.tick();
        match found {
            Some(ix) => {
                let entry = &mut self.entries[ix];
                adopt(entry, target);
                if entry.reply.text != reply.text {
                    entry.revision = now;
                }
                entry.reply = reply;
                entry.touched = now;
                entry.apart = false;
            }
            None => {
                self.entries.push(Entry { target: target.clone(), reply, revision: now, touched: now, apart: false, pinned: false });
            }
        }
    }

    /// The reply that was kept for `target`, if one was: for the same agent in the same Thread, or for the Thread of the same session on the same computer
    /// when its pane went and it came back in another (resumed from the list). Asking is what puts it back on the rail.
    pub fn recall(&mut self, target: &Target) -> Option<Reply> {
        let ix = self.here(target).or_else(|| self.returned(target))?;
        let now = self.tick();
        let entry = &mut self.entries[ix];
        adopt(entry, target);
        entry.touched = now;
        entry.apart = false;
        Some(entry.reply.clone())
    }

    /// The agents that are on the rail now (`live`, as the roster tells it). What was kept for an agent that is not among them stays, apart, for when it
    /// comes back, up to `MOST_APART` of them and the one left longest first; a roster that is empty for a moment (a computer that is reached again) loses
    /// nothing. What is kept for one that is among them learns what the roster now knows of its Thread, so that a Thread that changed in a pane is told from
    /// the one before it. It is how a reply for a Thread that is not this one is kept from the card that shows this one.
    pub fn sweep(&mut self, live: &[Target]) {
        for entry in &mut self.entries {
            match live.iter().find(|target| entry.target.same_thread(target)) {
                Some(target) => {
                    adopt(entry, target);
                    entry.apart = false;
                }
                None => entry.apart = true,
            }
        }
        let mut loose: Vec<u64> = self.entries.iter().filter(|entry| entry.apart && !entry.pinned).map(|entry| entry.touched).collect();
        if loose.len() > MOST_APART {
            loose.sort_unstable();
            let oldest_kept = loose[loose.len() - MOST_APART];
            self.entries.retain(|entry| !(entry.apart && !entry.pinned && entry.touched < oldest_kept));
        }
    }

    /// `target` with the Thread that the words kept for it were written in, where the card says none now. A handoff of those words is for that Thread, whatever
    /// the card says when the composer comes.
    pub fn known(&self, target: &Target) -> Target {
        match self.here(target) {
            Some(ix) if target.thread.is_none() => target.clone().in_thread(self.entries[ix].target.thread.as_deref()),
            _ => target.clone(),
        }
    }

    /// The number that says which words are kept for `target`: it is the same while the person only moves the caret, and new when the words change.
    pub fn revision(&self, target: &Target) -> Option<u64> {
        self.here(target).map(|ix| self.entries[ix].revision)
    }

    /// Keeps the reply of `target` from being let go while a handoff of it is under way.
    pub fn pin(&mut self, target: &Target) {
        if let Some(ix) = self.here(target) {
            self.entries[ix].pinned = true;
        }
    }

    /// The handoff of the reply of `target` is over.
    pub fn unpin(&mut self, target: &Target) {
        if let Some(ix) = self.here(target) {
            self.entries[ix].pinned = false;
        }
    }

    /// Lets go of the reply of `target` if its words are those of `revision`; a person who typed on since keeps what they typed.
    pub fn clear_if(&mut self, target: &Target, revision: u64) {
        if let Some(ix) = self.here(target).filter(|ix| self.entries[*ix].revision == revision) {
            self.entries.remove(ix);
        }
    }

    /// How many replies are kept, for the tests of what lets them go.
    #[cfg(test)]
    pub fn kept(&self) -> usize {
        self.entries.len()
    }

    fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    /// The entry that is for `target` where it is: on the same pane of the same computer, in a Thread that is not told to be another (the one that was touched
    /// last, when a pane has had more than one Thread).
    fn here(&self, target: &Target) -> Option<usize> {
        self.latest(|entry| entry.target.same_thread(target))
    }

    /// The entry of a Thread that came back in another pane than the one it left: for a session that is known, one that is apart on the same computer with
    /// exactly that session, and that no handoff is carrying. Only `recall` takes it, which is a person's card being shown for that Thread: what is typed
    /// or wiped in one pane is never a word about another's.
    fn returned(&self, target: &Target) -> Option<usize> {
        let session = target.thread.as_deref()?;
        self.latest(|entry| entry.apart && !entry.pinned && entry.target.host == target.host && entry.target.thread.as_deref() == Some(session))
    }

    fn latest(&self, matches: impl Fn(&Entry) -> bool) -> Option<usize> {
        self.entries.iter().enumerate().filter(|(_, entry)| matches(entry)).max_by_key(|(_, entry)| entry.touched).map(|(ix, _)| ix)
    }
}

/// An entry learns of `target` what it did not know: the Thread its agent is in, and the pane a Thread came back in.
fn adopt(entry: &mut Entry, target: &Target) {
    entry.target.pane = target.pane;
    if target.thread.is_some() {
        entry.target.thread = target.thread.clone();
    }
}

#[cfg(test)]
#[path = "draft_tests.rs"]
mod draft_tests;
