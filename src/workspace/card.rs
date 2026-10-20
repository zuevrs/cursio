//! Two panels sit beside the panes, and show three views of the project that the pane in front is in. At the left, the
//! sessions that agents had in it; at the right, its files and what has changed in it since the last commit, which are one
//! panel with a switch between the two (`render_sessions`, `render_files`).
//!
//! The files are drawn in `files_view`. Here are the other two views, and what goes with them: going back to a session that
//! an agent had before, and reading a change over the panes: it is read again while it is looked
//! at, a piece of it can be handed to the agent in front, and a line of it can
//! have a comment, which goes to the agent with the others as a review.

use super::peek::{Peek, Review};
use super::*;
use crate::controls::{Phase, Room, StateBlock, Way, Why, state_block};
use crate::design::{self, Surface as _, Tone};
use crate::{asked, diff, family, gitops, limits, pricing, sessions};
use std::collections::BTreeMap;
use std::time::SystemTime;

pub(super) mod calm;
mod family_rows;
mod feed_rows;
mod preview;
mod session_buttons;
mod session_marks;
mod session_rows;
mod session_tail;
mod ship_view;
mod review_ask;

/// How long what was read of the sessions is believed.
const EARLIER_FOR: Duration = Duration::from_secs(20);
/// How long what was read of the answers of the agents (what is kept of them) is believed.
const HEARD_FOR: Duration = Duration::from_secs(20);
/// How long what another computer said of the agents it can be asked about is believed, and how long after it could
/// not be reached it is not asked again.
const THERE_FOR: Duration = Duration::from_secs(600);
const THERE_RETRY: Duration = Duration::from_secs(60);

/// What the agents used is told for this many days (and for `SPEND_MONTH`, which the switch of the Usage block has as its other
/// choice: one read of the files gives both), of this many projects (the ones worked in last), and is read again when it is this old.
const SPEND_DAYS: usize = 7;
const SPEND_MONTH: usize = 30;
const SPEND_PROJECTS: usize = 12;
/// The newest so many sessions of a project are read for it: a busy month of one project is a few hundred, and a session that is not
/// one of these is not counted. A file that has not changed since it was read is not read again, so this is not what a refresh costs.
const SPEND_SESSIONS: usize = 600;
const SPEND_FOR: Duration = Duration::from_secs(60);
/// The most models that the Usage block names, one to a row; the others are one line, "and N more".
const MODELS_SHOWN: usize = 4;
/// How long what was counted of the changes is believed.
const COUNTED_FOR: Duration = Duration::from_secs(6);
/// The most files of the changes that are listed.
const MOST_LISTED: usize = 500;

/// What a panel shows: the sessions, which have the panel at the left to themselves, or the files or the changes, which
/// share the panel at the right (it has a switch for the two, and `Card::view` says which is shown there).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum View {
    Sessions,
    #[default]
    Files,
    Changes,
    /// A panel that a plugin draws (`Card::plugin` says which): its tab follows Files and Changes in the switch.
    Plugin,
}

impl View {
    /// The views of the panel at the right that Cursio has of its own, in the order of its switch.
    const RIGHT: [View; 2] = [View::Files, View::Changes];

    fn label(self) -> &'static str {
        match self {
            View::Sessions => "Sessions",
            View::Files => "Files",
            View::Changes => "Changes",
            View::Plugin => "Plugin",
        }
    }

    fn slug(self) -> &'static str {
        match self {
            View::Sessions => "sessions",
            View::Files => "files",
            View::Changes => "changes",
            View::Plugin => "plugin",
        }
    }

    /// How the view of the panel at the right is written in the layout that is kept: the files are what it shows when
    /// nothing is said. The sessions are not a view of it, and are never written there.
    pub(super) fn saved(self) -> Option<String> {
        matches!(self, View::Changes).then(|| self.slug().to_string())
    }

    /// What a layout says the panel at the right showed. A layout from before the sessions had a panel of their own may say
    /// "sessions", for the card that was one place with three views: the sessions are the panel at the left now (see
    /// `files_panel::docks_saved`), and the panel at the right shows what it shows when nothing is said.
    fn from_saved(saved: Option<&str>) -> View {
        match saved {
            Some("changes") => View::Changes,
            _ => View::Files,
        }
    }
}

/// What the panels know beyond the files: the views, and what the sessions and the changes are made of.
#[derive(Default)]
pub(super) struct Card {
    /// What the panel at the right shows: the files or the changes.
    pub(super) view: View,
    /// The sessions of the project that are over, as they were last read.
    earlier: Option<Earlier>,
    reading: Option<Task<()>>,
    digesting: Option<Task<()>>,
    /// What the agents of the chat list said they had in the project, when asked over ACP (see `asked`): what is kept of
    /// their answers is read when the sessions are shown, and the agents that are due are asked in the background.
    heard: Option<Heard>,
    hearing: Option<Task<()>>,
    /// What the computer the project is on says of the agents it can be asked about (when it is another computer than this
    /// one: here the chat list is this one's), read now and then.
    there: Option<There>,
    rostering: Option<Task<()>>,
    /// The agents that are being asked now.
    asking: Vec<Asking>,
    /// When each agent was last asked about a project in this run, whatever came of it: none is asked twice in `asked::EVERY`.
    tried: HashMap<(String, PathBuf), Instant>,
    /// Why an agent did not tell about a project (by its name and the project), as of the last time it was asked: it is
    /// said of that project only, for another one it may have answered.
    unsaid: BTreeMap<(String, PathBuf), String>,
    /// The sessions that were gone back to from here, and the panes they are in. An agent that is at work
    /// in one is not an earlier session, whether or not it has written to its files lately.
    resumed: Vec<(String, PaneId)>,
    /// How many lines each changed file has put in and taken out.
    counted: Option<Counted>,
    counting: Option<Task<()>>,
    /// The files were seen to change (see `card_woken`): the change that is looked at is read again, and the lines are
    /// counted again, as soon as git has said which files they are. And that the counting is wanted again when
    /// the one that is going on is over: what it counts may be from before.
    woken: bool,
    recount: bool,
    /// The change that is looked at over the panes.
    pub(super) peek: Option<Peek>,
    /// The file that is read over the panes (see `preview`): not at the same time as a change.
    preview: Option<preview::Preview>,
    /// What was written about the lines of the changes of a project, to go to the agent in one message.
    pub(super) review: Option<Review>,
    /// The place a comment is typed in, made the first time it is wanted.
    pub(super) field: Option<Entity<Field>>,
    scroll_sessions: ScrollHandle,
    scroll_changes: ScrollHandle,
    /// The names the user gave to sessions (by `sessions::name_key`): they are said where the first thing
    /// that was asked would be, and are kept with the layout.
    pub(super) names: BTreeMap<String, String>,
    /// The name that is being typed.
    naming: Option<Naming>,
    /// What the person did to the list of sessions (names, pins, hiding), as `session-marks.json` said when it was last read.
    marks: session_marks::Marks,
    marks_at: Option<Instant>,
    /// The place the sessions are filtered by words in, made when the panel is first drawn.
    filter: Option<Entity<Field>>,
    /// The agents the list is of (by `session_rows::agent_key`): none is all of them. Kept with the layout.
    chips: std::collections::BTreeSet<String>,
    /// The list is of all folders and not of the project that is shown. Kept with the layout.
    all_folders: bool,
    /// The sessions that were archived are listed too, dimmed (the fold at the foot of the list is open).
    show_archived: bool,
    /// The sessions under the first rows of the days are listed.
    more: bool,
    /// The menu of a session, and where the keyboard was before it.
    menu: Option<session_rows::SessionMenu>,
    menu_focus: Option<FocusHandle>,
    /// What the person chose for the panes an agent began (by the agent's pane): open (true) or folded away (false). Where they chose
    /// nothing, the panes are folded once all are done (`family::folded`).
    family_open: HashMap<rail::Key, bool>,
    /// A click on a row that waits to see whether a second one comes (a double click names the session).
    pending: Option<Task<()>>,
    /// What the agents used lately, in the projects that are worked in: read now and then.
    spend: Option<Spent>,
    spending: Option<Task<()>>,
    /// The foot of the sessions is open: the days, and the projects.
    spend_open: bool,
    /// The foot of the sessions is told for the last 30 days and not the last 7 (its switch): what it was left at is kept with the
    /// layout.
    usage_month: bool,
    /// The limits of the agents are being read (see `limits`).
    limiting: Option<Task<()>>,
    /// The list of the changes is folded to its header line (the button there, "Collapse all").
    pub(super) changes_folded: bool,
    /// Which scope of changes is listed in the Changes panel (`Uncommitted`, `Branch vs Base`, `Staged Only`).
    pub(super) changes_scope: ReviewScope,
    /// What the Changes view keeps beyond what git says: the commit box, what is asked a second time, the pull request.
    pub(super) ship: ship::Ship,
    /// The files that are picked in the Files view (clicked with ⌘ held), in the order they were picked in, to be sent to the
    /// agent together (`files_choice`).
    pub(super) chosen: Vec<PathBuf>,
    /// The file that was clicked last in the Files view, which a click with Shift held picks the files from (`files_choice`).
    pub(super) anchor: Option<PathBuf>,
    /// The line in which the name of a new file or folder is being typed.
    pub(super) new_entry: Option<super::files_choice::NewEntry>,
    /// Which plugin's panel (the plugin and the panel) the panel at the right shows while its view is `View::Plugin`.
    pub(super) plugin: Option<(String, String)>,
    /// Cached O(1) lookup table for `tree.changes()` and their `diff::Count`s by path.
    pub(super) changes_lookup: std::cell::RefCell<Option<ChangesLookup>>,
    /// How many times a changed file's line count was looked up in `Counted` while building `changes_lookup`.
    pub(super) changes_count_lookups: std::cell::Cell<usize>,
    /// How many file rows `#card-changes-list` built in its most recent frame.
    pub(super) changes_rows_drawn: std::cell::Cell<usize>,
    /// Revision counter of `marks`, bumped whenever `marks` changes.
    pub(super) marks_version: u64,
    /// Cached merged, sorted, and filtered sessions list (`earlier_all`, `Item`s, `Arranged`).
    sessions_cache: std::cell::RefCell<Option<session_rows::SessionsCache>>,
    /// How many times the merged and arranged sessions list was rebuilt.
    pub(super) sessions_rebuilds: std::cell::Cell<usize>,
    /// How many session rows `#card-sessions-list` built in its most recent frame.
    pub(super) sessions_rows_drawn: std::cell::Cell<usize>,
    /// Whether the Usage block was open on the previous frame of `card_sessions`.
    spend_was_open: std::cell::Cell<bool>,
    /// Whether `#card-sessions-list` was scrolled to its bottom on the previous frame.
    sessions_at_end: std::cell::Cell<bool>,
    /// The height of `#card-sessions-list` on the previous frame of `card_sessions`.
    sessions_list_h: std::cell::Cell<f32>,
    /// How many children of `#card-sessions-list` stood over the section of the earlier sessions on the previous frame (the `Running`
    /// head, its rows and their feeds): the layout of that frame says where the section began only while the same number stands over it.
    sessions_before: std::cell::Cell<Option<usize>>,
    /// When a press of Archive or Pin last moved the rows of the list, and where the pointer was: the buttons of the rows are held back
    /// (`session_buttons::held`) until the pointer has left that spot or has rested on it.
    rows_moved: std::cell::Cell<Option<(Instant, (f32, f32))>>,
    /// The row of the earlier sessions that the pointer came onto last, and when (`session_buttons::meant_for_the_row`): a press on a button
    /// of that row that comes with the pointer is the hand going to the row.
    arrived: std::cell::Cell<Option<(usize, Instant)>>,
    /// The row that has the keyboard in the Sessions panel (running rows first, then earlier rows).
    pub(super) session_pick: usize,
    /// The row that has the keyboard in the Changes panel (in visual order across groups).
    pub(super) change_pick: usize,
    /// Reusable `FocusHandle`s for controls and lists in the side panels, keyed by stop name.
    pub(super) stops: std::cell::RefCell<HashMap<String, FocusHandle>>,
}

/// Which scope of changes the Changes panel displays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum ReviewScope {
    /// Working tree + staged changes against `HEAD` (default).
    #[default]
    Uncommitted,
    /// All changes on the current branch since its merge-base with `main`/`master` or the task base branch.
    BranchVsBase,
    /// Only staged changes (`Group::Staged`).
    StagedOnly,
}

/// What the agents used lately, and when that was read.
struct Spent {
    /// The last 7 days, and the last 30: one read of the files gives both.
    week: sessions::Spend,
    month: sessions::Spend,
    at: Instant,
    /// Why what another computer's agents used is not told, when it is not: that Cursio over there is
    /// older than this one, and does not know the question.
    trouble: Option<String>,
}

impl Spent {
    /// The days that the switch of the Usage block is at.
    fn of(&self, month: bool) -> &sessions::Spend {
        if month { &self.month } else { &self.week }
    }
}

/// What is being given a name in the sessions' panel.
#[derive(Clone, Debug, PartialEq, Eq)]
enum NameFor {
    /// A session that is over, by `sessions::name_key`.
    Session(String),
    /// The tab (by its id) that an agent at work is in: it is what the tab is called.
    Tab(u64),
}

/// The name that is being typed, and what it is for.
struct Naming {
    target: NameFor,
    field: Entity<Field>,
}

impl Card {
    /// The file that was read over the panes is closed: a change is looked at in its place.
    pub(super) fn close_preview(&mut self) {
        self.preview = None;
    }

    /// The panels' views as the layout that was kept left them.
    pub(super) fn saved(saved: Option<&str>, names: BTreeMap<String, String>) -> Card {
        let plugin = saved.and_then(super::plugin_panels::tab_of_saved);
        let view = if plugin.is_some() { View::Plugin } else { View::from_saved(saved) };
        Card { view, names, plugin, ..Card::default() }
    }

    /// How the view of the panel at the right is written in the layout that is kept: a plugin's tab says whose it is.
    pub(super) fn right_saved(&self) -> Option<String> {
        match (&self.plugin, self.view) {
            (Some((plugin, panel)), View::Plugin) => Some(super::plugin_panels::saved_of_tab(plugin, panel)),
            _ => self.view.saved(),
        }
    }

    /// What the list of sessions was asked to be when the layout was kept: of all folders, and of these agents.
    pub(super) fn with_list(mut self, all_folders: bool, chips: &[String]) -> Card {
        self.all_folders = all_folders;
        self.chips = chips.iter().cloned().collect();
        self
    }

    /// What the layout keeps of the list of sessions.
    pub(super) fn list_saved(&self) -> (bool, Vec<String>) {
        (self.all_folders, self.chips.iter().cloned().collect())
    }

    /// For how long the Usage block was told when the layout was kept: the last 30 days (true), or the last 7.
    pub(super) fn with_usage(mut self, month: bool) -> Card {
        self.usage_month = month;
        self
    }

    /// What the layout keeps of the Usage block.
    pub(super) fn usage_saved(&self) -> bool {
        self.usage_month
    }

    /// Nothing is looked at.
    pub(super) fn put_away(&mut self) {
        self.peek = None;
        self.preview = None;
    }

    /// The files were seen to change.
    pub(super) fn woke(&mut self) {
        self.woken = true;
    }

    fn peeking(&self) -> bool {
        self.peek.is_some()
    }

    /// The place a comment is typed in, when it is made.
    pub(super) fn field(&self) -> Option<&Entity<Field>> {
        self.field.as_ref()
    }

    pub(super) fn has_menu(&self) -> bool {
        self.menu.is_some()
    }

    #[cfg(test)]
    pub(super) fn set_test_earlier(&mut self, root: PathBuf, list: Vec<sessions::Past>) {
        // The number of a list is what the rows' cache is keyed by, so a list that is set by hand takes a fresh one, as a read does
        // (a fixed 1 met the 1 of the first real read of a lone run and the cache answered with the rows of the list before). A
        // read that is still going would put its own list over this one when it ends: it is let go, and the timestamps are put an
        // hour ahead so that a slow run under load never crosses `MARKS_FOR` (3 s), `EARLIER_FOR` (20 s), `HEARD_FOR` (20 s) or
        // `SPEND_FOR` (60 s) and replaces the test rows with a disk read of `/tmp/...`.
        let at = Instant::now() + Duration::from_secs(3600);
        self.reading = None;
        self.hearing = None;
        self.spending = None;
        self.limiting = None;
        self.earlier = Some(Earlier {
            id: NEXT_EARLIER_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            root: root.clone(),
            all: self.all_folders,
            list,
            trouble: None,
            at,
            digests: HashMap::new(),
        });
        self.heard = Some(Heard {
            id: NEXT_HEARD_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            root: root.clone(),
            roots: vec![root],
            of: Vec::new(),
            caches: Vec::new(),
            at,
        });
        self.marks_at = Some(at);
        if self.spend.is_none() {
            self.spend = Some(Spent {
                week: sessions::Spend::default(),
                month: sessions::Spend::default(),
                at,
                trouble: None,
            });
        }
    }

    /// The place the sessions are filtered in, when it is made.
    pub(super) fn filter_field(&self) -> Option<&Entity<Field>> {
        self.filter.as_ref()
    }

    /// The place a name is typed in, while one is.
    pub(super) fn naming_field_here(&self) -> Option<Entity<Field>> {
        self.naming.as_ref().map(|naming| naming.field.clone())
    }

    /// The place a comment is typed in, when the keyboard is in it.
    pub(super) fn comment_field_here(&self, window: &Window, cx: &gpui_kit::App) -> Option<Entity<Field>> {
        self.field.clone().filter(|field| field.read(cx).focus.is_focused(window))
    }
}

static NEXT_EARLIER_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
static NEXT_HEARD_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub(super) struct Earlier {
    pub(super) id: u64,
    pub(super) root: PathBuf,
    /// Read for all folders, and not for the project.
    pub(super) all: bool,
    pub(super) list: Vec<sessions::Past>,
    /// Why they could not be read, when they could not.
    pub(super) trouble: Option<String>,
    pub(super) at: Instant,
    /// What each of them used and how it ended (by the id of the session), as far as the files
    /// have been read: they come a little after the list, which does not wait for them.
    pub(super) digests: HashMap<String, sessions::Digest>,
}

/// What the agents said they had in a project, as far as it is known.
pub(super) struct Heard {
    pub(super) id: u64,
    pub(super) root: PathBuf,
    /// The project as an agent may say where it was: as it is written, and as the system tells it.
    pub(super) roots: Vec<PathBuf>,
    /// The agents it was read for.
    pub(super) of: Vec<String>,
    pub(super) caches: Vec<asked::Cache>,
    pub(super) at: Instant,
}

/// What another computer said of the agents that it can be asked about, and when.
struct There {
    askers: Vec<asked::Asker>,
    /// Why it could not say, in words for the sessions' panel: it was not reached, or its Cursio is older and does not know the
    /// question (`older`), which is said once, in a line.
    said: Option<String>,
    older: bool,
    at: Instant,
}

impl There {
    /// What is known of a computer once it has answered the question of which agents it can be asked about, or has not
    /// (`told`): `known` is what was known before, which stays when it could not be asked again. A Cursio that does not
    /// know the question says so, once, for all its agents (`older`), and has none to ask.
    fn of(told: Result<Vec<asked::AskerTold>, String>, known: Vec<asked::Asker>, host: &str, at: Instant) -> There {
        match told {
            Ok(told) => There { askers: asked::askers_told(&told), said: None, older: false, at },
            Err(why) if far::is_older(&why) => {
                let said = format!("Cursio on {host} is older than this one: update it there (Settings, Computers) to see the sessions of its other agents.");
                There { askers: Vec::new(), said: Some(said), older: true, at }
            }
            Err(why) => There { askers: known, said: Some(far::explained(&why, host)), older: false, at },
        }
    }

    /// Whether it is time to ask again, `elapsed` after it said: a computer that said is asked again in ten minutes, one
    /// that could not be reached in one (a wait, and not a try every second), and an older Cursio in ten (it may be
    /// updated by then).
    fn stale_after(&self, elapsed: Duration) -> bool {
        let believed = if self.said.is_some() && !self.older { THERE_RETRY } else { THERE_FOR };
        elapsed >= believed
    }

    fn stale(&self) -> bool {
        self.stale_after(self.at.elapsed())
    }
}

/// An agent that is being asked which sessions it has in a project.
struct Asking {
    name: String,
    root: PathBuf,
    _task: Task<()>,
}

/// A row of the Earlier list: a session that a file tells of, or one that its agent said it had.
#[derive(Clone)]
pub(super) enum Seen {
    File(sessions::Past),
    Said(asked::Said),
}

