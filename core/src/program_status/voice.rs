//! What the rail is told of a pane's records, and when: how a report of a program becomes a word of the hooks' own door, under the rules of
//! order, of echo and of pace. Pure. It holds the records and the gaps of one pane, takes the time and how the rail stands as arguments, and
//! says what is to be told; the server does the telling (`server_program_status.rs`), so every rule here is tried with times that a test makes up.
//!
//! The one rule against the hooks: the newest word for the pane wins, and the newest is the one that is applied last. A hook is a process of its
//! own that talks to the server over its socket and a report is read out of the pane's output, but both come to the one door (`apply_told`) under
//! the pane's lock, so the order in which they are applied is the order the rail has them in, and nothing here compares clocks across the two.
//! The one thing added to it is the echo: a report that says what a hook said a moment ago, for a state that wants a look, adds no word.

use super::pace::Paces;
use super::{Event, Kind, Look, Records, State};
use std::time::{Duration, Instant};

/// How long a word of a hook is taken for the report's as well when they say the same: a hook and a report that tell one change come within a
/// moment of each other, and the hook is a process of its own and may be the later (it has to start, read its file and talk to the server).
pub const ECHO: Duration = Duration::from_secs(3);

/// What the rail says of a program that asks for a login and gave no words of its own. It is the word the window already has for it; the line it
/// ends up in reads `Needs you: Sign in`.
pub const AUTH_WORDS: &str = "Sign in";

/// How an agent stands, as the rail has it: what a word comes to once the details are put aside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gist {
    /// Nothing in particular: ready.
    Nothing,
    Working,
    Waiting,
    Done,
    Error,
}

/// What the rail is told, in the terms of the door that the hooks use (`Said`), but with no more than a report can say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Told {
    /// It is no longer anything in particular: what a hook calls ready.
    Nothing,
    Working { words: Option<String> },
    /// It waits for the person: `approval` is a permission, which the rail words as `Needs approval` and not as `Needs you`.
    Waiting { approval: bool, words: Option<String> },
    Done { words: Option<String> },
    Error { words: Option<String> },
}

impl Told {
    pub fn gist(&self) -> Gist {
        match self {
            Told::Nothing => Gist::Nothing,
            Told::Working { .. } => Gist::Working,
            Told::Waiting { .. } => Gist::Waiting,
            Told::Done { .. } => Gist::Done,
            Told::Error { .. } => Gist::Error,
        }
    }

    /// Whether the person is to be told: a notice and a mark on the tab follow it. Working and ready never are.
    pub fn wants_a_look(&self) -> bool {
        matches!(self.gist(), Gist::Waiting | Gist::Done | Gist::Error)
    }
}

/// What a look says to the rail. No look (no root record) says nothing in particular.
pub fn told_of(look: Option<&Look>) -> Told {
    let Some(look) = look else {
        return Told::Nothing;
    };
    let words = look.words.clone();
    match look.state {
        State::Idle | State::Clear => Told::Nothing,
        State::Working => Told::Working { words },
        State::Blocked => match look.kind {
            Some(Kind::Permission) => Told::Waiting { approval: true, words: words.map(|words| without_lead(words, "approve ")) },
            Some(Kind::Auth) => Told::Waiting { approval: false, words: words.or_else(|| Some(AUTH_WORDS.to_string())) },
            Some(Kind::Question) | None => Told::Waiting { approval: false, words: words.map(|words| without_lead(words, "answer: ")) },
        },
        State::Done => Told::Done { words },
        State::Error => Told::Error { words },
    }
}

/// The words of a program with the word that only says what kind of ask it is taken off the front (Claude Code writes `approve Bash: ls` and
/// `answer: Which branch?`): the window's line already says `Needs approval` or `Needs you`, and what follows is what is asked. What is left
/// is never empty: a text that is only that word stays as it is.
fn without_lead(words: String, lead: &str) -> String {
    match words.get(..lead.len()) {
        Some(head) if head.eq_ignore_ascii_case(lead) && words.len() > lead.len() => words[lead.len()..].trim_start().to_string(),
        _ => words,
    }
}

/// Whose word the rail has now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// An agent's hook.
    Hook,
    /// A report of the protocol (this module's own).
    Report,
    /// Anything else: a report of OSC 777, the screen, a helper's, or none.
    Other,
}

