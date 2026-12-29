//! Whether the voice call of an agent itself (a native call: the agent listens and speaks, on the Thread the person is in, and what it costs is taken from the person's own plan) may be
//! offered, decided from what was SHOWN and never from what was guessed.
//!
//! Three agents have something that is called a live or a voice call, and each stands somewhere else. Codex has a realtime session on its server that a client of a Thread can start; its
//! protocol is public but experimental, its audio is carried by a component that only the vendor publishes (and no word that was read says that it is supported for other clients), and no word says that a
//! client other than the vendor's own app may place the call, or what a minute costs when it does. omp has `live_start` and its sisters on its RPC; its transport tells the vendor's server that
//! it is another program (`Codex Desktop`), so a call placed through it is a call made under another name. Claude Code has nothing that a client may place: its adapter takes no audio, and the
//! `/voice` of the program is words dictated into the prompt.
//!
//! So the question is a table and not a feeling. A `Record` says, for an agent, what stops its surface for good (`Refusal`) and what has been shown of the six things that must all be shown, for
//! the system the person is on, before a control may promise a call (`Need`). Nothing is shown today, so no control promises a call: the three agents are `Unsupported` in the view of a session
//! (`session_actions`), as they were, and the rest are `Unknown`. A showing is an entry of `Shown` with a place where it can be found again; a mark with no place is not one, and no simulation, stand-in
//! or test of ours is a kind of showing there is (`codex_bridge::live` builds a call against a synthetic server so that its failures are known, and that proves feasibility at the level of the protocol
//! and nothing about a microphone, a speaker, a subscription or a bill).
//!
//! A version of an adapter that Cursio moves to is read again before it is believed: `fixtures/native_call.json` holds what was read at the version that the card pins, and a test says which
//! card moved without it.

use super::VendorId;

/// The six things that stand between an agent's call and a control that promises it. Each is shown for a system (`std::env::consts::OS`); a thing that nobody has shown is a gap, and never a yes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// The vendor says, in print, that a client other than its own app may use this surface with the person's own sign-in, under that client's own name.
    Entitlement,
    /// The vendor says, in print, what a minute of the call costs and out of which budget it is taken, and no path falls back to an API key that bills by the token.
    Spend,
    /// The versions of the agent that went through the whole call. A version that is not among them is not covered.
    Compatibility,
    /// A component that carries the audio of the call on this system is published and supported by the vendor and installed by the person; nothing of the vendor's is kept in this repository.
    Media,
    /// A call was held on this system with a real microphone and a real speaker.
    Device,
    /// A call was held on a real signed-in account, and what it cost was read from the vendor's own page afterwards.
    Account,
}

impl Need {
    /// All six, in the order that a person would have to show them.
    pub const ALL: [Need; 6] = [Need::Entitlement, Need::Spend, Need::Compatibility, Need::Media, Need::Device, Need::Account];

    /// What is missing, in the words that a person who must find it would need.
    #[cfg(any(test, test_support))]
    pub fn words(self) -> &'static str {
        match self {
            Need::Entitlement => "a printed statement of the vendor that a client other than its own app may place the call with the person's own sign-in, under its own name",
            Need::Spend => "a printed statement of what a minute of the call costs and from which budget it is taken, with no path that falls back to an API key",
            Need::Compatibility => "the versions of the agent that went through a whole call on this system",
            Need::Media => "a component, published and supported by the vendor, that carries the audio of the call on this system",
            Need::Device => "a call held on this system with a real microphone and a real speaker",
            Need::Account => "a call held on a real signed-in account, with its cost read from the vendor's own page afterwards",
        }
    }
}

/// What stops the surface of an agent for good, whatever is shown of the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The only call the agent has speaks to the vendor's server under the name of another program, so to place it is to take part in that.
    PresentsAsAnotherClient,
    /// There is no call that a client of ours may place: the adapter takes no audio, and the agent's own voice is dictation.
    NoPublicSurface,
}