impl Seen {
    fn when(&self) -> Option<SystemTime> {
        match self {
            Seen::File(past) => Some(past.at),
            Seen::Said(said) => said.when(),
        }
    }
}

static NEXT_COUNTED_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub(super) struct Counted {
    pub(super) id: u64,
    pub(super) root: PathBuf,
    /// The changes that were counted: when the list is another, they are counted again.
    pub(super) of: Vec<crate::disk::Change>,
    /// How each of them stood, by its path.
    marks: HashMap<String, files::Mark>,
    pub(super) counts: HashMap<String, diff::Count>,
    pub(super) at: Instant,
}

impl Counted {
    pub(super) fn new(root: PathBuf, of: Vec<crate::disk::Change>, counts: HashMap<String, diff::Count>) -> Counted {
        let marks = of.iter().map(|change| (change.path.clone(), change.mark)).collect();
        let id = NEXT_COUNTED_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Counted { id, root, of, marks, counts, at: Instant::now() }
    }

    /// The count of a change, when what was counted was this file as it stands now: the same path, in the same state.
    /// A change that is new, or that git says another thing of, has none until it has been counted, and the others keep
    /// theirs meanwhile: the list does not go blank each time it moves.
    pub(super) fn count_of(&self, change: &crate::disk::Change) -> Option<&diff::Count> {
        if self.marks.get(&change.path) != Some(&change.mark) {
            return None;
        }
        self.counts.get(&change.path)
    }
}

/// Cached O(1) lookup of `tree.changes()` and their `diff::Count`s by path, rebuilt only when `changes` or `Counted` changes.
pub(super) struct ChangesLookup {
    counted_id: Option<u64>,
    changes: Vec<crate::disk::Change>,
    pub(super) by_path: HashMap<String, (crate::disk::Change, Option<diff::Count>)>,
    pub(super) total: Option<(usize, usize)>,
}

impl ChangesLookup {
    pub(super) fn matches(&self, changes: &[crate::disk::Change], counted: Option<&Counted>) -> bool {
        self.counted_id == counted.map(|c| c.id) && self.changes.as_slice() == changes
    }

    pub(super) fn build(
        changes: &[crate::disk::Change],
        counted: Option<&Counted>,
        lookups: &std::cell::Cell<usize>,
    ) -> Self {
        let mut by_path = HashMap::with_capacity(changes.len());
        let mut added = 0usize;
        let mut removed = 0usize;
        for change in changes {
            let count = counted.and_then(|counted| {
                lookups.set(lookups.get() + 1);
                counted.count_of(change).copied()
            });
            if let Some(count) = count {
                added += count.added;
                removed += count.removed;
            }
            by_path.insert(change.path.clone(), (change.clone(), count));
        }
        Self {
            counted_id: counted.map(|c| c.id),
            changes: changes.to_vec(),
            by_path,
            total: counted.map(|_| (added, removed)),
        }
    }
}

/// How many lines the changes put in and took out, where the project is.
fn count_in(far: Option<&Arc<Far>>, root: &Path, changes: &[crate::disk::Change]) -> HashMap<String, diff::Count> {
    match far {
        None => crate::disk::counts(root, changes),
        Some(far) => far
            .ask(Question::Counts { root: far::text_of(root) })
            .map(|told| told.counts)
            .unwrap_or_default(),
    }
}

/// What the agents used in the last 7 days and in the last 30, in that order, from the rows of the sessions that were read. A day is
/// one on the clock of this computer.
fn spends(rows: &[sessions::Used], now: SystemTime) -> (sessions::Spend, sessions::Spend) {
    let offset = sessions::utc_offset(now);
    (sessions::spend(rows, now, offset, SPEND_DAYS), sessions::spend(rows, now, offset, SPEND_MONTH))
}

/// What the agents used in the last days in these projects, from the sessions that are over: their files
/// are read (a file that has not changed since it was is not read again), and only those written to in the
/// days that are told of. For a thread that is not the window's.
fn spend_read(roots: &[PathBuf]) -> (sessions::Spend, sessions::Spend) {
    let now = sessions::wall_now();
    let Some(homes) = sessions::Homes::here() else {
        return spends(&[], now);
    };
    // A day more than are told of: where the day ends depends on the clock. The month is read, and the week is the first days of it.
    let window = Duration::from_secs((SPEND_MONTH as u64 + 1) * 86_400);
    let mut rows = Vec::new();
    for root in roots {
        for past in sessions::earlier(root, &homes, SPEND_SESSIONS, now) {
            if now.duration_since(past.at).is_ok_and(|age| age > window) {
                continue;
            }
            let Some(digest) = sessions::digest(&past) else { continue };
            let Some(usage) = digest.usage else { continue };
            let models = digest.models;
            rows.push(sessions::Used { product: past.product, root: root.clone(), at: past.at, usage, models, cost_nanos: digest.cost_nanos });
        }
    }
    spends(&rows, now)
}

/// What the agents used in the last days in these projects, where the projects are: on this computer, or
/// on the one that `far` is the way to. The days are those of this computer's clock, for it is what the
/// user reads the days by: the other computer tells how long ago each session was at work.
fn spend_in(far: Option<&Arc<Far>>, roots: &[PathBuf]) -> Result<(sessions::Spend, sessions::Spend), String> {
    match far {
        None => Ok(spend_read(roots)),
        Some(far) => {
            let told = far
                .ask(Question::Used {
                    roots: roots.iter().map(|root| far::text_of(root)).collect(),
                    most: SPEND_SESSIONS,
                    // A day more than are told of: where the day ends depends on the clock.
                    days: SPEND_MONTH as u32 + 1,
                })
                .map_err(|why| far::explained(&why, far.host()))?;
            let now = sessions::wall_now();
            let rows: Vec<sessions::Used> = told.used.iter().filter_map(|row| row.used(now)).collect();
            Ok(spends(&rows, now))
        }
    }
}

/// The sessions of a project that are over, where the project is: on this
/// computer, or on the one that `far` is the way to (and why not, when not).
fn earlier_in(far: Option<&Arc<Far>>, root: &Path, all: bool) -> Result<Vec<sessions::Past>, String> {
    match far {
        None => Ok(match sessions::Homes::here() {
            Some(homes) if all => sessions::earlier_everywhere(&homes, session_rows::READ_ALL, sessions::wall_now()),
            Some(homes) => sessions::earlier(root, &homes, session_rows::READ_PROJECT, sessions::wall_now()),
            None => Vec::new(),
        }),
        Some(far) => {
            let told = far
                .ask(Question::Earlier { root: far::text_of(root), most: session_rows::READ_PROJECT })
                .map_err(|why| far::explained(&why, far.host()))?;
            let now = sessions::wall_now();
            Ok(told.earlier.iter().map(|session| session.past(now)).collect())
        }
    }
}

/// The plus and the minus of a count of lines, each in its colour, as one
/// small text.
pub(super) fn counts_text(count: Option<&diff::Count>, theme: Theme) -> Option<gpui_kit::Div> {
    let count = count?;
    let mut line = div().flex_none().flex().items_center().gap(px(5.0)).text_size(px(11.0));
    if count.binary {
        return Some(line.text_color(theme.text_faint).child("binary"));
    }
    if count.added > 0 {
        line = line.child(div().text_color(theme.ok).child(format!("+{}", diff::thousands(count.added))));
    }
    if count.removed > 0 {
        line = line.child(div().text_color(theme.danger).child(format!("\u{2212}{}", diff::thousands(count.removed))));
    }
    if count.added + count.removed > 0 {
        line = line.child(
            div().flex().items_center().gap(px(1.0)).children(diff_cells(count.added, count.removed).into_iter().map(|cell| {
                div().w(px(4.0)).h(px(9.0)).rounded_full().bg(match cell {
                    Cell::Added => theme.ok,
                    Cell::Removed => theme.danger,
                    Cell::Plain => design::pressed(&theme, Tone::Raised),
                })
            })),
        );
    }
    Some(line)
}

/// A cell of the little bar that shows how a change divides into lines put in and lines taken out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cell {
    Added,
    Removed,
    Plain,
}

/// The five cells of that bar, as the divisions of a pull request are drawn: each side has as many as its share of the lines
/// comes to (rounded), a side that has any lines has at least one, and what no side has is plain.
fn diff_cells(added: usize, removed: usize) -> [Cell; 5] {
    let total = added + removed;
    let mut cells = [Cell::Plain; 5];
    if total == 0 {
        return cells;
    }
    let share = |part: usize| (part as f64 / total as f64 * 5.0).round() as usize;
    let mut green = if added > 0 { share(added).max(1) } else { 0 };
    let mut red = if removed > 0 { share(removed).max(1) } else { 0 };
    // The shares are rounded, so they can come to more than there are cells: the greater side gives way.
    while green + red > 5 {
        if green >= red {
            green -= 1;
        } else {
            red -= 1;
        }
    }
    for (ix, cell) in cells.iter_mut().enumerate() {
        *cell = if ix < green {
            Cell::Added
        } else if ix < green + red {
            Cell::Removed
        } else {
            Cell::Plain
        };
    }
    cells
}

/// A path cut to at most `most` letters from its middle: where the folders of it are what tells which it is, its start (which part
/// of the project) and its end (which folder) both stay, and what is between is said with a mark. `src/workspace/rail/panels/` in
/// 18 letters is `src/\u{2026}/rail/panels/`; one name too long for that has its own middle cut.
fn middle(path: &str, most: usize) -> String {
    let most = most.max(1);
    if path.chars().count() <= most {
        return path.to_string();
    }
    let parts: Vec<&str> = path.split_inclusive('/').collect();
    if parts.len() > 2 {
        for keep in (1..parts.len() - 1).rev() {
            let text = format!("{}\u{2026}/{}", parts[0], parts[parts.len() - keep..].concat());
            if text.chars().count() <= most {
                return text;
            }
        }
    }
    let chars: Vec<char> = path.chars().collect();
    let keep = most - 1;
    let (start, end) = (keep.div_ceil(2), keep / 2);
    format!("{}\u{2026}{}", chars[..start].iter().collect::<String>(), chars[chars.len() - end..].iter().collect::<String>())
}

// The head of the panel at the right (`files_view`): the switch between Files and Changes, the quiet name of the project, the chip of
// the pull request and the way to put the panel away. The lengths are design points, as the head is laid out in.
/// The room kept at each edge of the head, and between the switch, the name and the way to put the panel away.
const HEAD_EDGE: f32 = 8.0;
/// The switch with no count beside Changes (its two words, set as they are), and the way to put the panel away.
const HEAD_SWITCH: f32 = 133.0;
const HEAD_CLOSE: f32 = 22.0;
/// The count of the changed files beside Changes: a gap, and the room of each digit.
const HEAD_COUNT_GAP: f32 = 4.0;
const HEAD_DIGIT: f32 = 6.0;
/// The least the chip of the pull request is left before it goes: the dot and a letter or two, cut by an ellipsis.
const HEAD_CHIP_LEAST: f32 = 44.0;

/// What of the head of the panel at the right there is room for at `width`, with the way to put the panel away never left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct HeadFit {
    /// The count of the changed files beside Changes.
    pub count: bool,
    /// The chip of the pull request.
    pub chip: bool,
}

/// What the head of the panel keeps at a narrow `width`. It gives way in one order: the name of the project, which is only the room
/// that is left, goes first; then the words of the chip are cut with an ellipsis, down to `HEAD_CHIP_LEAST` (the chip lays itself out
/// by flex: that needs no deciding here); then the count beside Changes goes (`digits` is how many it has, none for no count); and
/// the chip itself goes last, for the foot of the Changes view has the pull request too. The way to put the panel away is none of
/// these: it is in the head at the narrowest the panel can be.
#[cfg(test)]
pub(super) fn head_fit(width: f32, digits: usize, chip: bool) -> HeadFit {
    head_fit_with(width, digits, chip, 0.0)
}

/// What the head of the panel at the right is bare of: the margins, the switch of Files and Changes and the way to put the panel away.
pub(super) const HEAD_BARE: f32 = 3.0 * HEAD_EDGE + HEAD_SWITCH + HEAD_CLOSE;

/// `head_fit` for a switch that is `extra` wider than Files and Changes alone: the tabs of plugins that stand in it keep their room
/// before the name, the chip and the count give way.
pub(super) fn head_fit_with(width: f32, digits: usize, chip: bool, extra: f32) -> HeadFit {
    let bare = HEAD_BARE + extra;
    let chip_room = HEAD_EDGE + HEAD_CHIP_LEAST;
    let count_room = if digits > 0 { HEAD_COUNT_GAP + HEAD_DIGIT * digits as f32 } else { 0.0 };
    let count = digits > 0 && width >= bare + count_room + if chip { chip_room } else { 0.0 };
    HeadFit { count, chip: chip && width >= bare + chip_room }
}

/// How high the words over a group of rows are, with the space over them that sets the group apart (no line does).
const GROUP: f32 = 34.0;

/// The words over a group of rows: a quiet caption, level with the tiles of the rows under it.
pub(super) fn heading(text: impl Into<SharedString>, theme: Theme) -> gpui_kit::Div {
    heading_with(None, text, theme)
}

/// The same with a dot before the words that says the group is live: it is lit while something is going on in it. It
/// does not breathe: a window that is idle stays idle.
fn heading_live(text: &'static str, live: bool, theme: Theme) -> gpui_kit::Div {
    heading_with(Some(widgets::dot(if live { theme.working() } else { theme.text_faint }, 6.0)), text, theme)
}

fn heading_with(lead: Option<gpui_kit::Div>, text: impl Into<SharedString>, theme: Theme) -> gpui_kit::Div {
    div()
        .flex_none()
        .h(px(GROUP))
        .pt(px(design::MD))
        .px(px(design::SM))
        .flex()
        .items_center()
        .gap(px(6.0))
        .text_size(px(11.0))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(theme.text_faint)
        .children(lead)
        .child(text.into())
}

/// A line that says something that is not a row: a trouble, a note.
pub(super) fn said(text: impl Into<SharedString>, theme: Theme) -> gpui_kit::Div {
    div().flex_none().px(px(11.0)).py(px(5.0)).text_size(px(11.5)).text_color(theme.text_faint).child(text.into())
}

/// What a group says when there is nothing in it: a quiet picture and one line (`controls::state_block`).
fn quiet(icon: &'static str, text: impl Into<SharedString>, theme: Theme) -> StateBlock {
    state_block(Phase::Empty, Room::Panel, text, &theme).icon(icon)
}

/// What a panel says of a tab whose computer is not in the config any more: the sentence, and the line under it that says what to do
/// about it. `what` is what the panel cannot read without the computer ("sessions", "files").
fn computer_gone_words(machine: &str, what: &str) -> (String, String) {
    (format!("{machine} is not in the config any more"), format!("Add it again to read its {what}"))
}

/// The panel of a tab whose computer is not in the config any more: a failure whose button opens Settings at Computers, where it is
/// added again. `name` is the button's name for scripted runs.
pub(super) fn computer_gone(machine: &str, what: &str, name: &'static str, theme: Theme, cx: &mut Context<Workspace>) -> StateBlock {
    let (title, line) = computer_gone_words(machine, what);
    let open = Way::new(name, "Open Computers", cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(WorkspaceEvent::AddComputer)));
    StateBlock::failed(Room::Panel, title, Why::plain(line), open, &theme)
}

/// What the Changes list says when there is nothing in it, in one line: that nothing has changed, or, in a folder that is in no git
/// repository, that changes, commits and pull requests need git while Undo works without it.
fn nothing_changed(in_repository: bool) -> &'static str {
    if in_repository {
        "Nothing has changed since the last commit"
    } else {
        "Changes, commits and pull requests need git. Undo works without it."
    }
}

/// The line under that: what the Changes list is for, and, in a folder that is in no git repository, the words that start one. They
/// are only said: nothing here runs `git init`.
fn nothing_changed_hint(in_repository: bool) -> &'static str {
    if in_repository { "What you change shows here, to review and commit" } else { "Run git init in this folder to start one" }
}

/// The button of a panel that has no folder to show: the list of projects, where the folder is chosen (the chip in the head of the
/// panels opens the same one).
pub(super) const GO_TO_PROJECT: &str = "Go to a Project";

/// What the Sessions list says of itself when it is empty: what it is for (the one button under it starts a thread).
const SESSIONS_ARE_FOR: &str = "Your agents' sessions show here, to open again";

/// What the line of an agent that is asked when it is clicked offers on its right (`ask_row`), by where it stands: before it was asked, to
/// load its sessions (the word says what the click does, which is to start the agent for a moment; `Show` was read as unfolding a list that
/// is there already), when it did not say, to retry, once it has, to refresh, and while it is asked, nothing.
fn ask_offer(asking: bool, failed: bool, kept: bool) -> Option<&'static str> {
    match (asking, failed, kept) {
        (true, _, _) => None,
        (false, true, _) => Some("Retry"),
        (false, false, true) => Some("Refresh"),
        (false, false, false) => Some("Load"),
    }
}

/// A row that stands for the ones that are not listed: the three dots where a mark would be, and how many there are.
fn fold_row(text: impl Into<SharedString>, theme: Theme) -> gpui_kit::Div {
    div()
        .w_full()
        .flex_none()
        .h(px(32.0))
        .pl(px(10.0))
        .pr(px(6.0))
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(div().size(px(22.0)).flex_none().flex().items_center().justify_center().child(glyph(assets::MORE, crate::controls::ICON_SMALL, theme.text_faint)))
        .child(div().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text_faint).child(text.into()))
}

/// Which heading of the Earlier list a session is under, by the day it was last at work on the clock of the one who looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Day {
    Today,
    Yesterday,
    ThisWeek,
    Older,
}

impl Day {
    fn label(self) -> &'static str {
        match self {
            Day::Today => "Today",
            Day::Yesterday => "Yesterday",
            Day::ThisWeek => "Earlier this week",
            Day::Older => "Older",
        }
    }

    /// The group of what happened at `then`, as `now` sees it: by calendar days of a clock `offset` seconds ahead of UTC,
    /// so that what was done at one in the night is yesterday's for the one who sits up, and not a day and a half old.
    /// What is in the future (two clocks that differ) is today's; two to six days back is this week's; the rest is older.
    fn of(now: SystemTime, then: SystemTime, offset: i64) -> Day {
        let day = |at: SystemTime| {
            let secs = at.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
            (secs + offset).div_euclid(86_400)
        };
        match day(now) - day(then) {
            ..=0 => Day::Today,
            1 => Day::Yesterday,
            2..=6 => Day::ThisWeek,
            _ => Day::Older,
        }
    }
}

/// A thin bar that is `fill` (of 0 to 1) full: in the colour of a window that is nearly used up, from 80 and from 95 percent.
/// It is 44 points when there is room and gives way (to 12) when the card is narrow, so that the percentages are not pushed out of the block of the usage.
fn limit_bar(fill: f32, percent: u32, theme: Theme) -> gpui_kit::Div {
    const WIDTH: f32 = 44.0;
    let colour = if percent >= 95 {
        theme.danger
    } else if percent >= 80 {
        theme.warn
    } else {
        theme.text_dim
    };
    div()
        .w(px(WIDTH))
        .min_w(px(12.0))
        .h(px(4.0))
        .rounded_full()
        .tone(&theme, Tone::Sunken)
        .child(div().h_full().w(gpui_kit::relative(fill.clamp(0.0, 1.0))).rounded_full().bg(colour))
}

/// A line of the limits of one agent: its mark, the 5 hours and the week each with a bar and what is used (and a dot
/// where it is going faster than its time), and then when it resets: dim, and how old it is, when it was told a while ago.
fn limits_row(ix: usize, name: &'static str, said: &limits::Said, theme: Theme) -> gpui_kit::AnyElement {
    let face = match crate::mark::auto_logo(name) {
        Some(path) => widgets::Face::Logo(path),
        None => widgets::Face::Initials(rail::monogram(name)),
    };
    let agent = probe::slug(name, || "agent".to_string());
    let window = |label: &'static str, part: &Option<limits::Part>| {
        part.as_ref().map(|part| {
            let agent = agent.clone();
            let cell = div()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(div().flex_none().text_color(theme.text_faint).child(label))
                .child(limit_bar(part.fill, part.percent, theme))
                .child(div().flex_none().text_color(theme.text_dim).child(SharedString::from(format!("{}%", part.percent))))
                .when(part.pace == limits::Pace::Over, |this| this.child(div().flex_none().size(px(5.0)).rounded_full().bg(theme.warn)));
            probe::named(cell, move || format!("card-limits-{agent}-{label}"))
        })
    };
    let at = said.old.clone().or_else(|| said.resets.as_ref().map(|at| format!("resets {at}")));
    let line = div()
        .id(("card-limits", ix))
        .w_full()
        .h(px(18.0))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.0))
        .text_size(px(11.0))
        .tooltip(widgets::tip_with(format!("{name}: limits"), said.text(), theme))
        .child(widgets::disc(14.0, crate::mark::auto_rgb(name), face, None, theme))
        .children(window("5h", &said.five))
        .children(window("week", &said.week))
        .children(at.map(|at| div().flex_1().min_w_0().truncate().text_color(theme.text_faint).child(SharedString::from(at))));
    probe::named(line, move || format!("card-limits-{}", probe::slug(name, || "agent".to_string()))).into_any_element()
}

