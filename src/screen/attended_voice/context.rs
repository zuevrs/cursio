//! What the host knows, which is trusted, and what was said, which is not: the two kinds of fact that the adapter's decisions are made from, as plain values.
//!
//! Nothing here reads a request or writes one (`wire`) and nothing decides (`decide`). The words of the boundary are in one place, so that a word of the request and the
//! word that answers it cannot drift apart.

use serde_json::Value;

/// What the adapter may ask the controller for: to look, to point, to go on and to stop. A word never works a window, so there is no `act` among them, and it never holds one
/// back on its own request either: the controller holds a lease back for words that are for the agent, and that is how a person who speaks over the agent holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    Preview,
    Show,
    Stop,
    Resume,
}

impl Op {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Op::Preview => "preview",
            Op::Show => "show",
            Op::Stop => "stop",
            Op::Resume => "resume",
        }
    }
}

/// How much of the screen is lent. A display is for looking at, and nothing that points or works is ever asked of one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scope {
    Window,
    Display,
}

impl Scope {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Scope::Window => "window",
            Scope::Display => "display",
        }
    }

    pub(crate) fn parse(word: &str) -> Option<Scope> {
        [Scope::Window, Scope::Display].into_iter().find(|scope| scope.word() == word)
    }
}

/// What the person's yes allows in the window it is for: to look and point, or to work it as well.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Authority {
    View,
    Do,
}

impl Authority {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Authority::View => "view",
            Authority::Do => "do",
        }
    }

    pub(crate) fn parse(word: &str) -> Option<Authority> {
        [Authority::View, Authority::Do].into_iter().find(|authority| authority.word() == word)
    }
}

/// Whose words these are: the person's own, at the microphone or at the keyboard of this computer. Never an agent's, a bot's or a page's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    Voice,
    Typed,
}

impl Source {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Source::Voice => "voice",
            Source::Typed => "typed",
        }
    }

    pub(crate) fn parse(word: &str) -> Option<Source> {
        [Source::Voice, Source::Typed].into_iter().find(|source| source.word() == word)
    }
}

/// Words that may still change (a partial of the recognizer), or the last of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Partial,
    Final,
}

impl Kind {
    pub(crate) fn parse(word: &str) -> Option<Kind> {
        match word {
            "partial" => Some(Kind::Partial),
            "final" => Some(Kind::Final),
            _ => None,
        }
    }
}

/// What the controller says it holds for the Thread: the facts of the lease, as the boundary names them. The words never say them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Lease {
    pub id: String,
    pub window: String,
    pub generation: String,
    /// The last observation that was handed out: a pointing carries this one or is stale.
    pub frame: Option<String>,
    pub scope: Scope,
    pub authority: Authority,
    pub paused: bool,
}

/// What the screen is doing for the Thread, told from the lease and from nothing a person said: a word cannot talk a screen into a state it is not in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    /// Nothing is lent to this Thread: no word is for the screen.
    Off,
    /// A window or a display is lent for looking and pointing.
    Viewing,
    /// A window is lent for work too, and the agent may be working it.
    Acting,
    /// Held back: it goes on only when the person says so.
    Paused,
}

/// The last look at the window that the host has: the frame it was and the tree it showed. The names in a tree are the window's own, which anyone may have written;
/// they are only compared with, and never said or sent on.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Seen {
    pub frame: String,
    pub tree: Value,
}

/// A step that the agent proposed and the person has not yet said yes to: what it is, in the words of the boundary, and whether the person has been shown it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pending {
    /// The element as the agent named it: only the keys of a selector, and no place on the screen.
    pub selector: Value,
    /// What would be done to it, by its kind alone: what is typed is never kept here.
    pub kind: &'static str,
    /// The element has been pointed at, and the person has seen which it is.
    pub previewed: bool,
}

/// The facts of the host that the words are decided against.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Context {
    /// The Thread the words were said in, as the host knows it.
    pub thread: String,
    /// The host's clock in milliseconds, for telling words that were held up too long from fresh ones.
    pub now_ms: u64,
    /// The lease of this Thread, when it has one that is not over.
    pub lease: Option<Lease>,
    /// The opening of the microphone that the host listens to now, and the place of the newest partial it has had from it. Words of another capture, or older, are stale.
    pub capture: String,
    pub latest: u32,
    pub seen: Option<Seen>,
    /// Whether the agent is working the window right now, when the host knows it. Unknown is taken as working: a person who speaks over the agent holds it back.
    pub working: Option<bool>,
    /// Whether the Thread has kept steps that can be repeated, when the host knows it. Unknown is taken as yes, and the agent says so if there are none.
    pub can_replay: Option<bool>,
    pub pending: Option<Pending>,
}

impl Context {
    /// A Thread with nothing lent and nothing seen, at a time.
    pub(crate) fn new(thread: &str, now_ms: u64) -> Context {
        Context {
            thread: thread.to_string(),
            now_ms,
            lease: None,
            capture: String::new(),
            latest: 0,
            seen: None,
            working: None,
            can_replay: None,
            pending: None,
        }
    }

    pub(crate) fn state(&self) -> State {
        match &self.lease {
            None => State::Off,
            Some(lease) if lease.paused => State::Paused,
            Some(lease) if lease.authority == Authority::Do => State::Acting,
            Some(_) => State::Viewing,
        }
    }
}

/// What was said, as the recognizer or the keyboard gave it. Nothing of it is believed but the letters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Said {
    pub kind: Kind,
    pub source: Source,
    pub text: String,
    /// The opening of the microphone the words come from; empty for typed words.
    pub capture: String,
    /// The place of a partial among those of its capture, counted from 1; 0 where it is not known.
    pub seq: u32,
    /// When they were heard, on the host's clock in milliseconds.
    pub at_ms: Option<u64>,
}

impl Said {
    /// Words of the recognizer that may still change.
    pub(crate) fn partial(capture: &str, seq: u32, text: &str) -> Said {
        Said { kind: Kind::Partial, source: Source::Voice, text: text.to_string(), capture: capture.to_string(), seq, at_ms: None }
    }

    /// The recognizer's last words of a talk.
    pub(crate) fn heard(capture: &str, text: &str) -> Said {
        Said { kind: Kind::Final, source: Source::Voice, text: text.to_string(), capture: capture.to_string(), seq: 0, at_ms: None }
    }

    /// Words typed where the microphone would have been: the same words, the same rules, no capture to be stale against.
    pub(crate) fn typed(text: &str) -> Said {
        Said { kind: Kind::Final, source: Source::Typed, text: text.to_string(), capture: String::new(), seq: 0, at_ms: None }
    }
}
