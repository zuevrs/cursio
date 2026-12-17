//! What is wrong with the way to an agent, as far as the window can tell, and when help with it is offered.
//!
//! Help is offered for a connection that FAILED in a way the window can name (`Seen`: the program is not there, it is not signed in, the account is refused, the other computer does not
//! answer, the session cannot be opened, the network is in the way, nothing answered in the time that was given), and on a person's own request while a wait has gone on longer than its
//! ladder allows (`wait_ladder`). It is never offered for an agent that is only slow: a model that thinks for a minute or writes for ten is working, and a Thread that says it is quiet is
//! not a Thread that is cut off. Failures that are the provider's own words (a limit, a model that is not on the plan, a refusal, a message that is too long) have their own lines and
//! buttons in the Thread and are no business of this help.
//!
//! What the window saw is handed over as plain facts, never as text: the words that an agent or a program printed stay in the Thread. That is what keeps a secret or a path out of anything
//! that is built from here.

use crate::adapters::Reason;
use crate::thread_states::errors_form::Cause;
use crate::thread_states::ended::Why;
use crate::wait_ladder::{DOOR_AT, SILENT_LEAST, SILENT_MOST, SILENT_WITHIN, WAYS_AT};
use std::time::Duration;

/// What is wrong, in the six ways the help knows by name and the two that stand beside them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Trouble {
    /// The agent's program is not on this computer.
    MissingProgram,
    /// The agent is not signed in, or its sign-in did not hold.
    SignIn,
    /// The account, the network or the country that the request came from is refused.
    Permission,
    /// The other computer that the Thread runs on does not answer.
    ComputerOffline,
    /// The agent could not open the session that the Thread was to go back to: another program holds it, it is gone, or it could not be loaded.
    SessionUnavailable,
    /// The road to the agent's servers (or to the registry that holds its adapter) is closed or not trusted: no network, a name with no address, a certificate that is not accepted, a proxy.
    Network,
    /// Nothing answered in the time that was given and nothing says why.
    Timeout,
    /// No agent is ready on this computer at all.
    NoAgent,
}

impl Trouble {
    /// Every trouble, in the order the sheet lists them in a test.
    #[cfg(test)]
    pub const ALL: [Trouble; 8] = [
        Trouble::MissingProgram,
        Trouble::SignIn,
        Trouble::Permission,
        Trouble::ComputerOffline,
        Trouble::SessionUnavailable,
        Trouble::Network,
        Trouble::Timeout,
        Trouble::NoAgent,
    ];

    /// What this trouble is called in a sentence and in the report, in the words of the window.
    pub fn name(self) -> &'static str {
        match self {
            Trouble::MissingProgram => tr!("The program is not on this computer"),
            Trouble::SignIn => tr!("Not signed in"),
            Trouble::Permission => tr!("Access is refused"),
            Trouble::ComputerOffline => tr!("The other computer does not answer"),
            Trouble::SessionUnavailable => tr!("The session cannot be opened"),
            Trouble::Network => tr!("The way to its servers is closed"),
            Trouble::Timeout => tr!("Nothing answered in time"),
            Trouble::NoAgent => tr!("No agent is ready"),
        }
    }

    /// Whether another agent could be asked about it from this computer: a computer that is offline is somebody else's, and a missing program is the same wherever the question is asked, but
    /// the help is still of use there. The one trouble that has nobody to ask is the one where no agent is ready, which the offer says by finding no recipient.
    pub fn may_ask_another(self) -> bool {
        !matches!(self, Trouble::NoAgent)
    }
}

/// What a wait is: the start of the agent's program, the opening of a session, the link to a computer or the server, and a turn that is at work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Starting,
    Opening,
    Reconnecting,
    Turn,
}

impl Phase {
    /// From how old this wait is the Thread itself offers ways out of it (`wait_ladder`): the same numbers, so that the help never speaks of a stall before the Thread does.
    pub fn stalled_from(self) -> Duration {
        match self {
            Phase::Starting => DOOR_AT,
            Phase::Opening | Phase::Reconnecting => WAYS_AT,
            Phase::Turn => SILENT_WITHIN,
        }
    }
}

/// A wait, how long it has gone on without a word, and the age from which the Thread itself offers ways out of it (the ladder's own number, or the card's for a turn that is at work).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quiet {
    pub phase: Phase,
    pub for_how_long: Duration,
    pub stalls_at: Duration,
}

impl Quiet {
    /// A wait that the ladder's numbers judge.
    pub fn new(phase: Phase, for_how_long: Duration) -> Quiet {
        Quiet { phase, for_how_long, stalls_at: phase.stalled_from() }
    }

    /// The same wait of an agent whose card says how long it may say nothing at work (`VendorAcpQuirks::silent_within_secs`, kept between the least and the most that the clock allows).
    pub fn within(self, secs: Option<u64>) -> Quiet {
        match (self.phase, secs) {
            (Phase::Turn, Some(secs)) => Quiet { stalls_at: Duration::from_secs(secs).clamp(SILENT_LEAST, SILENT_MOST), ..self },
            _ => self,
        }
    }

    /// Whether the Thread itself would offer ways out by now: only then is a wait a stall.
    pub fn is_stalled(self) -> bool {
        self.for_how_long >= self.stalls_at
    }
}

