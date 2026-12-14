//! Two panels sit beside the panes, and show three views of the project that the pane in front is in. At the left, the
//! sessions that agents had in it; at the right, its files and what has changed in it since the last commit, which are one
//! panel with a switch between the two (`render_sessions`, `render_files`).
//!
//! The files are drawn in `files_view`. Here are the other two views, and what goes with them: going back to a session that
//! an agent had before, and reading a change in the panel: it is read again while it is looked
//! at, a piece of it can be handed to the agent in front, and a line of it can
//! have a comment, which goes to the agent with the others as a review.

use super::peek::{Peek, Review};
use super::*;
use crate::controls::{Phase, Room, StateBlock, Way, Why, state_block, waiting_block};
use crate::design::{self, Lit, Surface as _, Tone};
use crate::{asked, diff, family, gitops, limits, sessions};
use std::collections::BTreeMap;
use std::time::SystemTime;
use crate::design::{Form, Shaped};

pub(super) mod calm;
mod family_rows;
mod feed_rows;
mod read_marks;
mod preview;
mod session_buttons;
// The archives of the last seconds, for the key that takes one back (b3724).
pub(in crate::workspace) mod session_archive_history;
// Shift-Command-Z after an undo of an archive: the archive that was taken back last is put away again (b3604).
mod session_redo;
// The lines of the card on a row of an earlier session: the folder, the computer, the worktree, the agent and where it was read from (b3371).
mod session_facts;
mod session_marks;
mod session_note_rows;
/// How a session was archived before a press of Archive: what the line at the foot keeps, to put it back (`notice::Action::UndoArchive`).
pub(in crate::workspace) use session_marks::Archiving;
mod session_hidden;
// Several rows of the list chosen at once, and the bar that does one thing to all of them (b3713).
mod session_select;
mod session_rows;
// The words typed in the panel look through every project, as the one search does: what they find in the others' folders joins the rows and says whose it is (`session_wide`).
mod session_wide;
// The list in groups (`Group by` in its funnel): what a group is made of and in which order they stand (`session_groups`), and how the window draws, folds and keeps them (`session_group_rows`).
mod session_group_rows;
mod session_groups;
// The state of the pull request of the branch each session ran on: a word on the row and lines of the funnel (`session_prs`).
mod session_prs;
// What a row says besides its title, and the five switches `Show` of the funnel that put it there (b3720).
mod session_show;
// Who else is attached to the server that holds this window's panes: one quiet line at the foot of the list (b3716).
mod session_presence;
// The ring round the dot of a running row that says how far the agent has come (b3717).
mod progress_ring;
// A run of the Sessions list put away, or marked read, with one press: `Archive older sessions`, `Archive all` and `Mark all as read` (b3703, b3704).
mod session_bulk;
// What Archive does to the background commands of a Thread, and the words that say how many it stopped.
mod session_stop;
// `Copy session as markdown`: what an earlier session said, read from the file of its agent, put on the clipboard as the document of a Thread (b3702).
mod session_markdown;
mod session_stands;
mod session_tail;
// The lines at the foot of the list of All folders that bring the rest of an agent's sessions, a page at a time (`sessions::scope`).
mod session_rest;
// The past sessions as plain rows of the list of tabs, and the body of the card of the strip (his A1089a).
mod past_rows;
// The past sessions of the projects of the list that are not in front: what is read for them and the rows made of it (his A1234b).
mod past_glimpse;
// A row of an earlier session carried onto a pane: the session goes back there (b1662).
mod session_drop;
pub(in crate::workspace) use session_drop::DraggedSession;
// The group `Running` over the earlier sessions: the sessions that run on this computer now, whoever started them (design41).
mod running_group;
// `Join a session...` (build273): the sessions that run, as a list of their own, and the agent's own screen joined to the one that is picked; and what it says.
mod join;
mod join_words;
// The Branch view: what it says as data (`branch_view`) and the block that draws it in the panel and in a popover (`branch_block`).
mod branch_block;
pub(in crate::workspace) mod branch_view;
/// The sheet `Clean up branches`, as data: its rows, ticks, words and second question (the sheet itself is `tasks/sheet/cleanup.rs`).
pub(in crate::workspace) mod branch_cleanup;
/// What the Branch view keeps under its line about the checks: the notes of the failing ones, as data (b3396).
pub(in crate::workspace) mod branch_notes;
mod ship_view;
// The box over a long list of changes that narrows it by words, and the funnel that leaves out the deleted, the viewed and the test files.
mod changes_filter;
// The button that starts a repository in a folder that has none, in the Changes panel (b3402).
mod git_init;
// What the foot of the Changes panel says beside the commit: the stashes (and, after them, the tags and the history of a file).
pub(in crate::workspace) mod ship_depth;
// The tags section of that foot.
pub(in crate::workspace) mod ship_tags;
// The history of a file in that foot.
pub(in crate::workspace) mod ship_history;
// Who a commit is by: the calm line in the commit box where git does not know, and the two lines that set a name and an email.
pub(in crate::workspace) mod ship_who;
pub(super) mod turn_group;
mod review_ask;
// The turns of a Thread one at a time (the picker of the Changes side): what was kept, and what one turn changed.
pub(in crate::workspace) mod turn_pick;
// The files of the Changes list that a person marked as viewed: what is kept, the walk to the next one, and the tick (`build49_review_remembers`).
pub(in crate::workspace) mod viewed;
// The page of one commit in the Branch view (what it changed, a line for each file) and the menu of the bases that the view can be compared with: the plan, and what draws it.
pub(in crate::workspace) mod commit_page;
mod commit_block;
// What a Sessions row asks of the agent that keeps the session (`Delete…`, the title), and the words that say where the agent has no method for it.
mod session_agent;
// The Changes tab with a diff in it: how the list and the diff share the tab, and the drawing of the two.
pub(in crate::workspace) mod diff_columns;
// Whether the folder of a session that is gone back to is there, asked of a disk that may not answer.
mod resume_folder;

/// How long what was read of the sessions is believed.
const EARLIER_FOR: Duration = Duration::from_secs(20);
/// How many rows the first read of a project's sessions asks for: about what the first screen of the list shows.
const FIRST_ROWS: usize = 25;
/// How long what was read of the answers of the agents (what is kept of them) is believed.
const HEARD_FOR: Duration = Duration::from_secs(20);
/// How long what another computer said of the agents it can be asked about is believed, and how long after it could
/// not be reached it is not asked again.
const THERE_FOR: Duration = Duration::from_secs(600);
const THERE_RETRY: Duration = Duration::from_secs(60);

/// How long what was counted of the changes is believed.
const COUNTED_FOR: Duration = Duration::from_secs(6);
/// The most files of the changes that are listed.
const MOST_LISTED: usize = 500;
/// The one name of the act of putting a file, some of its lines, a piece of a change or the comments on an agent's prompt: the head of
/// a file, the diff's hunk row, the search's foot, the menu of a row and the bar of several files all say it. Nothing is sent: the
/// text lands on the input line and the person adds the question (the owner took this word over `Ask agent`, 2026-10-20).
pub(in crate::workspace) const ADD_TO_PROMPT: &str = tr_const!("Add to prompt");
/// The picture of that act, on every door that says it: the plus the window already has for adding (the field's attach button wears
/// it). Never `assets::SEND`, the arrow of a message that has left: a door that only puts words on the line must not wear it.
pub(in crate::workspace) const ADD_ICON: &str = assets::PLUS;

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
            View::Sessions => tr!("Sessions"),
            View::Files => tr!("Files"),
            View::Changes => tr!("Changes"),
            View::Plugin => tr!("Plugin"),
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
    /// "sessions", for the card that was one place with three views: the sessions are the past rows of the list now (see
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
    /// When that read began, and the timer that has the list drawn again when it has gone on for `controls::SLOW_AFTER` (a disk that does not answer): the list then says so and has `Try again`.
    reading_watch: Option<crate::controls::SlowWatch>,
    /// The sessions of every folder, read while words are typed in the panel so that they find the ones of other projects too (`session_wide`), and the read that is under way.
    wide: Option<session_wide::Wide>,
    wide_reading: Option<Task<()>>,
    digesting: Option<Task<()>>,
    /// What the agents of the chat list said they had in the project, when asked over ACP (see `asked`): what is kept of
    /// their answers is read when the sessions are shown, and the agents that are due are asked in the background.
    heard: Option<Heard>,
    hearing: Option<Task<()>>,
    /// What was read of the past sessions of the other projects of the list, by project (`past_glimpse`), and the read of one of them that is under way: never two at once.
    glimpses: HashMap<PathBuf, past_glimpse::Glimpse>,
    glimpsing: Option<Task<()>>,
    /// The sessions that run now, as the files of the agents said: the group `Running` over the earlier ones (`running_group`).
    running: running_group::Group,
    /// A `Join a session...` that is going on: the readers being asked, and the door of the session that was picked (`join`).
    join: join::State,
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
    /// The change that is looked at in the panel, on the Changes tab: the one of the current card of the review (`pile`), whose other cards keep theirs in their entries.
    pub(super) peek: Option<Peek>,
    /// The review in the panel as one list of cards, one for each changed file (`peek::pile`); none while nothing is looked at.
    pub(super) pile: Option<super::peek::pile::Pile>,
    /// Where the person was in the reviews that were put away, and which cards they folded, for as long as the window runs.
    pub(super) peek_places: super::peek::pile::Places,
    /// The differences of whitespace at the edges of a line are not shown in a change (the key `W`, b3641): kept with the window, so the files that follow have it too.
    pub(super) ignore_trim: bool,
    /// The file that is read in the panel (see `preview`): not at the same time as a change.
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
    /// The notes on sessions (`session_notes`), read with the marks.
    notes: crate::session_notes::Notes,
    /// The place the sessions are filtered by words in, made when the group is first drawn.
    pub(super) filter: Option<Entity<Field>>,
    /// The agents the list is of (by `session_rows::agent_key`): none is all of them. Kept with the layout.
    chips: std::collections::BTreeSet<String>,
    /// The ways an agent stands that the list is of (`session_stands::Posture`): none is all of them. Not kept: a window starts with every agent in it.
    states: std::collections::BTreeSet<session_stands::Posture>,
    /// The list is of all folders and not of the project that is shown. Kept with the layout.
    all_folders: bool,
    /// The agents whose other sessions (those of no Project's folder, which Cursio did not begin) the list of All folders brings, and how many rows of each are asked for: a page for
    /// each press (`sessions::scope::PAGE`). Which agents is kept with the layout; how far each was brought is not.
    rest: Vec<(sessions::Product, usize)>,
    /// What the list was read with is not what is asked now (a line of the rest was pressed): it is read again at once and not when its time comes.
    rest_asked: bool,
    /// How the list is put in groups: the way, the order of the groups and which are folded to their head (`session_groups`). Kept with the layout.
    groups: session_groups::View,
    /// Where the sessions ran (their project, and what kind of folder it is), read from the disk once for each folder (`session_group_rows`).
    places: std::cell::RefCell<HashMap<PathBuf, session_groups::Where>>,
    /// The state of the pull request of the branch each session ran on, asked of GitHub in the background (`session_prs`).
    prs: session_prs::Prs,
    /// The states of pull request that the list is cut to, chosen in the funnel: none is every session.
    pr_picks: std::collections::BTreeSet<session_prs::Pick>,
    /// Who else is attached to the server that holds this window's panes, as it last told (`session_presence`): none while no other window is.
    attached: Option<session_presence::Told>,
    /// The sessions that were archived are listed too, dimmed (the switch `Show archived` of the funnel's menu, or the fold at the foot of the card's list, is on).
    pub(super) show_archived: bool,
    /// The sessions with no title are listed too, among the others by time (the fold `No title (N)` is open; `design26_sessions_door` s2).
    show_untitled: bool,
    /// How many rows are listed under the first of the days beyond what shows at first: each press of `More sessions` adds a batch (`session_rows::MORE_STEP`), and `Show fewer`
    /// puts it back to none.
    more: usize,
    /// The menu of a session, and where the keyboard was before it.
    menu: Option<session_rows::SessionMenu>,
    menu_focus: Option<FocusHandle>,
    /// What the person chose for the panes an agent began (by the agent's pane): open (true) or folded away (false). Where they chose
    /// nothing, the panes are folded once all are done (`family::folded`). The list of the tabs reads and writes the same word for the helpers under a
    /// Manager's row (`Workspace::toggle_family`), so the two places show one fold.
    pub(super) family_open: HashMap<rail::Key, bool>,
    /// What the list of the agents at work keeps of its order while the pointer is on the Sessions list, by the agent's pane (`hold_still`, b2855). In memory, never saved.
    pub(super) hold: super::hold_still::Hold<rail::Key>,
    /// A click on a row that waits to see whether a second one comes (a double click names the session).
    pending: Option<Task<()>>,
    /// A row of an earlier session is carried: every pane takes a drop (`session_drop`). Put down with every other carry (`put_down_pane`).
    pub(super) carrying_session: bool,
    /// The pane that the carried row is over now: the one that shows the box that says what a drop does (`Workspace::session_over`).
    pub(super) session_over: Option<PaneId>,
    /// The Used block of the Subscriptions page is told for the last 30 days and not the last 7 (its switch): what it was left at is kept
    /// with the layout (the page asks the window to keep it: `Workspace::set_usage_month`).
    usage_month: bool,
    /// The limits of the agents are being read (see `limits`).
    limiting: Option<Task<()>>,
    /// The list of the changes is folded to its header line (the button there, "Collapse all").
    pub(super) changes_folded: bool,
    /// What the box and the funnel over that list leave out of it (`changes_filter`).
    pub(super) changes_filter: changes_filter::ChangesFilter,
    /// The tree of the Files view is folded to its root row (the arrow of that row, `files_view::root_row`).
    pub(super) tree_folded: bool,
    /// The groups of the Changes list that are folded to their head (the arrow of the head, `ship_view::ship_group_head`); the others list their files.
    pub(super) groups_folded: Vec<turn_group::Section>,
    /// Which scope of changes is listed in the Changes panel (`Uncommitted`, `Branch vs Base`, `Staged Only`).
    pub(super) changes_scope: ReviewScope,
    /// What the Changes view keeps beyond what git says: the commit box, what is asked a second time, the pull request.
    pub(super) ship: ship::Ship,
    /// The question and the start of `Start a git repository`, which the Changes of a folder with no repository offers.
    git_init: git_init::State,
    /// The files that the last turn of a Thread changed, which are the first group of the changes (`turn_group`).
    pub(super) turn: turn_group::TurnGroup,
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
    /// The presses of Archive of the last seven seconds, for the key that takes the newest back (`session_archive_history`, b3724).
    pub(super) archived_lately: session_archive_history::History,
    /// Cached merged, sorted, and filtered sessions list (`earlier_all`, `Item`s, `Arranged`).
    sessions_cache: std::cell::RefCell<Option<session_rows::SessionsCache>>,
    /// How many times the merged and arranged sessions list was rebuilt.
    pub(super) sessions_rebuilds: std::cell::Cell<usize>,
    /// How many session rows `#card-sessions-list` built in its most recent frame.
    pub(super) sessions_rows_drawn: std::cell::Cell<usize>,
    /// When a press of Archive or Pin last moved the rows of the list, and where the pointer was: the buttons of the rows are held back
    /// (`session_buttons::held`) until the pointer has left that spot or has rested on it.
    rows_moved: std::cell::Cell<Option<(Instant, (f32, f32))>>,
    /// The row of the earlier sessions that the pointer came onto last, and when (`session_buttons::meant_for_the_row`): a press on a button
    /// of that row that comes with the pointer is the hand going to the row.
    arrived: std::cell::Cell<Option<(usize, Instant)>>,
    /// The row that has the keyboard in the Sessions panel (running rows first, then earlier rows).
    pub(super) session_pick: usize,
    /// The rows of the list that were chosen with a click that held the secondary key or Shift (`session_select`): of the window, not saved.
    chosen_rows: session_select::ChosenRows,
    /// The place in the walk that a key moved the ring to and that no frame has brought into view yet: the frame that draws that row turns the list to it
    /// (`walked_to`, `card_sessions`, `earlier_section`) and clears it.
    bring_pick: std::cell::Cell<Option<usize>>,
    /// The row that has the keyboard in the Changes panel (in visual order across groups).
    pub(super) change_pick: usize,
    /// Reusable `FocusHandle`s for controls and lists in the side panels, keyed by stop name.
    pub(super) stops: std::cell::RefCell<HashMap<String, FocusHandle>>,
    /// The question that `Delete…` on a session row asks, and the sessions that an agent is being asked to delete (`session_agent`).
    agent_ask: session_agent::State,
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