/// The chart of what the agents used in the last days (`spend_foot`) is this high all told, with the letter of the day under each bar.
const USAGE_CHART: f32 = 32.0;
/// The line the letter of a day takes, and the gap between it and its bar: what the chart has left is the room of the bars.
const USAGE_LETTER: f32 = 11.0;
const USAGE_GAP: f32 = 1.0;
/// How far the block of the usage is from the sides and the foot of the panel: as far as the list of sessions above it is from the sides,
/// so that the rows and the block have one edge.
const USAGE_INSET: f32 = 6.0;
/// How far in from the left and from the right of the column the sessions' rows stand when they are a section of it (the tabs' rows are
/// inset by 8 and have 8 of their own: the pictures of the two stand over each other), and the foot of the usage under them.
const SIDE_ROWS_LEFT: f32 = 10.0;
const SIDE_ROWS_RIGHT: f32 = 3.0;

/// How tall the bar of a day is: the day that used the most reaches the top of the room the chart has for bars (so that it never
/// rises into the head above the chart), and a day that used nothing is still a stub, so that it is a day in the row.
fn usage_bar(total: u64, most: u64) -> f32 {
    (total as f32 / most.max(1) as f32 * (USAGE_CHART - USAGE_LETTER - USAGE_GAP)).max(2.0)
}

/// How tall the bar of a day is in the chart of 30 days, which has no letters under its bars: the whole room of the chart.
fn usage_bar_plain(total: u64, most: u64) -> f32 {
    (total as f32 / most.max(1) as f32 * USAGE_CHART).max(2.0)
}

/// What the open fold of the usage leaves of a card for what is not in it (its head, the list of sessions, the limits above the
/// fold): the body of the fold is no taller than the card is over this, and scrolls past it, so that a short card still has a list.
const USAGE_ROOM: f32 = 330.0;
/// The body is at least this tall, which is the switch and the chart.
const USAGE_BODY_LEAST: f32 = 96.0;
/// The columns of a row of the models, as wide as `1.2M` and `$1,284` are in the type of the rows: the numbers are right-aligned in them.
const MODEL_TOKENS: f32 = 38.0;
const MODEL_COST: f32 = 46.0;

/// What the fold of the Usage block is asked to be (`Workspace::spend_block`).
#[derive(Clone, Copy)]
struct Shown {
    open: bool,
    /// The days are the last 30 and not the last 7.
    month: bool,
    /// When it is: the list prices say that they are old.
    now: SystemTime,
    /// How tall the card is.
    room: f32,
}

type OnClick = std::rc::Rc<dyn Fn(&ClickEvent, &mut Window, &mut gpui_kit::App)>;

/// What a click on a part of the fold does: its head opens it and shuts it, and the two choices of its switch pick the days.
#[derive(Clone)]
struct Clicks {
    toggle: OnClick,
    week: OnClick,
    month: OnClick,
}

#[cfg(all(test, feature = "offscreen"))]
impl Clicks {
    /// Clicks that do nothing, for a test that lays the fold out.
    fn none() -> Clicks {
        let nothing: OnClick = std::rc::Rc::new(|_, _, _| {});
        Clicks { toggle: nothing.clone(), week: nothing.clone(), month: nothing }
    }
}

/// What the head of the fold says while it is shut: what was used today and in the days that it is told for. It is one short line.
fn usage_line(spend: &sessions::Spend, spent_said: &dyn Fn(&sessions::Kinds) -> String) -> String {
    // words-allow: A count of the days that the usage window holds (7 or 30), not how long ago anything was
    format!("{} today \u{b7} {} in {} days", sessions::tokens_said(spend.today().total()), spent_said(&spend.all()), spend.days.len())
}

/// The two choices of the days, "7 days" and "30 days": a small switch in the well of the block, the one that is chosen raised.
fn period_switch(month: bool, clicks: &Clicks, theme: Theme) -> gpui_kit::AnyElement {
    let choice = |name: &'static str, label: &'static str, active: bool, click: &OnClick| {
        let click = click.clone();
        probe::named(
            controls::segment(name, label, active, theme)
                .h(px(22.0))
                .px(px(design::SM))
                .text_size(px(11.5))
                .on_click(move |event, window, cx| click(event, window, cx)),
            move || name.to_string(),
        )
    };
    div()
        .flex_none()
        .w_full()
        .px(px(design::XS))
        .flex()
        .child(
            controls::segmented(theme)
                .child(choice("card-usage-7d", "7 days", !month, &clicks.week))
                .child(choice("card-usage-30d", "30 days", month, &clicks.month)),
        )
        .into_any_element()
}

/// A bar for each day, the oldest first. A week has the letter of the day under each bar; a month has no room for 30 letters, and its
/// bars take the room of the letters, so that the block is as tall with one as with the other.
fn usage_chart(spend: &sessions::Spend, spent_said: &dyn Fn(&sessions::Kinds) -> String, theme: Theme) -> gpui_kit::AnyElement {
    let most = spend.days.iter().map(sessions::Kinds::total).max().unwrap_or(0);
    let lettered = spend.days.len() <= SPEND_DAYS;
    const LETTERS: [&str; 7] = ["S", "M", "T", "W", "T", "F", "S"];
    let bars = spend.days.iter().enumerate().rev().map(|(ago, kinds)| {
        let total = kinds.total();
        let when = match ago {
            0 => "Today".to_string(),
            1 => "Yesterday".to_string(),
            n => crate::elapsed::ago(n as u64 * 86_400),
        };
        let said = if total == 0 { "nothing".to_string() } else { spent_said(kinds) };
        let bar = div()
            .h(px(if lettered { usage_bar(total, most) } else { usage_bar_plain(total, most) }))
            .rounded(px(design::R_SMALL))
            // Neutral: the accent is today's bar and nothing else, as it was.
            .bg(if ago == 0 {
                // accent: owed — today's bar in the chart of the week is the accent, which tells a state (B6)
                theme.accent
            } else if total == 0 {
                design::pressed(&theme, Tone::Sunken)
            } else {
                theme.text_faint
            });
        let bar = if lettered { bar.w(px(14.0)) } else { bar.w_full().max_w(px(14.0)) };
        probe::named(
            div()
                .id(("card-usage-day", ago))
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_end()
                .gap(px(USAGE_GAP))
                .tooltip(widgets::tip_with(when, said, theme))
                .child(bar)
                .children(lettered.then(|| {
                    div().text_size(px(9.5)).line_height(px(USAGE_LETTER)).text_color(theme.text_faint).child(LETTERS[spend.weekday(ago)])
                })),
            move || format!("card-usage-day-{ago}"),
        )
    });
    div().flex_none().w_full().h(px(USAGE_CHART)).px(px(design::XS)).flex().items_end().gap(px(if lettered { 4.0 } else { 2.0 })).children(bars).into_any_element()
}

/// What the Usage block says the tokens would have cost, and what its tooltip says: what it would come to at the prices that the vendors
/// list, as sure as it is (`pricing::headline`), and which rows are not in it. None where no model has a price.
fn cost_words(spend: &sessions::Spend, rows: &[ModelRow], now: SystemTime) -> Option<(String, String)> {
    let worth = pricing::worth(spend.models.iter().map(|part| (part.model.as_deref(), &part.usage)));
    let amount = pricing::headline(&worth)?;
    let unpriced: Vec<String> = rows.iter().filter(|row| row.cents.is_none()).map(|row| row.name.clone()).collect();
    Some((format!("{amount} at API list prices"), pricing::tip(now, &unpriced)))
}

/// The line that says what the tokens would cost at list prices (`cost_words`): in the words of the block, and with a tooltip
/// that says what it is and what it is not.
fn cost_line(said: String, tip: String, theme: Theme) -> gpui_kit::AnyElement {
    probe::named(
        div()
            .id("card-usage-cost")
            .flex_none()
            .w_full()
            .px(px(design::XS))
            .truncate()
            .text_size(px(11.5))
            .text_color(theme.text_dim)
            .tooltip(widgets::tip_with("API list prices".to_string(), tip, theme))
            .child(SharedString::from(said)),
        || "card-usage-cost".to_string(),
    )
    .into_any_element()
}

/// The word over a group of rows in the open fold, as the "Usage" in its head is said.
fn group_head(word: &'static str, theme: Theme) -> gpui_kit::AnyElement {
    div()
        .flex_none()
        .w_full()
        .px(px(design::XS))
        .pt(px(design::XS))
        .text_size(px(11.0))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(theme.text_faint)
        .child(word)
        .into_any_element()
}

/// A model of the Models rows: what it is called, what it used, and what that comes to at list prices where there is a price for it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ModelRow {
    /// The name said short (`sonnet 5.5`), or `other` for the turns that said no model.
    name: String,
    /// Every id that this row is of: one model is one row whatever date or route its id ends in. None for the row of `other`.
    ids: Vec<String>,
    tokens: u64,
    /// The price at the list, in cents; none when any of what the row is of has no price.
    cents: Option<u64>,
}

impl ModelRow {
    /// What a tooltip says under the name: the ids that the agents wrote, or what `other` is.
    fn said_of(&self) -> String {
        if self.ids.is_empty() {
            "Turns that did not say which model they ran on.".to_string()
        } else {
            self.ids.join(", ")
        }
    }
}

/// The models of the days as rows, the one that used most first. Ids that are said the same short are one row; the turns that said no
/// model are the row `other`, which never gets the name of a model, and is last where it ties.
fn model_rows(models: &[sessions::ByModel]) -> Vec<ModelRow> {
    let mut rows: Vec<ModelRow> = Vec::new();
    for part in models {
        let (name, id) = match &part.model {
            Some(id) => (pricing::short_name(id), Some(id.clone())),
            None => ("other".to_string(), None),
        };
        let cents = id.as_deref().and_then(|id| pricing::cost_cents(id, &part.usage));
        match rows.iter_mut().find(|row| row.name == name && row.ids.is_empty() == id.is_none()) {
            Some(row) => {
                row.tokens = row.tokens.saturating_add(part.usage.total());
                row.cents = row.cents.zip(cents).map(|(sum, more)| sum.saturating_add(more));
                row.ids.extend(id);
            }
            None => rows.push(ModelRow { name, ids: id.into_iter().collect(), tokens: part.usage.total(), cents }),
        }
    }
    rows.sort_by(|a, b| {
        b.tokens.cmp(&a.tokens).then_with(|| a.ids.is_empty().cmp(&b.ids.is_empty())).then_with(|| a.name.cmp(&b.name))
    });
    rows
}

/// A row of the models: its name (cut short with an ellipsis where it is long), and what it used and what that comes to, in
/// columns that are right-aligned so that the numbers stand one over the other.
fn model_line(ix: usize, row: &ModelRow, theme: Theme) -> gpui_kit::AnyElement {
    let cell = |part: &'static str, width: f32, said: String| {
        probe::named(
            div().flex_none().w(px(width)).flex().justify_end().text_color(theme.text_faint).child(SharedString::from(said)),
            move || format!("card-usage-model-{ix}-{part}"),
        )
    };
    probe::named(
        div()
            .id(("card-usage-model", ix))
            .flex_none()
            .w_full()
            .flex()
            .items_center()
            .gap(px(8.0))
            .px(px(design::XS))
            .text_size(px(11.5))
            .tooltip(widgets::tip_with(row.name.clone(), row.said_of(), theme))
            .child(probe::named(
                div().flex_1().min_w_0().truncate().text_color(theme.text_dim).child(SharedString::from(row.name.clone())),
                move || format!("card-usage-model-{ix}-name"),
            ))
            .child(cell("tokens", MODEL_TOKENS, sessions::tokens_said(row.tokens)))
            .child(cell("cost", MODEL_COST, row.cents.map(pricing::cost_said).unwrap_or_default())),
        move || format!("card-usage-model-{ix}"),
    )
    .into_any_element()
}

/// The tile of an agent at the head of a row of the Sessions panel: a small rounded square, the same wherever an agent is shown.
pub(super) fn session_badge(
    tint: impl Into<widgets::Tint>,
    face: widgets::Face,
    ring: Option<Hsla>,
    theme: Theme,
) -> gpui_kit::Div {
    widgets::brand_tile(calm::TILE, design::R_SMALL, tint, face, ring, theme)
}

/// What a row of the Running list calls its session: the name the person gave its tab, else what it does or asks
/// (`activity::View::telling_line`), else what it said, what it was asked, or where it is, and else the agent's own title.
/// Empty and whitespace-only strings in any slot are skipped so the row is never blank.
fn running_title(named: Option<&str>, agent: &rail::Agent) -> String {
    let telling = agent.say(|view| view.telling_line());
    tabs::first_non_empty(
        [
            named,
            telling.as_deref(),
            agent.message.as_deref(),
            agent.task.as_deref(),
            agent.place.as_deref(),
        ],
        agent.title(),
    )
}

/// What the tooltip of an earlier session says: the whole of its title (or of the name it was given), and under it what there
/// is more to tell: what was asked first when it has a name, how it ended, and what it used. What a click does is not said: a row
/// that is pointed at shows it.
fn earlier_tip(title: &str, first: &str, named: bool, recap: Option<&str>, used: Option<sessions::Usage>) -> (String, String) {
    let sentence = |text: &str| {
        let text = text.trim();
        if text.ends_with(['.', '!', '?', '\u{2026}']) { text.to_string() } else { format!("{text}.") }
    };
    let mut told = Vec::new();
    if named {
        told.push(format!("First asked: {}", sentence(first)));
    }
    if let Some(recap) = recap.filter(|recap| !recap.trim().is_empty()) {
        told.push(format!("It ended: {}", sentence(recap)));
    }
    if let Some(usage) = used {
        told.push(format!(
            "Used {} tokens ({} written, {} read for the first time){}.",
            sessions::tokens_said(usage.total()),
            sessions::tokens_said(usage.out),
            sessions::tokens_said(usage.fresh),
            if usage.cached > 0 { format!(", and read {} more from its cache", sessions::tokens_said(usage.cached)) } else { String::new() },
        ));
    }
    (title.to_string(), told.join(" "))
}

/// A row that is the one in front: a tone, the one the sidebar gives the tab that is in front.
fn picked_row(row: Stateful<gpui_kit::Div>, theme: Theme) -> Stateful<gpui_kit::Div> {
    row.selected_tone(&theme, Tone::Raised)
}

/// A small button with a picture and a word, in the line of a row: what a row can be asked to do besides its click. It is a
/// quiet tone with no stroke, a step lit more than a row that is picked.
fn small_action(id: impl Into<ElementId>, icon: &'static str, label: impl Into<SharedString>, theme: Theme) -> Stateful<gpui_kit::Div> {
    let quiet = design::quiet(&theme);
    div()
        .id(id)
        .h(px(20.0))
        .px(px(design::SM))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(design::XS))
        .rounded(px(design::R_SMALL))
        .cursor_pointer()
        .bg(quiet.fill)
        .text_size(px(11.0))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(quiet.ink)
        .hover(move |style| style.bg(quiet.hover))
        .active(move |style| style.bg(quiet.pressed))
        .child(glyph(icon, controls::ICON_SMALL, quiet.ink))
        .child(label.into())
}

/// A small button with words in it: the one that does the thing (Primary: the one fill of the place), or the one that does not
/// (Ghost: words, and a tone when it is pointed at).
pub(super) fn small_button(id: impl Into<ElementId>, label: impl Into<SharedString>, primary: bool, theme: Theme) -> Stateful<gpui_kit::Div> {
    let button = div()
        .id(id)
        .h(px(22.0))
        .px(px(9.0))
        .flex_none()
        .flex()
        .items_center()
        .rounded_full()
        .cursor_pointer()
        .text_size(px(11.5))
        .font_weight(gpui_kit::FontWeight::MEDIUM);
    if primary {
        let primary = design::primary(&theme);
        button.bg(primary.fill).text_color(primary.ink).hover(move |style| style.bg(primary.hover)).active(move |style| style.bg(primary.pressed)).child(label.into())
    } else {
        button.text_color(theme.text_dim).hover_tone(&theme, Tone::Raised).pressed_tone(&theme, Tone::Raised).child(label.into())
    }
}

impl Workspace {
    // ---- which view --------------------------------------------------------

    /// A panel is shown, and shows this: the sessions in the panel at the left, the files or the changes in the one at the
    /// right. Whichever it is, the panel at the other side is left as it was, open or shut: this is how the palette, the
    /// keys, a notification or a review comment reach a view, and none of them has a reason to put the other one away.
    pub(super) fn card_open(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        let side = if view == View::Sessions { files_panel::Side::Left } else { files_panel::Side::Right };
        let opened = match side {
            files_panel::Side::Left => !std::mem::replace(&mut self.files.sessions.open, true),
            files_panel::Side::Right => !std::mem::replace(&mut self.files.open, true),
        };
        if view == View::Sessions {
            // What is seen first is what is there now.
            if opened {
                self.files.card.earlier = None;
                self.files.card.heard = None;
            }
            // Asked for, the sessions are shown: a section that was folded to its head (in the sidebar) comes back.
            self.files.sessions.folded = false;
            self.card_follow(cx);
        } else {
            self.card_show(view, window, cx);
        }
        if opened {
            self.touch(cx);
            self.say_if_no_room(side, window, cx);
        }
        cx.notify();
    }

