//! What `hooks.rs` asks of an agent's card by the agent's name (`build121_one_card_per_agent`, C6): whether the agent runs `cursio hook KEY` itself,
//! which of its events is the start of a session, and whether it wants an object on standard output from whoever runs its hook. They were
//! `match`es on the names of the six that had them; a new agent says them here, in its own card.

/// The facts of one card that `cursio hook` is read by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HookWords {
    /// The agent's settings run `cursio hook KEY` (`hooks::hook_command`): Claude Code, Codex, Gemini CLI, Cursor Agent, Grok, dsh, Droid, Devin and Antigravity. False for
    /// the agents whose hooks are a file Cursio puts in their folder (pi, OpenCode) and for the one that tells Cursio by itself (omp).
    pub runs_hook_command: bool,
    /// What the agent calls the event that is the start of a session, in the report's `hook_event_name` (`SessionStart`; `sessionStart` for
    /// Cursor Agent too): `hooks::is_session_start_for_hint` takes the five lines of the hint only at these. None where the agent has no such event.
    pub session_start: &'static [&'static str],
    /// The word of a session's start in the report's own `event` field, for an agent whose reports say their events there (dsh: `session-start`).
    pub session_start_event: Option<&'static str>,
    /// Whether the agent wants an object on standard output from whoever runs its hook, even where Cursio is not there to say one: Gemini CLI,
    /// whose line then ends with `else echo '{}'` (`hooks::run_for`).
    pub wants_object: bool,
}

impl HookWords {
    /// What says nothing: an agent that runs no `cursio hook`, has no session start of its own to hear, and wants nothing printed.
    pub const NONE: HookWords = HookWords { runs_hook_command: false, session_start: &[], session_start_event: None, wants_object: false };
}
