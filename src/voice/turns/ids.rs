//! Who a conversation is with, and the numbers that tell one thing of it from another.

use std::sync::atomic::{AtomicU64, Ordering};

/// One conversation, from its start to its end. The number is the process's own and is never used twice, so that a callback of a conversation that
/// is over can never be taken for one of the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Call(pub u64);

impl Call {
    /// The next number: never 0, never given twice.
    pub fn next() -> Call {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Call(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

macro_rules! numbered {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name {
            call: Call,
            n: u32,
        }

        impl $name {
            pub(super) fn new(call: Call, n: u32) -> Self {
                Self { call, n }
            }

            /// The conversation it belongs to.
            pub fn call(self) -> Call {
                self.call
            }

            /// Its place among those of the conversation, counted from 1.
            pub fn number(self) -> u32 {
                self.n
            }
        }
    };
}

numbered! {
    /// One opening of the microphone. What the recognizer says is stamped with it, and what is stamped with another is let go.
    CaptureId
}
numbered! {
    /// One thing said aloud.
    SpeechId
}

impl SpeechId {
    /// The `n`th thing said in a reading of one reply aloud (`voice::reader`), which is no conversation: the reading takes a number of the same series as a
    /// conversation does, so that a late word about what it said is never taken for one of another reading's, or of a conversation's.
    pub(crate) fn in_reading(reading: Call, n: u32) -> SpeechId {
        SpeechId::new(reading, n)
    }
}
numbered! {
    /// One message of the person that the conversation hands to the Thread, and the reply that is waited for. Never used again, not even for a
    /// second try at the same words.
    TurnId
}

/// Reply profiles for a spoken conversation. Desktop adapters share the Thread event stream.
/// The Thread owns the displayed vendor, account and session generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Agent {
    Omp,
    Codex,
    Claude,
}

impl Agent {
    /// The agent for a vendor's key (`VendorSpec::key`) or one of the other names it goes by.
    pub fn from_key(key: &str) -> Option<Agent> {
        use crate::vendors::VendorId;
        let vendor = match key.trim().to_ascii_lowercase().as_str() {
            "oh-my-pi" => VendorId::Omp,
            "claude-code" => VendorId::Claude,
            key => crate::vendors::by_key(key)?,
        };
        Some(match vendor {
            VendorId::Codex => Agent::Codex,
            VendorId::Claude => Agent::Claude,
            // The common text path uses the same normalized events as omp. Only
            // an actual Codex Thread may enter the native Codex call path.
            _ => Agent::Omp,
        })
    }

    /// The canonical key of this reply profile.
    pub fn key(self) -> &'static str {
        match self {
            Agent::Omp => "omp",
            Agent::Codex => "codex",
            Agent::Claude => "claude",
        }
    }
}

/// What a conversation is tied to. It is taken once, at the start, and never moved: when the Thread in front, the agent, the account or the session
/// of the agent is another one, the conversation pauses and never carries its recording or its words over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding<A = Agent> {
    /// The Thread (its pane). Only its own number matters here.
    pub thread: u64,
    /// The computer the agent runs on; empty for this one.
    pub host: String,
    pub agent: A,
    /// The account the agent is signed in with; empty where there is none to tell apart.
    pub account: String,
    /// Changes whenever the agent's session is begun again: a switch of agent, a new login, a restart, a resume from the history.
    pub generation: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_are_never_given_twice() {
        let first = Call::next();
        let second = Call::next();
        assert_ne!(first, second);
        assert_ne!(first.0, 0);
    }

    #[test]
    fn a_number_remembers_its_conversation() {
        let id = CaptureId::new(Call(7), 3);
        assert_eq!(id.call(), Call(7));
        assert_eq!(id.number(), 3);
        assert_ne!(id, CaptureId::new(Call(8), 3), "the same place of another conversation is another capture");
    }

    // Conversations now accept every registered desktop adapter, including Gemini.
    #[test]
    fn all_desktop_agents_can_use_text_conversations() {
        for vendor in crate::vendors::VendorId::ALL {
            let key = vendor.spec().key;
            let profile = Agent::from_key(key).expect(key);
            assert_eq!(profile == Agent::Codex, vendor == crate::vendors::VendorId::Codex, "{key}");
        }
        for key in ["gemini", "cursor", "opencode", "droid", "pi"] {
            assert!(Agent::from_key(key).is_some(), "{key}");
        }
    }

    #[test]
    fn reply_profiles_keep_their_keys_and_aliases() {
        assert_eq!(Agent::from_key("claude"), Some(Agent::Claude));
        assert_eq!(Agent::from_key("Claude-Code"), Some(Agent::Claude));
        assert_eq!(Agent::from_key("codex"), Some(Agent::Codex));
        assert_eq!(Agent::from_key("omp"), Some(Agent::Omp));
        assert_eq!(Agent::from_key("oh-my-pi"), Some(Agent::Omp));
        assert_eq!(Agent::from_key("unknown-voice-vendor"), None);
        for agent in [Agent::Omp, Agent::Codex, Agent::Claude] {
            assert_eq!(Agent::from_key(agent.key()), Some(agent));
        }
    }
}

#[cfg(target_os = "macos")]
impl TurnId {
    pub(crate) fn for_direct(call: Call, index: u32) -> Self {
        Self::new(call, index)
    }
}
