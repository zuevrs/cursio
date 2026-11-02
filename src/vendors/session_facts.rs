//! What the rest of Cursio asks of an agent's card about its sessions (`build121_one_card_per_agent`, C3): the words that go back to one, how its
//! file is written, how its own screen forks one, whose folders it reads its skills from, and what it is called in the JSON of a list of
//! sessions. They were a `match` on the agent in six files; a new agent says them here, in its own card, and no other table.

use crate::library::NativeSource;
use crate::sessions::SessionFormat;

/// How an agent forks a session in its own screen (`handoff::fork_route`; a Thread forks over ACP where the agent says it can).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForkOnScreen {
    /// Nothing that is known of its own screen forks.
    No,
    /// Words after its name, with `{id}` where the session goes: `claude --resume {id} --fork-session`.
    ResumeFlag(&'static [&'static str]),
    /// The words of a command of its own, with `{id}` where the session goes: `codex fork {id}`.
    Subcommand(&'static [&'static str]),
    /// Over ACP (`session/fork`), in a Thread: its own screen has no flag for it.
    Acp,
}

/// The facts of one card about its sessions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionFacts {
    /// The words typed before a session's id to go back to it in the agent's own screen (`claude --resume`, `codex resume`,
    /// `dsh --profile tui --resume`): `Product::resume` puts the id after them. None where the agent keeps no session to go back to.
    pub resume_words: &'static [&'static str],
    /// How its session file is written, where it has files of its own that Cursio reads (`sessions::SessionFormat`: the readers of a file
    /// ask the format, never the agent); none where it keeps none, or says what it has when it is asked.
    pub format: Option<SessionFormat>,
    /// How its own screen forks a session.
    pub fork: ForkOnScreen,
    /// Whose folders it reads its own skills from, where that is a convention of its own (`chat_offer::own_source`).
    pub native_source: Option<NativeSource>,
    /// What it is called in the JSON of a list of sessions, which a Cursio on another computer reads too: its key, except that OpenCode has
    /// been `open_code` since the first list was written, and a list that an older Cursio wrote or reads says so.
    pub wire: &'static str,
}

impl SessionFacts {
    /// An agent that keeps no session Cursio can go back to.
    pub const NONE: SessionFacts =
        SessionFacts { resume_words: &[], format: None, fork: ForkOnScreen::No, native_source: None, wire: "" };
}
