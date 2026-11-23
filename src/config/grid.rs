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
//!
//! `fires` is the one question that every path asks: the banner of an agent, the tone, the mark on a tab, the number on the Dock. The number
//! is counted here too (`dock_number`), from the Badge cells and nothing else: `dock_badge_counts` (build105, `waiting` or
//! `waiting_and_done`) is only the DEFAULT of the Error and the Done Badge cells where the file does not say them, so the two keys can never
//! disagree about what the number counts: a cell that the file says wins, and Settings says so (`counts_row`).

use super::{Config, DockCounts, NotificationConfig};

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

    /// How much the state wants the person: lower is more, in the order of every list of agents (what asks, what failed, what finished, and
    /// what carries on). A tone or a banner of a state is never lost to one of a state that wants them less.
    pub fn urgency(self) -> u8 {
        match self {
            State::Needs => 0,
            State::Error => 1,
            State::Done => 2,
            State::Working => 3,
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

/// The key in `[notifications]` that says which sound a state plays when its Sound cell is on (b3507). Not a cell of the grid, and spelled out as `key` is.
pub fn tone_key(state: State) -> &'static str {
    match state {
        State::Working => "working_tone",
        State::Needs => "needs_tone",
        State::Error => "error_tone",
        State::Done => "done_tone",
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
    /// The switch of one cell as the file has it, before the master of its way is asked (`fires` does that). The Error and the Done Badge
    /// cells are the two that `dock_badge_counts` speaks for (`counts`): where the file does not say one, it has what that key makes it
    /// (`waiting_and_done` turns both on, `waiting` leaves both off); where the file says one, it has what it says, whatever the key says.
    pub fn cell(&self, state: State, way: Way, counts: DockCounts) -> bool {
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
            (State::Error, Way::Badge) => self.error_badge.unwrap_or_else(|| counts.ended_too()),
            (State::Error, Way::Sound) => self.error_sound,
            (State::Done, Way::Mark) => self.done_mark,
            (State::Done, Way::Banner) => self.done_banner,
            (State::Done, Way::Badge) => self.done_badge.unwrap_or_else(|| counts.ended_too()),
            (State::Done, Way::Sound) => self.done_sound,
        }
    }

    /// The sound a state plays when its Sound cell is on, as the file has it: the one the state always had where the file says none (b3507).
    #[cfg(any(feature = "gui", test))]
    pub fn tone_of(&self, state: State) -> super::SoundTone {
        match state {
            State::Working => self.working_tone,
            State::Needs => self.needs_tone,
            State::Error => self.error_tone,
            State::Done => self.done_tone,
        }
    }

    /// The four sounds, in the order of `STATES`: what the notifier is told once a tone is asked for (`Notifier::set_tones`).
    #[cfg(any(feature = "gui", test))]
    pub fn tones(&self) -> [super::SoundTone; 4] {
        STATES.map(|state| self.tone_of(state))
    }
}

/// What the two keys about the number on the Dock icon say, as the cells are asked: `badge` is `dock_badge`, the master of the whole Badge
/// column, and `counts` is `dock_badge_counts`, which is what the Error and the Done Badge cells are where the file does not say them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dock {
    pub badge: bool,
    pub counts: DockCounts,
}

impl Default for Dock {
    /// What a file that says neither key has: the number on, and counting the asks.
    fn default() -> Dock {
        Dock { badge: true, counts: DockCounts::default() }
    }
}

/// Whether Cursio tells a person of `state` the way `way` says, under what `notifications` says and with the two keys about the Dock (`dock`).
/// A banner needs `notifications.enabled` as well as its cell and the number on the Dock needs `dock.badge`: the two old switches that
/// each way had before the grid. This is the one function every path asks (a project's own view of the notifications is given here
/// as it is, so the folder of a pane says what it says of the banners).
pub fn fires_in(state: State, way: Way, notifications: &NotificationConfig, dock: Dock) -> bool {
    let cell = notifications.cell(state, way, dock.counts);
    match way {
        Way::Banner => notifications.enabled && cell,
        Way::Badge => dock.badge && cell,
        Way::Mark | Way::Sound => cell,
    }
}

/// `fires_in` for the general settings of a window.
pub fn fires(state: State, way: Way, config: &Config) -> bool {
    fires_in(state, way, &config.notifications, config.dock())
}

/// Whether the tone of `state` is made for a pane whose folder says `effective` while the general settings say `general`. The tone has no
/// master of its own, so only a folder can quiet it: a project that keeps its panes quiet (`enabled = false` there, true in general) is
/// quiet in sound as it is in banners. A general `enabled = false` is the banners' master and does not take a tone away.
pub fn tone_in(state: State, effective: &NotificationConfig, general: &NotificationConfig) -> bool {
    let kept_quiet = general.enabled && !effective.enabled;
    fires_in(state, Way::Sound, effective, Dock::default()) && !kept_quiet
}

