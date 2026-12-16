//! The reply of a card on its way to the composer of the Thread it was written for (the card's arrow, "Open in Thread", with words typed): what the composer is to
//! hold when the words come (`land`), and the handoff itself, which goes through once and loses nothing when it does not. The rule is data: it opens no window,
//! moves no focus and sends nothing. A reply that arrives is a draft in the composer for the person to read and send, as if they had typed it there, and no word
//! of this file is a way to send it for them.
//!
//! THE WAY OF ONE HANDOFF
//! 1. `offer`: the card hands over what its field holds for an agent. The words stay where they are, in the store (`Drafts`), which is told not to let them go
//!    while this is under way; the card's field is not emptied.
//! 2. `claim`: the Thread's composer is there (its pane is shown; a computer that had to be opened is open) and says which Thread it is and what its field holds.
//!    The answer is what to put in the field (`Landing`), or, when the field has words of its own, that the person is to be asked: adding the reply after them or
//!    leaving it where it is are the two choices, and neither throws a word away. A handoff is claimed once: a second claim (a second click, a second event) is
//!    turned away, so the words are never put in twice. The composer of another Thread, another pane or another computer is turned away too, and so is one that tells
//!    no Thread when the words are for one that is known: a program that begins again says none for a moment, and it may be a new Thread when it speaks.
//!    Words that were offered while no Thread was known are for the first composer that tells one, and for that Thread from then on.
//! 3. `confirm`: the composer says the words are in. Only now is the reply let go of in the store, and only if the person did not type on in the card meanwhile.
//!    `fail` is the other end: the words did not get there (the pane went, the computer could not be reached) or the person let go of the choice. The reply is
//!    still in the store as it was, and the card has it, so that nothing needs to be typed again; a second try is a new offer, which the person makes, never one
//!    that is made for them.
//!
//! The composer has more than words: files that were attached, and what else it holds. `Words` has a place for the words and the caret and for nothing else,
//! so nothing a handoff does can reach the rest.

use crate::rail::draft::{Drafts, Reply, Target};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};

/// How many handoffs that are over are remembered, to tell a second claim of one that was taken from a ticket that was never given.
const MOST_OVER: usize = 32;

/// What the person says to do with the reply when the Thread's field has words of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Put the reply after those words, as a paragraph of its own.
    Append,
    /// Leave the reply where it is, in the card: the field is not touched.
    Hold,
}

/// The words and the caret that the Thread's field is to have. The caret is a byte place, at the edge of a cluster.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    pub text: String,
    pub caret: usize,
}

/// What the Thread's field is to do with the reply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Landing {
    /// The field has no words (only spaces, or none): it takes the reply as it is, with the caret where it was left. Files in the composer stay.
    Fill(Words),
    /// The field has words of its own and the person chose to add: the reply comes after them as a paragraph of its own, and the caret is in it where it was.
    Append(Words),
    /// The field has words of its own and nothing was said of what to do: nothing is changed, and the person is asked (`Choice`).
    Ask,
    /// The person chose to leave the reply in the card: nothing is changed in the field, and the handoff is over.
    Hold,
}

/// What `reply` becomes in a field that holds `field` now, given what the person chose (none while they have not been asked). The files of the composer are
/// not asked and not in the answer: a field that has files and no words takes the reply, and the files stay.
pub fn land(reply: &Reply, field: &str, choice: Option<Choice>) -> Landing {
    match (choice, field.trim().is_empty()) {
        (Some(Choice::Hold), _) => Landing::Hold,
        (_, true) => Landing::Fill(Words { text: reply.text().to_string(), caret: reply.caret() }),
        (None, false) => Landing::Ask,
        (Some(Choice::Append), false) => {
            let between = gap(field);
            Landing::Append(Words {
                text: format!("{field}{between}{}", reply.text()),
                caret: field.len() + between.len() + reply.caret(),
            })
        }
    }
}

/// What goes between the words that are in the field and a reply that is added after them: a blank line, or what is missing of one when the words end with a
/// line break or two already. It is the Thread's own rule for words that are added to a draft (`chat_ui::added`), so that a reply is joined as a dropped text is.
fn gap(field: &str) -> &'static str {
    match field.bytes().rev().take_while(|byte| *byte == b'\n').count() {
        0 => "\n\n",
        1 => "\n",
        _ => "",
    }
}

