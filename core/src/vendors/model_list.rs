//! How a card's agent can be asked for its models with no Thread of it (the slice `model_list`, build322): the first menu's tab of ANOTHER agent lists that agent's
//! models at once, and what the window needs for that is one fact of the agent, so it is the card's. `models_probe` reads it: the plan of the read as data, and the read.
//!
//! A card says one of five things, each for a reason that was read in the agent's saved `--help`, in a wire that was recorded, or in the source of the package that is
//! installed, and never guessed:
//!
//! - `Command`: the agent's own program has a command that prints the models and starts no session (`opencode models`);
//! - `OneShot`: the agent answers `session/new` with its models, was recorded to list no session after it, and says that it can delete one;
//! - `OneShotOnce`: the agent answers `session/new` with its models, can close a session and not delete one, so the one session that the read makes stays in the agent's own history.
//!   It is asked ONCE, only where no list is kept at all, and the card says what is left behind and why that was taken;
//! - `Initialize`: the agent lists its models in its answer to `initialize` itself, so the one connection stops there: no session is made, nothing is left in the agent's own history, and no note is kept
//!   (Grok CLI: `_meta.modelState`, in the answer that was recorded);
//! - `None`: no way is known that leaves nothing behind, and the tab says `Continue with` the agent as it always did. The card says why, in a line.

/// How an agent's models are read with no Thread of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelList {
    /// A command of the agent's own program (`VendorSpec::tui_binary`): the words after the program, and how what it prints is read.
    Command { argv: &'static [&'static str], parse: Parse },
    /// A one-shot connection to the agent as a Thread starts it: `session/new` in a folder of Cursio's own, the models read from the answer as a Thread reads them, the
    /// session deleted where the agent can delete one, and the program ended.
    OneShot,
    /// The same connection for an agent that cannot delete a session (it closes one, and the session stays in its own list): it is made once for a home, only where no list of the
    /// agent's models is known, and never to refresh one (a Thread of the agent keeps the list fresh). The note that it was made is kept beside the lists (`small_jobs::probe_noted`),
    /// so that a later run does not make a second session whatever the first one gave. `why` says what is left behind, for the card.
    OneShotOnce { why: &'static str },
    /// No way that is known to leave nothing behind.
    None { why: &'static str },
    /// The agent lists its models in its answer to `initialize` (Grok CLI: `_meta.modelState`): the program is started as a Thread starts it, asked `initialize` and nothing else, and ended. No
    /// session is made and nothing is left in the agent's own history, so it needs no note, and it is asked again behind an old list as a command is.
    Initialize,
}

/// The format of what a command prints: one reader for each (`models_probe::parse`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parse {
    /// omp's `models --json`: one line of JSON, `{"models":[{"selector":"provider/id","name":"..."}]}`.
    OmpJson,
    /// pi's `--list-models`: a table under a header of six words; a row of it is a provider, a model and four more columns.
    PiTable,
    /// OpenCode's `models`: one `provider/model` on each line.
    Slugs,
    /// Cursor Agent's `--list-models`: `id - Name` on each line, with `(default)` or `(current)` after the name where the agent says so.
    IdDashName,
}
