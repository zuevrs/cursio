//! Who a view is about.
//!
//! A capability is a fact about ONE session of ONE agent on ONE computer, in one folder, under one account, in one start of its program. A switch of agent in a Thread, a restart, a
//! sign-in as another account, a session that is begun or gone back to, a computer that is reached again: each makes another target, and what was known of the one before is not known of
//! the new one until the new one says it. `Target` names all six, so that whoever acts on a view later can see that it is still the view of what is in front.

/// The six things that tell one session from another. The account is the NAME of its folder and never anything inside it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Target {
    /// The computer the agent runs on; empty for this one.
    pub host: String,
    /// The folder the Thread works in: another folder is another project, and an agent may file its sessions by it.
    pub project: String,
    /// The key of the agent's card, empty where no card names the program.
    pub agent: String,
    /// The account the agent runs on, as the run began with it; empty where there is none to tell apart.
    pub account: String,
    /// The agent's own name for the session, once it has said.
    pub session: Option<String>,
    /// Changes whenever the agent's session is begun again (`Target::generation_of`).
    pub generation: u64,
}

impl Target {
    /// What changes whenever the agent's session of a Thread is begun again: the program that ran it ended (a restart, a sign-in, a switch of agent, a resume from the history) or the session
    /// is another. A spoken conversation names a start by this number too (`voice::call::generation_of` asks here), so that the two never name one start differently.
    pub fn generation_of(restarts: u32, session: Option<&str>) -> u64 {
        // FNV-1a over the session's name: the number only has to differ when the name does, and be the same for the same name in every run of the window.
        let mut hash: u32 = 0x811c_9dc5;
        for byte in session.unwrap_or_default().bytes() {
            hash ^= u32::from(byte);
            hash = hash.wrapping_mul(0x0100_0193);
        }
        (u64::from(restarts) << 32) | u64::from(hash)
    }
}