    /// The panel at the right shows this (the files or the changes) from now on.
    fn card_show(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.card.view != view {
            self.files.card.view = view;
            // Where a file is looked for is only there among the files.
            if view != View::Files
                && self.files.search.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window))
            {
                self.focus_current(window, cx);
            }
            // What is seen first is what is there now.
            if view == View::Changes {
                self.files.card.counted = None;
            }
            self.touch(cx);
        }
        self.card_follow(cx);
        cx.notify();
    }

    /// Keeps what the panels show up to date: the sessions that are over are
    /// read again now and then, and the changes are counted when they are
    /// other than they were. Called with every frame, and every little while,
    /// and it does something only when something is different.
    pub(super) fn card_follow(&mut self, cx: &mut Context<Self>) {
        self.plugin_tab_follow(cx);
        let root = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf());
        // What is looked at is a change in the project that is shown.
        if self.files.card.peek.as_ref().is_some_and(|peek| Some(&peek.root) != root.as_ref()) {
            self.files.card.peek = None;
        }
        self.files.card.resumed.retain(|(_, pane)| self.panes.contains_key(pane));
        self.card_refresh_peek(false, cx);
        let Some(root) = root else { return };
        // What is on another computer is asked of it, when it can be.
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        if self.files.sessions.open {
            let sessions_root = self.sessions_root().unwrap_or_else(|| root.clone());
            self.card_read_marks(cx);
            self.card_read_earlier(&sessions_root, cx);
            self.card_hear_agents(&sessions_root, cx);
            self.card_read_spend(&sessions_root, cx);
            self.card_read_limits(cx);
        }
        if self.files.open && self.files.card.view == View::Changes {
            self.card_count_changes(&root, false, cx);
        }
        if self.files.open {
            // The checks of the pull request, while the panel is there to show them; and what git says of the changes, while
            // they are what the panel shows.
            self.ship_poll(&root, cx);
            if self.files.card.view == View::Changes {
                self.ship_follow(&root, cx);
            }
        }
    }

    /// The button of a trouble in reading the earlier sessions: read them again now, not when they are due.
    pub(super) fn card_again(&mut self, cx: &mut Context<Self>) {
        self.files.card.earlier = None;
        self.card_follow(cx);
        cx.notify();
    }

    /// Git has said what has changed, after the files were seen to change (see `card_woken`): the change that is looked
    /// at is read again, whatever the time since it was, and so are the lines of the list when it is what is shown. A
    /// file that was written in does not change the list, only its lines.
    pub(super) fn card_catch_up(&mut self, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.files.card.woken) {
            return;
        }
        self.ship_woke();
        self.card_refresh_peek(true, cx);
        let root = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf());
        if let Some(root) = root
            && self.files.open
            && self.files.card.view == View::Changes
            && !(self.machine.is_some() && self.far.is_none())
        {
            self.card_count_changes(&root, true, cx);
        }
    }

    // ---- sessions ----------------------------------------------------------

    /// Has what the agents used lately read, out of the way of the window, now and then: the files of this
    /// computer's agents, or what another computer says of the files it has.
    fn card_read_spend(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.files.card.spending.is_some() || (self.machine.is_some() && self.far.is_none()) {
            return;
        }
        if self.files.card.spend.as_ref().is_some_and(|spent| spent.at.elapsed() < SPEND_FOR) {
            return;
        }
        let mut roots: Vec<PathBuf> = self.projects.recents.list().iter().take(SPEND_PROJECTS).cloned().collect();
        if !roots.iter().any(|known| known == root) {
            roots.push(root.to_path_buf());
        }
        let far = self.far.clone();
        self.files.card.spending = Some(cx.spawn(async move |this, cx| {
            let read = cx.background_executor().spawn(async move { spend_in(far.as_ref(), &roots) }).await;
            let _ = this.update(cx, |this, cx| {
                this.files.card.spending = None;
                let (spend, trouble) = match read {
                    Ok(spend) => (spend, None),
                    // A Cursio over there that is older does not know the question, and that is said. Any
                    // other trouble (it is not reached) is told by the sessions, which ask it as well; what
                    // was known stays.
                    Err(why) if why.contains("older than this one") => ((sessions::Spend::default(), sessions::Spend::default()), Some(why)),
                    Err(_) => match this.files.card.spend.take() {
                        Some(known) => ((known.week, known.month), known.trouble),
                        None => ((sessions::Spend::default(), sessions::Spend::default()), None),
                    },
                };
                let changed = this.files.card.spend.as_ref().map(|spent| (&spent.week, &spent.month, &spent.trouble)) != Some((&spend.0, &spend.1, &trouble));
                this.files.card.spend = Some(Spent { week: spend.0, month: spend.1, at: Instant::now(), trouble });
                if changed {
                    cx.notify();
                }
            });
        }));
    }

    /// Has the limits of the agents read, out of the way of the window: not more than once a minute, whichever of the
    /// card and the rail asks, and not while Cursio is not the app in front (see `limits::wanted`).
    fn card_read_limits(&mut self, cx: &mut Context<Self>) {
        if self.files.card.limiting.is_some() || self.machine.is_some() || !limits::wanted() {
            return;
        }
        self.files.card.limiting = Some(cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async { limits::poll() }).await;
            let _ = this.update(cx, |this, cx| {
                this.files.card.limiting = None;
                if found.is_some() {
                    cx.notify();
                }
            });
        }));
    }

    fn card_read_earlier(&mut self, root: &Path, cx: &mut Context<Self>) {
        let all = self.session_all();
        let fresh = self
            .files
            .card
            .earlier
            .as_ref()
            .is_some_and(|earlier| earlier.root == root && earlier.all == all && earlier.at.elapsed() < EARLIER_FOR);
        if fresh || self.files.card.reading.is_some() {
            return;
        }
        let root = root.to_path_buf();
        let far = self.far.clone();
        self.files.card.reading = Some(cx.spawn(async move |this, cx| {
            let asked = root.clone();
            let read = cx.background_executor().spawn(async move { earlier_in(far.as_ref(), &asked, all) }).await;
            let _ = this.update(cx, |this, cx| {
                this.files.card.reading = None;
                let (list, trouble) = match read {
                    Ok(list) => (list, None),
                    Err(why) => (Vec::new(), Some(why)),
                };
                // Another computer's clock is not ours: what was told is how long ago, so a
                // session is the same one when it is the same to the minute.
                let key = |list: &[sessions::Past]| -> Vec<(String, String, PathBuf, u64)> {
                    list.iter()
                        .map(|past| {
                            let at = past.at.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs() / 60;
                            (past.id.clone(), past.title.clone(), past.cwd.clone(), at)
                        })
                        .collect()
                };
                let same = this.files.card.earlier.as_ref().is_some_and(|earlier| {
                    earlier.root == root && earlier.all == all && earlier.trouble == trouble && key(&earlier.list) == key(&list)
                });
                // What was read of their files stays while the list is read again.
                let digests = this
                    .files
                    .card
                    .earlier
                    .as_ref()
                    .filter(|earlier| earlier.root == root)
                    .map(|earlier| earlier.digests.clone())
                    .unwrap_or_default();
                let id = NEXT_EARLIER_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                this.files.card.earlier = Some(Earlier { id, root, all, list, trouble, at: Instant::now(), digests });
                if !same {
                    cx.notify();
                }
                this.card_read_digests(cx);
            });
        }));
    }

    /// The agents that are asked which sessions they have in the project: those of the chat list that are on this computer,
    /// or, for a project that is on another one, those that it said it can ask (none until it has said).
    fn card_askers(&self) -> Vec<asked::Asker> {
        if self.machine.is_none() {
            return asked::askers(&self.candidates, &self.found);
        }
        self.files.card.there.as_ref().map(|there| there.askers.clone()).unwrap_or_default()
    }

    /// Whether it is known which agents the computer that the project is on can be asked about. When it is not, or not
    /// lately, it is asked (out of the way of the window, and one asking at a time), and the agents are looked at as soon
    /// as it has said; a computer that cannot be reached, or whose Cursio is older and does not know the question, is
    /// not asked again for a while, and says so in one line.
    fn card_know_askers(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(far) = self.far.clone() else { return false };
        if self.files.card.there.as_ref().is_some_and(|there| !there.stale()) {
            return true;
        }
        if self.files.card.rostering.is_some() {
            return self.files.card.there.is_some();
        }
        let host = far.host().to_string();
        self.files.card.rostering = Some(cx.spawn(async move |this, cx| {
            let told = cx.background_executor().spawn(async move { far.ask(Question::Askers) }).await;
            let _ = this.update(cx, |this, cx| {
                this.files.card.rostering = None;
                // What was known stays when it could not be asked again.
                let known = this.files.card.there.take().map(|there| there.askers).unwrap_or_default();
                this.files.card.there = Some(There::of(told.map(|told| told.askers), known, &host, Instant::now()));
                cx.notify();
                // Only what is shown is looked at: nothing is asked for a panel that is closed.
                if this.files.sessions.open {
                    let shown = this.sessions_root();
                    if let Some(root) = shown {
                        this.card_hear_agents(&root, cx);
                    }
                }
            });
        }));
        self.files.card.there.is_some()
    }

    /// Has what the agents said they had read, out of the way of the window: what was kept of their answers, so that it is
    /// shown at once, and then the agents that are due are asked: here, or over the connection to the computer that the
    /// project is on, whose agents they are.
    fn card_hear_agents(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.files.card.hearing.is_some() {
            return;
        }
        if self.machine.is_some() && !self.card_know_askers(cx) {
            return;
        }
        let askers = self.card_askers();
        let machine = self.machine.clone();
        let of: Vec<String> = askers.iter().map(|asker| asker.name.clone()).collect();
        let fresh = self
            .files
            .card
            .heard
            .as_ref()
            .is_some_and(|heard| heard.root == root && heard.of == of && heard.at.elapsed() < HEARD_FOR);
        if fresh {
            return;
        }
        let root = root.to_path_buf();
        self.files.card.hearing = Some(cx.spawn(async move |this, cx| {
            let asked_of = root.clone();
            let (roots, caches) = cx
                .background_executor()
                .spawn(async move {
                    let dir = crate::config::data_dir();
                    let mut roots = vec![asked_of.clone()];
                    // (Over there a link is for the computer there to say: it tells the folder as it was asked about.)
                    if machine.is_none() {
                        if let Ok(real) = asked_of.canonicalize()
                            && real != asked_of
                        {
                            roots.push(real);
                        }
                        for copy in projects::copies_of(&asked_of) {
                            if let Ok(real) = copy.root.canonicalize()
                                && real != copy.root
                                && !roots.contains(&real)
                            {
                                roots.push(real);
                            }
                            if !roots.contains(&copy.root) {
                                roots.push(copy.root);
                            }
                        }
                    }
                    let caches: Vec<asked::Cache> = askers
                        .iter()
                        .filter_map(|asker| asked::load(&dir, machine.as_deref(), &asker.name, &asked_of))
                        .collect();
                    (roots, caches)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.files.card.hearing = None;
                let same = this
                    .files
                    .card
                    .heard
                    .as_ref()
                    .is_some_and(|heard| heard.root == root && heard.of == of && heard.caches == caches);
                let id = NEXT_HEARD_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                this.files.card.heard = Some(Heard { id, root: root.clone(), roots, of, caches, at: Instant::now() });
                if !same {
                    cx.notify();
                }
                this.card_ask_due(&root, cx);
            });
        }));
    }

    /// Asks the agents that are due, in the background: each at most once in ten minutes for a project (what was kept of
    /// the last answer says, for the runs before this one, and what was tried in this run, for it was no answer). The
    /// ones that a package runner would fetch are not asked by themselves: a click does that.
    fn card_ask_due(&mut self, root: &Path, cx: &mut Context<Self>) {
        #[cfg(feature = "offscreen")]
        if crate::widgets::deterministic_clock() {
            return;
        }
        let now = asked::unix_now();
        // What was kept is what says who is due: it is not known for a project that is not the one that was read.
        if self.files.card.heard.as_ref().is_none_or(|heard| heard.root != root) {
            return;
        }
        for asker in self.card_askers().into_iter().filter(|asker| !asker.on_click) {
            // A few at a time: each is a program, and a thread of the window that waits for it. The next one is asked
            // when one has answered.
            if self.files.card.asking.len() >= asked::AT_ONCE {
                break;
            }
            let tried =
                self.files.card.tried.get(&(asker.name.clone(), root.to_path_buf())).is_some_and(|at| at.elapsed() < asked::EVERY);
            let busy = self.files.card.asking.iter().any(|asking| asking.name == asker.name && asking.root == root);
            let kept = self
                .files
                .card
                .heard
                .as_ref()
                .filter(|heard| heard.root == root)
                .and_then(|heard| heard.caches.iter().find(|cache| cache.agent == asker.name));
            if tried || busy || !asked::due(kept, now) {
                continue;
            }
            self.card_ask(asker, root, asked::WITHIN_AUTO, cx);
        }
    }

    /// Starts asking an agent which sessions it has in the project: `cursio acp --list` runs it, and ends it when it
    /// has taken `within`. What it says is kept on disk and shown; why it could not is said in a quiet line. For a project
    /// that is on another computer the question goes there, to its Cursio, which runs the agent that it knows by this name.
    fn card_ask(&mut self, asker: asked::Asker, root: &Path, within: Duration, cx: &mut Context<Self>) {
        let exe = std::env::current_exe().ok();
        let (machine, far) = (self.machine.clone(), self.far.clone());
        if (machine.is_some() && far.is_none()) || (machine.is_none() && exe.is_none()) {
            return;
        }
        let (name, root) = (asker.name.clone(), root.to_path_buf());
        self.files.card.tried.insert((name.clone(), root.clone()), Instant::now());
        self.files.card.unsaid.remove(&(name.clone(), root.clone()));
        let (done_name, done_root) = (name.clone(), root.clone());
        let task = cx.spawn(async move |this, cx| {
            let asked_of = done_root.clone();
            let answered = cx
                .background_executor()
                .spawn(async move {
                    let dir = crate::config::data_dir();
                    match (machine, far, exe) {
                        (Some(machine), Some(far), _) => asked::refresh_far(&dir, &machine, &far, &asked_of, &asker, within),
                        (_, _, Some(exe)) => {
                            let command = asked::command_for(&exe, &asked_of, &asker.argv);
                            asked::refresh(&dir, command, &asked_of, &asker, within)
                        }
                        _ => Err("it cannot be asked from here".to_string()),
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.files.card.asking.retain(|asking| !(asking.name == done_name && asking.root == done_root));
                match answered {
                    Ok(cache) => {
                        // Another project is shown by now: what was kept is read when this one is shown again.
                        if let Some(heard) = this.files.card.heard.as_mut().filter(|heard| heard.root == done_root) {
                            heard.caches.retain(|kept| kept.agent != cache.agent);
                            heard.caches.push(cache);
                            heard.id = NEXT_HEARD_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        }
                    }
                    Err(why) => {
                        this.files.card.unsaid.insert((done_name, done_root.clone()), why);
                    }
                }
                cx.notify();
                let shown = this.files.sessions.open
                    && this.sessions_root().as_deref() == Some(done_root.as_path());
                if shown {
                    this.card_ask_due(&done_root, cx);
                }
            });
        });
        self.files.card.asking.push(Asking { name, root, _task: task });
        cx.notify();
    }

    /// A click on the row of an agent that is not asked by itself: it is asked now, and the row says so.
    fn ask_by_click(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(root) = self.sessions_root() else { return };
        if self.files.card.asking.iter().any(|asking| asking.name == name && asking.root == root) {
            return;
        }
        let Some(asker) = self.card_askers().into_iter().find(|asker| asker.name == name) else {
            return;
        };
        self.card_ask(asker, &root, asked::WITHIN_CLICK, cx);
    }

    /// Reads the files of the sessions that are listed, out of the way of the window, for what each used
    /// and how it ended. A file that was read and has not changed is not read again.
    fn card_read_digests(&mut self, cx: &mut Context<Self>) {
        if self.files.card.digesting.is_some() {
            return;
        }
        let Some(earlier) = self.files.card.earlier.as_ref() else { return };
        let root = earlier.root.clone();
        let asked: Vec<sessions::Past> =
            earlier.list.iter().filter(|past| past.file.is_some()).take(session_rows::DIGESTS).cloned().collect();
        // The files of another computer are read there: it is asked what each session used and how it ended.
        let far = self.far.clone().filter(|_| !earlier.list.is_empty());
        if asked.is_empty() && far.is_none() {
            return;
        }
        self.files.card.digesting = Some(cx.spawn(async move |this, cx| {
            let asked_of = root.clone();
            let read = cx
                .background_executor()
                .spawn(async move {
                    match far {
                        Some(far) => far
                            .ask(Question::Used { roots: vec![far::text_of(&asked_of)], most: session_rows::DIGESTS, days: 0 })
                            .map(|told| told.used.into_iter().map(|row| (row.id.clone(), row.digest())).collect::<Vec<_>>())
                            // An older Cursio there says what it cannot tell in the foot of the sessions.
                            .unwrap_or_default(),
                        None => asked
                            .into_iter()
                            .filter_map(|past| sessions::digest(&past).map(|digest| (past.id, digest)))
                            .collect::<Vec<_>>(),
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.files.card.digesting = None;
                let Some(earlier) = this.files.card.earlier.as_mut().filter(|earlier| earlier.root == root) else {
                    return;
                };
                let mut changed = false;
                for (id, digest) in read {
                    if earlier.digests.get(&id) != Some(&digest) {
                        earlier.digests.insert(id, digest);
                        changed = true;
                    }
                }
                if changed {
                    cx.notify();
                }
            });
        }));
    }

    /// Goes back to a session that an agent had: a tab in the folder it was
    /// in, which says to the agent to carry on from it.
    fn resume_session(&mut self, past: &sessions::Past, as_chat: bool, window: &mut Window, cx: &mut Context<Self>) {
        // As a chat: the agent is run by `cursio acp`, which shows what was said in the session as a conversation. The pane is in
        // that session from the start (`pane_resumes`), whatever the agent says of it.
        let Some((command, session)) = past.product.resume_pane(&past.id, as_chat) else { return };
        // Whether a folder over there is there is for its shell to say, in the tab that goes to it.
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        if self.machine.is_none() && !past.cwd.is_dir() {
            let shown = projects::shown(&past.cwd, crate::procinfo::home().as_deref());
            cx.emit(WorkspaceEvent::Tell(format!("{shown} is not there any more.")));
            return;
        }
        self.open_tab(Some(past.cwd.clone()), Some(format!("{command}\r")), window, cx);
        self.session_taken_up(&sessions::name_key(past.product, &past.id), cx);
        if let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) {
            self.files.card.resumed.push((past.id.clone(), pane));
            self.pane_resumes(pane, &session, cx);
        }
        // A session that has a name goes back to its tab with it.
        if let Some(name) = self.session_given(&sessions::name_key(past.product, &past.id))
            && let Some(tab) = self.tabs.get_mut(self.active)
        {
            tab.name = Some(name);
        }
    }

    /// Goes back to a session that an agent said it had, as a chat with that agent: a tab in the folder it was in, where
    /// `cursio acp` starts the agent and asks it for the session (`session/load`, or `session/resume` where that is all it can).
    fn resume_asked(&mut self, said: &asked::Said, window: &mut Window, cx: &mut Context<Self>) {
        let askers = self.card_askers();
        let Some(command) = askers
            .iter()
            .find(|asker| asker.name == said.agent)
            .and_then(|asker| asked::resume_command(&asker.chat, &said.id))
        else {
            return;
        };
        let cwd = PathBuf::from(&said.cwd);
        // Whether a folder over there is there is for its shell to say, in the tab that goes to it (as for the sessions that
        // files tell of): the command is typed there, and `$CURSIO_BIN` is the Cursio of that computer.
        if self.machine.is_none() && !cwd.is_dir() {
            let shown = projects::shown(&cwd, crate::procinfo::home().as_deref());
            cx.emit(WorkspaceEvent::Tell(format!("{shown} is not there any more.")));
            return;
        }
        self.open_tab(Some(cwd), Some(format!("{command}\r")), window, cx);
        self.session_taken_up(&session_marks::key_of(&said.agent, &said.id), cx);
        if let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) {
            self.files.card.resumed.push((said.id.clone(), pane));
            self.pane_resumes(pane, &said.id, cx);
        }
    }

    /// A pane was put in the place of another (the agent in it was switched to its other form): the sessions that
    /// were gone back to in the old one are in the new one.
    pub(super) fn card_moved(&mut self, from: PaneId, to: PaneId) {
        for (_, pane) in self.files.card.resumed.iter_mut().filter(|(_, pane)| *pane == from) {
            *pane = to;
        }
    }

    /// What a session is called: the name the user gave it, else what was asked first in it.
    fn session_called(&self, past: &sessions::Past) -> String {
        let given = self.session_given(&sessions::name_key(past.product, &past.id));
        tabs::first_non_empty([given.as_deref(), Some(past.title.as_str())], past.product.name())
    }

    /// Puts a field where the name is, with the name selected so that typing replaces it. Enter keeps what
    /// was typed, Escape does not, and so does clicking elsewhere; a name with nothing in it takes the
    /// name away.
    fn start_naming(&mut self, target: NameFor, current: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.card.naming.as_ref().is_some_and(|naming| naming.target == target) {
            return;
        }
        // One at a time.
        self.finish_naming(true, false, window, cx);
        let theme = self.theme;
        let field = cx.new(|cx| {
            let mut field = Field::new("Name it", theme, 12.5, window, cx);
            field.preset(current, window, cx);
            field
        });
        field.update(cx, |field, cx| field.select_all(window, cx));
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        self.files.card.naming = Some(Naming { target, field });
        cx.notify();
    }

    /// Ends the naming, keeping what was typed or not.
    pub(super) fn finish_naming(&mut self, keep: bool, refocus: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(naming) = self.files.card.naming.take() else {
            return;
        };
        if keep {
            let name = crate::tabs::clean_name(naming.field.read(cx).text());
            match naming.target {
                NameFor::Session(key) => self.mark_session(&key, session_marks::Edit::Name(name), cx),
                NameFor::Tab(id) => {
                    if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
                        tab.name = name;
                    }
                }
            }
            self.touch(cx);
        }
        if refocus {
            self.focus_current(window, cx);
        }
        cx.notify();
    }

    /// Whether the keyboard has left the name that is being typed, which ends the naming (asked at every
    /// drawing, as the tabs' names are: a window that is not in front is not sent a focus event).
    pub(super) fn naming_left(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(naming) = &self.files.card.naming else {
            return;
        };
        let gone = match &naming.target {
            NameFor::Tab(id) => !self.tabs.iter().any(|tab| tab.id == *id),
            NameFor::Session(_) => false,
        };
        // The panel of the sessions is not open any more, or the keyboard is elsewhere.
        if gone || !self.files.sessions.open || !naming.field.read(cx).focus.is_focused(window) {
            self.finish_naming(!gone, false, window, cx);
        }
    }

    /// The place a name is typed in, for the row it is for.
    fn naming_field(&self, target: &NameFor, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let naming = self.files.card.naming.as_ref().filter(|naming| naming.target == *target)?;
        Some(
            probe::named(
                div()
                    .flex_1()
                    .min_w_0()
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| match event.keystroke.key.as_str() {
                        "enter" => {
                            cx.stop_propagation();
                            this.finish_naming(true, true, window, cx);
                        }
                        "escape" => {
                            cx.stop_propagation();
                            this.finish_naming(false, true, window, cx);
                        }
                        _ => {}
                    }))
                    .child(naming.field.clone()),
                || "session-naming-field".to_string(),
            )
            .into_any_element(),
        )
    }

    /// Why the sessions of the project could not be read, when they could not.
    fn earlier_trouble(&self, root: &Path) -> Option<String> {
        let earlier = self.files.card.earlier.as_ref().filter(|earlier| earlier.root == root)?;
        earlier.trouble.clone()
    }

    /// The sessions of the project that are over: what was read of them, less the ones that were gone back
    /// to from here and are in a pane that is still there.
    fn earlier_now(&self, root: &Path, cx: &gpui_kit::App) -> Option<Vec<&sessions::Past>> {
        let earlier = self.files.card.earlier.as_ref().filter(|earlier| earlier.root == root && earlier.all == self.session_all())?;
        let at_work = self.resumed_at_work(cx);
        Some(earlier.list.iter().filter(|past| !at_work.contains(&past.id.as_str())).collect())
    }

    /// The ids of the sessions that were gone back to from here and are in a pane that is still there.
    fn resumed_at_work(&self, cx: &gpui_kit::App) -> Vec<&str> {
        self.files
            .card
            .resumed
            .iter()
            .filter(|(_, pane)| self.panes.get(pane).is_some_and(|pane| pane.terminal.read(cx).exited.is_none()))
            .map(|(id, _)| id.as_str())
            .collect()
    }

    /// What the agents said they had in the project, as the list shows it (see `asked::shown`): none while they have not
    /// been heard from.
    fn asked_shown(&self, root: &Path) -> Option<asked::Shown> {
        let heard = self.files.card.heard.as_ref().filter(|heard| heard.root == root)?;
        let askers = self.card_askers();
        // What a file told of, even if it is at work now, is not told again by its agent.
        let known: HashSet<&str> = self.files.card.earlier.iter().flat_map(|earlier| earlier.list.iter()).map(|past| past.id.as_str()).collect();
        let caches: Vec<asked::Cache> =
            heard.caches.iter().filter(|cache| askers.iter().any(|asker| asker.name == cache.agent)).cloned().collect();
        // Of all folders, every session an agent said it had (of the projects it was asked about) is one.
        let everywhere = [PathBuf::from("/")];
        let (roots, most) = if self.session_all() { (&everywhere[..], session_rows::READ_ALL) } else { (&heard.roots[..], session_rows::READ_PROJECT) };
        Some(asked::shown(&caches, roots, &known, most))
    }

    /// The rows of the Earlier list: the sessions that files tell of, and the ones that the agents said they had (which a
    /// file did not tell of already), the newest first. None while there is something that is not read yet.
    fn earlier_all(&self, root: &Path, cx: &gpui_kit::App) -> Option<Vec<Seen>> {
        let files = self.earlier_now(root, cx)?;
        let mut rows: Vec<Seen> = files.into_iter().cloned().map(Seen::File).collect();
        // On this computer, or over there: the agents that are asked are the ones of the computer the project is on, and their
        // sessions meet the files' by id and by time all the same.
        if !self.card_askers().is_empty() {
            let at_work = self.resumed_at_work(cx);
            for said in self.asked_shown(root)?.rows {
                if !at_work.contains(&said.id.as_str()) {
                    rows.push(Seen::Said(said));
                }
            }
        }
        // Stable: a file and an agent that tie have the file first.
        rows.sort_by_key(|row| std::cmp::Reverse(row.when()));
        Some(rows)
    }

    /// The sessions panel's body: the head (the filter, the scope), the list under it, and the foot of what was used. `rect` is
    /// where the panel is, which says how much room a title has before it is cut short. `in_sidebar` is that it is a section of
    /// the sidebar: the tabs over it are the agents at work, so it has no Running block of its own.
    ///
    /// Layout rule: the panel is a column (`flex_col`, `flex_1`, `min_h_0`); the Sessions list is the flexible part (`flex_1`,
    /// `min_h_0`, `overflow_y_scroll`, scrolling inside itself) and the Usage block is the fixed foot under it (`flex_none`),
    /// never `absolute` and never drawn over the list. The list's last row can always be scrolled to a place where its whole box
    /// is above the block, and when the block opens or the panel shrinks while the list is scrolled down, the scroll offset
    /// advances with the reduced viewport so the bottom rows are never buried under the rising block. The block's open height is
    /// limited by what the panel has left (`USAGE_ROOM` stays as the least list that must remain) and scrolls inside itself past
    /// that. Between the list and the block there is one edge the person can see in dark and light (the sunken well's surface and
    /// `design::edge` in the dock panel, and a hairline of `design::line` in the flat sidebar section), so the two never blend.
    pub(super) fn card_sessions(&self, rect: Rect, in_sidebar: bool, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Some(root) = self.sessions_root() else {
            return state_block(Phase::Empty, Room::Panel, "Open a folder to see its sessions", &theme)
                .icon(assets::FOLDER)
                .action("sessions-go-to-project", GO_TO_PROJECT, cx.listener(|this, _: &ClickEvent, window, cx| this.open_projects(window, cx)))
                .named("state-sessions-nofolder")
                .into_any_element();
        };
        let scroll = &self.files.card.scroll_sessions;
        let bound_h = f32::from(scroll.bounds().size.height);
        let max_y = f32::from(scroll.max_offset().y);
        let offset_y = f32::from(scroll.offset().y);
        let prev_h = self.files.card.sessions_list_h.replace(bound_h);
        let was_open = self.files.card.spend_was_open.replace(self.files.card.spend_open);
        let was_at_end = self.files.card.sessions_at_end.get();
        if bound_h > 0.0 && prev_h > 0.0 && bound_h < prev_h - 0.5 {
            let next_y = if was_at_end {
                -max_y
            } else if offset_y < -0.5 {
                (offset_y - (prev_h - bound_h)).clamp(-max_y, 0.0)
            } else {
                offset_y
            };
            if (next_y - offset_y).abs() > 0.5 {
                scroll.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(next_y)));
            }
        } else if self.files.card.spend_open && !was_open && offset_y < -0.5 {
            let est_delta = crate::scale::lens((rect.h - USAGE_ROOM).max(USAGE_BODY_LEAST));
            scroll.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(offset_y - est_delta)));
        }
        let cur_y = f32::from(scroll.offset().y);
        self.files.card.sessions_at_end.set(max_y <= 1.0 || -cur_y >= max_y - 2.0);

        let list_focus = self.card_stop_handle("sessions-list", cx);
        // The ring is for the row that has the keyboard, once a key was pressed: a click takes the focus for the list too (a click on a
        // heading, on Load, on the fold), and a ring round the top session would say that it is picked and that Enter opens it.
        let ringed = list_focus.is_focused(window) && window.last_input_was_keyboard();
        // What is at work in the project: the panes that an agent began stand under it, and are left out while they are folded.
        let running = if in_sidebar { Vec::new() } else { self.running_lines(&root, cx) };
        let running_len = running.len();
        let mut list = div()
            .id("card-sessions-list")
            .key_context(controls::stop_context("sessions-list"))
            .track_focus(&list_focus)
            .tab_stop(true)
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                this.sessions_list_key(in_sidebar, event, window, cx);
            }))
            // The buttons of the rows come back once the pointer has left the spot where a press moved the rows (`pointer_over_rows`).
            .on_mouse_move(cx.listener(|this, event: &gpui_kit::MouseMoveEvent, _, cx| this.pointer_over_rows(event.position, cx)))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.files.card.scroll_sessions)
            // In the column of the tabs the rows begin where the tabs' own do (their pictures stand over each other), and end
            // where the times of the tabs would.
            .pl(px(if in_sidebar { SIDE_ROWS_LEFT } else { 6.0 }))
            .pr(px(if in_sidebar { SIDE_ROWS_RIGHT } else { 6.0 }))
            .pb(px(8.0))
            .flex()
            .flex_col();
        // How many children of the list stand over the earlier sessions: the section below is told where it begins by them (`section_above`).
        let mut before = 0usize;
        if !running.is_empty() {
            list = list.child(heading_live("Running", true, theme));
            before += 1;
            for (ix, line) in running.iter().enumerate() {
                let row_focused = ringed && self.files.card.session_pick == ix;
                list = list.child(self.running_row(ix, line, row_focused, cx));
                // A manager has what its panes did under its row, before the panes themselves.
                let feed = self.feed_section(ix, line, rect.w, window, cx);
                before += 1 + usize::from(feed.is_some());
                list = list.children(feed);
            }
        }
        let above = self.files.card.section_above(before);
        // What was before is under the day it was last at work (the rows are the newest first, so a day is a run).
        let mut items = std::rc::Rc::new(Vec::new());
        if self.machine.is_some() && self.far.is_none() {
            list = list.child(heading("Earlier", theme));
            let machine = self.machine.clone().unwrap_or_default();
            list = list.child(computer_gone(&machine, "sessions", "sessions-open-computers", theme, cx));
        } else {
            (list, items) = self.earlier_section(list, &root, rect, running_len, above, ringed, window, cx);
        }
        // The way to a new session is the plus in the head of the panel (`render_sessions`): the list has nothing under it.
        let head = self.sessions_head(&items, in_sidebar, window, cx);
        let list = probe::named(widgets::scrolling(list, &self.files.card.scroll_sessions), || "card-sessions-list".to_string());
        let mut column = div().flex_1().min_h_0().flex().flex_col().child(head).child(list);
        if let Some(foot) = self.usage_foot(rect, in_sidebar, cx) {
            column = column.child(foot);
        }
        column.into_any_element()
    }

    /// What it came to, in tokens and, with prices, in money: `182k`, `182k · $1.20`.
    fn spent_said(&self, kinds: &sessions::Kinds) -> String {
        let tokens = sessions::tokens_said(kinds.total());
        match kinds.cost(self.config.usage.prices()) {
            Some(cost) => format!("{tokens} \u{b7} {}{cost:.2}", self.config.usage.currency),
            None => tokens,
        }
    }

    /// The foot of the sessions: what the agents have told of their limits, a line each, and what they used today and in
    /// the last days. Each is there only when there is something to tell, and the foot is not when there is nothing. It is ONE block
    /// with a ground of its own, a well one step under the panel, inset like the list above it and ending 6 above the panel's foot,
    /// whether the fold is open or shut: the rows of sessions end over it and none touches it, and the chart is inside it with room
    /// round. What it says begins where the words over the groups of the list begin (14 in from the panel).
    fn usage_foot(&self, rect: Rect, in_sidebar: bool, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let (limits, spend) = (self.limits_foot(), self.spend_foot(rect.h, cx));
        if in_sidebar {
            return Self::usage_flat(self.theme, limits, spend);
        }
        Self::usage_block(self.theme, limits, spend)
    }

    /// The same two parts in the section under the tabs: the column has one ground, so the block has none of its own and no corners,
    /// and a hairline of `design::line` separates the list above from the foot below. The words of the foot begin where the words over
    /// the groups of the list above it begin and end where its times end (the plus of New Tab is under it, in the foot of the column).
    /// It keeps the probe name of the block.
    fn usage_flat(theme: Theme, limits: Option<gpui_kit::AnyElement>, spend: Option<gpui_kit::AnyElement>) -> Option<gpui_kit::AnyElement> {
        if limits.is_none() && spend.is_none() {
            return None;
        }
        let edge = probe::named(design::divider(&theme, Tone::Ground), || "card-usage-edge".to_string());
        Some(
            probe::named(
                div()
                    .flex_none()
                    .ml(px(SIDE_ROWS_LEFT))
                    .mr(px(SIDE_ROWS_RIGHT))
                    .mt(px(design::XS))
                    .mb(px(design::SM))
                    .px(px(design::XS))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(edge)
                    .children(limits)
                    .children(spend),
                || "card-usage-block".to_string(),
            )
            .into_any_element(),
        )
    }

    /// The block itself, of the two parts that there are (`usage_foot`); a function of its own so that a test can lay it out.
    fn usage_block(theme: Theme, limits: Option<gpui_kit::AnyElement>, spend: Option<gpui_kit::AnyElement>) -> Option<gpui_kit::AnyElement> {
        if limits.is_none() && spend.is_none() {
            return None;
        }
        Some(
            probe::named(
                probe::named(
                    div()
                        .flex_none()
                        .mx(px(USAGE_INSET))
                        .mt(px(design::XS))
                        .mb(px(USAGE_INSET))
                        .px(px(design::XS))
                        .py(px(design::SM))
                        .rounded(px(design::R_CONTROL))
                        .tone(&theme, Tone::Sunken)
                        .edge(&theme, Tone::Sunken)
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .children(limits)
                        .children(spend),
                    || "card-usage-edge".to_string(),
                ),
                || "card-usage-block".to_string(),
            )
            .into_any_element(),
        )
    }

    /// The limits that the agents have told, a line each: what is used of the 5 hours and of the week, and when the
    /// next resets, or how old what was told is. No line for an agent that has not told, and no foot if none has. They
    /// are of this computer's agents: not there for a project on another computer.
    fn limits_foot(&self) -> Option<gpui_kit::AnyElement> {
        if self.machine.is_some() {
            return None;
        }
        let theme = self.theme;
        let (now, offset) = (limits::now(), sessions::utc_offset(sessions::wall_now()));
        let shown = limits::shown();
        let rows: Vec<(&'static str, limits::Said)> =
            shown.each().into_iter().filter_map(|(name, told)| Some((name, limits::said(told, now, offset)?))).collect();
        if rows.is_empty() {
            return None;
        }
        Some(Self::limits_block(&rows, theme))
    }

    /// The lines of the limits, one under the other, in the block of the usage.
    fn limits_block(rows: &[(&'static str, limits::Said)], theme: Theme) -> gpui_kit::AnyElement {
        div()
            .flex_none()
            .w_full()
            .px(px(design::XS))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .children(rows.iter().enumerate().map(|(ix, (name, said))| limits_row(ix, name, said, theme)))
            .into_any_element()
    }

    /// What the agents used today and in the last days, which opens to each day, each model and each project. Not there for another
    /// computer, or when nothing was used. `room` is how tall the card is.
    fn spend_foot(&self, room: f32, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if self.machine.is_some() && self.far.is_none() {
            return None;
        }
        let spent = self.files.card.spend.as_ref()?;
        let month = self.files.card.usage_month;
        let toggle = cx.listener(|this, _: &ClickEvent, _, cx| {
            this.files.card.spend_open = !this.files.card.spend_open;
            cx.notify();
        });
        // What is chosen is kept with the layout (`touch`), and a click on the choice that is already the one does nothing.
        let pick = |month: bool| {
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                if this.files.card.usage_month != month {
                    this.files.card.usage_month = month;
                    this.touch(cx);
                    cx.notify();
                }
            })
        };
        let clicks = Clicks { toggle: Rc::new(toggle), week: Rc::new(pick(false)), month: Rc::new(pick(true)) };
        let shown = Shown { open: self.files.card.spend_open, month, now: sessions::wall_now(), room };
        Self::spend_block(spent.of(month), spent.trouble.as_deref(), shown, self.theme, &|kinds| self.spent_said(kinds), clicks)
    }

    /// The fold itself (`spend_foot`), a function of its own so that a test can lay it out: its head, and open, the switch between
    /// the days, the chart of them, what it came to at list prices, the models and the projects; or, for another computer that cannot
    /// tell, the line that says so. `spent_said` is how a day or a project is worded, and `clicks` what a click on its parts does.
    fn spend_block(
        spend: &sessions::Spend,
        trouble: Option<&str>,
        shown: Shown,
        theme: Theme,
        spent_said: &dyn Fn(&sessions::Kinds) -> String,
        clicks: Clicks,
    ) -> Option<gpui_kit::AnyElement> {
        let Shown { open, month, now, room } = shown;
        // Another computer's Cursio that cannot tell it says so, in a line.
        if let Some(trouble) = trouble {
            return Some(
                div()
                    .flex_none()
                    .w_full()
                    .px(px(design::XS))
                    .py(px(5.0))
                    .text_size(px(11.5))
                    .text_color(theme.text_faint)
                    .child(SharedString::from(trouble.to_string()))
                    .into_any_element(),
            );
        }
        let all = spend.all();
        if all.total() == 0 {
            return None;
        }
        let toggle = clicks.toggle.clone();
        let head = probe::named(
            div()
                .id("card-usage")
                .w_full()
                .h(px(26.0))
                .flex_none()
                .px(px(design::XS))
                .flex()
                .items_center()
                .gap(px(8.0))
                .rounded(px(design::R_SMALL))
                .cursor_pointer()
                .hover_tone(&theme, Tone::Sunken)
                .pressed_tone(&theme, Tone::Sunken)
                .on_click(move |event, window, cx| toggle(event, window, cx))
                // The word of a head like the words over the groups of the list above (`heading_with`).
                .child(div().text_size(px(11.0)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text_faint).child("Usage"))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(11.0))
                        .text_color(theme.text_faint)
                        .child(SharedString::from(usage_line(spend, spent_said))),
                )
                .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_UP }, controls::ICON_SMALL, theme.text_faint)),
            || "card-usage".to_string(),
        );
        let mut foot = div().flex_none().w_full().flex().flex_col().gap(px(3.0)).child(head);
        if open {
            // Everything under the head is as tall as it needs to be, and no taller than leaves the list of sessions some room in a
            // card that is short: it scrolls past that.
            let mut body = div()
                .id("card-usage-body")
                .w_full()
                .max_h(px((room - USAGE_ROOM).max(USAGE_BODY_LEAST)))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(period_switch(month, &clicks, theme))
                .child(usage_chart(spend, spent_said, theme));
            let rows = model_rows(&spend.models);
            if let Some((said, tip)) = cost_words(spend, &rows, now) {
                body = body.child(cost_line(said, tip, theme));
            }
            if !rows.is_empty() {
                body = body.child(group_head("Models", theme));
                body = body.children(rows.iter().take(MODELS_SHOWN).enumerate().map(|(ix, row)| model_line(ix, row, theme)));
                if rows.len() > MODELS_SHOWN {
                    body = body.child(probe::named(
                        div()
                            .flex_none()
                            .w_full()
                            .px(px(design::XS))
                            .text_size(px(11.5))
                            .text_color(theme.text_faint)
                            .child(SharedString::from(format!("and {} more", rows.len() - MODELS_SHOWN))),
                        || "card-usage-models-more".to_string(),
                    ));
                }
            }
            if !spend.projects.is_empty() {
                body = body.child(group_head("Folders", theme));
            }
            for (root, kinds) in spend.projects.iter().take(4) {
                body = body.child(
                    div()
                        .flex_none()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .px(px(design::XS))
                        .text_size(px(11.5))
                        .child(div().flex_1().min_w_0().truncate().text_color(theme.text_dim).child(SharedString::from(projects::name_of(root))))
                        .child(div().flex_none().text_color(theme.text_faint).child(SharedString::from(spent_said(kinds)))),
                );
            }
            foot = foot.child(probe::named(body, || "card-usage-body".to_string()));
        }
        Some(foot.into_any_element())
    }

    /// An agent at work in this project: its tile (ringed while it works or waits), what it is doing in one line, and, at the end,
    /// the state and how long it has been in it. A click goes to its pane. While the row is pointed at, the slot of the state is
    /// the pencil that names its tab. A row of a family (`family_rows`) says more under its name, and has its menu.
    fn running_row(&self, ix: usize, line: &family_rows::Line, row_focused: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let agent = &line.agent;
        let pane = agent.key.1;
        let ring = match agent.look {
            rail::Look::Working => Some(theme.working()),
            rail::Look::Waiting => Some(theme.waiting),
            rail::Look::Error => Some(theme.danger),
            _ => None,
        };
        let face = match agent.logo() {
            Some(path) => widgets::Face::Logo(path),
            None => widgets::Face::Initials(agent.monogram()),
        };
        let mut state = agent.look.word().to_string();
        if matches!(agent.look, rail::Look::Working | rail::Look::Waiting) && agent.for_secs >= 5 {
            state = format!("{state} {}", crate::elapsed::span(agent.for_secs));
        }
        let color = match agent.look {
            rail::Look::Waiting => theme.waiting,
            rail::Look::Error => theme.danger,
            rail::Look::Working => theme.working(),
            _ => theme.text_faint,
        };
        // The tab it is in, when the user named it: that name is what the session is called. Otherwise it is called by what it is
        // doing, and by the agent's own name when it is doing nothing that it says.
        let tab = self.tabs.iter().find(|tab| tab.root.leaves().contains(&pane));
        let tab_id = tab.map(|tab| tab.id);
        // A pane that stands beside its parent has no tab of its own: it is called what it was started with (`own_name`).
        let named = self.own_name(pane).map(str::to_string).or_else(|| tab.and_then(|tab| tabs::non_empty(tab.name.as_deref()).map(str::to_string)));
        let title = running_title(named.as_deref(), agent);
        let drag_label = SharedString::from(title.clone());
        let field = tab_id.and_then(|id| self.naming_field(&NameFor::Tab(id), cx));
        let naming = field.is_some();
        let group: SharedString = format!("running-row-{ix}").into();
        // A row of a family says more under its name (not while the tab is being named: the field is the whole of the row then).
        let family_rows::Second { element: second, taller } =
            if naming { family_rows::Second { element: None, taller: 0.0 } } else { self.running_second(ix, &title, line, cx) };
        let words = match field {
            Some(field) => field,
            None => {
                let name = div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.0))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child(SharedString::from(title));
                // A manager has its crown before its name, whether or not it began anything (not while it is being named).
                if agent.key.0 == self.machine && self.session.is_manager(pane) {
                    div().flex_1().min_w_0().flex().items_center().gap(px(4.0)).child(self.session_crown(ix)).child(name).into_any_element()
                } else {
                    name.into_any_element()
                }
            }
        };
        let meta = div()
            .flex()
            .items_center()
            .gap(px(5.0))
            .child(widgets::dot(color, 5.0))
            .child(calm::meta_words(state, color))
            .into_any_element();
        let rename = tab_id.filter(|_| !naming).map(|id| {
            let current = named.clone().unwrap_or_default();
            probe::named(
                controls::icon_button(("session-running-rename", ix), assets::PENCIL, theme)
                    .lifted()
                    .tooltip(widgets::tip_for_icon("Name this tab", None, theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.start_naming(NameFor::Tab(id), &current, window, cx);
                    })),
                move || format!("session-running-rename-{ix}"),
            )
            .into_any_element()
        });
        let actions = if naming { Vec::new() } else { self.family_actions(ix, line, rename, cx) };
        let kid = matches!(line.role, family_rows::Role::Kid { .. });
        let in_family = !matches!(line.role, family_rows::Role::Alone);
        let slot = calm::slot(meta, actions, group.clone());
        let row = calm::list_row(("session-running", ix), calm::session_row_height() + taller, theme)
            .group(group)
            .when(row_focused, |row| session_rows::ringed_stop(row, theme))
            .when(kid, |row| row.child(self.kid_lead()))
            .child(session_badge(agent.tint(), face, ring, theme));
        let row = match second {
            Some(second) => row.child(self.family_cell(words, slot, second)),
            None => row.child(words).child(slot),
        };
        // The row carries its agent, and the row of a manager takes what is dropped on it: an agent goes under it.
        let row = if naming { row } else { self.family_drag(row, pane, drag_label, cx) };
        let shown = probe::named(
            row.when(!naming, |row| {
                row.on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        if in_family {
                            this.open_family_menu(pane, event.position, window, cx);
                        } else {
                            this.open_head_menu(pane, event.position, window, cx);
                        }
                    }),
                )
            })
            .when(!naming, |this| {
                this.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.reveal(pane, window, cx);
                }))
            }),
            move || format!("session-running-{ix}"),
        );
        // An agent that has come to work arrives in the list: the row fades in, once, where motion is wanted.
        widgets::eased(widgets::moves(), shown, ("session-running-in", pane as usize), widgets::FADE, |row, done| row.opacity(done))
    }

    /// What goes under the earlier sessions about the agents that were asked: how many sessions with no title are not
    /// shown, which agents are being asked, why one did not tell (one quiet line), and a row for each agent that is asked
    /// only when a click says so.
    fn asked_notes(&self, root: &Path, ringed: Option<&str>, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let theme = self.theme;
        let mut notes: Vec<gpui_kit::AnyElement> = Vec::new();
        let card = &self.files.card;
        // The sessions with no title that are not shown, said quietly: there are more of them than rows are worth.
        if let Some(shown) = self.asked_shown(root)
            && shown.folded > 0
        {
            notes.push(fold_row(format!("and {} more", shown.folded), theme).into_any_element());
        }
        // A computer whose Cursio is older says so in one line, for all its agents; one that is not reached has said so in the
        // list already (the sessions of its files are asked the same way), and is not said twice.
        if self.machine.is_some()
            && let Some(there) = card.there.as_ref()
            && let Some(why) = &there.said
            && (there.older || self.earlier_trouble(root).is_none())
        {
            notes.push(said(why.clone(), theme).into_any_element());
        }
        let askers = self.card_askers();
        let by_themselves = || askers.iter().filter(|asker| !asker.on_click);
        let busy = |name: &str| card.asking.iter().any(|asking| asking.name == name && asking.root == root);
        let asking: Vec<&str> = by_themselves().filter(|asker| busy(&asker.name)).map(|asker| asker.name.as_str()).collect();
        if !asking.is_empty() {
            notes.push(said(format!("Asking {}\u{2026}", asking.join(", ")), theme).into_any_element());
        }
        let unsaid = |name: &str| card.unsaid.get(&(name.to_string(), root.to_path_buf()));
        if let Some((name, why)) = by_themselves().find_map(|asker| unsaid(&asker.name).map(|why| (asker.name.as_str(), why))) {
            let again = name.to_string();
            let slug = probe::slug(name, || "agent".to_string());
            let action = probe::named(
                controls::chip(format!("sessions-ask-again-{slug}"), "Retry", theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.ask_by_click(&again, cx))),
                move || format!("sessions-ask-again-{slug}"),
            );
            notes.push(
                probe::named(
                    calm::note_line(
                        glyph(assets::ALERT, controls::ICON, theme.danger).into_any_element(),
                        format!("Couldn\u{2019}t load {name} sessions"),
                        Some(action.into_any_element()),
                        theme,
                    )
                    .id("sessions-ask-failed")
                    .when(ringed == Some(name), |line| session_rows::ringed_stop(line, theme))
                    .tooltip(widgets::tip_with(
                        format!("{name} did not list its sessions"),
                        format!("{} Check that it starts in a terminal, then try again.", controls::reason_line(why)),
                        theme,
                    )),
                    || "state-sessions-ask-failed".to_string(),
                )
                .into_any_element(),
            );
        }
        for (ix, asker) in askers.iter().filter(|asker| asker.on_click).enumerate() {
            notes.push(self.ask_row(ix, asker, root, ringed == Some(asker.name.as_str()), cx));
        }
        notes
    }

    /// The line of an agent that is asked when it is clicked (its program is fetched by a package runner, which is not done unless
    /// it is wanted): one line, and one thing to do. Before it was asked the line offers to load its sessions (`ask_offer`); while it is
    /// asked it says so; after, it offers to ask again (what it told is in the list above, as rows); if it did not say, it says that.
    fn ask_row(&self, ix: usize, asker: &asked::Asker, root: &Path, focused: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let card = &self.files.card;
        let name = asker.name.as_str();
        let kept = card.heard.as_ref().filter(|heard| heard.root == root).and_then(|heard| heard.caches.iter().find(|cache| cache.agent == name));
        let asking = card.asking.iter().any(|asking| asking.name == name && asking.root == root);
        let failed = card.unsaid.get(&(name.to_string(), root.to_path_buf()));
        let face = match crate::mark::auto_logo(name) {
            Some(path) => widgets::Face::Logo(path),
            None => widgets::Face::Initials(rail::monogram(name)),
        };
        let slug = probe::slug(name, || "agent".to_string());
        // What the line offers, the words of the line, and what its tooltip adds: the reason of a failure, how long ago it was asked.
        let offer = ask_offer(asking, failed.is_some(), kept.is_some());
        let (words, tip) = if asking {
            (format!("{name} sessions"), Some(("It can take a minute".to_string(), "Its program may be fetched first.".to_string())))
        } else if let Some(why) = failed {
            (
                format!("Couldn\u{2019}t load {name} sessions"),
                Some((format!("{name} did not list its sessions"), format!("{} Check that it starts in a terminal, then try again.", controls::reason_line(why)))),
            )
        } else if let Some(kept) = kept {
            let at = SystemTime::UNIX_EPOCH + Duration::from_secs(kept.when);
            let count = kept.sessions.len();
            (
                format!("{name} sessions"),
                Some((
                    format!("Asked {}", crate::elapsed::ago_at(sessions::wall_now(), at)),
                    format!("{count} session{} in this project.", if count == 1 { "" } else { "s" }),
                )),
            )
        } else {
            (
                format!("{name} sessions"),
                Some((format!("Load the sessions of {name}"), "Starts it for a moment to list the sessions of this project.".to_string())),
            )
        };
        let lead = if failed.is_some() && !asking {
            glyph(assets::ALERT, controls::ICON, theme.danger).into_any_element()
        } else {
            session_badge(crate::mark::auto_rgb(name), face, None, theme).into_any_element()
        };
        let end = match offer {
            Some(label) => Some(div().flex_none().px(px(design::SM)).text_size(px(11.5)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text_dim).child(label).into_any_element()),
            None => Some(div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child("Asking\u{2026}").into_any_element()),
        };
        let asked_name = asker.name.clone();
        let line = calm::note_line(lead, words, end, theme);
        // The line is another element for each thing it says (offered, asking, kept, failed): a tip that was open on one of them belongs to the
        // element it was opened on, so a line that says something else is not under it any more (the third audit's S3-15: after a failed
        // Load the tip still said "Load the sessions of ...").
        let state = if asking {
            "session-ask-asking"
        } else if failed.is_some() {
            "session-ask-failed"
        } else if kept.is_some() {
            "session-ask-kept"
        } else {
            "session-ask-offer"
        };
        let line = match tip {
            Some((label, hint)) => line.id((state, ix)).tooltip(widgets::tip_with(label, hint, theme)),
            None => line.id((state, ix)),
        };
        let line = line
            .rounded(px(design::R_CONTROL))
            .when(focused, |line| session_rows::ringed_stop(line, theme))
            .when(!asking, |line| {
                line.cursor_pointer()
                    .hover_tone(&theme, Tone::Raised)
                    .pressed_tone(&theme, Tone::Raised)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.ask_by_click(&asked_name, cx)))
            });
        probe::named(probe::named(line, move || format!("session-ask-{ix}")), move || format!("sessions-ask-again-{slug}")).into_any_element()
    }

    /// What the harness says of the agents that are asked which sessions they have: how each is asked, and how it went.
    fn asked_describe(&self, root: &Path) -> String {
        let card = &self.files.card;
        let mut out = String::new();
        // What the computer over there said of why it cannot tell which agents it can ask (see `asked_notes`).
        if self.machine.is_some()
            && let Some(why) = card.there.as_ref().and_then(|there| there.said.as_ref())
        {
            out.push_str(&format!("sessions asked: not told: {why}\n"));
        }
        let told: Vec<String> = self
            .card_askers()
            .iter()
            .map(|asker| {
                let how = if asker.on_click { "on click" } else { "by itself" };
                let state = if card.asking.iter().any(|asking| asking.name == asker.name && asking.root == root) {
                    ", asking".to_string()
                } else if let Some(why) = card.unsaid.get(&(asker.name.clone(), root.to_path_buf())) {
                    format!(", did not say: {why}")
                } else {
                    String::new()
                };
                format!("{} ({how}{state})", asker.name)
            })
            .collect();
        if !told.is_empty() {
            out.push_str(&format!("sessions asked: {}\n", told.join("; ")));
        }
        out
    }

    // ---- changes -----------------------------------------------------------

    /// Counts the lines of the changes, out of the way of the window, when they are not counted for the list there is
    /// or the count is old. `seen`: the files were seen to change, so the count is not believed whatever its age.
    fn card_count_changes(&mut self, root: &Path, seen: bool, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_ref() else { return };
        let changes = tree.changes();
        if changes.is_empty() {
            self.files.card.counted = None;
            return;
        }
        if self.files.card.counting.is_some() {
            // What is being counted may be from before: counted again when it is over.
            self.files.card.recount |= seen;
            return;
        }
        let believed = self.safety_net(COUNTED_FOR);
        let fresh = !seen
            && self
                .files
                .card
                .counted
                .as_ref()
                .is_some_and(|counted| counted.root == root && counted.of == changes && counted.at.elapsed() < believed);
        if fresh {
            return;
        }
        let list = changes.to_vec();
        let root = root.to_path_buf();
        let far = self.far.clone();
        self.files.card.recount = false;
        self.files.card.counting = Some(cx.spawn(async move |this, cx| {
            let (asked, of) = (root.clone(), list.clone());
            let counts = cx.background_executor().spawn(async move { count_in(far.as_ref(), &asked, &of) }).await;
            let _ = this.update(cx, |this, cx| {
                this.files.card.counting = None;
                let same = this.files.card.counted.as_ref().is_some_and(|counted| {
                    counted.root == root && counted.of == list && counted.counts == counts
                });
                this.files.card.counted = Some(Counted::new(root, list, counts));
                if !same {
                    cx.notify();
                }
                // The list moved, or the files were seen to change, while they were being counted: counted once more,
                // without waiting for something to look at the panel.
                let again = std::mem::take(&mut this.files.card.recount);
                let shown = this.files.tree.as_ref().map(|tree| tree.root().to_path_buf());
                if let Some(shown) = shown
                    && this.files.open
                    && this.files.card.view == View::Changes
                {
                    this.card_count_changes(&shown, again, cx);
                }
            });
        }));
    }

    /// What was counted for the project that is shown. A count is told of a change that is as it was when it was
    /// counted (see `Counted::count_of`), so that the list keeps its counts while it is counted again.
    fn counted_now(&self) -> Option<&Counted> {
        let tree = self.files.tree.as_ref()?;
        self.files.card.counted.as_ref().filter(|counted| counted.root == tree.root())
    }

    /// Whether the folder of the tree is in a git repository. On another computer it is not known from here: it is as if it were.
    fn in_repository(&self, tree: &files::Tree) -> bool {
        self.machine.is_some() || projects::find(tree.root(), crate::procinfo::home().as_deref()).is_some()
    }

    // ---- the switch --------------------------------------------------------

    /// The views of the panel at the right, as one row of choices in its head: Files and Changes, then the tabs of plugins, of which
    /// `shown` stand in the row. `counted` is whether there is room in the head for the count of the changed files beside Changes
    /// (see `head_fit`).
    pub(super) fn card_stop_handle(&self, name: &str, cx: &gpui_kit::App) -> FocusHandle {
        let mut stops = self.files.card.stops.borrow_mut();
        stops
            .entry(name.to_string())
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone()
    }

    pub(super) fn card_stop<F>(
        &self,
        name: &str,
        element: impl IntoElement,
        radius: f32,
        window: &Window,
        cx: &mut Context<Self>,
        activate: F,
    ) -> Stateful<gpui_kit::Div>
    where
        F: Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    {
        let _ = window;
        let focus = self.card_stop_handle(name, cx);
        let theme = self.theme;
        controls::key_stop(
            div().id(ElementId::Name(SharedString::from(format!("stop-{name}")))).rounded(px(radius)),
            &focus,
            SharedString::from(name.to_string()),
            &theme,
        )
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            if event.keystroke.modifiers.platform || event.keystroke.modifiers.control || event.keystroke.modifiers.alt {
                return;
            }
            match event.keystroke.key.as_str() {
                "enter" | "space" => {
                    activate(this, window, cx);
                    cx.stop_propagation();
                    cx.notify();
                }
                "escape" => {
                    this.focus_current(window, cx);
                    cx.stop_propagation();
                    cx.notify();
                }
                _ => {}
            }
        }))
        .child(element)
    }

    pub(super) fn card_switch(&self, counted: bool, shown: usize, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let current = self.files.card.view;
        let changed = self.files.tree.as_ref().map_or(0, |tree| tree.changed());
        controls::segmented(theme).children(View::RIGHT.into_iter().map(|view| {
            let count = (view == View::Changes && changed > 0 && counted).then_some(changed);
            let stop_name = format!("card-{}", view.slug());
            // The choice of the pane between Chat and Terminal, made to fit a head.
            let seg = probe::named(
                controls::segment(("card-view", view as usize), view.label(), view == current, theme)
                    .px(px(10.0))
                    .justify_center()
                    .gap(px(design::XS))
                    .text_size(px(12.0))
                    .when_some(count, |segment, count| {
                        segment.child(div().text_size(px(10.5)).text_color(theme.text_faint).child(count.to_string()))
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.card_show(view, window, cx))),
                move || format!("card-{}", view.slug()),
            );
            self.card_stop(
                &stop_name,
                seg,
                999.0,
                window,
                cx,
                move |this, window, cx| this.card_show(view, window, cx),
            )
        }))
        // The panels that plugins draw follow the two, as many as there is room for, and the rest are behind an ellipsis.
        .children(self.plugin_segments(shown, cx))
    }

    // ---- for the scripted runs ---------------------------------------------

    /// What a panel shows, in words, for the harness: the sessions of the panel at the left, or the view of the one at the
    /// right, which is the one that holds the review and the change that is looked at.
    pub(super) fn card_describe(&self, view: View, out: &mut String, cx: &gpui_kit::App) {
        out.push_str(&format!("card: {}\n", view.slug()));
        if view != View::Sessions {
            out.push_str(if self.files.live.listening() { "card live: listening\n" } else { "card live: on the timer\n" });
        }
        match view {
            View::Sessions => {
                let sessions_root = self.sessions_root();
                if let Some(root) = &sessions_root {
                    let running = self.running_lines(root, cx);
                    let told: Vec<String> =
                        running.iter().map(|line| format!("{} ({})", line.agent.title(), line.agent.look.word())).collect();
                    out.push_str(&format!("sessions running: {}: {}\n", running.len(), told.join(", ")));
                    // How the rows stand among each other, for a script: who began whom, and whether they are listed or folded away.
                    for line in &running {
                        match &line.role {
                            family_rows::Role::Alone => {}
                            family_rows::Role::Head { kids, folded } => {
                                out.push_str(&format!(
                                    "sessions family: pane {} {} ({})\n",
                                    line.agent.key.1,
                                    self.started_words_of(&line.agent, kids, cx),
                                    if *folded { "folded" } else { "open" }
                                ));
                            }
                            family_rows::Role::Kid { head, via } => out.push_str(&format!(
                                "sessions kid: pane {} ({}) under pane {}{}\n",
                                line.agent.key.1,
                                line.agent.look.word(),
                                head.1,
                                via.as_deref().map(|name| format!(", {}", family::via_words(name))).unwrap_or_default()
                            )),
                        }
                        // What the caps said to a start that this pane asked for, as its row says it.
                        if let Some(refused) = asked::refusal_of(line.agent.key.1) {
                            out.push_str(&format!("sessions note: pane {} {}\n", line.agent.key.1, family::refusal_note(&refused)));
                        }
                        if line.agent.key.0 == self.machine {
                            self.feed_describe(line.agent.key.1, out, cx);
                        }
                    }
                }
                // What the agents have told of their limits: a line each, as the foot of the sessions has it.
                if self.machine.is_none() {
                    let (now, offset) = (limits::now(), sessions::utc_offset(sessions::wall_now()));
                    for (name, told) in limits::shown().each() {
                        if let Some(said) = limits::said(told, now, offset) {
                            out.push_str(&format!("usage limits: {name}: {}\n", said.text()));
                        }
                    }
                }
                if let Some(spent) = &self.files.card.spend {
                    let spend = spent.of(self.files.card.usage_month);
                    if let Some(trouble) = &spent.trouble {
                        out.push_str(&format!("usage: not told: {trouble}\n"));
                    } else if spend.all().total() > 0 {
                        out.push_str(&format!(
                            "usage: {} today, {} in {} days ({} sessions){}\n",
                            sessions::tokens_said(spend.today().total()),
                            self.spent_said(&spend.all()),
                            spend.days.len(),
                            spend.sessions,
                            if self.files.card.spend_open { ", open" } else { "" }
                        ));
                        out.push_str(&format!("usage period: {}\n", if self.files.card.usage_month { "30 days" } else { "7 days" }));
                        let rows = model_rows(&spend.models);
                        if let Some((said, _)) = cost_words(spend, &rows, sessions::wall_now()) {
                            out.push_str(&format!("usage cost: {said}\n"));
                        }
                        for row in &rows {
                            let cost = row.cents.map_or_else(|| "no price".to_string(), pricing::cost_said);
                            out.push_str(&format!("usage model: {} {} {cost}\n", row.name, sessions::tokens_said(row.tokens)));
                        }
                        let days: Vec<String> = spend
                            .days
                            .iter()
                            .map(|kinds| sessions::tokens_said(kinds.total()))
                            .collect();
                        out.push_str(&format!("usage days: {}\n", days.join(" ")));
                        for (root, kinds) in &spend.projects {
                            out.push_str(&format!("usage project: {} {}\n", projects::name_of(root), self.spent_said(kinds)));
                        }
                    }
                }
                if self.machine.is_some() && self.far.is_none() {
                    out.push_str("sessions earlier: not read over there\n");
                } else {
                    self.sessions_describe(out, cx);
                    let earlier = sessions_root.as_deref().and_then(|root| self.cached_sessions(root, cx).map(|cached| cached.rows));
                    let trouble = sessions_root.as_deref().and_then(|root| self.earlier_trouble(root));
                    match (earlier, trouble) {
                        (Some(_), Some(why)) => out.push_str(&format!("sessions earlier: trouble: {why}\n")),
                        (Some(earlier), None) => {
                            let digests = self.files.card.earlier.as_ref().map(|earlier| &earlier.digests);
                            let told: Vec<String> = earlier
                                .iter()
                                .map(|row| {
                                    let past = match row {
                                        Seen::File(past) => past,
                                        Seen::Said(told) => return format!("[{}] {}", told.agent, told.title_said()),
                                    };
                                    let digest = digests.and_then(|digests| digests.get(&past.id));
                                    let used = digest
                                        .and_then(|digest| digest.usage)
                                        .filter(|usage| usage.total() > 0)
                                        .map(|usage| format!(" {{{} tokens}}", sessions::tokens_said(usage.total())))
                                        .unwrap_or_default();
                                    let recap = digest
                                        .and_then(|digest| digest.recap.as_ref())
                                        .map(|recap| format!(" \u{21b3} {recap}"))
                                        .unwrap_or_default();
                                    let named = self.session_given(&sessions::name_key(past.product, &past.id)).is_some();
                                    format!(
                                        "[{}] {}{}{used}{recap}",
                                        past.product.name(),
                                        self.session_called(past),
                                        if named { " (named)" } else { "" },
                                    )
                                })
                                .collect();
                            out.push_str(&format!("sessions earlier: {}: {}\n", earlier.len(), told.join("; ")));
                            // When the rows that agents said they had are from, as the list says it.
                            let now = sessions::wall_now();
                            let when: Vec<String> = earlier
                                .iter()
                                .filter_map(|row| match row {
                                    Seen::Said(told) => Some(told.when().map_or_else(|| "no time".to_string(), |at| crate::elapsed::ago_at(now, at))),
                                    Seen::File(_) => None,
                                })
                                .collect();
                            if !when.is_empty() {
                                out.push_str(&format!("sessions asked times: {}\n", when.join("; ")));
                            }
                            if let Some(shown) = sessions_root.as_deref().and_then(|root| self.asked_shown(root))
                                && shown.folded > 0
                            {
                                out.push_str(&format!("sessions folded: {}\n", shown.folded));
                            }
                        }
                        (None, _) => out.push_str("sessions earlier: reading\n"),
                    }
                    if let Some(root) = &sessions_root {
                        out.push_str(&self.asked_describe(root));
                    }
                }
            }
            View::Changes => {
                if let Some(tree) = &self.files.tree {
                    let counts = self.counted_now();
                    // The rows are numbered (`change-N`) in the order they are drawn, in groups: the line names the files in that order.
                    let rows = self.files.card.ship.rows();
                    let row_pos: HashMap<&str, usize> = rows
                        .iter()
                        .enumerate()
                        .map(|(ix, row)| (row.file.path.as_str(), ix))
                        .collect();
                    let mut order: Vec<&crate::disk::Change> = tree.changes().iter().collect();
                    order.sort_by_key(|change| row_pos.get(change.path.as_str()).copied().unwrap_or(usize::MAX));
                    let mut notes_by_path: HashMap<&str, usize> = HashMap::new();
                    if let Some(review) = self.files.card.review.as_ref().filter(|review| review.root == tree.root()) {
                        for comment in &review.comments {
                            *notes_by_path.entry(comment.path.as_str()).or_insert(0) += 1;
                        }
                    }
                    let told: Vec<String> = order
                        .iter()
                        .map(|change| {
                            let how = match counts.and_then(|counted| counted.count_of(change)) {
                                Some(count) if count.binary => " binary".to_string(),
                                Some(count) => format!(" +{} -{}", count.added, count.removed),
                                None => String::new(),
                            };
                            let notes = notes_by_path.get(change.path.as_str()).copied().unwrap_or(0);
                            let notes = if notes > 0 { format!(" [{notes} comments]") } else { String::new() };
                            format!("{} {}{how}{notes}", change.path, change.mark.letter())
                        })
                        .collect();
                    out.push_str(&format!(
                        "changes: {}{}: {}\n",
                        tree.changed(),
                        if counts.is_some() { " (counted)" } else { "" },
                        told.join(", ")
                    ));
                    if tree.changed() == 0 {
                        out.push_str(&format!("changes state: {}\n", nothing_changed(self.in_repository(tree))));
                    }
                }
                self.ship_describe(out, cx);
                self.review_ask_describe(out);
            }
            View::Files => self.choice_describe(out),
            View::Plugin => self.plugin_panel_describe(out, cx),
        }
        if view == View::Sessions {
            return;
        }
        self.peek_describe(out, cx);
        self.preview_describe(out);
    }

    /// Whether a change is looked at, for the render.
    pub(super) fn card_peeking(&self) -> bool {
        self.files.card.peeking()
    }
}