/// Why a handoff is not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// It was taken already: a second claim of what is done.
    Taken,
    /// It is over, not taken: it failed, was left where it is, or was overtaken by a later offer of the same card.
    Closed,
    /// It is being taken now: the words were put in a field and the composer has not said so yet.
    Underway,
    /// The composer is not the one the words are for: another computer, another pane, or another Thread (another session, or none told where the words are for
    /// a Thread that is known). The handoff is as it was.
    Elsewhere,
    /// A ticket that these handoffs never gave.
    Unknown,
}

/// What the store did when the composer said the words are in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confirmed {
    /// The reply is let go of: the card's field is to be emptied.
    Cleared,
    /// The person typed on in the card after the reply was offered: what is there now is kept, and the card's field is left as it is.
    Kept,
    /// Nothing is confirmed: the handoff was confirmed already, was never claimed, or is over some other way.
    Stale,
}

/// How a handoff that is over ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Taken,
    Held,
    Failed,
    Overtaken,
}

/// The ticket of one handoff of one set of `Handoffs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Ticket {
    shelf: u64,
    number: u64,
}

/// One handoff, as the card and the composer pass it from hand to hand. It says nothing itself: what it is for is in the `Handoffs` that gave it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handoff(Ticket);

/// A handoff that is not over: the words that were offered, for whom, and how it stands.
#[derive(Debug)]
struct Flight {
    number: u64,
    target: Target,
    reply: Reply,
    /// The revision of the words in the store when they were offered (`Drafts::revision`).
    revision: u64,
    /// The words were handed to a field (`claim`) and the composer has not said they are in.
    taken: bool,
    /// The Thread that the first composer to tell its session said it was, for words that were offered while none was known (`target` says none). It is kept
    /// apart from `target`, which is the words' place in the store and does not change.
    identified: Option<String>,
}

impl Flight {
    /// The Thread the words are for, where it is known: the one they were written in, or else the one that the first composer to tell it said.
    fn thread(&self) -> Option<&str> {
        self.target.session().or(self.identified.as_deref())
    }

    /// Whether the composer at `at` is the one the words are for: the same pane of the same computer, and where the Thread is known, that very Thread. A composer
    /// that tells no session is not taken for it then, since it may be another Thread that has not told yet. Where no Thread is known, any composer of the pane is
    /// the one, and the first that tells its session is how the Thread is known from then on.
    fn is_for(&self, at: &Target) -> bool {
        self.target.same_agent(at)
            && match (self.thread(), at.session()) {
                (Some(mine), Some(theirs)) => mine == theirs,
                (Some(_), None) => false,
                (None, _) => true,
            }
    }
}

/// The handoffs of a window. There is at most one under way for each agent: a later offer of the same card overtakes the one before it, so that a click that
/// is made twice is one handoff and not two.
#[derive(Debug)]
pub struct Handoffs {
    /// Which set of handoffs it is, so that a ticket that an older set gave is not taken for one of this.
    shelf: u64,
    issued: u64,
    open: Vec<Flight>,
    over: VecDeque<(u64, Outcome)>,
}

impl Default for Handoffs {
    fn default() -> Handoffs {
        Handoffs::new()
    }
}

impl Handoffs {
    pub fn new() -> Handoffs {
        static SHELVES: AtomicU64 = AtomicU64::new(1);
        Handoffs { shelf: SHELVES.fetch_add(1, Ordering::Relaxed), issued: 0, open: Vec::new(), over: VecDeque::new() }
    }