/// What is being given a name in the sessions' panel.
#[derive(Clone, Debug, PartialEq, Eq)]
enum NameFor {
    /// A session that is over, by `sessions::name_key`.
    Session(String),
    /// The note on a session (by `sessions::name_key`): the line under its title.
    Note(String),
    /// A group of the person's own in the Sessions list (by its id in the marks): its name, typed in its head.
    Group(String),
}

/// The name that is being typed, and what it is for.
struct Naming {
    target: NameFor,
    field: Entity<Field>,
}

impl Card {
    /// The file that was read in the panel is closed: a change is looked at in its place.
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

    /// The agents whose other sessions the list of All folders brought when the layout was kept: a page of each (a name that no agent of files has is let go).
    pub(super) fn with_rest(mut self, saved: &[String]) -> Card {
        for product in saved.iter().filter_map(|key| sessions::scope::file_agent_of(key)) {
            if !self.rest.iter().any(|(asked, _)| *asked == product) {
                self.rest.push((product, sessions::scope::PAGE));
            }
        }
        self
    }

    /// What the layout keeps of the rest: the agents whose other sessions are brought, by name.
    pub(super) fn rest_saved(&self) -> Vec<String> {
        self.rest.iter().map(|(product, _)| product.key().to_string()).collect()
    }

    /// How the list of sessions was put in groups when the layout was kept.
    pub(super) fn with_groups(mut self, saved: &crate::config::SessionGroups) -> Card {
        self.groups = session_groups::View::from_saved(saved);
        self
    }

    /// What the layout keeps of the groups of the list: nothing for a list that is as it begins.
    pub(super) fn groups_saved(&self) -> crate::config::SessionGroups {
        self.groups.saved()
    }

    /// For how long the Used block of the Subscriptions page was told when the layout was kept: the last 30 days (true), or the last 7.
    pub(super) fn with_usage(mut self, month: bool) -> Card {
        self.usage_month = month;
        self
    }

    /// What the layout keeps of the Used block.
    pub(super) fn usage_saved(&self) -> bool {
        self.usage_month
    }

    /// Nothing is looked at.
    pub(super) fn put_away(&mut self) {
        self.put_pile_away();
        self.preview = None;
    }