/// What the window saw. No field holds text that a program or an agent printed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    /// The program behind the Thread is gone or never came up (the band of an ended Thread).
    Ended(Why),
    /// The Thread could not open the session it was to go back to; the cause where the words of the failure had a name for it.
    SessionFailed(Option<Cause>),
    /// A turn failed, and the cause that its words had.
    TurnFailed(Cause),
    /// A wait that has gone on, and the person asked about it.
    Quiet(Quiet),
    /// Nothing is wrong that the window can see: a person asked, and the Thread is up and answering.
    Nothing,
    /// No agent is ready on this computer (the first run's review, a window that has none).
    NoAgent,
}

/// What the help makes of what was seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// A trouble that has a name, and the local steps for it.
    Trouble(Trouble),
    /// The agent is slow and not cut off: nothing is offered, and the line says how long it takes before a wait is called a stall.
    StillWorking { waited: Duration, stalls_at: Duration },
    /// What was seen is not a connection failure (a limit, a refusal of the model, a crash): the Thread's own card is the way, and this help has nothing to add.
    NotThis,
    /// Nothing that the window can see is wrong: a person asked, and the Thread is up and answering.
    Fine,
}

/// The trouble that a cause of a turn's failure names, where the help is about it. `opening` is for the words of a Thread that could not open its session: any cause that is not
/// more exactly one of the others is a session that cannot be opened.
pub fn from_cause(cause: Cause, opening: bool) -> Option<Trouble> {
    Some(match cause {
        Cause::SignedOut | Cause::SigningInFailed | Cause::NoAllowedModel => Trouble::SignIn,
        Cause::NoAccess | Cause::AccountRefused | Cause::Region => Trouble::Permission,
        Cause::NoAddress | Cause::NotVerified | Cause::Lost | Cause::ProxyBlocked | Cause::ProxySignIn => Trouble::Network,
        Cause::TimedOut | Cause::NoAnswer | Cause::DidNotStart => Trouble::Timeout,
        Cause::InUse | Cause::SessionGone | Cause::NotLoaded => Trouble::SessionUnavailable,
        // What an agent that could not open a session said with no name for it is still a session that did not open.
        Cause::Unknown | Cause::Told | Cause::NoReason if opening => Trouble::SessionUnavailable,
        _ => return None,
    })
}

/// The trouble that the way an agent's program ended names.
pub fn from_ended(why: Why) -> Option<Trouble> {
    Some(match why {
        Why::NotInstalled => Trouble::MissingProgram,
        Why::TimedOut => Trouble::Timeout,
        Why::NotReady(Reason::NoProgram) => Trouble::MissingProgram,
        Why::NotReady(Reason::Certificate | Reason::Offline | Reason::ProxyLogin | Reason::Registry | Reason::TooSlow) => Trouble::Network,
        Why::NotReady(Reason::NoRight) => Trouble::Permission,
        // A disk that is full, an install that another start is doing, one that the person stopped and a program that is too old have their own lines in the band.
        Why::NotReady(Reason::DiskFull | Reason::Busy | Reason::Stopped | Reason::OldProgram) => return None,
        // The program ran and is gone (a crash, a kill), or the agent refused a new session in its own words: the band says which, and what mends it is not the connection.
        Why::Stopped | Why::Refused | Why::NotStarted => return None,
    })
}

/// The trouble that a failure that stands on the screen names, with no request: the one that the link on its card or band is shown for. A wait is never one of these, and
/// neither is a Thread that works.
pub fn on_screen(seen: &Seen) -> Option<Trouble> {
    match seen {
        Seen::Ended(why) => from_ended(*why),
        // A session that did not open for a cause of the provider's own (a limit, a refusal) is that cause's card and not this help's; one with no name for its cause is a session that cannot be opened.
        Seen::SessionFailed(cause) => match cause {
            Some(cause) => from_cause(*cause, true),
            None => Some(Trouble::SessionUnavailable),
        },
        Seen::TurnFailed(cause) => from_cause(*cause, false),
        Seen::NoAgent => Some(Trouble::NoAgent),
        Seen::Quiet(_) | Seen::Nothing => None,
    }
}

/// What the help says to a person who asked for it. A failure on the screen is the trouble it names (or not this help's, when it is not about the connection); a wait is a stall only
/// from the age the Thread itself starts to offer ways out (`Phase::stalled_from`), and before that the agent is working: slow is no failure. A wait on another computer's link is that
/// computer not answering, and on this one a time-out.
pub fn on_request(seen: &Seen, on_another_computer: bool) -> Decision {
    match seen {
        Seen::Quiet(quiet) if !quiet.is_stalled() => Decision::StillWorking { waited: quiet.for_how_long, stalls_at: quiet.stalls_at },
        Seen::Quiet(Quiet { phase: Phase::Reconnecting, .. }) if on_another_computer => Decision::Trouble(Trouble::ComputerOffline),
        Seen::Quiet(_) => Decision::Trouble(Trouble::Timeout),
        Seen::Nothing => Decision::Fine,
        other => on_screen(other).map_or(Decision::NotThis, Decision::Trouble),
    }
}

#[cfg(test)]
mod tests;
