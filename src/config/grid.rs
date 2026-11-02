//! The notification grid: four states of an agent, four ways of being told, one switch for each of the sixteen cells
//! (`build106`, Settings, Notifications).
//!
//! The rows are the four things that the mark of a tab can say of an agent (`mark::Status`), under the words of the page:
//! working is `Working` (a third of a ring that turns), needs you is `Needs` (it asks for something), error is `Failed` (it stopped with
//! an error nobody has seen) and done is `Unseen` (it finished while you were elsewhere and you have not looked yet). The columns are
//! the ways Cursio has of saying so: the mark on the tab, a banner of the system, the number on the Dock icon and a short tone.
//!
//! The grid is a view over what was there before it. The old switch of a way stays its MASTER: `notifications.enabled` (the page's
//! Banners) is the master of the banner cells, and `dock_badge` (the page's Dock badge) of the badge cells, so a cell speaks only when both
//! are on, and a config file written before the grid acts exactly as it did. Every cell has a key of its own in `[notifications]`
//! (`needs_banner`, `done_sound`, ...) and its default is what Cursio did before the grid existed (`default_of`). This file has no window
//! in it, so that the config reader and the writer (`config_edit`) can name a cell on a computer that has none.

use super::NotificationConfig;

/// How an agent stands, as the grid has it: a row of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum State {
    /// It is at work.
    Working,
    /// It asks you for something (a permission, a question, a plan).
    Needs,
    /// It stopped with an error.
    Error,
    /// It finished.
    Done,
}

/// How Cursio tells a person of a state: a column of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Way {
    /// The dot or the ring on the tab of the pane, on its row of the rail and in the sidebar.
    Mark,
    /// A banner of the system, while the window is away.
    Banner,
    /// The number on the Dock icon, while the window is away.
    Badge,
    /// A short tone, while the window is away.
    Sound,
}

/// The rows of the page, in the order they are drawn: the order of the story of one task.
pub const STATES: [State; 4] = [State::Working, State::Needs, State::Error, State::Done];

/// The columns of the page, in the order they are drawn.
pub const WAYS: [Way; 4] = [Way::Mark, Way::Banner, Way::Badge, Way::Sound];

impl State {
    /// The word of it in a key of the file and in the name that a script clicks (`needs_banner`, `notify-grid-needs-banner`).
    pub fn word(self) -> &'static str {
        match self {
            State::Working => "working",
            State::Needs => "needs",
            State::Error => "error",
            State::Done => "done",
        }
    }

    /// What the row is called on the page.
    pub fn title(self) -> &'static str {
        match self {
            State::Working => "Working",
            State::Needs => "Needs you",
            State::Error => "Error",
            State::Done => "Done",
        }
    }
}

impl Way {
    /// The word of it in a key of the file and in the name that a script clicks.
    pub fn word(self) -> &'static str {
        match self {
            Way::Mark => "mark",
            Way::Banner => "banner",
            Way::Badge => "badge",
            Way::Sound => "sound",
        }
    }

    /// What the column is called on the page.
    pub fn title(self) -> &'static str {
        match self {
            Way::Mark => "Mark",
            Way::Banner => "Banner",
            Way::Badge => "Badge",
            Way::Sound => "Sound",
        }
    }
}

/// The key of a cell in `[notifications]`: its state, an underscore and its way. Spelled out, so that the writer can hand the file a name
/// that lives as long as the program.
pub fn key(state: State, way: Way) -> &'static str {
    match (state, way) {
        (State::Working, Way::Mark) => "working_mark",
        (State::Working, Way::Banner) => "working_banner",
        (State::Working, Way::Badge) => "working_badge",
        (State::Working, Way::Sound) => "working_sound",
        (State::Needs, Way::Mark) => "needs_mark",
        (State::Needs, Way::Banner) => "needs_banner",
        (State::Needs, Way::Badge) => "needs_badge",
        (State::Needs, Way::Sound) => "needs_sound",
        (State::Error, Way::Mark) => "error_mark",
        (State::Error, Way::Banner) => "error_banner",
        (State::Error, Way::Badge) => "error_badge",
        (State::Error, Way::Sound) => "error_sound",
        (State::Done, Way::Mark) => "done_mark",
        (State::Done, Way::Banner) => "done_banner",
        (State::Done, Way::Badge) => "done_badge",
        (State::Done, Way::Sound) => "done_sound",
    }
}

/// What a cell is when the file says nothing: what Cursio did before the grid. Every state had its mark; a banner came for what asks, what
/// failed and what finished, and never for work going on; the number on the Dock counted what asks and nothing else; and no tone
/// was ever made.
pub fn default_of(state: State, way: Way) -> bool {
    match way {
        Way::Mark => true,
        Way::Banner => state != State::Working,
        Way::Badge => state == State::Needs,
        Way::Sound => false,
    }
}

impl NotificationConfig {
    /// The switch of one cell as the file has it, before the master of its way is asked.
    pub fn cell(&self, state: State, way: Way) -> bool {
        match (state, way) {
            (State::Working, Way::Mark) => self.working_mark,
            (State::Working, Way::Banner) => self.working_banner,
            (State::Working, Way::Badge) => self.working_badge,
            (State::Working, Way::Sound) => self.working_sound,
            (State::Needs, Way::Mark) => self.needs_mark,
            (State::Needs, Way::Banner) => self.needs_banner,
            (State::Needs, Way::Badge) => self.needs_badge,
            (State::Needs, Way::Sound) => self.needs_sound,
            (State::Error, Way::Mark) => self.error_mark,
            (State::Error, Way::Banner) => self.error_banner,
            (State::Error, Way::Badge) => self.error_badge,
            (State::Error, Way::Sound) => self.error_sound,
            (State::Done, Way::Mark) => self.done_mark,
            (State::Done, Way::Banner) => self.done_banner,
            (State::Done, Way::Badge) => self.done_badge,
            (State::Done, Way::Sound) => self.done_sound,
        }
    }
}