    /// The panel at the right takes the page that a Tab remembered (`panel_memory`). Nothing is clicked and no window is asked, so this is
    /// what `card_show` and the switch of the scopes do besides naming the view: what is counted of the changes is read again when the
    /// Changes come, and the rows of the branch are asked for when its scope does.
    pub(super) fn take_page(&mut self, page: super::panel_memory::Page) {
        use super::panel_memory::Page;
        match page {
            Page::Files => self.view = View::Files,
            Page::Changes(scope) => {
                if self.view != View::Changes {
                    self.counted = None;
                }
                self.view = View::Changes;
                if self.changes_scope != scope {
                    self.changes_scope = scope;
                    if scope == ReviewScope::BranchVsBase {
                        self.ship.stale = true;
                    }
                }
            }
            Page::Plugin { plugin, panel } => {
                self.view = View::Plugin;
                self.plugin = Some((plugin, panel));
            }
        }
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

    /// The menu of a session is let go with no keyboard given back, for the one search that took the keyboard from it (`Workspace::show_palette`).
    pub(super) fn drop_menu(&mut self) {
        self.menu = None;
    }

    #[cfg(test)]
    pub(super) fn set_test_earlier(&mut self, root: PathBuf, list: Vec<sessions::Past>) {
        // The number of a list is what the rows' cache is keyed by, so a list that is set by hand takes a fresh one, as a read does
        // (a fixed 1 met the 1 of the first real read of a lone run and the cache answered with the rows of the list before). A
        // read that is still going would put its own list over this one when it ends: it is let go, and the timestamps are put an
        // hour ahead so that a slow run under load never crosses `MARKS_FOR` (3 s), `EARLIER_FOR` (20 s) or `HEARD_FOR` (20 s) and
        // replaces the test rows with a disk read of `/tmp/...`.
        let at = Instant::now() + Duration::from_secs(3600);
        self.reading = None;
        self.reading_watch = None;
        self.hearing = None;
        self.limiting = None;
        // A list that is set by hand was cut where it is longer than the cap, as a read says it (`card_read_earlier_within`); it is kept whole, for the tests that page through it.
        let cut = list.len() > session_rows::read_cap(self.all_folders);
        self.earlier = Some(Earlier {
            id: NEXT_EARLIER_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            root: root.clone(),
            all: self.all_folders,
            list,
            cut,
            behind: Vec::new(),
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
    /// The read stopped at its cap with sessions behind it: the list is the newest of what there is, and says so (`cut_words`). Not while the read ended by itself, even if it ended at the cap.
    pub(super) cut: bool,
    /// What stands behind the rows of each agent that keeps files, for the list of All folders: how many files are not rows, and whether the rest of the agent was asked for
    /// (`sessions::scope::Behind`). None for the list of a project.
    pub(super) behind: Vec<sessions::scope::Behind>,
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
    /// Which of the programs that its chat list needs it has (`Told::found`), where it said: what an agent that is to be started there is judged by. None until it has said, and where its Cursio does
    /// not tell it; what it said last stays where it could not be asked again.
    found: Option<std::collections::HashSet<String>>,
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
            Ok(told) => There { askers: asked::askers_told(&told), found: None, said: None, older: false, at },
            Err(why) if far::is_older(&why) => {
                let said = tr_f!("Cursio on {host} is older than this one: update it there (Settings, Computers) to see the sessions of its other agents.", host = host);
                There { askers: Vec::new(), found: None, said: Some(said), older: true, at }
            }
            Err(why) => There { askers: known, found: None, said: Some(far::explained(&why, host)), older: false, at },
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

/// Who asks the agents that are due once what they said last time was read (`card_hear`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Ask {
    /// A door to the sessions (the panel) or the end of an answer: every agent that is asked by itself and is due.
    Door,
    /// The list of tabs, for the project in front (his A1248f): the same agents, and not Cursor Agent (`asked::the_list_may_ask`).
    List,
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

/// Where a way back to a session starts: in a tab of its own, as a press on a row does it, or in the place of a pane, which a row that was let go over
/// that pane does (`session_drop`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ResumeAt {
    Tab,
    Pane(PaneId),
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

/// What the agents said the last time they were asked about the project at `root`, as the disk has it, and the project as an agent may say where it was: as it is written, and as the system
/// tells it (a link, and the folders of the project's copies). Nobody is asked; this reads files, so it is for a thread that is not the window's (`card_hear`, `past_glimpse`).
fn heard_in(root: &Path, askers: &[asked::Asker], machine: Option<&str>) -> (Vec<PathBuf>, Vec<asked::Cache>) {
    let dir = crate::config::data_dir();
    let mut roots = vec![root.to_path_buf()];
    // (Over there a link is for the computer there to say: it tells the folder as it was asked about.)
    if machine.is_none() {
        if let Ok(real) = crate::os_fs::canonical(root)
            && real != root
        {
            roots.push(real);
        }
        for copy in projects::copies_of(root) {
            if let Ok(real) = crate::os_fs::canonical(&copy.root)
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
    let caches: Vec<asked::Cache> = askers.iter().filter_map(|asker| asked::load(&dir, machine, &asker.name, root)).collect();
    (roots, caches)
}

/// The sessions of a project that are over, where the project is: on this
/// computer, or on the one that `far` is the way to (and why not, when not), and whether
/// there were more of them than the list keeps (`session_rows::read_cap`). What another
/// computer tells is the newest of what it keeps, which is no cut of this cap.
fn earlier_in(far: Option<&Arc<Far>>, root: &Path, all: bool) -> Result<(Vec<sessions::Past>, bool), String> {
    match far {
        None => Ok(match sessions::Homes::here() {
            Some(homes) => {
                let cap = session_rows::read_cap(all);
                // One read of the files tells both the rows and whether there were more of them than the cap (it asked a second read for one row more).
                if all {
                    sessions::everywhere::earlier_everywhere_counted(&homes, cap, sessions::wall_now())
                } else {
                    sessions::earlier_listed_counted(root, &homes, cap, sessions::wall_now())
                }
            }
            None => (Vec::new(), false),
        }),
        Some(far) => {
            let told = far
                .ask(Question::Earlier { root: far::text_of(root), most: session_rows::READ_PROJECT })
                .map_err(|why| far::explained(&why, far.host()))?;
            let now = sessions::wall_now();
            Ok((told.earlier.iter().map(|session| session.past(now)).collect(), false))
        }
    }
}

/// The list of All folders as it is read now (`sessions::scope`): the sessions of the Projects' folders and the ones that were begun here, the newest `read_cap` of them, and the rest of the
/// agents whose rest was asked for; whether the first were cut, and what stands behind the rows of each agent.
fn earlier_in_scope(projects: &[PathBuf], open: &[(sessions::Product, usize)]) -> (Vec<sessions::Past>, bool, Vec<sessions::scope::Behind>) {
    let Some(homes) = sessions::Homes::here() else { return (Vec::new(), false, Vec::new()) };
    let wanted = sessions::scope::Wanted::for_projects(projects, &sessions::begun::all());
    let scoped = sessions::scope::earlier_scoped(&wanted, open, &homes, session_rows::read_cap(true), sessions::wall_now());
    (scoped.rows, scoped.cut, scoped.behind)
}

/// How many sessions of dsh's workers are read from its logs for one answer, the newest first: a project that a superagent has worked in for a long while has a worktree for each ticket.
const MOST_WORKER_SESSIONS: usize = 300;

/// How many sessions with no title are asked of their log for one in one answer, the newest first: a log is read whole to find the head of it, and the rest wait behind `No title (N)` as they did.
const MOST_TITLES_FROM_LOGS: usize = 60;

/// The folders of the linked worktrees of a project, as a program that was started in one of them knows its folder: as it is written, and as the system says it (a link is not followed by what a
/// program says of its own folder).
fn copy_roots(root: &Path) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for copy in projects::copies_of(root) {
        if let Ok(real) = crate::os_fs::canonical(&copy.root)
            && real != copy.root
            && !roots.contains(&real)
        {
            roots.push(real);
        }
        if !roots.contains(&copy.root) {
            roots.push(copy.root);
        }
    }
    roots
}

/// The sessions that dsh has in the linked worktrees of a project, read from its own logs (b2571). `session/list` answers for the folder it is asked in, and a superagent starts each of its workers in
/// a worktree of its own, whose sessions dsh keeps under that folder's name: none of them was in any answer. A session is the folder of its log, and its id is the folder's name (the form that dsh
/// writes an id in, and finds a log by); one with a name that dsh had to write out (`~` and four digits) is not guessed at, and one that nothing was said in is no row (`dsh_session_has_no_turn`).
fn dsh_worker_rows(sessions: &Path, copies: &[PathBuf], agent: &str) -> Vec<asked::Said> {
    let mut rows: Vec<asked::Said> = Vec::new();
    for copy in copies {
        let cwd = copy.to_string_lossy().into_owned();
        let Ok(entries) = std::fs::read_dir(sessions.join(asked::dsh_project_key(&cwd))) else { continue };
        for entry in entries.flatten() {
            let Some(id) = entry.file_name().to_str().filter(|id| !id.contains('~')).map(str::to_string) else { continue };
            if !entry.path().is_dir() || rows.iter().any(|row| row.id == id) || asked::dsh_session_has_no_turn(sessions, &cwd, &id) {
                continue;
            }
            rows.push(asked::Said { agent: agent.to_string(), at: asked::dsh_time(sessions, &cwd, &id), id, cwd: cwd.clone(), title: None });
        }
    }
    rows.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
    rows.truncate(MOST_WORKER_SESSIONS);
    rows
}

/// What dsh answered about a project with what it does not say: the sessions of its workers in the project's linked worktrees (`dsh_worker_rows`), and the title of each session that has none, which is
/// what the log of the session says it was named (`session/title`, where a superagent puts the ticket's title: `dsh_history::title_of`). A session that dsh listed keeps what dsh said of it. The rows
/// are the list's own kind, so the fold, the order and the way back in are the ones that every other session has.
fn with_workers_and_titles(mut cache: asked::Cache, sessions: &Path, copies: &[PathBuf]) -> asked::Cache {
    for row in dsh_worker_rows(sessions, copies, &cache.agent) {
        if !cache.sessions.iter().any(|kept| kept.id == row.id) {
            cache.sessions.push(row);
        }
    }
    let mut untitled: Vec<usize> = (0..cache.sessions.len()).filter(|&at| cache.sessions[at].is_untitled()).collect();
    untitled.sort_by_key(|&at| std::cmp::Reverse(cache.sessions[at].at));
    for at in untitled.into_iter().take(MOST_TITLES_FROM_LOGS) {
        let said = &cache.sessions[at];
        if let Some(title) = crate::acp::dsh_history::title_of(sessions, &said.id, Path::new(&said.cwd)) {
            cache.sessions[at].title = Some(title);
        }
    }
    cache
}

/// `with_workers_and_titles` for what dsh answered about `root` on this computer, kept as it is shown, so that the panel has the workers' rows the next time it is opened before anyone is asked. What
/// any other agent answered is as it was.
fn with_dsh_workers(dir: &Path, root: &Path, cache: asked::Cache) -> asked::Cache {
    if sessions::Product::named(&cache.agent) != Some(sessions::Product::Dsh) {
        return cache;
    }
    let cache = with_workers_and_titles(cache, &asked::dsh_sessions(), &copy_roots(root));
    let _ = asked::save(dir, &cache);
    cache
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
        line = line.child(div().text_color(theme.diff_add()).child(format!("+{}", diff::thousands(count.added))));
    }
    if count.removed > 0 {
        line = line.child(div().text_color(theme.diff_del()).child(format!("\u{2212}{}", diff::thousands(count.removed))));
    }
    Some(line)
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
    let keep = most - 1;
    let (start, end) = (keep.div_ceil(2), keep / 2);
    format!("{}\u{2026}{}", crate::graphemes::head(path, start), crate::graphemes::tail(path, end))
}

// THE TABLE OF THE PANEL AT THE RIGHT (design65, his A949j 2026-11-17: «весь правый сайдбар тоже просто ужасный по дизайну»). Read before the
// code was drawn: the explorer that Cursor 3.30 carries (its bundle read with `rg -o -a`, the app never started), the file tree of its Glass
// (`workbench.glass.main.js`), Zed's project panel (from memory, not checked) and, by names only, Rex and Tern. The numbers are design points
// at a panel 280 wide; every later number of the panel is held to this table by `panel_table_tests.rs`.
//
//   what            Cursor Glass / explorer            Zed (memory)   ours before                               ours now
//   head            none on the tree / title 22 with   none           36 row + search well 28+8 = 72, three     ONE row of 36: Files Changes as two words, the
//                   New File, New Folder, Refresh,                    rims (the pair, the toggle, the well)     count, three 24-pt icons at the right (find,
//                   Collapse as 16-pt icons on hover                                                             new file, new folder); no rim round the pair
//   search          a find widget over the tree, on    none           a well always drawn, a rim at rest        an icon in the head; the field is a row only
//                   typing                                                                                      while it has the keyboard or holds words
//   row             28 (Glass) / 22 (explorer)         ~24            32 (28 compact)                           28 (24 compact), the corner of its height (a control's, a chip's compact)
//   indent          14 per level (Glass keylines)      20             8 + 14 per level                          8 + 14 per level, the root is level 0
//   guides          keylines / on hover, 7.5% ink      always, 1 px   none                                      1 pt at 6% of the ink (`design::LINE_STEP`), always
//   fills           hover and inactive pick 6.7%,      n/a            hover 6%, pick 10% on `Raised`            the same two steps (the library's `list_hover` and
//                   active pick 11.8%                                                                           `list_active`, from the one mapping)
//   ink             names 74% of the text, section     n/a            folder `text`, file `text_dim`            one ink for names (`text`), faint for dotfiles
//                   heads 36%                                                                                   and the words beside a name; chevron faint
//   git marks       a letter at the right edge in the  name tinted    a letter at the right edge, a dot on a    kept as it is: one letter in `warn`/`ok`/`danger`,
//                   status colour, a dot on a folder                  folder                                    the name is never tinted
//   root and foot   a root row / no foot               root row       no root row; a foot of 34 with a hint     a root row of 28 (chevron, name, the branch faint,
//                                                                     and two 24-pt buttons                     folds the tree); no foot
//
// The head of the panel at the right (`files_view`): the switch between Files and Changes, the chip of the pull request when the
// branch has one, the tools of the tree (find, new file, new folder) and the way to put the panel away. The lengths are design points, as
// the head is laid out in.
/// The room kept at each edge of the head, and between the switch, the chip and the way to put the panel away.
const HEAD_EDGE: f32 = 8.0;
/// The switch with no count beside Changes (its two words, set as they are, and the gap between them: no track round them since design65, which took the track's
/// two points off the 133 it had: the Glass's own face sets the two words 131 wide, the widest of the looks, and `panel_window_tests` measures it), and the way to
/// put the panel away.
const HEAD_SWITCH: f32 = 132.0;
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

/// What the head of the panel keeps at a narrow `width`. It gives way in one order: the words of the chip are cut with an ellipsis,
/// down to `HEAD_CHIP_LEAST` (the chip lays itself out by flex: that needs no deciding here); then the count beside Changes goes
/// (`digits` is how many it has, none for no count); and the chip itself goes last, for the foot of the Changes view has the pull
/// request too. The way to put the panel away is none of these: it is in the head at the narrowest the panel can be.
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

/// What one tool of the head takes: an icon button of the window, 24 points (`controls::ICON_BUTTON`).
pub(super) const HEAD_TOOL: f32 = controls::ICON_BUTTON;

/// The tools that the head of the panel has, in the order they are kept in: find a file, the `...` of the panel (`panel_menu.rs`; a new file and a new folder are lines of it), the one
/// that shuts every folder of the tree (the Files page's own: the Changes page has three), and the one that fills the window with the panel and puts it back (`files_fill.rs`), a way that
/// the `...` has as a line too. The last goes first; the one that shuts the folders and the one that fills are drawn before the `...` (b5191).
pub(super) const HEAD_TOOLS: usize = 4;

/// One tool of the head of the panel (`HEAD_TOOLS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tool {
    Find,
    More,
    Collapse,
    Fill,
}

/// What the head of the panel is asked to draw in its tools: which of them its page has, and whether the panel fills the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ToolPage {
    /// There is a folder to look in: the search sign is its.
    pub tree: bool,
    /// The Files page of that folder: the tool that shuts the folders is its.
    pub folders: bool,
    /// The panel can fill the window here (not in a window in one row, where the key only says why it cannot).
    pub can_fill: bool,
    /// The panel fills the window now.
    pub filling: bool,
}

/// The tools of the head that are drawn: the same four that `Tool` names, each as drawn or not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct HeadTools {
    pub find: bool,
    pub more: bool,
    pub collapse: bool,
    pub fill: bool,
}

impl HeadTools {
    /// How many are drawn: what the head gives room to (`head_tools_room`).
    pub(super) fn count(self) -> usize {
        [self.find, self.more, self.collapse, self.fill].into_iter().filter(|drawn| *drawn).count()
    }
}

/// The tools that `page` has, in the order they are kept in as the head narrows: find a file, the `...`, the one that shuts the folders, and last the one that fills the window, which is the first to go
/// (the `...` has it as a line, so nothing is lost). While the panel fills the window it is the other way for that one: the way back is kept before the rest, so that the panel
/// that covers the panes is never left with no way back in sight.
pub(super) fn tools_wanted(page: ToolPage) -> Vec<Tool> {
    let mut wanted = Vec::with_capacity(HEAD_TOOLS);
    if page.can_fill && page.filling {
        wanted.push(Tool::Fill);
    }
    if page.tree {
        wanted.push(Tool::Find);
    }
    wanted.push(Tool::More);
    if page.folders {
        wanted.push(Tool::Collapse);
    }
    if page.can_fill && !page.filling {
        wanted.push(Tool::Fill);
    }
    wanted
}

/// Which tools of `page` the head draws at `width` (`head_tools` says how many there is room for, `extra` and `close` are as it has them), taken in the order they are kept in. A panel that
/// fills the window always has its way back: one tool is kept whatever the room, for the panes are out of sight and a way out must be in sight.
pub(super) fn head_tool_set(width: f32, extra: f32, close: bool, page: ToolPage) -> HeadTools {
    let wanted = tools_wanted(page);
    let kept = head_tools(width, extra, wanted.len(), close);
    let kept = if page.can_fill && page.filling { kept.max(1) } else { kept };
    let has = |tool: Tool| wanted[..kept].contains(&tool);
    HeadTools { find: has(Tool::Find), more: has(Tool::More), collapse: has(Tool::Collapse), fill: has(Tool::Fill) }
}

/// What the head of `page` draws at `width`: its tools, and what the rest of it (`head_fit_with`: the count and the chip, with `digits` and `chip` as the head has them) keeps in the room that
/// the tools leave. The tool that fills the window is the first of everything to go, the count of the changes and the chip of the pull request too: it is a line of the `...` as well, and the
/// count and the chip say what no line does. So it is drawn only where the head keeps all that it would keep without it. While the panel fills the window it is the way back, and nothing goes before it.
pub(super) fn head_plan(width: f32, extra: f32, close: bool, digits: usize, chip: bool, page: ToolPage) -> (HeadTools, HeadFit) {
    let plan = |page: ToolPage| {
        let tools = head_tool_set(width, extra, close, page);
        (tools, head_fit_with(width - head_tools_room(tools.count()), digits, chip, extra))
    };
    let (tools, fit) = plan(page);
    if tools.fill && !page.filling {
        let (without, fit_without) = plan(ToolPage { can_fill: false, ..page });
        if fit_without != fit {
            return (without, fit_without);
        }
    }
    (tools, fit)
}

/// What `tools` of them take of the head: a box each, with no gap between the switch and the first (the last word of the switch has its own room
/// round it, and so has the glyph of a tool in its box). None take nothing.
pub(super) fn head_tools_room(tools: usize) -> f32 {
    tools as f32 * HEAD_TOOL
}

/// How many of the `wanted` tools of the head there is room for at `width` (`extra` is what the tabs of plugins take of the switch, `close` whether the way
/// to put the panel away is drawn in the head). They are kept before the count and the chip, which are words that the Changes view says as well, and after the
/// switch and the way to put the panel away, which are never given up for them. The head is laid out with what is left (`head_fit_with`).
pub(super) fn head_tools(width: f32, extra: f32, wanted: usize, close: bool) -> usize {
    // The room of the way to put the panel away is kept only where it is drawn: where the bar's Files button lies over the head (`close` is false) that button is it.
    let bare = 2.0 * HEAD_EDGE + HEAD_SWITCH + extra + if close { HEAD_EDGE + HEAD_CLOSE } else { 0.0 };
    (0..=wanted).rev().find(|&tools| bare + head_tools_room(tools) <= width).unwrap_or(0)
}

/// A word of the switch of the head: plain words on the card, with no track and no line round them (design65, his A949j). The one that is open is
/// in the text's own ink on the card's own tone taken a step (`design::selected`), with the corner of a control as tall as it is (`controls::RADIUS`,
/// design60: what is up to 26 points tall); the others are in the quiet ink and take the one wash of the window while the pointer is on them. What a
/// click does is for the caller to add.
pub(super) fn head_word(id: impl Into<gpui_kit::ElementId>, label: impl Into<SharedString>, open: bool, theme: Theme) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .h(px(controls::ICON_BUTTON))
        .px(px(10.0))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(design::XS))
        .shaped(Form::Chip)
        .cursor_pointer()
        .text_size(px(12.0))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .when(open, |word| word.text_color(controls::ink(controls::State::Active, &theme)).selected_tone(&theme, Tone::Panel))
        .when(!open, |word| {
            word.text_color(controls::ink(controls::State::Rest, &theme)).lit_shaped(&theme, Lit::Chip)
        })
        .child(label.into())
}

