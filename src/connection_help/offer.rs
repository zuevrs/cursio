//! What is offered for a trouble: the steps on this computer, and, where an agent that already works could be asked, a Thread of its own to ask it in.
//!
//! The first is always there. The second is offered only when it can be done without harm: another agent is ready (not the one that failed, and not one whose help Thread failed already), the
//! Thread that would be made for it is private (`private_line`), and the Thread that asked is not a help Thread itself, so that help never asks for help in a ring. Where it cannot be offered
//! the sheet says why in a line and the steps stand alone.
//!
//! What was shown is remembered as a `Basis` (the recipient, its account, the line that would start it and the report). A press that makes the Thread looks again at what is true now
//! (`revalidate`) and does nothing but show the new facts if any of them changed: an account that was switched or a mode that was raised since the sheet came up is never carried on from.

use super::case::{Account, Case, Machine};
use super::draft::Snapshot;
use super::steps::{Step, can_look_again, steps_for};
use super::trouble::Trouble;
use crate::vendors::power::Level;

/// Why a Thread of an agent cannot be made private.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unavailable {
    /// The empty folder for it could not be made.
    NoFolder,
    /// The agent has only its own screen: there is no Thread of it to ask in.
    Terminal,
    /// Its start asks for more than a question that waits for a yes (it changes files, or nothing asks), and no mode of its card brings it down.
    Power(Level),
    /// The card says nothing of what its start may do, so it cannot be told to be harmless.
    Unreadable,
    /// The Thread would not be on this computer.
    NotHere,
}

impl Unavailable {
    /// The line that the sheet says when the agent cannot be asked.
    pub fn words(self) -> &'static str {
        match self {
            Unavailable::NoFolder => tr!("A private, empty folder could not be made for the help Thread."),
            Unavailable::Terminal => tr!("That agent only has its own screen, so there is no Thread to ask in."),
            Unavailable::Power(_) => tr!("That agent could not be started so that it only answers: it would be allowed to change files."),
            Unavailable::Unreadable => tr!("Cursio cannot tell what that agent would be allowed to do, so it is not asked."),
            Unavailable::NotHere => tr!("A help Thread can only be made on this computer."),
        }
    }
}

/// An agent that is ready, and the Thread that asking it would make.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recipient {
    pub key: String,
    pub name: String,
    /// The account it would run under.
    pub account: Account,
    /// The line that starts its private Thread, or why there can be none.
    pub line: Result<String, Unavailable>,
}

/// Why no agent is offered to ask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// No agent is ready on this computer.
    NoWorkingAgent,
    /// The one that is ready is the agent that failed, or one whose help Thread failed.
    OnlyTheFailingOne,
    /// The Thread is itself a help Thread: help does not ask for help.
    ThisIsAHelpThread,
    /// An agent is ready and its Thread cannot be made private.
    NotPrivate(Unavailable),
}

impl Why {
    /// The line that the sheet says in the place of the offer.
    pub fn words(self) -> &'static str {
        match self {
            Why::NoWorkingAgent => tr!("No other agent is ready on this computer to ask. These steps do not need one."),
            Why::OnlyTheFailingOne => tr!("The only agent that is ready is the one that has the trouble. These steps do not need another."),
            Why::ThisIsAHelpThread => tr!("This Thread was made to ask for help, so it does not offer to ask again. The steps are the same."),
            Why::NotPrivate(unavailable) => unavailable.words(),
        }
    }
}

/// What is offered besides the steps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Help {
    /// An agent that works can be asked, in a Thread of its own.
    Ask(Recipient),
    /// It cannot be, and why.
    Local(Why),
}

/// What the sheet shows for one trouble.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub trouble: Trouble,
    pub steps: Vec<Step>,
    /// A look at the agent again can say that this is over.
    pub look_again: bool,
    pub help: Help,
}

/// What is known of earlier help that must not be repeated.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Loops {
    /// The agents whose help Thread failed to begin or to answer: they are not asked again.
    pub failed_helpers: Vec<String>,
}

impl Offer {
    /// The offer for a case: the steps for its trouble, and the first agent of `recipients` that may be asked.
    pub fn new(case: &Case, trouble: Trouble, recipients: &[Recipient], loops: &Loops) -> Offer {
        Offer { trouble, steps: steps_for(trouble, &case.standing), look_again: can_look_again(trouble), help: help_for(case, trouble, recipients, loops) }
    }
}

fn help_for(case: &Case, trouble: Trouble, recipients: &[Recipient], loops: &Loops) -> Help {
    if case.help_thread {
        return Help::Local(Why::ThisIsAHelpThread);
    }
    if !trouble.may_ask_another() || recipients.is_empty() {
        return Help::Local(Why::NoWorkingAgent);
    }
    let allowed: Vec<&Recipient> = recipients.iter().filter(|who| who.key != case.agent.key && !loops.failed_helpers.contains(&who.key)).collect();
    if allowed.is_empty() {
        return Help::Local(Why::OnlyTheFailingOne);
    }
    match allowed.iter().find(|who| who.line.is_ok()) {
        Some(who) => Help::Ask((*who).clone()),
        None => Help::Local(Why::NotPrivate(allowed.iter().find_map(|who| who.line.as_ref().err().copied()).unwrap_or(Unavailable::Unreadable))),
    }
}

/// What the sheet showed when it was made, to be compared with what is true when its button is pressed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Basis {
    pub recipient: String,
    pub account: Account,
    pub line: String,
    pub report: u64,
    pub machine: Machine,
}

impl Basis {
    /// The basis of an offer that asks, with the report as it stands.
    pub fn of(who: &Recipient, snapshot: &Snapshot, machine: &Machine) -> Option<Basis> {
        let line = who.line.as_ref().ok()?;
        Some(Basis { recipient: who.key.clone(), account: who.account.clone(), line: line.clone(), report: snapshot.digest(), machine: machine.clone() })
    }
}

/// What differs between what was shown and what is true now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Changed {
    /// Another agent would be asked.
    Recipient,
    /// The agent would run under another account.
    Account,
    /// The line that starts it is another: its mode, its folder or its words.
    Line,
    /// The report is not the one that was looked at.
    Report,
    /// The Thread is on another computer than it was.
    Machine,
}

/// The answer to a press that would make the Thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Check {
    /// Everything is as it was shown: the Thread is made.
    Same,
    /// Something is not: the new facts are shown, nothing is made, and the next press is the person's word on them.
    Changed(Changed),
    /// Nobody can be asked any more.
    Gone(Why),
}

/// Whether what was shown still holds. `now` is the offer made again from what is true now, and `snapshot` the report as it stands.
pub fn revalidate(shown: &Basis, now: &Offer, snapshot: &Snapshot, machine: &Machine) -> Check {
    let who = match &now.help {
        Help::Ask(who) => who,
        Help::Local(why) => return Check::Gone(*why),
    };
    if who.key != shown.recipient {
        return Check::Changed(Changed::Recipient);
    }
    if who.account != shown.account {
        return Check::Changed(Changed::Account);
    }
    if who.line.as_ref().ok() != Some(&shown.line) {
        return Check::Changed(Changed::Line);
    }
    if machine != &shown.machine {
        return Check::Changed(Changed::Machine);
    }
    if snapshot.digest() != shown.report {
        return Check::Changed(Changed::Report);
    }
    Check::Same
}

#[cfg(test)]
mod tests;