#[cfg(test)]
#[path = "card/ask_tests.rs"]
mod ask_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_computer_that_is_not_in_the_config_is_named_and_the_line_says_what_to_add_it_for() {
        assert_eq!(
            computer_gone_words("devbox", "sessions"),
            ("devbox is not in the config any more".to_string(), "Add it again to read its sessions".to_string())
        );
        assert_eq!(computer_gone_words("Mac mini", "files").1, "Add it again to read its files");
    }

    #[test]
    fn the_files_are_what_the_panel_at_the_right_shows_when_nothing_is_said_and_so_are_not_written() {
        assert_eq!(View::default(), View::Files);
        assert_eq!(View::Files.saved(), None);
        assert_eq!(View::Changes.saved().as_deref(), Some("changes"));
        // The sessions are not a view of the panel at the right: they are never written as one.
        assert_eq!(View::Sessions.saved(), None);
        for view in [View::Files, View::Changes] {
            assert_eq!(View::from_saved(view.saved().as_deref()), view);
        }
        // Whatever a layout of another time says that is not a view of it is the files, and so is what an older Cursio wrote for
        // a card that showed the sessions: they have a panel of their own now.
        assert_eq!(View::from_saved(Some("browser")), View::Files);
        assert_eq!(View::from_saved(Some("rigs")), View::Files);
        assert_eq!(View::from_saved(Some("sessions")), View::Files);
        assert_eq!(View::from_saved(None), View::Files);
    }

    #[test]
    fn a_bar_of_the_usage_chart_with_its_letter_never_comes_to_more_than_the_chart() {
        // The day that used the most, with the gap and the letter under it, is the whole chart and not a point more.
        assert_eq!(usage_bar(900, 900) + USAGE_GAP + USAGE_LETTER, USAGE_CHART);
        assert_eq!(usage_bar(450, 900), 10.0);
        // A day that used nothing, or next to nothing, is a stub of two points: still a day in the row.
        assert_eq!(usage_bar(0, 900), 2.0);
        assert_eq!(usage_bar(1, 900), 2.0);
        // No day used anything: nothing is divided by nothing.
        assert_eq!(usage_bar(0, 0), 2.0);
        // No total is taller than the room, whatever the most was said to be.
        assert!((0..=1000).all(|total| usage_bar(total, 1000) + USAGE_GAP + USAGE_LETTER <= USAGE_CHART));
    }

    #[test]
    fn the_head_of_the_panel_gives_way_in_one_order_and_always_has_room_for_the_way_to_put_it_away() {
        // At the narrowest panel the switch and the way to put the panel away fit, with a point to spare.
        const { assert!(3.0 * HEAD_EDGE + HEAD_SWITCH + HEAD_CLOSE <= FILES_LEAST) };
        assert_eq!(head_fit(FILES_LEAST, 2, true), HeadFit { count: false, chip: false });
        assert_eq!(head_fit(FILES_LEAST, 0, false), HeadFit { count: false, chip: false });
        // The panel as it begins (244): one digit of changes and the chip both fit, with the chip's words cut; two digits take the count away.
        assert_eq!(head_fit(244.0, 1, true), HeadFit { count: true, chip: true });
        assert_eq!(head_fit(244.0, 2, true), HeadFit { count: false, chip: true });
        assert_eq!(head_fit(400.0, 3, true), HeadFit { count: true, chip: true });
        // What is not there needs no room: no chip, no room kept for it; no count, none for it.
        assert_eq!(head_fit(244.0, 2, false), HeadFit { count: true, chip: false });
        assert_eq!(head_fit(400.0, 0, true), HeadFit { count: false, chip: true });
        // Narrowing the panel a point at a time takes the count first and the chip after it, and never brings either back.
        let mut before = head_fit(500.0, 2, true);
        let mut width = 500.0;
        while width >= FILES_LEAST {
            let fit = head_fit(width, 2, true);
            assert!(!fit.count || fit.chip, "{width}: a count and no chip");
            assert!(before.count || !fit.count, "{width}: the count is back");
            assert!(before.chip || !fit.chip, "{width}: the chip is back");
            before = fit;
            width -= 1.0;
        }
    }

    #[test]
    fn a_list_that_moves_keeps_the_counts_of_the_files_that_are_as_they_were() {
        use crate::disk::Change;
        let change = |path: &str, mark| Change { path: path.to_string(), mark };
        let count = |added, removed| diff::Count { added, removed, binary: false };
        let counted = Counted::new(
            PathBuf::from("/project"),
            vec![change("a.rs", files::Mark::Modified), change("b.rs", files::Mark::Untracked)],
            HashMap::from([("a.rs".to_string(), count(3, 1)), ("b.rs".to_string(), count(10, 0))]),
        );
        // As they were counted: their counts.
        assert_eq!(counted.count_of(&change("a.rs", files::Mark::Modified)), Some(&count(3, 1)));
        assert_eq!(counted.count_of(&change("b.rs", files::Mark::Untracked)), Some(&count(10, 0)));
        // A file that is new to the list has none yet, and the rest keep theirs: no blank list while it is counted.
        assert_eq!(counted.count_of(&change("c.rs", files::Mark::Modified)), None);
        assert_eq!(counted.count_of(&change("a.rs", files::Mark::Modified)), Some(&count(3, 1)));
        // A file that git says another thing of (put in the index: it was new and is added) is counted again, and not
        // shown with what it had as another thing.
        assert_eq!(counted.count_of(&change("b.rs", files::Mark::Added)), None);
        // A file that git says nothing of any more has no row to show a count on, so it is not asked for; and one
        // that was listed and had no count (a folder that is new) has none.
        let folder = Counted::new(PathBuf::from("/project"), vec![change("new/", files::Mark::Untracked)], HashMap::new());
        assert_eq!(folder.count_of(&change("new/", files::Mark::Untracked)), None);
    }

    #[test]
    fn a_computer_is_asked_for_its_agents_again_in_ten_minutes_and_one_that_was_not_reached_in_one_with_what_was_known_kept() {
        let at = Instant::now();
        let secs = Duration::from_secs;
        let cursor = asked::AskerTold {
            name: "Cursor Agent".into(),
            chat: "\"$CURSIO_BIN\" acp --name \"Cursor Agent\" -- cursor-agent acp".into(),
            on_click: false,
        };
        // It said which agents it can be asked about: that is believed for ten minutes, to the second.
        let known = There::of(Ok(vec![cursor]), Vec::new(), "macmini", at);
        assert_eq!((known.askers.len(), known.said.is_none(), known.older), (1, true, false));
        assert!(!known.stale_after(secs(0)) && !known.stale_after(secs(599)) && known.stale_after(secs(600)));
        // It could not be reached: what was known stays, the panel says why, and it is not tried again every second but in a minute.
        let lost = There::of(Err("macmini did not answer".into()), known.askers.clone(), "macmini", at);
        assert_eq!((lost.askers.len(), lost.older), (1, false));
        assert_eq!(lost.said.as_deref(), Some("macmini did not answer"));
        assert!(!lost.stale_after(secs(1)) && !lost.stale_after(secs(59)) && lost.stale_after(secs(60)));
        // Nothing was known before, and nothing is now: no agent is asked about.
        assert!(There::of(Err("the connection was lost".into()), Vec::new(), "macmini", at).askers.is_empty());
        // A Cursio that does not know the question is an older one: one line for all its agents, none of them to ask, and
        // it is asked again in ten minutes (not sooner, for it will not know any better; not never, for it may be updated).
        let older = There::of(Err("this program does not know that question".into()), known.askers.clone(), "macmini", at);
        assert!(older.older && older.askers.is_empty());
        assert!(older.said.as_deref().is_some_and(|line| line.starts_with("Cursio on macmini is older than this one")));
        assert!(!older.stale_after(secs(599)) && older.stale_after(secs(600)));
    }

    #[test]
    fn earlier_sessions_are_grouped_by_the_calendar_day_of_the_one_who_looks() {
        // 2026-10-12 12:00:00 UTC, a Monday.
        let at = |secs: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(secs);
        let noon = 1_791_806_400;
        let now = at(noon);
        let hours = |count: u64| count * 3600;
        let day = |ago: u64, offset: i64| Day::of(now, at(noon - ago), offset);
        // This morning and a minute ago are today; the night before is yesterday, and so is the same hour a day back.
        assert_eq!(day(60, 0), Day::Today);
        assert_eq!(day(hours(11), 0), Day::Today);
        assert_eq!(day(hours(13), 0), Day::Yesterday);
        assert_eq!(day(hours(36), 0), Day::Yesterday);
        // Two to six days back is this week's, a week and more is older.
        assert_eq!(day(hours(36 + 1), 0), Day::ThisWeek);
        assert_eq!(day(hours(24 * 6), 0), Day::ThisWeek);
        assert_eq!(day(hours(24 * 7), 0), Day::Older);
        assert_eq!(day(hours(24 * 90), 0), Day::Older);
        // What is in the future (two clocks that differ) is today's.
        assert_eq!(Day::of(now, at(noon + hours(5)), 0), Day::Today);
        // At half past one in the night in Moscow (UTC+3) what was done at ten in the evening is yesterday's, though it is
        // three hours and a half old: the day is the one on the wall of the one who sits up, not 24 hours.
        let late = at(1_791_757_800); // 2026-10-12 01:30 on the clock of UTC+3 is 22:30 UTC the day before
        let before = at(1_791_745_200); // 22:00 on that wall, the 11th: 19:00 UTC
        assert_eq!(Day::of(late, before, 3 * 3600), Day::Yesterday);
        assert_eq!(Day::of(late, before, 0), Day::Today);
        // A file with no date at all (the epoch) is older, and is not a reason to panic.
        assert_eq!(Day::of(now, SystemTime::UNIX_EPOCH, 0), Day::Older);
    }

    #[test]
    fn the_headings_of_the_days_are_in_the_order_they_come_in_the_list() {
        let words: Vec<&str> = [Day::Today, Day::Yesterday, Day::ThisWeek, Day::Older].into_iter().map(Day::label).collect();
        assert_eq!(words, ["Today", "Yesterday", "Earlier this week", "Older"]);
    }

    #[test]
    fn the_tooltip_of_an_earlier_session_says_the_title_whole_and_then_what_else_there_is() {
        let title = "Refactor the session list so that the rows are grouped by the day on which the agent was last at work";
        // Nothing but a title: it, and nothing under it.
        let (label, hint) = earlier_tip(title, title, false, None, None);
        assert_eq!(label, title);
        assert_eq!(hint, "");
        // With what it used: one sentence.
        let used = sessions::Usage { fresh: 9_000, out: 3_100, cached: 40_000 };
        let (_, hint) = earlier_tip(title, title, false, None, Some(used));
        assert_eq!(hint, "Used 12k tokens (3.1k written, 9.0k read for the first time), and read 40k more from its cache.");
        // Named: the name is the label and what was asked first is under it; how it ended comes next, with a stop made.
        let (label, hint) = earlier_tip("Billing fix", title, true, Some("the tests pass"), None);
        assert_eq!(label, "Billing fix");
        assert_eq!(hint, format!("First asked: {title}. It ended: the tests pass."));
        // A sentence that has its stop is not given another.
        let (_, hint) = earlier_tip("x", "What now?", true, Some("Done\u{2026}"), None);
        assert_eq!(hint, "First asked: What now? It ended: Done\u{2026}");
    }

    #[test]
    fn a_path_that_is_too_long_is_cut_from_its_middle_so_that_its_start_and_its_end_stay() {
        // What fits is as it is.
        assert_eq!(middle("src/ui/", 20), "src/ui/");
        assert_eq!(middle("src/workspace/rail/panels/", 26), "src/workspace/rail/panels/");
        // Whole folders go from the middle, the first and the last stay.
        assert_eq!(middle("src/workspace/rail/panels/", 18), "src/\u{2026}/rail/panels/");
        assert_eq!(middle("src/workspace/rail/panels/", 13), "src/\u{2026}/panels/");
        assert_eq!(middle("a/b/c/d/e/f/", 9), "a/\u{2026}/e/f/");
        // Two folders have no middle to take: the letters of both ends stay, to the count asked for.
        assert_eq!(middle("a_very_long_folder_name/inside/", 12), "a_very\u{2026}side/");
        assert_eq!(middle("averyveryverylongfoldername/", 12).chars().count(), 12);
        assert_eq!(middle("averyveryverylongfoldername/", 12), "averyv\u{2026}name/");
        // The smallest room there is still gives something that is as long as it is asked to be, and no panic on any of it.
        for most in 0..30 {
            let cut = middle("src/workspace/rail/panels/", most);
            assert!(cut.chars().count() <= most.max(1), "{most}: {cut:?}");
        }
        assert_eq!(middle("src/workspace/", 1), "\u{2026}");
        // Letters that are more than a byte are cut as letters.
        assert_eq!(middle("\u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442}/\u{43a}\u{43e}\u{434}/\u{43c}\u{43e}\u{434}\u{443}\u{43b}\u{44c}/", 9).chars().count(), 9);
    }

    #[test]
    fn the_bar_of_a_change_has_a_cell_for_each_fifth_and_one_for_a_side_that_has_any_lines() {
        use Cell::{Added as A, Plain as P, Removed as R};
        assert_eq!(diff_cells(0, 0), [P; 5]);
        assert_eq!(diff_cells(10, 0), [A; 5]);
        assert_eq!(diff_cells(0, 3), [R; 5]);
        assert_eq!(diff_cells(47, 45), [A, A, A, R, R]);
        assert_eq!(diff_cells(50, 50), [A, A, R, R, R]);
        // A side with a line or two is not lost to the rounding: it has its cell, and the other side gives way.
        assert_eq!(diff_cells(1, 1000), [A, R, R, R, R]);
        assert_eq!(diff_cells(1000, 1), [A, A, A, A, R]);
        // Never more than five, never fewer than the sides there are.
        for added in 0..60 {
            for removed in 0..60 {
                let cells = diff_cells(added, removed);
                let (green, red) = (cells.iter().filter(|c| **c == A).count(), cells.iter().filter(|c| **c == R).count());
                assert!(green + red <= 5);
                assert_eq!(green > 0, added > 0, "{added} {removed}");
                assert_eq!(red > 0, removed > 0, "{added} {removed}");
            }
        }
    }

    #[test]
    fn a_folder_with_no_git_says_so_and_one_with_nothing_changed_says_that_in_one_line_each() {
        assert_eq!(nothing_changed(true), "Nothing has changed since the last commit");
        let title = nothing_changed(false);
        assert_eq!(title, "Changes, commits and pull requests need git. Undo works without it.");
        assert!(!title.contains('!') && !title.contains('\n'));
    }

    #[test]
    fn an_empty_changes_list_says_what_it_is_for_and_a_folder_with_no_git_is_told_the_words_that_start_one() {
        assert_eq!(nothing_changed_hint(true), "What you change shows here, to review and commit");
        assert_eq!(nothing_changed_hint(false), "Run git init in this folder to start one");
        for in_repository in [true, false] {
            let line = nothing_changed_hint(in_repository);
            assert!(!line.ends_with('.') && !line.contains('\n'), "{line}");
        }
    }

    #[test]
    fn a_running_session_row_skips_empty_and_whitespace_names_in_every_slot_and_falls_back_to_the_agent_title() {
        let base = || rail::Agent {
            key: (None, 99),
            name: "pi".to_string(),
            seat: None,
            place: None,
            look: rail::Look::Idle,
            message: None,
            task: None,
            activity: None,
            for_secs: 0,
            guessed: false,
            silence: None,
            subagents: Vec::new(),
            mark: crate::mark::Mark::default(),
            outside: None,
            gone: None,
        };
        // Named tab wins when non-empty, but Some("") and Some("  ") fall through.
        assert_eq!(running_title(Some("Custom tab"), &base()), "Custom tab");
        assert_eq!(running_title(Some(""), &base()), "pi");
        assert_eq!(running_title(Some("   "), &base()), "pi");

        // Blank message, task, place, and seat are each skipped in order.
        for blank in ["", "   "] {
            let mut with_message = base();
            with_message.message = Some("Asked for review".to_string());
            assert_eq!(running_title(Some(blank), &with_message), "Asked for review");

            let mut with_task = base();
            with_task.message = Some(blank.to_string());
            with_task.task = Some("Fix the parser".to_string());
            assert_eq!(running_title(Some(blank), &with_task), "Fix the parser");

            let mut with_place = base();
            with_place.message = Some(blank.to_string());
            with_place.task = Some(blank.to_string());
            with_place.place = Some("cursio".to_string());
            assert_eq!(running_title(Some(blank), &with_place), "cursio");

            let mut all_blank = base();
            all_blank.seat = Some(blank.to_string());
            all_blank.message = Some(blank.to_string());
            all_blank.task = Some(blank.to_string());
            all_blank.place = Some(blank.to_string());
            assert_eq!(running_title(Some(blank), &all_blank), "pi");
        }
    }
}