/// How high the words over a group of rows are, with the space over them that sets the group apart (no line does).
const GROUP: f32 = 36.0;

/// How tall the head of a group of the Changes list is (a row of the list is as tall, `scale::ROWS`) and the space over it that sets the group apart: the two make `GROUP`, so that the
/// reckoning of where a row stands (`ship_list`) is the one it was.
pub(super) const GROUP_HEAD: f32 = 28.0;
pub(super) const GROUP_GAP: f32 = GROUP - GROUP_HEAD;

/// The words over a group of rows: a quiet caption, level with the tiles of the rows under it.
pub(super) fn heading(text: impl Into<SharedString>, theme: Theme) -> gpui_kit::Div {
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
    // The two things a panel cannot read are told in a whole sentence each, so that a language can say them in its own order and its own case.
    let line = match what {
        "sessions" => tr!("Add it again to read its sessions").to_string(),
        "files" => tr!("Add it again to read its files").to_string(),
        other => tr_f!("Add it again to read its {what}", what = other),
    };
    (tr_f!("{machine} is not in the settings file any more", machine = machine), line)
}

/// The panel of a tab whose computer is not in the config any more: a failure whose button opens Settings at Computers, where it is
/// added again. `name` is the button's name for scripted runs.
pub(super) fn computer_gone(machine: &str, what: &str, name: &'static str, theme: Theme, cx: &mut Context<Workspace>) -> StateBlock {
    let (title, line) = computer_gone_words(machine, what);
    let open = Way::new(name, tr!("Open Computers"), cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(WorkspaceEvent::AddComputer)));
    StateBlock::failed(Room::Panel, title, Why::plain(line), open, &theme)
}

/// What `ask` says of whether the folder `root` is in a git repository, asked of the disk on a thread of its own and waited for a blink (`stuck_disk`): the panels ask it at every frame in which the list
/// of changes is empty. A folder that did not answer is as if it were in one, as another computer is: it is not known to be in none, which would offer to make one in it.
fn in_repository_by(root: &Path, ask: impl FnOnce(&Path) -> bool + std::marker::Send + 'static) -> bool {
    let asked = root.to_path_buf();
    crate::stuck_disk::looked("repository", root, move || ask(&asked)).unwrap_or(true)
}

/// What the Changes list says when there is nothing in it, in one sentence with no full stop (as every title of a state is): that
/// nothing has changed, or, in a folder that is in no git repository, that it is in none (the line under it says what that leaves).
fn nothing_changed(in_repository: bool) -> &'static str {
    if in_repository {
        tr!("No changes")
    } else {
        tr!("Not in a git repository")
    }
}

/// The line under that: what the Changes list is for, and, in a folder that is in no git repository, that Undo works there all the same
/// and the words that start one. These words are said where there is no button to start one (a folder of another computer, the home folder); in a
/// folder of this computer the button is there and says its own line (`git_init`).
fn nothing_changed_hint(in_repository: bool) -> &'static str {
    if in_repository {
        tr!("What you change shows here, to review and commit")
    } else {
        tr!("Undo works without it. Run git init in this folder to start one")
    }
}

/// What the line under `No changes` says (design65, his A949j): which branch it is, where the folder is in a repository and the branch is known; else the line of what the list is for
/// (`nothing_changed_hint`).
fn nothing_changed_line(in_repository: bool, branch: Option<&str>) -> String {
    match branch.filter(|_| in_repository) {
        Some(branch) => tr_f!("On branch {name}", name = branch),
        None => nothing_changed_hint(in_repository).to_string(),
    }
}

/// The button of a panel that has no folder to show: the list of projects, where the folder is chosen (the chip in the head of the
/// panels opens the same one).
pub(super) const GO_TO_PROJECT: &str = tr_const!("Go to a project");

/// What the Files and the Changes panels say of a project whose folder was taken away while it was open: not an empty folder, and not a folder that git could start
/// a repository in.
pub(super) const FOLDER_GONE: &str = tr_const!("The folder is not there any more");

/// What the Sessions list says of itself when it is empty: what it is for (the one button under it starts a thread).
const SESSIONS_ARE_FOR: &str = tr_const!("Your agents' sessions show here");

/// What the line of an agent that is asked when it is clicked offers on its right (`ask_row`), by where it stands: before it was asked, to
/// load its sessions (the word says what the click does, which is to start the agent for a moment; `Show` was read as unfolding a list that
/// is there already), when it did not say, to retry, once it has, to refresh, and while it is asked, nothing.
fn ask_offer(asking: bool, failed: bool, kept: bool) -> Option<&'static str> {
    match (asking, failed, kept) {
        (true, _, _) => None,
        (false, true, _) => Some(tr!("Retry")),
        (false, false, true) => Some(tr!("Refresh")),
        (false, false, false) => Some(tr!("Load")),
    }
}

/// What the one line says when agents that are asked by themselves did not tell: all their names, as the line of one of them said its own.
fn failed_words(names: &[&str]) -> String {
    tr_f!("Couldn\u{2019}t load {names} sessions", names = names.join(", "))
}

/// The tooltip's first words for them, and what it adds: why each did not tell.
fn failed_tip_title(failed: &[(&str, &String)]) -> String {
    match failed {
        [(name, _)] => tr_f!("{name} did not list its sessions", name = name),
        _ => tr_f!("{names} did not list their sessions", names = failed.iter().map(|(name, _)| *name).collect::<Vec<_>>().join(", ")),
    }
}

fn failed_tip_body(failed: &[(&str, &String)]) -> String {
    match failed {
        [(_, why)] => tr_f!("{reason} Check that it starts in a terminal, then try again.", reason = controls::reason_line(why)),
        _ => {
            let each: Vec<String> = failed.iter().map(|(name, why)| format!("{name}: {}", controls::reason_line(why))).collect();
            tr_f!("{reasons} Check that they start in a terminal, then try again.", reasons = each.join(" "))
        }
    }
}

/// How tall `fold_row` is: the past rows of the list count the line at their foot by it (`past_rows.rs`).
const FOLD_ROW_H: f32 = 32.0;

/// A row that stands for the ones that are not listed: the three dots where a mark would be, and how many there are. It is the look of a
/// press, and what builds it gives it one (`more_row`, `only_in_archived_row`, `untitled_row`): a line that only SAYS something about
/// what is left out is no such row, and is `said` (`cut_words`).
fn fold_row(text: impl Into<SharedString>, theme: Theme) -> gpui_kit::Div {
    div()
        .w_full()
        .flex_none()
        .h(px(FOLD_ROW_H))
        // One left edge for the whole list (the judge's row 8 of `pack_heads_cards_and_overlays_1201`): the dots stand where a row's mark stands and the words where its title does, in the boxes that
        // the list's own rows have (`calm::ROW_INSET`, `TILE`, `ROW_GAP`), and the notes under the rows stand at the title's edge too (`cut_row`, `hidden_row`).
        .pl(px(calm::ROW_INSET))
        .pr(px(6.0))
        .flex()
        .items_center()
        .gap(px(calm::ROW_GAP))
        .child(div().size(px(calm::TILE)).flex_none().flex().items_center().justify_center().child(glyph(assets::MORE, crate::controls::ICON_SMALL, theme.text_faint)))
        .child(div().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text_faint).child(text.into()))
}

/// What the last row says when the read of the sessions stopped at its bound (build164 s4): the list is the newest of what there is, and
/// older sessions are in the one search and in the agent's own screen, not here. The number is the bound itself.
fn cut_words(bound: usize) -> String {
    tr_f!("Newest {bound} shown", bound = bound)
}

/// How tall `cut_row` is: the past rows of the list count the line under them by it (`past_rows.rs`).
const CUT_ROW_H: f32 = 26.0;

/// Where a note under the rows of the list begins, from the row's edge: where a row's title does (`calm::ROW_INSET` + `TILE` + `ROW_GAP`), the one left edge of the dots' words, the titles and the notes.
pub(super) const NOTE_EDGE: f32 = calm::ROW_INSET + calm::TILE + calm::ROW_GAP;

/// `cut_words` as a line under the past rows of the list of tabs: no press and no mark, the faint ink of a note, in a box of a height that the list can count.
fn cut_row(bound: usize, theme: Theme) -> gpui_kit::Div {
    quiet_row(cut_words(bound), theme)
}

/// What the list says under a project's rows while the agents that keep no file of their sessions are asked for them the first time (his A1248f). `names` is not empty.
fn reading_words(names: &[String]) -> String {
    tr_f!("Reading {names} sessions\u{2026}", names = names.join(", "))
}

/// `reading_words` as a line of the list: the same quiet line as `cut_row`, and as tall (`past_rows.rs` counts it by `CUT_ROW_H`).
fn reading_row(names: &[String], theme: Theme) -> gpui_kit::Div {
    quiet_row(reading_words(names), theme)
}

/// A quiet line under the past rows: the faint ink of a note, `CUT_ROW_H` tall, standing where the titles of the rows do.
fn quiet_row(words: String, theme: Theme) -> gpui_kit::Div {
    div().w_full().flex_none().h(px(CUT_ROW_H)).pl(px(NOTE_EDGE)).pr(px(11.0)).flex().items_center().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(words))
}

/// What the list of All folders says of the agents that are asked (build164 s8): each can say only what it was asked of, which is the folders
/// that were opened here, so for them the list is not of all folders. `names` is not empty.
fn scope_words(names: &[String]) -> String {
    let who = match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => tr_f!("{rest} and {last}", rest = rest.join(", "), last = last),
    };
    tr_n!(names.len(), "{who} shows only the folders you opened here", "{who} show only the folders you opened here", who = who)
}

/// The tile of an agent at the head of a row of the Sessions panel: a small rounded square, the same wherever an agent is shown.
pub(super) fn session_badge(
    tint: impl Into<widgets::Tint>,
    face: widgets::Face,
    ring: Option<Hsla>,
    theme: Theme,
) -> gpui_kit::Div {
    widgets::brand_tile(calm::TILE, tint, face, ring, theme)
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
        told.push(tr_f!("First asked: {text}", text = sentence(first)));
    }
    if let Some(recap) = recap.filter(|recap| !recap.trim().is_empty()) {
        told.push(tr_f!("It ended: {text}", text = sentence(recap)));
    }
    if let Some(usage) = used {
        let (total, out, fresh) = (sessions::tokens_said(usage.total()), sessions::tokens_said(usage.out), sessions::tokens_said(usage.fresh));
        told.push(if usage.cached > 0 {
            tr_f!(
                "Used {total} tokens ({out} written, {fresh} read for the first time), and read {cached} more from its cache.",
                total = total,
                out = out,
                fresh = fresh,
                cached = sessions::tokens_said(usage.cached)
            )
        } else {
            tr_f!("Used {total} tokens ({out} written, {fresh} read for the first time).", total = total, out = out, fresh = fresh)
        });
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
        .shaped(Form::Chip)
        .cursor_pointer()
        .bg(quiet.fill)
        .text_size(px(11.0))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(quiet.ink)
        .lit_shaped(&theme, Lit::Button)
        .child(glyph(icon, controls::ICON_SMALL, quiet.ink))
        .child(label.into())
}

/// Whether a stop of the Tab key (by its name) has an Esc of its own above it: the file that is open in the panel (`preview-`, `file-preview-`) or the
/// change that is looked at in the panel (`peek-`). The names are the ones the scripts click.
fn of_overlay(name: &str) -> bool {
    ["peek-", "preview-", "file-preview-"].iter().any(|prefix| name.starts_with(prefix))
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
        .shaped(Form::Chip)
        .cursor_pointer()
        .text_size(px(11.5))
        .font_weight(gpui_kit::FontWeight::MEDIUM);
    if primary {
        let primary = design::primary(&theme);
        crate::controls::fade_fill_with_press(button.bg(primary.fill).text_color(primary.ink), primary.hover).active(move |style| style.bg(primary.pressed)).child(label.into())
    } else {
        button.text_color(theme.text_dim).lit_shaped(&theme, Lit::Chip).child(label.into())
    }
}

/// The button that a question of Discard's kind turns its button into: filled red, with the question for its words (`Discard?`). It takes the press that answers it, so that nothing under
/// it takes the question back first; what a click on it does is for the one who makes it to add.
pub(super) fn asked_chip(id: impl Into<ElementId>, label: impl Into<SharedString>, theme: Theme) -> Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .h(px(22.0))
        .px(px(9.0))
        .flex_none()
        .flex()
        .items_center()
        .shaped(Form::Chip)
        .cursor_pointer()
        .bg(theme.danger)
        .text_size(px(11.5))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(gpui_kit::white())
        .tooltip(widgets::tip(tr!("Click again to discard it for good"), Some(tr!("Esc, or a click elsewhere, keeps it")), None, theme))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(label.into())
}

impl Workspace {
    // ---- which view --------------------------------------------------------