/// One thing that was shown: on which system, by what, and for which versions where versions are the point.
pub struct Shown {
    pub need: Need,
    /// The system it was shown on (`std::env::consts::OS`). Only a statement in print (`Need::Entitlement`, `Need::Spend`) may name none, and then it holds on all of them: a run, a component, a
    /// microphone or an account is one on one system, and counts for no other.
    pub os: Option<&'static str>,
    /// The versions of the agent that it covers (a `Need::Compatibility` covers none without them).
    pub versions: &'static [&'static str],
    /// Where it can be found again: a page, or the file of a recorded run. A mark with no place is not a showing.
    pub source: &'static str,
}

/// What is known of the call of one agent.
pub struct Record {
    pub agent: VendorId,
    /// What stops the surface, or none where it may be ours to use once the six are shown.
    pub refusal: Option<Refusal>,
    pub shown: &'static [Shown],
}

impl Record {
    /// Whether `need` was shown for `os`: by an entry of that need that is for this system (or, for a statement in print, for all of them), that has a place where it can be found, and, for a
    /// compatibility, that names a version.
    fn shows(&self, need: Need, os: &str) -> bool {
        self.shown.iter().any(|shown| {
            let on_this_system = match shown.os {
                Some(on) => on == os,
                None => matches!(need, Need::Entitlement | Need::Spend),
            };
            shown.need == need && on_this_system && !shown.source.trim().is_empty() && (need != Need::Compatibility || !shown.versions.is_empty())
        })
    }

    /// Whether the call may be offered on `os`: nothing stops the surface for good, and all six things are shown for this system.
    pub fn allows(&self, os: &str) -> bool {
        self.refusal.is_none() && Need::ALL.iter().all(|&need| self.shows(need, os))
    }

    /// What is still to be shown on `os` (all six where nothing is; none where the call is allowed).
    #[cfg(any(test, test_support))]
    pub fn missing(&self, os: &str) -> Vec<Need> {
        Need::ALL.into_iter().filter(|&need| !self.shows(need, os)).collect()
    }

    /// The versions of the agent that were run through a whole call on `os`.
    #[cfg(any(test, test_support))]
    pub fn versions(&self, os: &str) -> Vec<&'static str> {
        let covers = |shown: &&Shown| shown.need == Need::Compatibility && shown.os == Some(os) && !shown.source.trim().is_empty();
        self.shown.iter().filter(covers).flat_map(|shown| shown.versions.iter().copied()).collect()
    }
}

/// What was read of the three agents that were looked at (the facts, with the versions they were read at, are in `fixtures/native_call.json`). Nothing is shown for any of them.
const RECORDS: [Record; 3] = [
    // Codex: the realtime protocol of its server is public and experimental; the component that carries the audio is the vendor's alone, and no word that was read says that it is supported for other clients; no print says
    // that another client may place the call or what it costs; no call was run against the vendor's server from here, so no version is covered.
    Record { agent: VendorId::Codex, refusal: None, shown: &[] },
    // omp: `live_start` and the others are on its RPC, and its transport names itself `Codex Desktop` to the vendor's server.
    Record { agent: VendorId::Omp, refusal: Some(Refusal::PresentsAsAnotherClient), shown: &[] },
    // Claude Code: the adapter advertises no audio and its program's voice is dictation; the call of the vendor's own apps has no interface for a client.
    Record { agent: VendorId::Claude, refusal: Some(Refusal::NoPublicSurface), shown: &[] },
];

/// The record of an agent, where one was made.
pub fn record_of(agent: VendorId) -> Option<&'static Record> {
    RECORDS.iter().find(|record| record.agent == agent)
}

/// Whether the native call of `agent` may be offered on `os`: `None` where nothing was looked at (nothing is known, and an unknown call is no call), `Some(false)` where it was and the call is
/// not allowed, `Some(true)` only where nothing stops it and all six things are shown for this system.
pub fn allowed(agent: VendorId, os: &str) -> Option<bool> {
    record_of(agent).map(|record| record.allows(os))
}

#[cfg(test)]
mod tests;