/// The states that a tab holds besides asking, a bit for each (what asks is counted from the queue, once for each ask on every computer, and
/// is not read from the tabs). The number on the Dock counts a tab once whatever it holds, so what a tab holds is a set and not a count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held(u8);

impl Held {
    /// A tab that holds none of them.
    pub const NONE: Held = Held(0);

    fn bit(state: State) -> u8 {
        match state {
            State::Working => 1,
            State::Error => 2,
            State::Done => 4,
            State::Needs => 0,
        }
    }

    /// What this holds, and `state` as well. `Needs` is not held by a tab (the queue has it), so it adds nothing.
    pub fn with(self, state: State) -> Held {
        Held(self.0 | Held::bit(state))
    }

    fn is_none(self) -> bool {
        self.0 == 0
    }

    fn shares_one_with(self, other: Held) -> bool {
        self.0 & other.0 != 0
    }
}

/// What the number on the Dock is counted from: how many asks wait (the queue counts each one once) and, for each set of states, how many
/// tabs hold exactly that set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Standing {
    /// What asks for the person, counted from the queue.
    pub asks: usize,
    /// How many tabs hold exactly the set that is the index (the bits of `Held`); the tests of `config` set it whole.
    pub(super) tabs: [usize; 8],
}

impl Standing {
    /// What asks, and no tab.
    pub fn asking(asks: usize) -> Standing {
        Standing { asks, ..Standing::default() }
    }

    /// One more tab, that holds `held` (a tab that holds none is not counted: there is nothing to say of it).
    pub fn add_tab(&mut self, held: Held) {
        if !held.is_none() {
            let count = &mut self.tabs[usize::from(held.0)];
            *count = count.saturating_add(1);
        }
    }

    /// `count` tabs that each hold `held`, for the tests that ask for numbers that a person never meets (a count that must not wrap).
    #[cfg(test)]
    pub fn of_tabs(asks: usize, held: Held, count: usize) -> Standing {
        let mut standing = Standing::asking(asks);
        if !held.is_none() {
            standing.tabs[usize::from(held.0)] = count;
        }
        standing
    }

    /// What two standings count together (the tabs of two computers).
    pub fn plus(self, other: Standing) -> Standing {
        let mut tabs = self.tabs;
        for (mine, theirs) in tabs.iter_mut().zip(other.tabs) {
            *mine = mine.saturating_add(theirs);
        }
        Standing { asks: self.asks.saturating_add(other.asks), tabs }
    }

    /// How many tabs hold at least one of `states`, each counted once.
    fn tabs_holding(&self, states: Held) -> usize {
        (1..8u8).filter(|held| Held(*held).shares_one_with(states)).fold(0usize, |sum, held| sum.saturating_add(self.tabs[usize::from(held)]))
    }
}

/// The number on the Dock icon: what asks, if the Badge cell of Needs you speaks, and each tab that holds a state whose Badge cell speaks,
/// once however many states and panes of it do. Before the grid it was what asks and nothing else, and that is still what a config file that
/// says nothing gets; `dock_badge_counts = "waiting_and_done"` turns the Error and the Done cell on (build105: each tab whose agent ended
/// while nobody looked), and a cell that the file says wins over it. Nothing at all while `dock.badge` is off.
pub fn dock_number(standing: &Standing, notifications: &NotificationConfig, dock: Dock) -> usize {
    let speaks = |state| fires_in(state, Way::Badge, notifications, dock);
    let asks = if speaks(State::Needs) { standing.asks } else { 0 };
    let held = [State::Working, State::Error, State::Done].into_iter().filter(|state| speaks(*state)).fold(Held::NONE, Held::with);
    asks.saturating_add(standing.tabs_holding(held))
}

/// Whether a number on the Dock can count anything but the asks: a Badge cell other than Needs speaks. Only then is the standing of the
/// tabs worth reading each time something changes.
pub fn counts_the_tabs(notifications: &NotificationConfig, dock: Dock) -> bool {
    [State::Working, State::Error, State::Done].into_iter().any(|state| fires_in(state, Way::Badge, notifications, dock))
}

/// What the row `Dock badge counts` can say of the grid: the choice `counts` while the Error and the Done Badge cells are what that choice
/// makes them (both on for `waiting_and_done`, both off for `waiting`), and nothing while they are not: when the two differ, or when the file
/// says a cell against the choice. The row shows no choice then, and a press on it puts the cells back in step with the choice it names.
pub fn counts_row(notifications: &NotificationConfig, counts: DockCounts) -> Option<DockCounts> {
    let agrees = [State::Error, State::Done].into_iter().all(|state| notifications.cell(state, Way::Badge, counts) == counts.ended_too());
    agrees.then_some(counts)
}