/// The block of the usage as the panel lays it out: the real limits, the real fold, the real wrapper, under a list that has more rows than the
/// panel has room for. What a card is made of at its two widths (`sessions_width`: 244 narrowest, 340 wide), in both looks.
#[cfg(all(test, feature = "offscreen"))]
mod usage_tests {
    use super::*;
    use crate::theme::Appearance;
    use crate::workspace::popover_kit as kit;
    use gpui_kit::{Render, TestAppContext, Window};
    use std::collections::HashMap;

    struct Panel {
        theme: Theme,
        width: f32,
        height: f32,
        open: bool,
        limits: bool,
        /// The days are the last 30 and not the last 7.
        month: bool,
    }

    /// What a model used, for a row of the models.
    fn part(model: Option<&str>, fresh: u64, out: u64) -> sessions::ByModel {
        sessions::ByModel { model: model.map(str::to_string), usage: sessions::Usage { fresh, out, cached: 0 } }
    }

    /// Six models, one of them with a name too long for any card, and the turns that said none: four rows and "and 2 more".
    fn six_models() -> Vec<sessions::ByModel> {
        vec![
            part(Some("claude-sonnet-5-5"), 500_000, 50_000),
            part(Some("claude-opus-4-6"), 200_000, 20_000),
            part(Some("gpt-5-codex"), 100_000, 9_000),
            part(Some("claude-haiku-4-5-20251001-with-a-name-that-is-far-too-long-for-a-card-of-244-points"), 80_000, 8_000),
            part(None, 30_000, 3_000),
            part(Some("gpt-5-mini"), 10_000, 1_000),
        ]
    }