/// How the rail stands at the time of a word: what it says, whose word it is and how long ago it was told.
#[derive(Clone, Copy, Debug)]
pub struct Rail {
    pub gist: Gist,
    pub source: Source,
    pub ago: Duration,
}

/// Whether a word is no news: it says what a hook said a moment ago, for a state that wants a look. A hook has more to say than a report
/// (the session, the question in the agent's words) and is never held back by this; a report that comes after it adds nothing.
pub fn is_echo(word: Gist, rail: Rail) -> bool {
    rail.source == Source::Hook && rail.ago < ECHO && rail.gist == word && matches!(word, Gist::Waiting | Gist::Done | Gist::Error)
}

/// The reports of one pane's program as they stand, and what the rail was last told of them.
#[derive(Default)]
pub struct Voice {
    records: Records,
    told: Option<Look>,
    /// The word that was last told to the rail, and when: a hook that says the same a moment later is the same change told twice.
    said: Option<(Gist, Instant)>,
    paces: Paces,
    pending: bool,
    /// What time it is, for a test.
    #[cfg(test)]
    pub clock: Option<Instant>,
}

impl Voice {
    /// An event of the pane's life: a report, a prompt, a reset (`osc`) or the end of the process.
    pub fn hear(&mut self, event: Event) {
        self.records.apply(event);
    }

    /// The watcher found the shell in front again and let go of what the rail said (`watch_panes`): the records go with it, or a word that was
    /// let go of would come back with the next report that touches the records.
    pub fn forget(&mut self) {
        // The gaps stay: what a program does with them is not for the shell's coming back to undo.
        #[cfg(test)]
        let clock = self.clock;
        *self = Voice { paces: self.paces, ..Voice::default() };
        #[cfg(test)]
        {
            self.clock = clock;
        }
    }

    /// What time it is for the gaps and for how long ago the rail was told.
    pub fn now(&self) -> Instant {
        #[cfg(test)]
        if let Some(at) = self.clock {
            return at;
        }
        Instant::now()
    }

    /// Whether a word is held back by a gap, to be told when the gap is over.
    pub fn is_pending(&self) -> bool {
        self.pending
    }

    /// What is to be told to the rail at `now`, when the records say something other than what it was last told, and the gaps allow it. The
    /// caller tells it, whole, at once.
    ///
    /// - No change: nothing. A word that came and went inside a gap is never told.
    /// - The records are gone (the program ended): the rail's word is taken away only if the rail has a word of a report, for a hook's word is
    ///   newer than that or is not ours to take.
    /// - A word that is an echo of a hook's: marked as told, and not told.
    /// - A gap that is not over: held, and the newest word is told when it is (it is read from the records again each time).
    pub fn due(&mut self, now: Instant, rail: Rail) -> Option<Told> {
        let look = self.records.look();
        if look == self.told {
            self.pending = false;
            return None;
        }
        if look.is_none() {
            self.told = None;
            self.pending = false;
            return (rail.source == Source::Report && rail.gist != Gist::Nothing).then_some(Told::Nothing);
        }
        let word = told_of(look.as_ref());
        // Ready says that work and a wait are over. It leaves an end that nobody has seen yet to be seen (a Done or an Error is taken off by the next
        // work, by the shell coming back or by a `clear`, as a hook's is), and it has nothing to take off a rail that says nothing.
        let ready_over_an_end = word == Told::Nothing && matches!(rail.gist, Gist::Nothing | Gist::Done | Gist::Error);
        if is_echo(word.gist(), rail) || ready_over_an_end {
            self.told = look;
            self.pending = false;
            return None;
        }
        let wants = word.wants_a_look();
        if !self.paces.allow(now, wants) {
            self.pending = true;
            return None;
        }
        self.paces.told(now, wants);
        self.told = look;
        self.said = Some((word.gist(), now));
        self.pending = false;
        Some(word)
    }

    /// Whether the word last told to the rail said `gist` within `ECHO` before `now`: a hook that says it too is the same change told twice
    /// (`apply_said` makes it one word, and so one notice).
    pub fn said(&self, gist: Gist, now: Instant) -> bool {
        self.said.is_some_and(|(told, at)| told == gist && now.saturating_duration_since(at) < ECHO)
    }
}