    /// The card of `target` hands over `reply`, which is what its field holds. None when there is nothing to hand over (no words, or spaces only). An offer that
    /// the same card made before and that is not over is overtaken: its ticket is refused from now on (`Refused::Closed`).
    pub fn offer(&mut self, drafts: &mut Drafts, target: &Target, reply: Reply) -> Option<Handoff> {
        if reply.is_blank() {
            return None;
        }
        drafts.keep(target, reply.clone());
        let target = &drafts.known(target);
        let revision = drafts.revision(target)?;
        if let Some(ix) = self.open.iter().position(|flight| flight.target.same_agent(target)) {
            let old = self.open.remove(ix);
            // The earlier one may have been for another Thread of the pane: it is not carried any more, so the store may deal with its reply as with any other.
            drafts.unpin(&old.target);
            self.settle(old.number, Outcome::Overtaken);
        }
        drafts.pin(target);
        self.issued += 1;
        self.open.push(Flight { number: self.issued, target: target.clone(), reply, revision, taken: false, identified: None });
        Some(Handoff(Ticket { shelf: self.shelf, number: self.issued }))
    }

    /// The composer at `at` is ready to take what was offered, and its field holds `field`; `choice` is what the person said when they were asked (none the
    /// first time). The answer is what to do (`Landing`), once: the claim of a handoff that is being taken, or was, is turned away. A claim that is
    /// answered with `Ask` is not used up: the same handoff is claimed again with the choice, and the field as it is then.
    pub fn claim(
        &mut self,
        drafts: &mut Drafts,
        handoff: &Handoff,
        at: &Target,
        field: &str,
        choice: Option<Choice>,
    ) -> Result<Landing, Refused> {
        let ix = self.open_at(handoff)?;
        let flight = &mut self.open[ix];
        if !flight.is_for(at) {
            return Err(Refused::Elsewhere);
        }
        if flight.taken {
            return Err(Refused::Underway);
        }
        if flight.thread().is_none() {
            flight.identified = at.session().map(str::to_string);
        }
        let landing = land(&flight.reply, field, choice);
        match landing {
            Landing::Fill(_) | Landing::Append(_) => flight.taken = true,
            Landing::Ask => {}
            Landing::Hold => {
                let flight = self.open.remove(ix);
                drafts.unpin(&flight.target);
                self.settle(flight.number, Outcome::Held);
            }
        }
        Ok(landing)
    }

    /// The composer says the words that `claim` gave are in its field. The reply is let go of in the store, unless the person typed on in the card since it was
    /// offered: what they typed is theirs and stays. It is the only way a reply leaves the store because of a handoff.
    pub fn confirm(&mut self, drafts: &mut Drafts, handoff: &Handoff) -> Confirmed {
        let Ok(ix) = self.open_at(handoff) else { return Confirmed::Stale };
        if !self.open[ix].taken {
            return Confirmed::Stale;
        }
        let flight = self.open.remove(ix);
        self.settle(flight.number, Outcome::Taken);
        drafts.unpin(&flight.target);
        drafts.clear_if(&flight.target, flight.revision);
        if drafts.revision(&flight.target).is_some() { Confirmed::Kept } else { Confirmed::Cleared }
    }

    /// The words did not get there, or the person let go of the choice they were asked. The reply is in the store as it was, and no word of it was put anywhere
    /// that is still to be undone by this. Nothing is tried again: the person offers it again if they want to. A handoff that is over is left as it is.
    pub fn fail(&mut self, drafts: &mut Drafts, handoff: &Handoff) {
        let Ok(ix) = self.open_at(handoff) else { return };
        let flight = self.open.remove(ix);
        self.settle(flight.number, Outcome::Failed);
        drafts.unpin(&flight.target);
    }

    /// Where the handoff is among those that are not over, or why it is not.
    fn open_at(&self, handoff: &Handoff) -> Result<usize, Refused> {
        let Ticket { shelf, number } = handoff.0;
        if shelf != self.shelf {
            return Err(Refused::Unknown);
        }
        if let Some(ix) = self.open.iter().position(|flight| flight.number == number) {
            return Ok(ix);
        }
        match self.over.iter().find(|(over, _)| *over == number) {
            Some((_, Outcome::Taken)) => Err(Refused::Taken),
            _ => Err(Refused::Closed),
        }
    }

    fn settle(&mut self, number: u64, outcome: Outcome) {
        if self.over.len() == MOST_OVER {
            self.over.pop_front();
        }
        self.over.push_back((number, outcome));
    }
}

#[cfg(test)]
#[path = "transfer_tests.rs"]
mod transfer_tests;
