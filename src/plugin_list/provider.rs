//! How the window holds its question to a plugin and the plugin's answer, for one list or one section: a plain state machine that is given the time and owns no clock, thread or window.
//!
//! The rules it keeps, each of them pinned in `provider_tests`:
//!
//! - One question at a time. A picture that changes while a question is out waits for the answer, and is asked then.
//! - Never one for each frame. A question is sent only for a picture that is not the one that was last asked (its fingerprint), and not sooner than `GAP` after the last one.
//! - An answer that does not belong to the question that is out (an old one, one that came after the window gave up) is ignored and counts for nothing.
//! - A question that is not answered in `PATIENCE` is a failure, and so is an error and a document that was refused. The list that stood before is not kept: a plugin that failed has no list, and the
//!   window's own is drawn at once (`active` is none), with the words of why for the strip that says it.
//! - After a failure nothing is asked again by itself. A failure stands until a person presses `Try again`, or the plugin is started again (`restarted`), or the choice is made again.
//! - While a question is out and a list stands from before, the list that stands is drawn: the answer replaces it, and nothing flickers between two.

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::document::Doc;
use super::snapshot::Known;

/// The least time between two questions of one list.
pub const GAP: Duration = Duration::from_millis(250);

/// How long a question may stay without an answer. The plugin's own call is held to two seconds and given a grace, so this is a little more than the longest that code may take.
pub const PATIENCE: Duration = Duration::from_secs(4);

/// What went wrong with a list, in the words that the strip says and the kind that the window tells apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub kind: Kind,
    pub why: String,
}

/// What kind of failure it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The code raised an error, or the host refused the call.
    Error,
    /// The code did not answer in time.
    Slow,
    /// The code answered with a document that is not made as the guide says.
    Malformed,
}

/// A document that stands, and the picture it was made for.
#[derive(Clone, Debug)]
pub struct Standing {
    pub doc: Arc<Doc>,
    /// What the plugin was told when it made this document: the Threads that are not in it and were not then are new.
    pub known: Arc<Known>,
}

enum Phase {
    /// Nothing is out. `asked` is the fingerprint of the picture that the list that stands (if one does) was made for.
    Idle,
    /// A question is out: its token, when it was sent and the picture it carries.
    Out { token: u64, since: Instant, known: Arc<Known> },
    Failed(Fault),
}

/// What the window does next, when it has looked at the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Nothing.
    Nothing,
    /// Send the question now: the window gives it a token of its own (`sent`), which is unique in the window so that an answer finds its list.
    Ask,
    /// Look again at this time: a question is due and the gap has not passed, or a question that is out is to be given up.
    Later(Instant),
}

/// One list or one section, as the window keeps it.
pub struct Provider {
    phase: Phase,
    standing: Option<Standing>,
    /// The fingerprint of the picture of the question that was last sent.
    asked: Option<u64>,
    sent: Option<Instant>,
}

impl Default for Provider {
    fn default() -> Provider {
        Provider::new()
    }
}

impl Provider {
    pub fn new() -> Provider {
        Provider { phase: Phase::Idle, standing: None, asked: None, sent: None }
    }

    /// What the window should do now that the picture has this fingerprint: ask, wait, or nothing.
    pub fn next(&self, fingerprint: u64, now: Instant) -> Next {
        match &self.phase {
            Phase::Failed(_) => Next::Nothing,
            Phase::Out { since, .. } => Next::Later(*since + PATIENCE),
            Phase::Idle => {
                if self.asked == Some(fingerprint) {
                    return Next::Nothing;
                }
                match self.sent {
                    Some(sent) if now.saturating_duration_since(sent) < GAP => Next::Later(sent + GAP),
                    _ => Next::Ask,
                }
            }
        }
    }

    /// The question with `token` was sent for a picture that has `fingerprint` and tells `known`.
    pub fn sent(&mut self, token: u64, fingerprint: u64, known: Known, now: Instant) {
        self.asked = Some(fingerprint);
        self.sent = Some(now);
        self.phase = Phase::Out { token, since: now, known: Arc::new(known) };
    }

    /// The window gave up on the question that is out when `now` is past its patience. Whether it did.
    pub fn expire(&mut self, now: Instant) -> bool {
        if matches!(&self.phase, Phase::Out { since, .. } if now.saturating_duration_since(*since) >= PATIENCE) {
            self.fail(Kind::Slow, "it did not answer in time".to_string());
            return true;
        }
        false
    }

    /// The answer to the question with `token` came: a document, or the words of why there is none. An answer that is not to the question that is out is ignored; whether this one was it.
    pub fn answered(&mut self, token: u64, answer: Result<Doc, Fault>) -> bool {
        let Phase::Out { token: out, known, .. } = &self.phase else { return false };
        if *out != token {
            return false;
        }
        match answer {
            Ok(doc) => {
                self.standing = Some(Standing { doc: Arc::new(doc), known: known.clone() });
                self.phase = Phase::Idle;
            }
            Err(fault) => self.fail(fault.kind, fault.why),
        }
        true
    }

    fn fail(&mut self, kind: Kind, why: String) {
        // A plugin that failed has no list: the window's own is drawn at once, and the one that stood is not brought back by a later answer.
        self.standing = None;
        self.phase = Phase::Failed(Fault { kind, why });
    }

    /// The list to draw: the one that stands, and none after a failure or before the first answer.
    pub fn active(&self) -> Option<&Standing> {
        self.standing.as_ref()
    }

    /// Why the list is not drawn, while it failed.
    pub fn fault(&self) -> Option<&Fault> {
        match &self.phase {
            Phase::Failed(fault) => Some(fault),
            _ => None,
        }
    }

    /// Whether a question is out.
    pub fn is_out(&self) -> bool {
        matches!(&self.phase, Phase::Out { .. })
    }

    /// What the question with `token` told the plugin, while it is the one that is out: the document that answers it is held to it.
    pub fn known_of(&self, token: u64) -> Option<Arc<Known>> {
        match &self.phase {
            Phase::Out { token: out, known, .. } if *out == token => Some(known.clone()),
            _ => None,
        }
    }

    /// The token of the question that is out.
    pub fn out(&self) -> Option<u64> {
        match &self.phase {
            Phase::Out { token, .. } => Some(*token),
            _ => None,
        }
    }

    /// The question could not even be sent (the plugin is not code that runs here): a failure with `why`, as any other.
    pub fn refused(&mut self, why: String) {
        self.fail(Kind::Error, why);
    }

    /// A person pressed `Try again`: the failure is forgotten and the picture is asked of the plugin as it is.
    pub fn retry(&mut self) {
        if matches!(&self.phase, Phase::Failed(_)) {
            self.phase = Phase::Idle;
            self.asked = None;
            self.sent = None;
        }
    }

    /// The plugin was started again (it failed and the breaker started it, or a person turned it off and on): what it failed at is no reason to stay away, and what stood is not trusted for the new code.
    pub fn restarted(&mut self) {
        self.standing = None;
        self.phase = Phase::Idle;
        self.asked = None;
        self.sent = None;
    }
}