    /// A view is shown, and shows this: the sessions as the past rows of the list (its drawer or the card of the strip: `sessions_door.rs`), the files or the changes in the panel at the
    /// right. Whichever it is, the other is left as it was, open or shut: this is how the palette, the
    /// keys, a notification or a review comment reach a view, and none of them has a reason to put the other one away.
    pub(super) fn card_open(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        // Zen mode keeps the panels away, so a panel that is asked for ends it first and what was asked for is seen (`zen.rs`).
        if self.zen_on() {
            self.leave_zen(window, cx);
        }
        self.board_gives_way(window, cx);
        self.board_gives_way(window, cx);
        // The sessions are a group of the list, which is open or not as one flag says; any other view is the panel at the right.
        let opened = if view == View::Sessions { !std::mem::replace(&mut self.files.sessions.open, true) } else { !std::mem::replace(&mut self.files.open, true) };
        if view == View::Sessions {
            // What was seen last is seen first (build164 s3): a panel that opened on `Reading sessions…` every time showed a block of one
            // word for a moment, with the list that had been there when it was shut. `card_follow` reads it again when it is older than
            // `EARLIER_FOR`, and what that finds takes its place, so what is seen is at most one read old and for the moment of a read. A
            // read that failed is not kept (it is tried again).
            if opened {
                if self.files.card.earlier.as_ref().is_some_and(|earlier| earlier.trouble.is_some()) {
                    self.files.card.earlier = None;
                }
                // The agents that did not tell the last time are asked again at an open (build164 s6): this and `Retry` are the only ways.
                self.ask_failed_again();
            }
            self.card_follow(cx);
        } else {
            self.card_show(view, window, cx);
        }
        if opened {
            self.touch(cx);
            // Only the panel at the right can be too wide for the window: the sessions are a group of the list and go where they have room.
            if view != View::Sessions {
                self.say_if_no_room(window, cx);
            }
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
        self.preview_follow(false, cx);
        let root = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf());
        // What is looked at is a change in the project that is shown (a file inside one of its submodules is read in the submodule's folder, and is the project's all the same).
        if self.files.card.peek.as_ref().is_some_and(|peek| Some(peek.project_root()) != root.as_ref()) {
            self.files.card.put_pile_away();
        }
        self.files.card.resumed.retain(|(_, pane)| self.panes.contains_key(pane));
        self.card_refresh_peek(false, cx);
        // The limits of the agents are what the line under the field of a Thread and the Subscriptions page say, so they are read whether the
        // Sessions panel is open or not (the rail asks for them too: whichever asks first in a minute has them read).
        self.card_read_limits(cx);
        let Some(root) = root else { return };
        // What is on another computer is asked of it, when it can be.
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        if self.files.sessions.open {
            let sessions_root = self.sessions_root().unwrap_or_else(|| root.clone());
            self.card_read_marks(cx);
            self.card_read_earlier(&sessions_root, cx);
            self.card_read_wide(&sessions_root, cx);
            self.card_read_prs(&sessions_root, cx);
            self.card_hear_agents(&sessions_root, cx);
            // What runs is read for the body in the list of tabs too: it draws no group `Running` (his A904), but a session that runs and that no pane holds is no row of its
            // earlier ones while it runs (`earlier_all`), and the readers are what says which they are.
            self.card_read_running(&sessions_root, cx);
        }
        if self.files.open && self.files.card.view == View::Changes {
            self.card_count_changes(&root, false, cx);
        }
        if self.files.open {
            // What the last turn of a Thread changed (the first group of the changes) is read while the panel is there, whichever
            // of its views is shown, so that it is already there when the changes are.
            self.turn_follow(&root, cx);
            // The checks of the pull request, while the panel is there to show them; and what git says of the changes, while
            // they are what the panel shows.
            self.ship_poll(&root, cx);
            if self.files.card.view == View::Changes {
                self.ship_follow(&root, cx);
            }
        }
        // The review is the Changes list as a list of cards, so what git says of the changes is read while the review is open, whichever view the panel shows and whether it is there at all.
        let reviewing = self.files.card.pile.as_ref().is_some_and(|pile| pile.of == super::peek::pile::Of::Changes);
        if reviewing && !(self.files.open && self.files.card.view == View::Changes) {
            self.ship_follow(&root, cx);
        }
    }

