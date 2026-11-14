//! What a second screen onto a session that already runs is, for one agent: the slice of the card that `Join a session...` reads
//! (`build273_one_server_many_screens`; `screens.tsv` of that run says what each agent offers and where each fact was read).
//!
//! A session that runs in one terminal can be looked at from a second in two ways, and only one of them is a second screen. The agent's own
//! screen can go to the session where the agent keeps it, which is one agent and two screens; or a program can be started on the session
//! AGAIN (`omp --resume ID`), which is two agents writing one session. Cursio opens the first, and says in one line why it cannot where there
//! is no first: it never starts a second agent on a session that runs. So a card says which door its agent has, and what is only a way to
//! start the agent again is no door.
//!
//! The card holds the kind of door and, where there is none, why. How the door is asked, at the press, is `sessions::join`, and what is said
//! is `workspace::card::join_words`: a new agent that has a door of a kind that is here costs one value in its card.

/// Who keeps a session apart from the screens that come and go, so that a second screen can join it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holder {
    /// A tmux server of the agent's own (Cursor Agent's persistent sessions): its own `persist attach` goes to the session by its name, and a second
    /// terminal attached to a tmux session is a second screen of the same program.
    Tmux,
    /// The shared server that every screen of the agent runs its sessions on (Codex since 0.157): the server holds a session while a screen has it, and the
    /// agent's own screen, asked for the same session, rejoins it. A screen asked for a session that the server does not hold begins a program of its own.
    SharedServer,
}

/// The door that an agent has onto a session that runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    /// No second screen that Cursio opens: the agent has none (a running session can only be gone back to by starting the agent on it again), or the way it has
    /// is one that Cursio has not been able to try. `why` is the reason, as one clause in plain words that a person reads after `<agent> has no second screen:`.
    Nothing { why: &'static str },
    /// The agent's session is kept by `Holder`, and its own screen goes to it.
    Held(Holder),
    /// The agent's session is on a server that has an address, which only the line that began the server says (OpenCode's `serve` and `web`). `attach` is
    /// the words after the agent's program that open a screen on it, with `{address}` and `{id}` where they go; `password` is the name of the variable that
    /// the server's password is given in, for a server that asks for one. Nothing keeps an address yet (`sessions::join::remembered`).
    Server { attach: &'static [&'static str], password: Option<&'static str> },
}
