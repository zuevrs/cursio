//! What an agent says of a SIDE: a question asked beside a Thread, in a copy of its session that only reads (`build48_side_thread`, research14
//! idea t02; the code is `chat_ui/side/`). The facts of one agent are in its card, as every fact of one agent is (`VendorSpec::side`, the last
//! slice): the one mode of the agent in which it changes nothing, what is known of a fork of a session that is at work, and whether the agent answers a side
//! question itself over the program that holds the Thread (omp's `btw`), which makes no fork at all.
//!
//! An agent with no such mode has no side. It is not given a weaker way: a side that could edit would change files behind the back of the Thread
//! it was asked beside, which is the one thing a side must never do. The mode is read from what the agent itself says in a session start
//! (`chat_options.rs`, `fixtures`: each agent's own words for its modes), never from memory, and the card says where, so that the next reader
//! can look.

/// How an agent keeps a side to reading once its read-only mode is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// In that mode the agent has no tool that changes anything, in its own words: the mode is the guard.
    Refuses,
    /// In that mode the agent still ASKS before it changes anything or runs a command. The guard is the refusal of every ask, which the side
    /// gives for each agent whatever the mode (`chat_ui/side`, `Input::Answer` with no choice); the mode alone would not hold it.
    AsksFirst,
}

/// The way that one agent reads only, and what is known of its fork.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SideWay {
    /// The id of the setting that holds the mode (`Setting::id` in the Thread's log): `mode` for every agent but Droid, whose session start names its modes as the option `autonomy_level`
    /// (category `mode`), the only id its settings hold.
    pub setting: &'static str,
    /// The value of that setting in which the agent only reads.
    pub value: &'static str,
    pub held: Held,
    /// The agent's own words for that value, as its session start says them.
    pub words: &'static str,
    /// Where those words were read: the fixture of `chat_options.rs` that holds the agent's session start.
    pub source: &'static str,
    /// What a side asked of a session that is AT WORK holds, said from code or not said: it begins `seen:` or `not seen:`, and a `seen:` line names the
    /// file it was seen in (a file of Cursio's own, or of the agent's source that was read). Cursio asks every agent to fork the whole session by its id and names no
    /// entry (`acp/engine/session.rs`, `session/fork`), so the answer for a turn that has not ended is the agent's own; an agent that answers a side question itself
    /// (`answers_itself`) is read in its own code.
    pub at_work: &'static str,
    /// Something a person should know of this agent's side that the mode's words do not say, or none.
    pub caveat: Option<&'static str>,
    /// Words of the agent's own that the line of a side adds, where reading only is held by what the agent is started WITHOUT and not by a mode of
    /// its own (`chat_ui/side/line.rs`). omp over its own protocol has no mode that only reads, and is started with no tools and no extensions;
    /// the window then tells the engine that the mode is there (`OmpRpcBridge::config_options`), and only a start that has both words is told so. pi's is a flag with its value: the allowlist of the tools
    /// that look (`--tools read,grep,find,ls`), which takes the place of a list of the Thread's own, and is told the same way (`PiRpcBridge::config_options`).
    /// Empty for every agent whose mode is the guard.
    pub flags: &'static [&'static str],
    /// Whether the agent answers a question asked beside its Thread ITSELF, over the program that holds the Thread (omp's `btw`, which keeps its own topics): no fork of the
    /// session is made, no second program is started and no copy of the session's file is needed (`chat_ui/side/offer.rs`, `Way::Own`; its card is `chat_ui/btw_panel`). The facts
    /// above are then those of a program that Cursio starts in the agent's place, which only the review of a change still does (`chat_ui/reviewer`).
    pub answers_itself: bool,
    /// Whether a side of this agent may run in a NEW session of its own that is seeded with a brief of the Thread, where the agent does not say that it can fork a session
    /// (`Event::Forkable`): the unified Cursor Agent's `sessionCapabilities` are `list`, `resume` and `close`, and `/fork` of its Thread is a new tab seeded with a brief for the same
    /// reason. The side is then held to reading by the same mode as a fork's, and what it knows of the Thread is that brief, taken when it opened (`chat_ui/side/offer.rs`, `Plan::seeded`).
    pub seeded: bool,
}

/// No words are added to the line of a side: the agent's mode is what holds it to reading.
pub const NO_FLAGS: &[&str] = &[];

/// What a card says of a fork of a session at work until one is seen (`SideWay::seen_at_work`): no agent's fork was read here, only asked for.
pub const AT_WORK_NOT_SEEN: &str = "not seen: Cursio forks the whole session by its id and names no entry, and no agent's answer for a turn that has not ended was read";

/// The card of an agent that has no read-only mode, so that it is not offered a side.
pub const NO_SIDE: Option<SideWay> = None;

/// The mode `plan` of an agent that has no tool that changes anything in it (Claude, Gemini, OpenCode and omp word theirs so); `words` and
/// `source` are the agent's own and are given.
pub const fn plan(words: &'static str, source: &'static str, caveat: Option<&'static str>) -> SideWay {
    SideWay { setting: "mode", value: "plan", held: Held::Refuses, words, source, at_work: AT_WORK_NOT_SEEN, caveat, flags: NO_FLAGS, answers_itself: false, seeded: false }
}

impl SideWay {
    /// The same way, for an agent that answers a side question itself (see `SideWay::answers_itself`).
    pub const fn answering_itself(self) -> SideWay {
        SideWay { answers_itself: true, ..self }
    }

    /// The same way, for an agent that says no `fork`: its side begins in a session of its own seeded with a brief of the Thread (see `SideWay::seeded`).
    pub const fn with_brief(self) -> SideWay {
        SideWay { seeded: true, ..self }
    }

    /// The same way, with `flags` added to the line of the side (see `SideWay::flags`).
    pub const fn with_flags(self, flags: &'static [&'static str]) -> SideWay {
        SideWay { flags, ..self }
    }

    /// The same way, with what a fork of a session at work holds said from code that was read (`SideWay::at_work`): a line that begins `seen:` and names the file it was seen in.
    pub const fn seen_at_work(self, at_work: &'static str) -> SideWay {
        SideWay { at_work, ..self }
    }
}