    /// The button of a trouble in reading the earlier sessions, and of a read that takes too long: read them again now, not when they are due. A read that is still going (it never ends
    /// where a disk does not answer) is let go of, so that it asks once more and does not wait for it.
    pub(super) fn card_again(&mut self, cx: &mut Context<Self>) {
        self.files.card.reading = None;
        self.files.card.reading_watch = None;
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
        self.preview_follow(true, cx);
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

    /// Where the Subscriptions page reads what the agents used from, and what its switch of the days was left at: the projects that were worked in last and the one in front, on
    /// this computer or on the one that this window is the way to (`spend_read`). A computer that is not reached is a source that reads nothing.
    pub(crate) fn spend_source(&self) -> (crate::spend_read::Source, bool) {
        let mut roots: Vec<PathBuf> = self.projects.recents.list().iter().take(crate::spend_read::PROJECTS).cloned().collect();
        if let Some(root) = self.sessions_root()
            && !roots.contains(&root)
        {
            roots.push(root);
        }
        let away = self.machine.is_some() && self.far.is_none();
        let source = crate::spend_read::Source { far: self.far.clone(), roots: if away { Vec::new() } else { roots }, place: self.machine.as_ref().map(|machine| machine.to_string()), away };
        (source, self.files.card.usage_month)
    }

    /// The switch of the days of the Used block of the Subscriptions page was pressed there: the choice is kept with the layout.
    pub(crate) fn set_usage_month(&mut self, month: bool, cx: &mut Context<Self>) {
        if self.files.card.usage_month != month {
            self.files.card.usage_month = month;
            self.touch(cx);
            cx.notify();
        }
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
        self.card_read_earlier_within(root, EARLIER_FOR, cx);
    }

    /// Has the earlier sessions of the project read, unless what was read is not older than `within`: the panel believes it for `EARLIER_FOR`, the list
    /// of the tabs, which reads them while no panel is open, for longer.
    fn card_read_earlier_within(&mut self, root: &Path, within: Duration, cx: &mut Context<Self>) {
        let all = self.session_all();
        let fresh = !self.files.card.rest_asked
            && self
                .files
                .card
                .earlier
                .as_ref()
                .is_some_and(|earlier| earlier.root == root && earlier.all == all && earlier.at.elapsed() < within);
        if fresh || self.files.card.reading.is_some() {
            return;
        }
        self.files.card.rest_asked = false;
        let root = root.to_path_buf();
        let far = self.far.clone();
        // The list of All folders is what is in scope and the rest that was asked for; the folders of the Projects are the window's to say (`sessions::scope`).
        let scope = (all && far.is_none()).then(|| (self.scope_projects(cx), self.files.card.rest.clone()));
        // A project that has no list yet is shown the newest rows from the newest files at once, and the whole list is read behind them: with thousands of sessions the first rows
        // were waiting for every head to be read (`earlier_listed_first`). Not in a test, which reads from the files it made and counts on one answer.
        let first = !cfg!(test)
            && far.is_none()
            && !all
            && !self.files.card.earlier.as_ref().is_some_and(|earlier| earlier.root == root && earlier.all == all);
        self.files.card.reading_watch = Some(crate::controls::SlowWatch::begin(cx));
        self.files.card.reading = Some(cx.spawn(async move |this, cx| {
            if first {
                let asked = root.clone();
                let rows = cx
                    .background_executor()
                    .spawn(async move {
                        let began = Instant::now();
                        let rows = sessions::Homes::here().map(|homes| sessions::earlier_listed_first(&asked, &homes, FIRST_ROWS, sessions::wall_now()));
                        crate::start_log::note("sessions_first_ms", began.elapsed().as_millis());
                        rows
                    })
                    .await;
                if let Some(rows) = rows.filter(|rows| !rows.is_empty()) {
                    let _ = this.update(cx, |this, cx| {
                        // Only if the project is still the one in front's and nothing was read for it in the meantime.
                        if !this.files.card.earlier.as_ref().is_some_and(|earlier| earlier.root == root && earlier.all == all) {
                            crate::start_log::note("sessions_read", rows.len());
                            this.earlier_arrived(root.clone(), all, Ok((rows, false, Vec::new())), cx);
                        }
                    });
                }
            }
            let asked = root.clone();
            // Off the window's thread, as a folder that may not answer is read (`read_later`): a disk that stands still holds this read and nothing else.
            let read = crate::read_later::off_the_window(cx.background_executor(), move || {
                let began = Instant::now();
                let read = match scope {
                    Some((projects, open)) => Ok(earlier_in_scope(&projects, &open)),
                    None => earlier_in(far.as_ref(), &asked, all).map(|(list, cut)| (list, cut, Vec::new())),
                };
                crate::start_log::note("sessions_scan_ms", began.elapsed().as_millis());
                read
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                this.files.card.reading = None;
                this.files.card.reading_watch = None;
                crate::start_log::note("sessions_read", read.as_ref().map_or(0, |(list, _, _)| list.len()));
                this.earlier_arrived(root, all, read, cx);
            });
        }));
    }

    /// What was read of the earlier sessions of `root` is the list that the card shows from now on: it is drawn again when it says something other than the one it replaces.
    fn earlier_arrived(&mut self, root: PathBuf, all: bool, read: Result<(Vec<sessions::Past>, bool, Vec<sessions::scope::Behind>), String>, cx: &mut Context<Self>) {
        let (list, cut, behind, trouble) = match read {
            Ok((list, cut, behind)) => (list, cut, behind, None),
            Err(why) => (Vec::new(), false, Vec::new(), Some(why)),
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
        let same = self.files.card.earlier.as_ref().is_some_and(|earlier| {
            earlier.root == root
                && earlier.all == all
                && earlier.trouble == trouble
                && earlier.cut == cut
                && earlier.behind == behind
                && key(&earlier.list) == key(&list)
        });
        // What was read of their files stays while the list is read again.
        let digests = self
            .files
            .card
            .earlier
            .as_ref()
            .filter(|earlier| earlier.root == root)
            .map(|earlier| earlier.digests.clone())
            .unwrap_or_default();
        let id = NEXT_EARLIER_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.files.card.earlier = Some(Earlier { id, root, all, list, cut, behind, trouble, at: Instant::now(), digests });
        if !same {
            cx.notify();
        }
        self.card_read_digests(cx);
    }

    /// The folders that the list of All folders is of: the Projects that the window lists, and the project and the folder of every pane of every tab that is open, so that the folder of
    /// the tab in front is in it whether or not it was ever listed (`sessions::scope`). A Computer's folders are not this Mac's: a window of one has none.
    pub(super) fn scope_projects(&self, cx: &gpui_kit::App) -> Vec<PathBuf> {
        if self.machine.is_some() {
            return Vec::new();
        }
        let mut folders = self.listed_projects();
        folders.extend((0..self.tabs.len()).filter_map(|ix| self.tab_root_at(ix)));
        folders.extend(self.panes.values().filter_map(|pane| pane.terminal.read(cx).cwd.clone()));
        let mut seen = HashSet::new();
        folders.retain(|folder| seen.insert(folder.clone()));
        folders
    }

    /// The agents that are asked which sessions they have in the project: those of the chat list that are on this computer,
    /// or, for a project that is on another one, those that it said it can ask (none until it has said).
    fn card_askers(&self) -> Vec<asked::Asker> {
        if self.machine.is_none() {
            return asked::askers(&self.candidates, &self.found);
        }
        self.files.card.there.as_ref().map(|there| there.askers.clone()).unwrap_or_default()
    }

    /// The programs that the Computer of this window said it has, for an agent that is to be started there to be judged by (`catalogue::probe`): none in a window of this Mac, whose own programs are
    /// `found`, and none until the Computer has said, or where its Cursio does not tell, when the window keeps judging by this Mac's as it did.
    pub(super) fn programs_there(&self) -> Option<&std::collections::HashSet<String>> {
        self.machine.as_ref()?;
        self.files.card.there.as_ref().and_then(|there| there.found.as_ref())
    }

    /// What `programs_there` says, told to each pane: the Thread of a pane that ends is judged by the programs of the Computer it ran on, and not by this Mac's (`Terminal::set_programs_there`).
    /// A pane that is made later is told as it is made (`add_pane`).
    pub(super) fn tell_panes_programs_there(&self, cx: &mut Context<Self>) {
        let there = self.programs_there().cloned();
        for pane in self.panes.values() {
            pane.terminal.update(cx, |terminal, cx| terminal.set_programs_there(there.as_ref(), cx));
        }
    }

    /// A test's window on a Computer that has said which programs it has (`None`: it did not say).
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn told_programs_there(&mut self, found: Option<Vec<String>>) {
        let found = found.map(|found| found.into_iter().collect());
        self.files.card.there = Some(There { askers: Vec::new(), found, said: None, older: false, at: Instant::now() });
    }

    /// Whether it is known which agents the computer that the project is on can be asked about. When it is not, or not
    /// lately, it is asked (out of the way of the window, and one asking at a time), and the agents are looked at as soon
    /// as it has said; a computer that cannot be reached, or whose Cursio is older and does not know the question, is
    /// not asked again for a while, and says so in one line.
    pub(super) fn card_know_askers(&mut self, cx: &mut Context<Self>) -> bool {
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
                let before = this.files.card.there.take();
                let known = before.as_ref().map(|there| there.askers.clone()).unwrap_or_default();
                let kept = before.and_then(|there| there.found);
                // Which programs it has: what it said now (none where its Cursio does not tell), or what it said before where it could not be asked.
                let said = told.as_ref().ok().map(|told| told.found.as_ref().map(|found| found.iter().cloned().collect::<std::collections::HashSet<String>>()));
                let mut there = There::of(told.map(|told| told.askers), known, &host, Instant::now());
                there.found = match said {
                    Some(said) => said,
                    None if !there.older => kept,
                    None => None,
                };
                this.files.card.there = Some(there);
                // The Thread of a pane that ends is judged by what it said.
                this.tell_panes_programs_there(cx);
                cx.notify();
                // The one search that is open lists the agents that this Computer has, and not the ones that this Mac has.
                this.refresh_palette(cx);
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
        self.card_hear(root, HEARD_FOR, Ask::Door, cx);
    }

    /// Reads what was kept of the agents' answers, believing what was read for `within`; and asks the agents that are due after it, for whom `ask` says. The list of tabs does it for the
    /// project in front with no panel open (`earlier_follow`, his A1248f: the past sessions of an agent that keeps no file came in only after a door was used or its Thread was started).
    pub(super) fn card_hear(&mut self, root: &Path, within: Duration, ask: Ask, cx: &mut Context<Self>) {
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
            .is_some_and(|heard| heard.root == root && heard.of == of && heard.at.elapsed() < within);
        if fresh {
            // What was read a moment ago is believed and not read again, but the agents that are due are still asked: a panel that was shut and
            // opened again within `within` has cleared the ones that did not tell (`ask_failed_again`), and only here are they asked again.
            self.card_ask_due(root, ask, cx);
            return;
        }
        let root = root.to_path_buf();
        self.files.card.hearing = Some(cx.spawn(async move |this, cx| {
            let asked_of = root.clone();
            let (roots, caches) = cx.background_executor().spawn(async move { heard_in(&asked_of, &askers, machine.as_deref()) }).await;
            let _ = this.update(cx, |this, cx| {
                this.files.card.hearing = None;
                let same = this
                    .files
                    .card
                    .heard
                    .as_ref()
                    .is_some_and(|heard| heard.root == root && heard.of == of && heard.caches == caches);
                // The list asks only after a read of the agents that are there now: the first read may have run before they were found, and has no word of what they said last time, so
                // an agent with a fresh answer would be asked. The next frame reads again (`of` differs), and asks after that.
                let read_all = ask == Ask::Door || this.card_askers().iter().map(|asker| asker.name.as_str()).eq(of.iter().map(String::as_str));
                let id = NEXT_HEARD_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                this.files.card.heard = Some(Heard { id, root: root.clone(), roots, of, caches, at: Instant::now() });
                if !same {
                    cx.notify();
                }
                if read_all {
                    this.card_ask_due(&root, ask, cx);
                }
            });
        }));
    }

    /// Asks the agents that are due, in the background: each at most once in ten minutes for a project (what was kept of
    /// the last answer says, for the runs before this one, and what was tried in this run, for it was no answer). The
    /// ones that a package runner would fetch are not asked by themselves: a click does that. The list of tabs (`Ask::List`) leaves Cursor Agent to the panel and the click as well.
    fn card_ask_due(&mut self, root: &Path, who: Ask, cx: &mut Context<Self>) {
        #[cfg(feature = "offscreen")]
        if crate::widgets::deterministic_clock() {
            return;
        }
        let now = asked::unix_now();
        // What was kept is what says who is due: it is not known for a project that is not the one that was read.
        if self.files.card.heard.as_ref().is_none_or(|heard| heard.root != root) {
            return;
        }
        for asker in self.card_askers().into_iter().filter(|asker| !asker.on_click && (who == Ask::Door || asked::the_list_may_ask(asker))) {
            // A few at a time: each is a program, and a thread of the window that waits for it. The next one is asked
            // when one has answered.
            if self.files.card.asking.len() >= asked::AT_ONCE {
                break;
            }
            let tried =
                self.files.card.tried.get(&(asker.name.clone(), root.to_path_buf())).is_some_and(|at| at.elapsed() < asked::EVERY);
            let busy = self.files.card.asking.iter().any(|asking| asking.name == asker.name && asking.root == root);
            // One that did not tell is asked again by `Retry` and when the panel is opened, and by nothing else: a program that cannot answer
            // was started again every ten minutes behind a person's back, and the red line for it went out for each start (build164 s6).
            let failed = self.files.card.unsaid.contains_key(&(asker.name.clone(), root.to_path_buf()));
            let kept = self
                .files
                .card
                .heard
                .as_ref()
                .filter(|heard| heard.root == root)
                .and_then(|heard| heard.caches.iter().find(|cache| cache.agent == asker.name));
            if tried || busy || failed || !asked::due(kept, now) {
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
                            // dsh says what it has in the folder it is asked about; its workers' sessions in the worktrees are added to the answer (b2571).
                            asked::refresh(&dir, command, &asked_of, &asker, within).map(|cache| with_dsh_workers(&dir, &asked_of, cache))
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
                    this.card_ask_due(&done_root, Ask::Door, cx);
                }
            });
        });
        self.files.card.asking.push(Asking { name, root, _task: task });
        cx.notify();
    }

    /// The agents that are being asked about the project at `root` for the first time, when nothing of theirs was kept for it: the list says so in a quiet line while they answer
    /// (`reading_row`). An agent that is asked again for what it said before is not told of: its rows are there already, and the new ones come in without a word.
    pub(super) fn reading_agents(&self, root: &Path) -> Vec<String> {
        let card = &self.files.card;
        let kept = |name: &str| card.heard.as_ref().is_some_and(|heard| heard.root == root && heard.caches.iter().any(|cache| cache.agent == name));
        card.asking.iter().filter(|asking| asking.root == root && !kept(&asking.name)).map(|asking| asking.name.clone()).collect()
    }

    /// The panel is opened: the agents that are asked by themselves and did not tell the last time are asked again, as `card_ask_due` does
    /// for the ones that are due (it leaves a failed one alone, so that this and `Retry` are the only ways).
    fn ask_failed_again(&mut self) {
        let own: Vec<String> = self.card_askers().into_iter().filter(|asker| !asker.on_click).map(|asker| asker.name).collect();
        self.files.card.unsaid.retain(|(name, _), _| !own.contains(name));
        self.files.card.tried.retain(|(name, _), _| !own.contains(name));
    }

    /// `Retry` on the line that says which agents did not tell: every one of them is asked again, as a click on a line of its own would.
    fn retry_failed(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.sessions_root() else { return };
        let failed: Vec<String> = self
            .card_askers()
            .into_iter()
            .filter(|asker| !asker.on_click && self.files.card.unsaid.contains_key(&(asker.name.clone(), root.clone())))
            .map(|asker| asker.name)
            .collect();
        for name in failed {
            self.ask_by_click(&name, cx);
        }
    }

    /// What a press on the line of an agent does (`Tail::Ask`): ask it, or, on the line that says that agents asked by themselves did not
    /// tell, ask all of them again.
    pub(super) fn press_ask(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.card_askers().iter().any(|asker| !asker.on_click && asker.name == name) {
            self.retry_failed(cx);
        } else {
            self.ask_by_click(name, cx);
        }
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
                        None => {
                            let read = asked
                                .into_iter()
                                .filter_map(|past| sessions::digest(&past).map(|digest| (past.id, digest)))
                                .collect::<Vec<_>>();
                            sessions::keep_digests();
                            read
                        }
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

    /// Brings the pane of this window that is in `session` to the front, as the one search does, and says whether there was one: two programs in
    /// one session make each other wait, so a session that a pane holds is not gone back to a second time (fix216, A596).
    pub(super) fn reveal_holder(&mut self, session: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(holder) = self.holder_of_session(PaneId::MAX, session, cx) else { return false };
        self.reveal(holder.pane, window, cx)
    }

    /// Goes back to a session that an agent had: a tab in the folder it was
    /// in, which says to the agent to carry on from it. A session that a pane
    /// is in has that pane brought to the front and no tab of its own.
    pub(super) fn resume_session(&mut self, past: &sessions::Past, as_chat: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.resume_session_at(ResumeAt::Tab, past, as_chat, window, cx);
    }

    /// `resume_session`, in a tab of its own or in the place of the pane that a row was let go over (`session_drop`).
    pub(super) fn resume_session_at(&mut self, at: ResumeAt, past: &sessions::Past, as_chat: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.reveal_holder(&past.id, window, cx) || self.pane_refuses(at, cx) {
            return;
        }
        // As a chat: the agent is run by `cursio acp`, which shows what was said in the session as a conversation. The pane is in
        // that session from the start (`pane_resumes`), whatever the agent says of it.
        let local = self.machine.is_none();
        let Some((command, session)) = past.product.resume_pane(&past.id, as_chat, local) else { return };
        // Whether a folder over there is there is for its shell to say, in the tab that goes to it.
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        if self.machine.is_none() && !self.resume_folder_is_there(&past.cwd, cx) {
            return;
        }
        let line = format!("{command}\r");
        let pane = self.start_session_at(at, Some(past.cwd.clone()), line, Some(session.clone()), window, cx);
        self.session_taken_up(&sessions::name_key(past.product, &past.id), cx);
        if let Some(pane) = pane {
            self.files.card.resumed.push((past.id.clone(), pane));
            self.pane_resumes(pane, &session, cx);
        }
        // A session that has a name goes back to its tab with it (a pane that took it has its tab's name).
        if matches!(at, ResumeAt::Tab)
            && let Some(name) = self.session_given(&sessions::name_key(past.product, &past.id))
            && let Some(tab) = self.tabs.get_mut(self.active)
        {
            tab.name = Some(name);
        }
    }

    /// A row let go over a pane that has something running in it (`Terminal::resume_refusal`) does nothing but say why, in the pane: the pane is not ended
    /// for it, as `Resume thread` does not end one. Whether it said so.
    fn pane_refuses(&mut self, at: ResumeAt, cx: &mut Context<Self>) -> bool {
        let ResumeAt::Pane(id) = at else { return false };
        let Some(words) = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).resume_refusal()) else { return false };
        self.say_for(id, words.to_string(), true, TROUBLED, cx);
        true
    }

    /// Starts `line` in the folder `cwd` where `at` says, and gives the pane that runs it: a tab of its own, or the place of a pane (which keeps its tab,
    /// room and neighbours, `replace_pane`).
    fn start_session_at(&mut self, at: ResumeAt, cwd: Option<PathBuf>, line: String, session: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Option<PaneId> {
        match at {
            ResumeAt::Tab => {
                self.open_tab(cwd, Some(line), window, cx);
                self.tabs.get(self.active).map(|tab| tab.focused)
            }
            ResumeAt::Pane(id) => self.replace_pane(id, line, cwd, session, window, cx),
        }
    }

    /// Goes back to a session that an agent said it had, as a chat with that agent: a tab in the folder it was in, where
    /// `cursio acp` starts the agent and asks it for the session (`session/load`, or `session/resume` where that is all it can).
    fn resume_asked(&mut self, said: &asked::Said, window: &mut Window, cx: &mut Context<Self>) {
        self.resume_asked_at(ResumeAt::Tab, said, window, cx);
    }

    /// `resume_asked`, in a tab of its own or in the place of the pane that a row was let go over (`session_drop`).
    pub(super) fn resume_asked_at(&mut self, at: ResumeAt, said: &asked::Said, window: &mut Window, cx: &mut Context<Self>) {
        if self.reveal_holder(&said.id, window, cx) || self.pane_refuses(at, cx) {
            return;
        }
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
        if self.machine.is_none() && !self.resume_folder_is_there(&cwd, cx) {
            return;
        }
        let pane = self.start_session_at(at, Some(cwd), format!("{command}\r"), Some(said.id.clone()), window, cx);
        self.session_taken_up(&session_marks::key_of(&said.agent, &said.id), cx);
        if let Some(pane) = pane {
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

    /// The Thread in `pane` went on with another agent (or began again from a brief): the pane is in a session of its own now, and the ones that were gone back to
    /// in the pane it replaced are earlier sessions again, which the panel lists. `card_moved` is for a pane that took the place of another in the SAME session.
    pub(super) fn card_left(&mut self, pane: PaneId) {
        self.files.card.resumed.retain(|(_, held)| *held != pane);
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
        let target_for_hint = target.clone();
        let field = cx.new(|cx| {
            // A name that is there shows what an empty one does once it is cleared; a note's hint is its own (an empty note takes the note away).
            let hint = match (&target_for_hint, current.is_empty()) {
                (NameFor::Note(_), _) => tr!(session_note_rows::ADD_NOTE),
                (NameFor::Group(_), _) => tr!("Name the group"),
                (_, true) => tr!("Name it"),
                (NameFor::Session(_), false) => tr!(crate::tabs::SESSION_NAME_CLEARED),
            };
            let mut field = Field::new(hint, theme, 12.5, window, cx);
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
            let typed = naming.field.read(cx).text().to_string();
            match naming.target {
                NameFor::Session(key) => {
                    let name = crate::tabs::clean_name(&typed);
                    self.mark_session(&key, session_marks::Edit::Name(name.clone()), cx);
                    // Cursio's record has the name; an agent that lists a title for its sessions is told it too.
                    if let Some(name) = name {
                        self.retitle_in_agent(&key, name, cx);
                    }
                }
                // A note with nothing in it takes the note away (`session_notes::clean`).
                NameFor::Note(key) => self.write_session_note(&key, crate::session_notes::clean(&typed), cx),
                // A name with nothing in it leaves the group's own name: a group has to be called something.
                NameFor::Group(id) => self.rename_group(&id, &typed, cx),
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
        // The sessions are not open any more, or the keyboard is elsewhere.
        if !self.files.sessions.open || !naming.field.read(cx).focus.is_focused(window) {
            self.finish_naming(true, false, window, cx);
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

    /// The sessions of the project that are over: what was read of them, less the ones that are at work in a pane
    /// of this window (`sessions_at_work`). While words are typed that look through every project, the sessions that they find in the others' folders are among them (`session_wide`).
    fn earlier_now(&self, root: &Path, cx: &gpui_kit::App) -> Option<Vec<&sessions::Past>> {
        let earlier = self.files.card.earlier.as_ref().filter(|earlier| earlier.root == root && earlier.all == self.session_all())?;
        let at_work = self.sessions_at_work(cx);
        let mut rows: Vec<&sessions::Past> = earlier.list.iter().filter(|past| !at_work.contains(&past.id.as_str())).collect();
        if let Some(wide) = self.wide_sessions(root, cx) {
            rows.extend(session_wide::beyond(&earlier.list, &wide.list, &at_work));
        }
        Some(rows)
    }

    /// The ids of the sessions that are at work in a pane of this window: the one each pane that has not ended is in (what its agent said, or what
    /// the pane was started to go back to: `session_at_work`), and the ones gone back to from here that are in a pane that is still there. Such a
    /// session is the Running list's row and no earlier one, whether or not its file has been written lately: the file of a Thread that has been
    /// quiet for `sessions::LIVE` is no longer going on, and a press on the row of its own session started a second program on it (fix216, A596).
    /// The sessions that such a pane has the whole talk of, because the Thread was continued there with another agent (`sessions_carried`), are named too: they are the
    /// same work as the tab's, and a list that offered them would offer one piece of work twice (his A1156c).
    fn sessions_at_work<'a>(&'a self, cx: &'a gpui_kit::App) -> Vec<&'a str> {
        let gone_back = self
            .files
            .card
            .resumed
            .iter()
            .filter(|(_, pane)| self.panes.get(pane).is_some_and(|pane| pane.terminal.read(cx).exited.is_none()))
            .map(|(id, _)| id.as_str());
        let held = self.panes.values().filter_map(|pane| Self::session_at_work(pane.terminal.read(cx)));
        gone_back.chain(held).chain(self.sessions_carried(cx)).collect()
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
        // A session of the group `Running` is told there, and not again here (a file that was written to a moment ago is going on, and a
        // session that an agent said it had is the same one).
        let running = self.running_ids(root, cx);
        let mut rows: Vec<Seen> = files.into_iter().filter(|past| !running.contains(&past.id)).cloned().map(Seen::File).collect();
        // On this computer, or over there: the agents that are asked are the ones of the computer the project is on, and their
        // sessions meet the files' by id and by time all the same.
        if !self.card_askers().is_empty() {
            let at_work = self.sessions_at_work(cx);
            for said in self.asked_shown(root)?.rows {
                if !at_work.contains(&said.id.as_str()) && !running.contains(&said.id) {
                    rows.push(Seen::Said(said));
                }
            }
        }
        // Stable: a file and an agent that tie have the file first.
        rows.sort_by_key(|row| std::cmp::Reverse(row.when()));
        Some(rows)
    }

    /// What the sessions' list says where there is no folder to list the sessions of: one sentence and the way to a project. The card's body (`past_rows.rs`) says it.
    pub(super) fn sessions_nofolder(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        state_block(Phase::Empty, Room::Panel, tr!("Open a folder to see its sessions"), &self.theme)
            .icon(assets::FOLDER)
            .action("sessions-go-to-project", tr!(GO_TO_PROJECT), cx.listener(|this, _: &ClickEvent, window, cx| this.open_projects(window, cx)))
            .named("state-sessions-nofolder")
            .into_any_element()
    }

    /// What an agent at work is called in the list: the name of its tab or the one it was started with (a pane that stands beside its
    /// parent has no tab of its own: `own_name`), and the title of its row, which that name is the first of.
    pub(super) fn running_names(&self, agent: &rail::Agent) -> (Option<String>, String) {
        let pane = agent.key.1;
        let tab = self.tabs.iter().find(|tab| self.float.holds(tab, pane));
        let named = self.own_name(pane).map(str::to_string).or_else(|| tab.and_then(|tab| tabs::non_empty(tab.name.as_deref()).map(str::to_string)));
        let title = running_title(named.as_deref(), agent);
        (named, title)
    }

    /// How many sessions the read of the files kept when it stopped at its bound with more behind it (the newest `READ_PROJECT`, or `READ_ALL` for All folders): the
    /// list says so (`cut_words`). None while the read ended by itself, even where it ended at the bound, or is not there.
    fn read_cut(&self, root: &Path) -> Option<usize> {
        let earlier = self.files.card.earlier.as_ref().filter(|earlier| earlier.root == root && earlier.trouble.is_none())?;
        earlier.cut.then(|| session_rows::read_cap(earlier.all))
    }

    /// The agents that the list of All folders cannot cover, by name: each that is asked says only what it was asked about. None for the list of a
    /// project, and where no agent is asked.
    fn scope_names(&self) -> Option<Vec<String>> {
        if !self.session_all() {
            return None;
        }
        let names: Vec<String> = self.card_askers().into_iter().map(|asker| asker.name).collect();
        (!names.is_empty()).then_some(names)
    }

    /// What goes under the earlier sessions about the agents that were asked: which agents are being asked, why one did not tell
    /// (one quiet line), and a row for each agent that is asked only when a click says so. (The sessions with no title are no line
    /// of it: they are one row, `No title (N)`, drawn after these by the list: `design26_sessions_door` s2.)
    fn asked_notes(&self, root: &Path, ringed: Option<&str>, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let theme = self.theme;
        let mut notes: Vec<gpui_kit::AnyElement> = Vec::new();
        let card = &self.files.card;
        // That the read stopped at its bound (build164 s4): a quiet line.
        if let Some(bound) = self.read_cut(root) {
            notes.push(probe::named(said(cut_words(bound), theme), || "state-sessions-cut".to_string()).into_any_element());
        }
        // Which agents are not of all folders, where the list is of all (build164 s8): a quiet line.
        if let Some(names) = self.scope_names() {
            notes.push(probe::named(said(scope_words(&names), theme), || "state-sessions-scope".to_string()).into_any_element());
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
            notes.push(said(tr_f!("Asking {names}\u{2026}", names = asking.join(", ")), theme).into_any_element());
        }
        // ONE line for every agent that did not tell, with one `Retry` that asks them all (build164 s6): a line for the first of them only
        // hid the others, and each of them was asked again behind the person's back.
        let unsaid = |name: &str| card.unsaid.get(&(name.to_string(), root.to_path_buf()));
        let failed: Vec<(&str, &String)> = by_themselves().filter_map(|asker| unsaid(&asker.name).map(|why| (asker.name.as_str(), why))).collect();
        if let Some(&(first, _)) = failed.first() {
            let action = probe::named(
                controls::chip("sessions-retry-failed", tr!("Retry"), theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.retry_failed(cx))),
                || "sessions-retry-failed".to_string(),
            );
            notes.push(
                probe::named(
                    calm::note_line(
                        glyph(assets::ALERT, controls::ICON, theme.danger).into_any_element(),
                        failed_words(&failed.iter().map(|(name, _)| *name).collect::<Vec<_>>()),
                        Some(action.into_any_element()),
                        theme,
                    )
                    .id("sessions-ask-failed")
                    .when(ringed == Some(first), |line| session_rows::ringed_stop(line, theme))
                    .tooltip(widgets::tip_with(failed_tip_title(&failed), failed_tip_body(&failed), theme)),
                    || "state-sessions-ask-failed".to_string(),
                )
                .into_any_element(),
            );
        }
        for (ix, asker) in askers.iter().filter(|asker| asker.on_click).enumerate() {
            notes.push(self.ask_row(ix, asker, root, ringed == Some(asker.name.as_str()), cx));
        }
        // Who else is attached to the server that holds these panes (b3716): a quiet line, only where another window is.
        if let Some(words) = card.attached.and_then(|told| told.line(Instant::now())) {
            notes.push(probe::named(said(words, theme), || "state-sessions-attached".to_string()).into_any_element());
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
            (tr_f!("{name} sessions", name = name), Some((tr!("It can take a minute").to_string(), tr!("Its program may be fetched first.").to_string())))
        } else if let Some(why) = failed {
            (
                tr_f!("Couldn\u{2019}t load {name} sessions", name = name),
                Some((tr_f!("{name} did not list its sessions", name = name), tr_f!("{reason} Check that it starts in a terminal, then try again.", reason = controls::reason_line(why)))),
            )
        } else if let Some(kept) = kept {
            let at = asked::time_of(kept.when);
            let count = kept.sessions.len();
            (
                tr_f!("{name} sessions", name = name),
                Some((
                    tr_f!("Asked {ago}", ago = crate::elapsed::ago_at(sessions::wall_now(), at)),
                    tr_n!(count, "{n} session in this project.", "{n} sessions in this project."),
                )),
            )
        } else {
            (
                tr_f!("{name} sessions", name = name),
                Some((tr_f!("Load the sessions of {name}", name = name), tr!("Starts it for a moment to list the sessions of this project.").to_string())),
            )
        };
        let lead = if failed.is_some() && !asking {
            glyph(assets::ALERT, controls::ICON, theme.danger).into_any_element()
        } else {
            session_badge(crate::mark::auto_rgb(name), face, None, theme).into_any_element()
        };
        let end = match offer {
            Some(label) => Some(div().flex_none().px(px(design::SM)).text_size(px(11.5)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text_dim).child(label).into_any_element()),
            None => Some(div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child(tr!("Asking\u{2026}")).into_any_element()),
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
            .shaped(Form::Control)
            .when(focused, |line| session_rows::ringed_stop(line, theme))
            .when(!asking, |line| {
                line.cursor_pointer()
                    .lit_shaped(&theme, Lit::Row)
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
        // The one line for the agents that did not tell, in its own words (`asked_notes`, build164 s6).
        let failed: Vec<String> = self
            .card_askers()
            .into_iter()
            .filter(|asker| !asker.on_click && card.unsaid.contains_key(&(asker.name.clone(), root.to_path_buf())))
            .map(|asker| asker.name)
            .collect();
        if !failed.is_empty() {
            out.push_str(&format!("sessions failed: {}\n", failed_words(&failed.iter().map(String::as_str).collect::<Vec<_>>())));
        }
        // That the read stopped at its bound (build164 s4).
        if let Some(bound) = self.read_cut(root) {
            out.push_str(&format!("sessions cut: {}\n", cut_words(bound)));
        }
        // Which agents All folders does not cover (build164 s8).
        if let Some(names) = self.scope_names() {
            out.push_str(&format!("sessions scope: {}\n", scope_words(&names)));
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

    /// Whether the folder of the tree is in a git repository. On another computer it is not known from here: it is as if it were, and so it is for a folder that does not answer (`in_repository_by`).
    pub(super) fn in_repository(&self, tree: &files::Tree) -> bool {
        let home = crate::procinfo::home();
        self.machine.is_some() || in_repository_by(tree.root(), move |root| projects::find(root, home.as_deref()).is_some())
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

    /// A stop of the Tab key round `element`. `corner` is the corner of that element, because the ring of the key follows it:
    /// A `Chip` for a segment or a small button, a `Press` for a round icon button.
    pub(super) fn card_stop<F>(
        &self,
        name: &str,
        element: impl IntoElement,
        corner: crate::design::Corner,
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
            div().id(ElementId::Name(SharedString::from(format!("stop-{name}")))).rounded_by(corner),
            &focus,
            SharedString::from(name.to_string()),
            &theme,
        )
        .on_key_down(Self::stop_keys(cx, name, activate))
        .child(element)
    }

    /// `card_stop` for a button that has a fill of its own. The ring of `card_stop` is an inset shadow of the stop's box, painted before
    /// what is in it, so a fill covers it (a translucent one shows it dimmer than the rest of the rings); here the ring is the stop's last
    /// child, laid over the button, and drawn only while the keyboard is on the stop (it has the focus and the last input was a key).
    pub(super) fn card_stop_over<F>(
        &self,
        name: &str,
        element: impl IntoElement,
        corner: crate::design::Corner,
        window: &Window,
        cx: &mut Context<Self>,
        activate: F,
    ) -> Stateful<gpui_kit::Div>
    where
        F: Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    {
        let focus = self.card_stop_handle(name, cx);
        let ringed = focus.is_focused(window) && window.last_input_was_keyboard();
        let theme = self.theme;
        // What `controls::key_stop` does, but for the ring, which is the overlay below.
        div()
            .id(ElementId::Name(SharedString::from(format!("stop-{name}"))))
            .relative()
            .rounded_by(corner)
            .track_focus(&focus)
            .tab_stop(true)
            .key_context(controls::stop_context(name.to_string()))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_key_down(Self::stop_keys(cx, name, activate))
            .child(element)
            .when(ringed, |stop| stop.child(div().absolute().top_0().left_0().size_full().rounded_by(corner).shadow(design::focus_ring(&theme))))
    }

    /// What a stop of the Tab key does with a key: Enter and Space press it, Esc gives the keyboard back to the pane (and puts the panel back first, where it fills the window and the stop is the
    /// panel's: `escape_from_the_panel`). A stop of an overlay (`of_overlay`) leaves Esc alone: it is the overlay's own, which puts the file or the change away, and the pane under it is not where
    /// the keyboard should go while the overlay is up.
    fn stop_keys<F>(cx: &mut Context<Self>, name: &str, activate: F) -> impl Fn(&KeyDownEvent, &mut Window, &mut gpui_kit::App) + 'static
    where
        F: Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    {
        let overlay = of_overlay(name);
        let panel = files_panel::is_files_stop(name);
        cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            if event.keystroke.modifiers.platform || event.keystroke.modifiers.control || event.keystroke.modifiers.alt {
                return;
            }
            match event.keystroke.key.as_str() {
                "enter" | "space" => {
                    // A held key repeats, and a repeat is nobody's second press: a stop that folds the tree, or reverts a hunk, would act again at every repeat.
                    if !event.is_held {
                        activate(this, window, cx);
                    }
                    cx.stop_propagation();
                    cx.notify();
                }
                "escape" if !overlay => {
                    if panel {
                        this.escape_from_the_panel(event, window, cx);
                    } else {
                        this.focus_current(window, cx);
                    }
                    cx.stop_propagation();
                    cx.notify();
                }
                _ => {}
            }
        })
    }

    /// The count beside Changes in the head of the panel: how many files have changed, and `3,000+` where the list of them was cut at the
    /// most that is kept (b52). None when none have.
    pub(super) fn changes_badge(&self) -> Option<String> {
        let tree = self.files.tree.as_ref()?;
        (tree.changed() > 0).then(|| diff::at_least(tree.changed(), tree.changes_cut()))
    }

    pub(super) fn card_switch(&self, counted: bool, shown: usize, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let current = self.files.card.view;
        let badge = self.changes_badge();
        // Two plain words on the card (`head_word`), and no track and no line round the pair: the head is one row and has one line logic (design65). The row is as tall as
        // its words, which a test holds (`card-switch`).
        probe::named(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(design::XS))
                .children(View::RIGHT.into_iter().map(|view| {
                    let count = badge.clone().filter(|_| view == View::Changes && counted);
                    let stop_name = format!("card-{}", view.slug());
                    let word = probe::named(
                        head_word(("card-view", view as usize), view.label(), view == current, theme)
                            .when_some(count, |word, count| word.child(div().text_size(px(10.5)).text_color(theme.text_faint).child(count)))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.card_show(view, window, cx))),
                        move || format!("card-{}", view.slug()),
                    );
                    self.card_stop(
                        &stop_name,
                        word,
                        Form::Chip.corner(),
                        window,
                        cx,
                        move |this, window, cx| this.card_show(view, window, cx),
                    )
                }))
                // The panels that plugins draw follow the two, as many as there is room for, and the rest are behind an ellipsis.
                .children(self.plugin_segments(shown, cx)),
            || "card-switch".to_string(),
        )
    }

    // ---- for the scripted runs ---------------------------------------------

    /// What the running agents of the window say, for a script: how many there are, how far each has come, who began whom, what the caps told a start and the feed of each manager. The card of the
    /// Sessions says it while it is drawn, and the window says it when it is not (his A1089a: no panel keeps these rows on the screen now, and the scripts that read the family and its feed read
    /// the window's model, not a picture of it).
    pub(super) fn running_family_describe(&self, root: &Path, out: &mut String, cx: &gpui_kit::App) {
        // Every agent at work, whether or not a row of the list stands for it: a script reads what the window knows, and `running_shown` is empty where the sessions are the list's group.
        let running = self.running_lines(root, cx);
        let told: Vec<String> =
            running.iter().map(|line| format!("{} ({})", line.agent.title(), line.agent.look.word())).collect();
        out.push_str(&format!("sessions running: {}: {}\n", running.len(), told.join(", ")));
        // How the rows stand among each other, for a script: who began whom, and whether they are listed or folded away.
        for line in &running {
            // How far an agent has come, as the ring round its dot says it (b3717), said only for a row that has one so that every other report is what it was.
            if let Some(fraction) = progress_ring::fraction(&line.agent) {
                out.push_str(&format!("sessions progress: pane {} {}%\n", line.agent.key.1, (fraction * 100.0).round() as u32));
            }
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

    /// What a panel shows, in words, for the harness: the sessions of the panel at the left, or the view of the one at the
    /// right, which is the one that holds the review and the change that is looked at.
    pub(super) fn card_describe(&self, view: View, out: &mut String, cx: &gpui_kit::App) {
        out.push_str(&format!("card: {}\n", view.slug()));
        if view != View::Sessions {
            out.push_str(if self.files.live.listening() { "card live: listening\n" } else { "card live: on the timer\n" });
            // The page that the Tab in front keeps for the panel (`panel_memory`): the Changes have three, which `card:` does not tell apart.
            let page = super::panel_memory::Page::of_card(&self.files.card).saved();
            out.push_str(&format!("card page: {}\n", page.as_deref().unwrap_or("files")));
        }
        match view {
            View::Sessions => {
                let sessions_root = self.sessions_root();
                if let Some(root) = &sessions_root {
                    self.running_family_describe(root, out, cx);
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
                    // A repository that is damaged is told by the line of the ship (`ship_describe`), and not as one with no changes.
                    if tree.changed() == 0 && !matches!(self.files.card.ship.trouble, Some(crate::gitops::Error::Damaged { .. })) {
                        let in_repository = self.in_repository(tree);
                        out.push_str(&format!("changes state: {}\n", nothing_changed(in_repository)));
                        // A folder that is offered the button says the line that the panel says, and what the button is doing (`ready`, `asked`, `working`, `failed`).
                        if !in_repository && self.init_offered(tree) {
                            out.push_str(&format!("changes state line: {}\n", self.init_line(tree.root())));
                            out.push_str(&format!("changes init: {}\n", self.files.card.git_init.word(tree.root())));
                        } else {
                            out.push_str(&format!("changes state line: {}\n", nothing_changed_line(in_repository, tree.branch())));
                        }
                    }
                }
                self.ship_describe(out, cx);
                self.changes_filter_describe(out);
                self.review_ask_describe(out);
            }
            View::Files => {
                self.choice_describe(out);
                self.root_describe(out, cx);
            }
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
#[path = "card/stop_tests.rs"]
mod stop_tests;

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_computer_that_is_not_in_the_config_is_named_and_the_line_says_what_to_add_it_for() {
        assert_eq!(
            computer_gone_words("devbox", "sessions"),
            // Mended to the new fact: the file is called the settings file in every sentence that names it.
            ("devbox is not in the settings file any more".to_string(), "Add it again to read its sessions".to_string())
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
    fn the_head_of_the_panel_gives_way_in_one_order_and_always_has_room_for_the_way_to_put_it_away() {
        // At the narrowest panel the switch and the way to put the panel away fit, with a point to spare.
        const { assert!(3.0 * HEAD_EDGE + HEAD_SWITCH + HEAD_CLOSE <= FILES_LEAST) };
        assert_eq!(head_fit(FILES_LEAST, 2, true), HeadFit { count: false, chip: false });
        assert_eq!(head_fit(FILES_LEAST, 0, false), HeadFit { count: false, chip: false });
        // The panel at 244 (where it began before `b868`, which made it 280, and a width that a person made it): one digit of changes and the chip
        // both fit, with the chip's words cut; two digits take the count away.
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
        let change = |path: &str, mark| Change { path: path.to_string(), mark, from: None };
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
    fn the_tooltip_of_an_earlier_session_says_the_title_whole_and_then_what_else_there_is() {
        let title = "Refactor the session list so that the rows are grouped by the day on which the agent was last at work";
        // Nothing but a title: it, and nothing under it.
        let (label, hint) = earlier_tip(title, title, false, None, None);
        assert_eq!(label, title);
        assert_eq!(hint, "");
        // With what it used: one sentence.
        let used = sessions::Usage { fresh: 9_000, out: 3_100, cached: 40_000, ..Default::default() };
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
    fn a_folder_with_no_git_says_so_and_one_with_nothing_changed_says_that_in_one_line_each() {
        // Mended to the new fact (design65, his A949j, rule 8): the title of a clean branch is two words and the line under it says the branch (`ship_view::empty_changes`).
        assert_eq!(nothing_changed(true), "No changes");
        let title = nothing_changed(false);
        assert_eq!(title, "Not in a git repository");
        assert!(!title.contains('!') && !title.contains('\n') && !title.ends_with('.'), "a title is one sentence with no full stop");
    }

    #[test]
    fn an_empty_changes_list_says_what_it_is_for_and_a_folder_with_no_git_is_told_the_words_that_start_one() {
        assert_eq!(nothing_changed_hint(true), "What you change shows here, to review and commit");
        assert_eq!(nothing_changed_hint(false), "Undo works without it. Run git init in this folder to start one");
        for in_repository in [true, false] {
            let line = nothing_changed_hint(in_repository);
            assert!(!line.ends_with('.') && !line.contains('\n'), "{line}");
        }
    }

    #[test]
    fn a_clean_branch_says_which_branch_it_is_and_every_other_empty_list_says_what_it_is_for() {
        // design65, his A949j: the line under `No changes` is the branch.
        assert_eq!(nothing_changed_line(true, Some("main")), "On branch main");
        assert_eq!(nothing_changed_line(true, Some("feature/right panel")), "On branch feature/right panel");
        // A branch that is not known, and a folder with no git (which has no branch to speak of), keep the line of what the list is for.
        assert_eq!(nothing_changed_line(true, None), nothing_changed_hint(true));
        assert_eq!(nothing_changed_line(false, Some("main")), nothing_changed_hint(false));
        assert_eq!(nothing_changed_line(false, None), nothing_changed_hint(false));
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
            how: None,
            plan: None,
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

#[cfg(all(test, feature = "offscreen"))]
#[path = "card/panel_foot_tests.rs"]
mod panel_foot_tests;
// The window that the keyboard tests of the panels and of the cards stand in (they stood in the Usage foot's tests until `build280_subscriptions_place`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "card/scene_tests.rs"]
mod scene_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "card/scrim_keyboard_tests.rs"]
mod scrim_keyboard_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "card/scrim_keyboard_ship_tests.rs"]
mod scrim_keyboard_ship_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "card/scrim_keyboard_peek_tests.rs"]
mod scrim_keyboard_peek_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "card/focus_returns_tests.rs"]
mod focus_returns_tests;
// What an agent tells of its own accord leaves the keyboard in the palette, the filter and the Board where a person put it.
#[cfg(all(test, feature = "offscreen"))]
#[path = "card/agent_news_keyboard_tests.rs"]
mod agent_news_keyboard_tests;
// What the tests of where the keyboard goes share, and what a pane that ends of its own accord leaves of it.
#[cfg(all(test, feature = "offscreen"))]
#[path = "card/keyboard_kit.rs"]
mod keyboard_kit;
#[cfg(all(test, feature = "offscreen"))]
#[path = "card/program_closes_keyboard_tests.rs"]
mod program_closes_keyboard_tests;
// The search that is put away with no pick gives the keyboard back; and the keyboard through a walk of such things.
#[cfg(all(test, feature = "offscreen"))]
#[path = "card/palette_return_tests.rs"]
mod palette_return_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "card/keys_walk_tests.rs"]
mod keys_walk_tests;
// A sheet over the window has the first Escape over a line that waits.
#[cfg(all(test, feature = "offscreen"))]
#[path = "card/sheet_escape_tests.rs"]
mod sheet_escape_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "card/field_dress_tests.rs"]
mod field_dress_tests;
#[cfg(test)]
#[path = "card/viewed_tests.rs"]
mod viewed_tests;
#[cfg(test)]
#[path = "card/panel_table_tests.rs"]
mod panel_table_tests;
// Which tools the head draws at each width, and the one that fills the window.
#[cfg(test)]
#[path = "card/head_tools_tests.rs"]
mod head_tools_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "card/panel_window_tests.rs"]
mod panel_window_tests;
// The tool of the head that shuts every folder of the tree (b5191).
#[cfg(all(test, feature = "offscreen"))]
#[path = "card/files_collapse_window_tests.rs"]
mod files_collapse_window_tests;
// The button of the head that fills the window with the panel and puts it back.
#[cfg(all(test, feature = "offscreen"))]
#[path = "card/files_fill_button_window_tests.rs"]
mod files_fill_button_window_tests;
// What waits in the head of the panel is brought by the keyboard in the head as by the pointer on it.
#[cfg(all(test, feature = "offscreen"))]
#[path = "card/quiet_head_window_tests.rs"]
mod quiet_head_window_tests;
// The rows and choices that are pointed at most come and go with the pointer (`controls::fade_hover`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "card/hover_fade_rows_tests.rs"]
mod hover_fade_rows_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "card/git_init_window_tests.rs"]
mod git_init_window_tests;
// A change looked at in the panel (his A1089a, way B): the sums of the Changes tab, every way in at three widths, and what Esc, the panel's shutting and a window with no room do to it.
#[cfg(all(test, feature = "offscreen"))]
#[path = "card/diff_in_panel_tests.rs"]
mod diff_in_panel_tests;

#[cfg(test)]
#[path = "card/dsh_workers_tests.rs"]
mod dsh_workers_tests;

// What the second slice of the Workspace files says in the language of the window (`i18n_workspace_b`): a counted noun, a sentence with a hole and a text that a `const` keeps,
// and that no name that a machine reads is behind the language.
#[cfg(test)]
#[path = "card/language_b_tests.rs"]
mod language_b_tests;

// The folders that the readers of the running sessions look in, and whether a folder is in a repository, are asked of the disk on threads of their own: a folder that does not answer holds no frame.
#[cfg(test)]
#[path = "card/running_folders_tests.rs"]
mod running_folders_tests;
#[cfg(test)]
#[path = "card/repository_look_tests.rs"]
mod repository_look_tests;
// A double press on a bare place of a head, in a window (`head_press.rs`): the panel's head fills the window, a pane's head zooms it, and a press on a control or at the end of a drag does neither.
#[cfg(all(test, feature = "offscreen"))]
#[path = "card/head_press_window_tests.rs"]
mod head_press_window_tests;
// Escape while the panel fills the window, in a window: what the panel's keys take first, and the Escape that is left over puts the panel back (`files_fill.rs`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "card/fill_escape_window_tests.rs"]
mod fill_escape_window_tests;