    /// What the agents used in the last `days` days, in three projects, by six models.
    fn spend_of(days: usize) -> sessions::Spend {
        let used = |claude: u64| sessions::Kinds { claude: sessions::Usage { fresh: claude, out: claude / 5, cached: 0 }, ..sessions::Kinds::default() };
        sessions::Spend {
            today: 20_000,
            days: (0..days).map(|ago| used(40_000 * (days as u64 - ago as u64))).collect(),
            projects: ["/work/cursio", "/work/notes", "/work/site"].iter().map(|root| (PathBuf::from(root), used(90_000))).collect(),
            models: six_models(),
            sessions: 9,
        }
    }

    /// When the panels were drawn: the day the prices were read, and a little after.
    fn day_after_the_prices() -> SystemTime {
        std::time::UNIX_EPOCH + Duration::from_secs((20_743 + 1) * 86_400 + 12 * 3600)
    }

    impl Render for Panel {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let theme = self.theme;
            let rows = (0..30usize).map(|ix| div().id(("card-test-row", ix)).flex_none().w_full().h(px(34.0)));
            let list = div().id("card-test-scroll").flex_1().min_h_0().overflow_y_scroll().px(px(6.0)).flex().flex_col().children(rows);
            let part = |percent: u32| limits::Part { percent, fill: percent as f32 / 100.0, pace: limits::Pace::On, resets_in: "2h".into(), at: "14:00".into() };
            let said = limits::Said { five: Some(part(42)), week: Some(part(17)), resets: Some("14:00".into()), old: None };
            let told = [("Claude", said.clone()), ("Codex", said.clone()), ("omp", said)];
            let limits = self.limits.then(|| Workspace::limits_block(&told, theme));
            let spend = spend_of(if self.month { 30 } else { 7 });
            let said = |kinds: &sessions::Kinds| sessions::tokens_said(kinds.total());
            let shown = Shown { open: self.open, month: self.month, now: day_after_the_prices(), room: self.height };
            let foot = Workspace::usage_block(theme, limits, Workspace::spend_block(&spend, None, shown, theme, &said, Clicks::none()));
            let head = probe::named(div().flex_none().w_full().h(px(34.0)), || "card-test-head".to_string());
            let column = div().flex_1().min_h_0().flex().flex_col().child(head).child(probe::named(list, || "card-test-list".to_string())).children(foot);
            probe::named(div().w(px(self.width)).h(px(self.height)).flex().flex_col().child(column), || "card-test-panel".to_string())
        }
    }

    #[gpui_kit::test]
    fn the_usage_block_is_one_well_at_the_foot_with_the_list_over_it_at_both_widths_open_or_shut_in_both_looks(cx: &mut TestAppContext) {
        let near = |a: f32, b: f32, what: &str| assert!((a - b).abs() <= 0.5, "{what}: {a} is not {b}");
        // What the shut fold of a card is, to hold the open one against: its left edge, its width and its foot.
        let mut shut: HashMap<(bool, u32, u32, bool, bool), [f32; 3]> = HashMap::new();
        for open in [false, true] {
            for dark in [true, false] {
                for width in [244.0_f32, 340.0] {
                    for height in [300.0_f32, 700.0] {
                        for (limits, month) in [(true, false), (true, true), (false, false), (false, true)] {
                            let theme = Theme::new(if dark { Appearance::Dark } else { Appearance::Light });
                            let at = format!("{} {width} wide, {height} high, fold {}, limits {limits}, {} days", if dark { "dark" } else { "light" }, if open { "open" } else { "shut" }, if month { 30 } else { 7 });
                            let (_guard, handle, _view) = kit::window(cx, |_, _| Panel { theme, width, height, open, limits, month });
                            let boxes = kit::spots(cx, handle, "card-");
                            let of = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{name} is not drawn at {at}: {:?}", boxes.keys().collect::<Vec<_>>()));
                            let (panel, list, block, head) = (of("card-test-panel"), of("card-test-list"), of("card-usage-block"), of("card-usage"));

                            // One block, inset like the list is from the sides of the panel, and 6 above its foot: also when the card is short.
                            near(block[0], panel[0] + USAGE_INSET, &format!("the block's left edge at {at}"));
                            near(block[2], panel[2] - 2.0 * USAGE_INSET, &format!("the block's width at {at}"));
                            near(block[1] + block[3], panel[1] + panel[3] - USAGE_INSET, &format!("the block ends above the foot of the panel at {at}"));
                            // The list gives way to it and none of its rows reaches into it: a lit step lies between them.
                            assert!(list[1] + list[3] + design::XS <= block[1] + 0.5, "the list reaches into the block at {at}: {list:?} over {block:?}");
                            assert!(list[3] > 0.0 && list[3] < 30.0 * 34.0, "the list is what scrolls at {at}: {list:?}");
                            // What it says begins where the words over the groups of the list begin: 14 from the panel, the fold's head and the limits.
                            near(head[0] + design::XS, panel[0] + 14.0, &format!("the head's words at {at}"));
                            if limits {
                                let first = of("card-limits-claude");
                                near(first[0], panel[0] + 14.0, &format!("the first limits line at {at}"));
                                assert!(first[1] + first[3] <= head[1] + 0.5, "the limits touch the head of the fold at {at}");
                                // What the week says ends inside the block with its 4 of padding: a narrow card shortens the bars, it does not push the percentages out.
                                for agent in ["claude", "codex", "omp"] {
                                    let week = of(&format!("card-limits-{agent}-week"));
                                    assert!(week[0] + week[2] <= block[0] + block[2] - design::XS + 0.5, "the week of {agent} is pushed out of the block at {at}: {week:?} in {block:?}");
                                }
                            }
                            // The chart is inside the block with room round it, and above its foot.
                            if open {
                                for ago in 0..if month { 30 } else { 7 } {
                                    let bar = of(&format!("card-usage-day-{ago}"));
                                    assert!(bar[0] >= block[0] + 8.0 - 0.5 && bar[0] + bar[2] <= block[0] + block[2] - 8.0 + 0.5, "bar {ago} is not inside the block at {at}: {bar:?} in {block:?}");
                                    assert!(bar[1] >= head[1] + head[3] - 0.5 && bar[1] + bar[3] <= block[1] + block[3] - design::SM + 0.5, "bar {ago} touches the foot of the block at {at}: {bar:?} in {block:?}");
                                }
                            }
                            // Shut or open it is the one block: the same edges and the same foot, the open one taller.
                            let key = (dark, width as u32, height as u32, limits, month);
                            let edges = [block[0], block[2], block[1] + block[3]];
                            if open {
                                let was = shut[&key];
                                near(edges[0], was[0], &format!("the left edge of the open block at {at}"));
                                near(edges[1], was[1], &format!("the width of the open block at {at}"));
                                near(edges[2], was[2], &format!("the foot of the open block at {at}"));
                            } else {
                                shut.insert(key, edges);
                            }
                        }
                    }
                }
            }
        }
    }


    #[test]
    fn the_models_are_one_row_each_and_what_said_no_model_is_other_and_last_where_it_ties() {
        let rows = model_rows(&[
            part(Some("claude-sonnet-5-5"), 500_000, 50_000),
            part(Some("claude-sonnet-5-5-20260101"), 100_000, 10_000),
            part(Some("claude-opus-4-6"), 200_000, 20_000),
            part(Some("acme-1"), 300_000, 30_000),
            part(None, 330_000, 0),
        ]);
        let said: Vec<(&str, u64, Option<u64>)> = rows.iter().map(|row| (row.name.as_str(), row.tokens, row.cents)).collect();
        // Two ids of one model are one row, and its price is theirs added: 0.5M new at $2 and 50k out at $10 is 150 cents, and 0.1M and 10k is
        // 30. A model that has no price has none, and nor has other, and the two that tie are told by `other` coming last.
        assert_eq!(
            said,
            [("sonnet 5.5", 660_000, Some(180)), ("acme-1", 330_000, None), ("other", 330_000, None), ("opus 4.6", 220_000, Some(150))]
        );
        assert_eq!(rows[0].ids, ["claude-sonnet-5-5", "claude-sonnet-5-5-20260101"]);
        assert_eq!(rows[0].said_of(), "claude-sonnet-5-5, claude-sonnet-5-5-20260101");
        assert!(rows[2].ids.is_empty());
        assert_eq!(rows[2].said_of(), "Turns that did not say which model they ran on.");
        assert!(model_rows(&[]).is_empty());
    }

    #[test]
    fn what_it_would_have_cost_is_said_as_sure_as_it_is_and_the_tooltip_says_what_is_left_out() {
        let now = day_after_the_prices();
        // Two of the six models have no price, and the turns that said none are not priced: the amount is "at least", and the tooltip
        // names what is not in it. sonnet 5.5 is 150 cents, opus 4.6 150, gpt-5-codex 22 (21.5), gpt-5-mini 0 (0.45): 322.
        let spend = spend_of(7);
        let rows = model_rows(&spend.models);
        let (said, tip) = cost_words(&spend, &rows, now).unwrap();
        assert_eq!(said, "at least $3.22 at API list prices");
        let long = pricing::short_name("claude-haiku-4-5-20251001-with-a-name-that-is-far-too-long-for-a-card-of-244-points");
        assert_eq!(
            tip,
            format!(
                "What these tokens would cost at the vendors' public API prices. A plan can cost you less. This is not your bill. \
                 Not in the amount, for it has no price: {long}, other."
            )
        );
        // Every model has a price: about.
        let priced = sessions::Spend { models: vec![part(Some("claude-sonnet-5-5"), 1_000_000, 100_000), part(Some("gpt-5-codex"), 800_000, 60_000)], ..spend_of(7) };
        let (said, tip) = cost_words(&priced, &model_rows(&priced.models), now).unwrap();
        assert_eq!(said, "about $4.60 at API list prices");
        assert!(tip.ends_with("This is not your bill."), "{tip}");
        // The prices are old: the tooltip says so.
        let later = now + Duration::from_secs(200 * 86_400);
        assert!(cost_words(&priced, &model_rows(&priced.models), later).unwrap().1.contains("may have changed"));
        // No price for any: no amount, no dollars at all; and nothing used by a model that said none is no amount either.
        let none = sessions::Spend { models: vec![part(Some("acme-1"), 1_000, 100), part(None, 500, 50)], ..spend_of(7) };
        assert_eq!(cost_words(&none, &model_rows(&none.models), now), None);
        assert!(model_rows(&none.models).iter().all(|row| row.cents.is_none()));
    }

    #[test]
    fn the_shut_line_is_short_and_follows_the_days_it_is_told_for() {
        let said = |kinds: &sessions::Kinds| sessions::tokens_said(kinds.total());
        let week = usage_line(&spend_of(7), &said);
        let month = usage_line(&spend_of(30), &said);
        assert_eq!(week, "336k today \u{b7} 1.3M in 7 days");
        assert_eq!(month, "1.4M today \u{b7} 22M in 30 days");
        // It is one line of a card of 244 points, and it has no dollars in it: those are in the open fold.
        assert!(week.chars().count() <= 40 && month.chars().count() <= 40, "{week} / {month}");
        assert!(!week.contains('$') && !month.contains('$'));
        // The bars of a month take the room of the letters, and no bar is taller than the room of the chart.
        assert_eq!(usage_bar_plain(900, 900), USAGE_CHART);
        assert_eq!(usage_bar_plain(0, 900), 2.0);
        assert!((0..=1000).all(|total| usage_bar_plain(total, 1000) <= USAGE_CHART));
    }

    #[gpui_kit::test]
    fn the_open_block_has_the_switch_the_chart_the_cost_and_the_models_and_the_shut_one_has_none_of_them(cx: &mut TestAppContext) {
        let near = |a: f32, b: f32, what: &str| assert!((a - b).abs() <= 0.5, "{what}: {a} is not {b}");
        for dark in [true, false] {
            for width in [244.0_f32, 340.0] {
                let mut heights = Vec::new();
                for month in [false, true] {
                    let theme = Theme::new(if dark { Appearance::Dark } else { Appearance::Light });
                    let at = format!("{} {width} wide, {} days", if dark { "dark" } else { "light" }, if month { 30 } else { 7 });
                    // Shut it is a line, and none of the rest is drawn.
                    {
                        let (_guard, handle, _view) = kit::window(cx, |_, _| Panel { theme, width, height: 700.0, open: false, limits: true, month });
                        let shut = kit::spots(cx, handle, "card-");
                        for name in ["card-usage-7d", "card-usage-30d", "card-usage-cost", "card-usage-model-0", "card-usage-models-more", "card-usage-day-0"] {
                            assert!(!shut.contains_key(name), "{name} is drawn in the shut fold at {at}");
                        }
                    }
                    let (_guard, handle, _view) = kit::window(cx, |_, _| Panel { theme, width, height: 700.0, open: true, limits: true, month });
                    let boxes = kit::spots(cx, handle, "card-");
                    let of = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{name} is not drawn at {at}: {:?}", boxes.keys().collect::<Vec<_>>()));
                    let (block, head) = (of("card-usage-block"), of("card-usage"));
                    let inside = |what: &str, spot: [f32; 4]| {
                        assert!(spot[0] >= block[0] + design::XS - 0.5, "{what} is out of the block's left edge at {at}: {spot:?} in {block:?}");
                        assert!(spot[0] + spot[2] <= block[0] + block[2] - design::XS + 0.5, "{what} is out of the block's right edge at {at}: {spot:?} in {block:?}");
                    };
                    // The switch: its two choices side by side under the head, small, in the block.
                    let (seven, thirty) = (of("card-usage-7d"), of("card-usage-30d"));
                    assert!(seven[1] >= head[1] + head[3] - 0.5, "the switch is over the head at {at}");
                    near(seven[1], thirty[1], &format!("the choices are in one row at {at}"));
                    assert!(seven[0] + seven[2] <= thirty[0] + 0.5, "7 days is left of 30 days at {at}: {seven:?} {thirty:?}");
                    assert!(seven[3] <= 24.0 && thirty[3] <= 24.0, "the switch is small at {at}: {seven:?}");
                    inside("7 days", seven);
                    inside("30 days", thirty);
                    // The chart, under it, a bar for each day and each bar in the block.
                    let days = if month { 30 } else { 7 };
                    for ago in 0..days {
                        let bar = of(&format!("card-usage-day-{ago}"));
                        inside(&format!("bar {ago}"), bar);
                        assert!(bar[1] >= seven[1] + seven[3] - 0.5, "bar {ago} is over the switch at {at}");
                        assert!(bar[2] >= 3.0, "bar {ago} is too thin to see at {at}: {bar:?}");
                    }
                    assert!(!boxes.contains_key(&format!("card-usage-day-{days}")), "more bars than days at {at}");
                    let chart_foot = (0..days).map(|ago| of(&format!("card-usage-day-{ago}"))).map(|bar| bar[1] + bar[3]).fold(0.0_f32, f32::max);
                    // What it would have cost, in one line under the chart.
                    let cost = of("card-usage-cost");
                    assert!(cost[1] >= chart_foot - 0.5 && cost[3] <= 20.0, "the cost is one line under the chart at {at}: {cost:?}");
                    inside("the cost", cost);
                    // The models: four rows, one under the other, and the rest in a line. The numbers of a row are in columns that end at
                    // one place in every row, and a name that is too long is cut short, never pushing them out.
                    assert!(!boxes.contains_key("card-usage-model-4"), "a fifth model has a row at {at}");
                    let mut was = cost;
                    let mut ends = Vec::new();
                    for ix in 0..4 {
                        let (row, name) = (of(&format!("card-usage-model-{ix}")), of(&format!("card-usage-model-{ix}-name")));
                        let (tokens, price) = (of(&format!("card-usage-model-{ix}-tokens")), of(&format!("card-usage-model-{ix}-cost")));
                        assert!(row[1] >= was[1] + was[3] - 0.5, "row {ix} is not under the one before at {at}");
                        assert!(row[3] <= 20.0, "row {ix} is more than a line at {at}: {row:?}");
                        inside(&format!("row {ix}"), row);
                        near(price[0] + price[2], row[0] + row[2] - design::XS, &format!("the cost of row {ix} ends at the row's edge at {at}"));
                        near(tokens[0] + tokens[2] + 8.0, price[0], &format!("the tokens of row {ix} end where the cost begins, 8 off, at {at}"));
                        assert!(name[0] + name[2] <= tokens[0] + 0.5, "the name of row {ix} runs into the tokens at {at}: {name:?} {tokens:?}");
                        assert!(name[2] > 20.0, "the name of row {ix} has no room at {at}: {name:?}");
                        ends.push((tokens[0] + tokens[2], price[0] + price[2]));
                        was = row;
                    }
                    for (ix, (tokens, price)) in ends.iter().enumerate() {
                        near(*tokens, ends[0].0, &format!("the tokens of row {ix} end where those of row 0 do at {at}"));
                        near(*price, ends[0].1, &format!("the cost of row {ix} ends where that of row 0 does at {at}"));
                    }
                    let more = of("card-usage-models-more");
                    assert!(more[1] >= was[1] + was[3] - 0.5, "\"and 2 more\" is not under the rows at {at}");
                    inside("\"and 2 more\"", more);
                    heights.push(block[3]);
                }
                // A month has as tall a block as a week: the bars take the room of the letters, and turning the switch does not move it.
                near(heights[1], heights[0], &format!("the block is as tall for 30 days as for 7 at {width} wide ({})", if dark { "dark" } else { "light" }));
            }
        }
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "card/panel_foot_tests.rs"]
mod panel_foot_tests;

