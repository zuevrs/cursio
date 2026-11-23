use super::one_surface::Margins;
use super::*;
use crate::watch;

/// What follows the files of the project while a panel is open, so that what the panels show is not left to a timer
/// alone: the folder is listened to (see `watch`), and what an agent says is taken for a sign that it wrote something.
pub(super) struct Live {
    /// The project on this computer that is listened to, and what listens.
    heard: Option<Heard>,
    /// The project that was last tried, whether or not it could be listened to: not tried again at every frame.
    tried: Option<PathBuf>,
    /// What agents said, as the wakes they may make: at once for the first, and no more than one a second.
    nudge: watch::Debounce,
    nudging: Option<Task<()>>,
}

/// The listening to a folder, and the task that carries what is heard to the window.
struct Heard {
    _watch: watch::Watch,
    _task: Task<()>,
}

impl Default for Live {
    fn default() -> Live {
        Live { heard: None, tried: None, nudge: watch::Debounce::new(Duration::ZERO, NUDGE_EVERY), nudging: None }
    }
}

impl Live {
    /// Whether the folder is listened to: the timer is then only the net under what the listening misses.
    pub(super) fn listening(&self) -> bool {
        self.heard.is_some()
    }
}

/// The most often what an agent says wakes the panels.
const NUDGE_EVERY: Duration = Duration::from_secs(1);

/// How long the timer of the files waits before it looks again: the files of another computer that have not come yet
/// are looked for quickly, a folder that is listened to is looked at now and then as a net, and any other is looked at
/// every little while, as it always was.
fn tick_every(listening: bool, waiting: bool) -> Duration {
    if waiting {
        FILES_QUICKLY
    } else if listening {
        FILES_SLOW
    } else {
        FILES_EVERY
    }
}

/// How long the timer of the files sleeps in one go: never as long as the net under a folder that is listened to, as
/// the folder that is shown when it wakes may be another than the one the wait was worked out for (a pane that goes
/// from a clone to a folder that is none would be looked at half a minute late).
fn nap(listening: bool, waiting: bool) -> Duration {
    tick_every(listening, waiting).min(FILES_EVERY)
}

/// Whether the timer looks now, when it woke `ago` after the last look (never looked, at first): as often as the folder
/// that is shown now is looked at.
fn tick_due(ago: Option<Duration>, listening: bool, waiting: bool) -> bool {
    ago.is_none_or(|ago| ago >= tick_every(listening, waiting))
}

/// Which of the two panels beside the panes: the sessions at the left, or the files and the changes at the right. This is the panel's identity, which its width, its memory, its name and
/// its handle are keyed by; the edge of the panes that the files and the changes stand at is `tabs_side::FilesAt` (they stand at the left with the list at the right).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    Left,
    Right,
}

/// The panel of files and changes crossing to the other edge of the panes (the list's side was flipped, or the list was put away in a window of a Mac and the panel went back to the
/// right edge), for the moment the panes' own slide takes (`widgets::MOTION`): where its left side stood, its number (a new one starts the glide again) and when it began.
#[derive(Clone, Copy, Debug)]
pub(super) struct Crossing {
    pub(super) from: f32,
    pub(super) serial: u64,
    pub(super) since: Instant,
}

/// Which panel a stop of the Tab key made by `card_stop_handle` stands in, by its name: the rows and the head of the sessions and the usage
/// foot are the left panel's, every other is the right panel's. None for the stops that are no panel's: the tabs, the sidebar's tabs and the
/// word of its last group `Earlier` (`side-earlier-head`, which the keyboard stands on after the Escape of the open group's filter), the heads of
/// the panes, and the file or the change that is looked at over the panes (`preview-`, `peek-`).
pub(super) fn panel_of_stop(name: &str) -> Option<Side> {
    const CHROME: [&str; 6] = ["tab-", "side-tab-", "side-earlier-", "pane-head-", "preview-", "peek-"];
    if CHROME.iter().any(|prefix| name.starts_with(prefix)) {
        None
    } else if name.starts_with("session") {
        Some(Side::Left)
    } else {
        Some(Side::Right)
    }
}

/// How wide the switch of the Changes is (Uncommitted, Branch and Staged, each with the room round its word), and what the list that
/// holds it (`card-changes-list`) keeps at each side. The switch does not shrink: a panel narrower than it and its room draws the last
/// word outside the window. Measured in a scripted run (`changes-scope`), as `HEAD_SWITCH` is.
const CHANGES_SWITCH: f32 = 226.0;
const CHANGES_LIST_PAD: f32 = 6.0;
/// The least the panel at the right is made: the switch, the room at each side of it and a point of air at each end. Well under
/// the panel as it begins (`FILES_WIDTH`, 40 points under since `b868`), which is wide enough with room to spare.
pub(super) const CHANGES_LEAST: f32 = CHANGES_SWITCH + 2.0 * CHANGES_LIST_PAD + 2.0;

impl Side {
    /// The narrowest this panel is made. The one at the right is held by the switch of the Changes (`CHANGES_LEAST`); the one at the left
    /// has no row that cannot be cut, and its head is a project's name (cut with an ellipsis when it is narrow) and one button, so it goes
    /// down to the least a head is laid out for (`FILES_LEAST`).
    pub(super) fn least(self) -> f32 {
        match self {
            Side::Left => FILES_LEAST,
            Side::Right => CHANGES_LEAST,
        }
    }
}

/// How wide a panel is wanted in a window that has `avail` of width for it, the other panel and the panes: as the person made
/// it by its edge, or else as it begins, and never less than its least, nor more than half of what there is.
fn wanted_width(made: Option<f32>, begins: f32, avail: f32, side: Side) -> f32 {
    let least = side.least();
    made.unwrap_or(begins).clamp(least, (avail * FILES_MOST).max(least))
}

/// How much short of `PANES_LEAST` the room of the panes may be before a panel is asked to give way. The widths are fractions (a window
/// in points at a scale of 110%, the place of a pointer) and a sum of them is a hair off in its last digit, so the panel at the right,
/// just made as narrow as the room needed, was read as still short by that hair, and the panel at the left, which was at its least,
/// went too, with the right one drawn (found by the model walk: seed 4, step 3058 of its walk of 5,000 steps).
const ROOM_SLACK: f32 = 0.001;

/// What the panes must be left between the panels (`fit_docks_for`). `PANES_LEAST` is what a pane needs to be worth the name, and it is all that a window needs where the
/// panel of the sessions stands at the left of the panes (that panel is the first card, and wears the corner of a window in one row). With that panel away the first
/// pane's head is the one that wears the corner: the room of the window's buttons and the two buttons after them, and its tile, its `...` and its close button, are
/// wider than a card of `PANES_LEAST` that a split gave the first of two panes (`one_row::corner_head_least`), so the close button stood outside its card (the layout hunt's R04).
/// `Workspace::panes_least` says what the first head needs in this window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Least {
    /// What the panes are left while the panel of the sessions is drawn.
    pub(super) with_sessions: f32,
    /// What the panes are left while it is not: the first of them wears the corner.
    pub(super) at_the_corner: f32,
}

impl Least {
    /// Every window that has no head at its corner: the panes are left `PANES_LEAST`, as they always were.
    pub(super) const PLAIN: Least = Least { with_sessions: PANES_LEAST, at_the_corner: PANES_LEAST };

    fn of(self, sessions_drawn: bool) -> f32 {
        if sessions_drawn { self.with_sessions } else { self.at_the_corner }
    }
}

/// How wide the card at the top left of a layout is: the first pane that stands in the top row, the one that wears the window's corner in one row.
fn first_card_width(layout: &Layout) -> f32 {
    let top = layout.panes.iter().map(|(_, rect)| rect.y).fold(f32::INFINITY, f32::min);
    layout.panes.iter().filter(|(_, rect)| rect.y <= top + 0.5).min_by(|a, b| a.1.x.total_cmp(&b.1.x)).map_or(f32::INFINITY, |(_, rect)| rect.w)
}

/// How wide the panel at the left and the panel at the right are drawn when a window has `avail` of width (the window
/// less its sidebar), and each is wanted at a width (`None`: it is not open). A panel that is not drawn is 0.
///
/// The panes are left at least `least` (`PANES_LEAST` unless a head at the window's corner asks for more) between the two margins and the panels' gaps. A window too narrow for that
/// puts the panels away: the RIGHT panel gives way first, then the LEFT, and each is made narrower, as far as its own least
/// (`Side::least`), before it goes. What the person opened stays opened: a panel that has no room comes back when the window is
/// wide enough. `avail` is the window less the column of the tabs, which is not asked to give way: in a narrow window it is the
/// files at the right that are made narrower, and then go, and the column stays (`sidebar::width`).
///
/// `margins` is the ground the cards leave at the window's edges and beside a panel (`one_surface.rs`): 12 points at each side and 8 beside a panel on a ground, none beside a
/// panel and none at a side with no list in the Glass, where the cards are one surface.
pub(super) fn fit_docks_for(avail: f32, margins: Margins, left: Option<f32>, right: Option<f32>, least: Least) -> (f32, f32) {
    let room = (avail - margins.across()).max(0.0);
    let mut sizes = [left, right];
    let spare = |sizes: &[Option<f32>; 2]| room - sizes.iter().flatten().map(|width| width + margins.between).sum::<f32>();
    for (gives_way, side) in [(1, Side::Right), (0, Side::Left)] {
        let short = least.of(sizes[0].is_some()) - spare(&sizes);
        if short <= ROOM_SLACK {
            break;
        }
        if let Some(width) = sizes[gives_way] {
            sizes[gives_way] = (width - short >= side.least()).then_some(width - short);
        }
    }
    (sizes[0].unwrap_or(0.0), sizes[1].unwrap_or(0.0))
}

/// The widths of the panels with the panes left `PANES_LEAST`, for the tests that pin them.
#[cfg(test)]
pub(super) fn fit_docks_with(avail: f32, margins: Margins, left: Option<f32>, right: Option<f32>) -> (f32, f32) {
    fit_docks_for(avail, margins, left, right, Least::PLAIN)
}

/// The widths of the panels on a ground (what every look but the Glass has), for the tests that pin Classic's numbers.
#[cfg(test)]
pub(super) fn fit_docks(avail: f32, left: Option<f32>, right: Option<f32>) -> (f32, f32) {
    fit_docks_with(avail, super::one_surface::GROUND, left, right)
}

/// How wide a panel is made when its edge is taken to `edge` (how far the pointer is from the side of the window it is on,
/// less the margin), in a window with `avail` of width, and `other` of it taken by the panel on the other side (0 when it is
/// not drawn): the panes keep what they are given least (`Least`: the first head's too, while the panel of the sessions is not
/// drawn), and the panel is never half the window nor narrower than its least.
fn dragged_width_with(edge: f32, avail: f32, margins: Margins, other: f32, side: Side, least: Least) -> f32 {
    let narrowest = side.least();
    // The panel of the sessions drawn is the left one, or the one beside the files that is open.
    let panes = least.of(side == Side::Left || other > 0.0);
    let by_room = avail - margins.across() - panes - margins.between - if other > 0.0 { other + margins.between } else { 0.0 };
    edge.clamp(narrowest, (avail * FILES_MOST).min(by_room).max(narrowest))
}

/// How wide a panel is made on a ground, for the tests that pin Classic's numbers.
#[cfg(test)]
fn dragged_width(edge: f32, avail: f32, other: f32, side: Side) -> f32 {
    dragged_width_with(edge, avail, super::one_surface::GROUND, other, side, Least::PLAIN)
}

/// The panels as a layout kept them: the sessions at the left, and the files and the changes at the right. A layout from
/// before the sessions had a panel of their own has the one card, open as `files`, with the view it showed in `files_view`:
/// a card that showed the sessions is the panel at the left now, and any other is the panel at the right.
pub(super) fn docks_saved(state: &State) -> (Dock, Dock) {
    let was_sessions = state.files_view.as_deref() == Some("sessions");
    let sessions = Dock {
        open: state.sessions || (state.files && was_sessions),
        width: state.sessions_width.or(state.files_width.filter(|_| was_sessions)),
        resizing: false,
    };
    let files = Dock {
        open: state.files && !was_sessions,
        width: state.files_width.filter(|_| !was_sessions),
        resizing: false,
    };
    (sessions, files)
}

impl Workspace {
    // ---- the panels --------------------------------------------------------

    /// How wide the panel at the left (the sessions) and the one at the right (the files and the changes) are drawn in a
    /// window `window_width` wide: 0 for one that is not open, or has no room (see `fit_docks_with`). What they have to share with the panes is the window less its
    /// sidebar, and less the ground the cards leave at its sides (`margins`: the Glass leaves none beside a panel).
    /// The sessions have their panel beside the panes whether the tabs are in the sidebar or along the top: the list of the tabs ends with
    /// its own few of them (`Earlier`), and this is the whole of them, with the filter.
    pub(super) fn docks(&self, window_width: f32) -> (f32, f32) {
        // Zen mode keeps the panes alone: a panel that is open stays open and has no room until Zen ends (`zen.rs`).
        if self.zen_on() {
            return (0.0, 0.0);
        }
        let avail = window_width - self.list_edges(window_width).list();
        let wanted = |side: Side, open: bool, made, begins| open.then(|| wanted_width(made, begins, avail, side));
        let margins = self.margins(window_width);
        // A list of tabs on the screen holds the sessions itself (its group `Earlier`, opened in place), so no panel stands beside the panes for them.
        let panel = self.files.sessions.open && !self.sessions_in_list(window_width);
        fit_docks_for(
            avail,
            margins,
            wanted(Side::Left, panel, self.files.sessions.width, SESSIONS_WIDTH),
            wanted(Side::Right, self.files.open, self.files.width, FILES_WIDTH),
            self.panes_least(window_width, avail, margins),
        )
    }

    /// What the panes are left between the panels in this window (`Least`): `PANES_LEAST`, and in a window in one row, where the first pane's head wears the corner (the
    /// room of the window's buttons and the first two buttons), what that head needs to keep its tile and its `...` and close buttons inside its card
    /// (`one_row::corner_head_least`) for as long as the panel of the sessions is not drawn at its left. Nothing is asked while no panel is open.
    pub(super) fn panes_least(&self, window_width: f32, avail: f32, margins: Margins) -> Least {
        let mut least = Least::PLAIN;
        if (self.files.open || self.files.sessions.open) && self.one_row(window_width) {
            least.at_the_corner = self.first_card_least(window_width, (avail - margins.across()).max(0.0));
        }
        least
    }

    /// The least that the panes are left, for the first card of this tab to be as wide as the head at the corner needs. The first card's width is a function of the room the
    /// panes are given (the layout divides it by ratios) and does not shrink as that grows, so the least is found by halving between `PANES_LEAST` and the `room` there is;
    /// `PANES_LEAST` where the card has it already, and where not even all the room gives it (a tab split into more than the room can hold is the layout's to mend, not the panels').
    fn first_card_least(&self, window_width: f32, room: f32) -> f32 {
        let Some(tab) = self.tabs.get(self.active) else { return PANES_LEAST };
        let head = crate::design::pane_head();
        // Full screen is the row with no buttons of the window's; a row whose buttons come only as a pill (`hover`) is not that: its head keeps the pill's room (fix390).
        let (fullscreen, hover) = self.sidebar.one_row.frame.borrow().as_ref().map_or((false, false), |row| (!row.lights && !row.hover, row.hover));
        let pad = self.corner_pad(fullscreen, hover, head.left, self.margins(window_width).left, super::one_row::PANE_EDGE);
        let need = super::one_row::corner_head_least(pad, self.corner_button_count());
        let first = |width: f32| first_card_width(&tab.root.layout_zoomed(Rect::new(0.0, 0.0, width, 1000.0), GAP, tab.zoomed));
        if first(PANES_LEAST) >= need || first(room) < need {
            return PANES_LEAST;
        }
        // Halved until the two ends are next to each other as numbers: the layout rounds a card to whole points, so the card steps up at an exact room (an odd width halved), and a room that
        // is exactly that must not be read as short by a fraction of a point, which would take Files away at a width where its least still leaves the head what it needs.
        let (mut short, mut enough) = (PANES_LEAST, room);
        for _ in 0..48 {
            let middle = (short + enough) / 2.0;
            if middle <= short || middle >= enough {
                break;
            }
            if first(middle) >= need {
                enough = middle;
            } else {
                short = middle;
            }
        }
        enough
    }

    /// What the two panels were in the last frame, as text for a scripted run: each as wide as it was drawn, or that it
    /// is shut, or that it is open and has no room; the sessions as the group `Earlier` of the list of tabs, when that is where they are.
    pub(super) fn describe_panels(&self) -> String {
        let (sessions, files) = self.files.drawn.get();
        let say = |open: bool, drawn: f32| match (open, drawn > 0.0) {
            (false, _) => "closed".to_string(),
            (true, false) => "no room".to_string(),
            (true, true) => format!("{drawn:.0} wide"),
        };
        let sessions = if self.files.sessions.open && self.files.card.in_list.get() { "in the list".to_string() } else { say(self.files.sessions.open, sessions) };
        // With the list at the right the files and the changes stand at the LEFT of the panes (`tabs_side::FilesAt`): the line says so after the width, so that a script reads the edge from it.
        let at = if files > 0.0 && self.files.at.get().left() { " at the left" } else { "" };
        // The panel that fills the window says so after its width (`files_fill.rs`), so that a script reads it.
        let filling = if self.files.open && files > 0.0 && self.files.fills { " filling" } else { "" };
        format!("panels: sessions {sessions} | files {}{at}{filling}\n{}", say(self.files.open, files), self.describe_place())
    }

    /// Looked at in each frame, with where the panel of files and changes stands (its left side and the edge of the panes, none where it is not drawn): when it has crossed to the other
    /// edge since the frame before, because the list's side was flipped, or the list was put away in a window of a Mac and brought back, it glides over from where it stood for as long as the
    /// panes' own slide takes, where motion is wanted (`widgets::moves`, which is false for reduced motion and in scripted runs: the panel is then at its place at once). The panes and
    /// the room round it are laid out where they end from the first frame, as `follow_sidebar` does, so that no terminal is made another size more than once.
    pub(super) fn follow_files_edge(&mut self, stands: Option<(f32, tabs_side::FilesAt)>, cx: &mut Context<Self>) {
        let before = std::mem::replace(&mut self.files.stood, stands);
        let (Some((from, was)), Some((_, now))) = (before, stands) else {
            return;
        };
        if was == now || !widgets::moves() {
            return;
        }
        self.files.crossings += 1;
        self.files.crossing = Some(Crossing { from, serial: self.files.crossings, since: widgets::now() });
        self.files.crossing_end = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(widgets::MOTION + Duration::from_millis(40)).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        }));
    }

    /// The panel that is crossing to the other edge of the panes now: none once the time of the glide is over, or where motion is not wanted.
    pub(super) fn crossing_now(&self) -> Option<Crossing> {
        self.files.crossing.filter(|crossing| widgets::moves() && widgets::now().saturating_duration_since(crossing.since) < widgets::MOTION)
    }

    /// Whether either panel is open: the project of the pane in front is followed while one is.
    pub(super) fn card_shown(&self) -> bool {
        self.files.open || self.files.sessions.open
    }

    /// Whether the sessions stand in the list of tabs, as the body of its group `Earlier`, and no panel beside the panes shows them: the list is the chrome's column
    /// that is on the screen (`chrome_buttons::Column::Shown`). A strip, a list that is put away or hides itself and a window too narrow for the list have the panel.
    pub(super) fn sessions_in_list(&self, window_width: f32) -> bool {
        self.door_column(window_width) == crate::chrome_buttons::Column::Shown
    }

    /// Whether a panel is open and is drawn, in the window as it is now: the sessions are drawn too where they are the body of the list's group.
    pub(super) fn dock_drawn(&self, side: Side, window: &Window) -> bool {
        let width = f32::from(crate::scale::viewport(window).width);
        let (sessions, files) = self.docks(width);
        match side {
            Side::Left => sessions > 0.0 || (self.files.sessions.open && self.sessions_in_list(width)),
            Side::Right => files > 0.0,
        }
    }

    /// The keyboard does not stay in a panel that is not drawn. A stop of the Tab key inside the panel (the Files tree, the list of changes,
    /// the rows of the sessions) is a handle that lives only while its element is drawn, and a key pressed while the keyboard is on a handle
    /// that is not in the frame is heard by nothing at all, shortcuts included. `Cmd-B` on the tree, the button, the palette, and a window
    /// made too narrow for the panel (`fit_docks`) all take the panel out of the frame under the keyboard: the pane in front has it back.
    /// The stops of the chrome that is no panel's (the tabs, the heads of the panes, the file or the change that is looked at) are not asked.
    /// Called with every frame.
    pub(super) fn panels_keep_keyboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (left, right) = (self.dock_drawn(Side::Left, window), self.dock_drawn(Side::Right, window));
        if left && right {
            return;
        }
        let lost = self.files.card.stops.borrow().iter().any(|(name, stop)| {
            let drawn = match panel_of_stop(name) {
                Some(Side::Left) => left,
                Some(Side::Right) => right,
                None => true,
            };
            !drawn && stop.contains_focused(window, cx)
        });
        if lost {
            self.focus_current(window, cx);
        }
    }

    /// A panel was just opened and is not drawn: there is no room for it. The person is told, as nothing else shows it.
    pub(super) fn say_if_no_room(&mut self, side: Side, window: &Window, cx: &mut Context<Self>) {
        if self.dock_drawn(side, window) {
            return;
        }
        let name = match side {
            Side::Left => "sessions",
            Side::Right => "files",
        };
        self.say_here(format!("No room for the {name} in a window this narrow: make it wider"), true, cx);
    }

    /// Something that the panels looked after is left when neither is open.
    fn docks_closed(&mut self) {
        if !self.card_shown() {
            self.files.watch = None;
        }
    }

    /// Shows the files and the changes of the project at the right of the panes, or puts them away.
    pub fn toggle_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.board_gives_way(window, cx);
        self.board_gives_way(window, cx);
        self.files.open = !self.files.open;
        if self.files.open {
            self.say_if_no_room(Side::Right, window, cx);
        } else {
            // Nothing is listened to where nothing is looked at.
            self.files.live = Live::default();
            self.files_menu = None;
            // A file read beside its Thread stays when it is still beside without the panel (the panel is what made the panes narrow);
            // a file that would cover the panes goes with it, as it always did.
            if self.file_fits_beside(window) {
                self.put_away_but_the_file();
            } else {
                self.files.card.put_away();
            }
            // The keyboard does not stay in a place that is not there.
            if self.files.search.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window)) {
                self.focus_current(window, cx);
            }
            if self.browser_has_keyboard(window) || self.browser_address_has_keyboard(window, cx) {
                self.focus_current(window, cx);
            }
            self.docks_closed();
        }
        self.touch(cx);
        cx.notify();
    }

    /// Shows the sessions of the project as a panel at the left of the panes, or puts them away. The panel at the right is not touched.
    pub fn toggle_sessions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.board_gives_way(window, cx);
        self.board_gives_way(window, cx);
        if self.files.sessions.open {
            self.files.sessions.open = false;
            self.docks_closed();
            self.touch(cx);
            cx.notify();
        } else {
            self.card_open(card::View::Sessions, window, cx);
        }
    }

    /// Whether the pane the keyboard is in runs an agent: what a file is
    /// named to is told by it.
    pub(super) fn focused_runs_agent(&self, cx: &gpui_kit::App) -> bool {
        let Some(pane) = self.focused_pane() else {
            return false;
        };
        let terminal = pane.terminal.read(cx);
        terminal.exited.is_none()
            && !terminal.lost
            && (pane.shows_chat()
                || terminal.chat().is_some()
                || terminal.status.is_some()
                || terminal.process.as_deref().is_some_and(|process| self.is_agent(process)))
    }

    /// Keeps the files on the project of the pane the keyboard is in, as that
    /// pane moves from folder to folder or another pane is in front, and has
    /// them read again now and then. Called with every frame; it does
    /// something only when something is different.
    pub(super) fn follow_files(&mut self, cx: &mut Context<Self>) {
        // The width and the page of the panel are the Tab in front's: before anything is laid out by them (`panel_memory`).
        self.follow_panel_memory();
        self.follow_files_tree(cx);
        self.follow_page(cx);
        self.follow_live(cx);
        self.sync_files_list(cx);
        self.browser_follow(cx);
        if self.card_shown() {
            self.card_follow(cx);
        } else {
            // The file that is read over the panes is the file as it is now, with the panels shut too.
            self.preview_follow(false, cx);
        }
        // The list of the tabs ends with the project's earlier sessions, which it reads for itself while the panel that shows them all is shut.
        self.earlier_follow(cx);
    }

    /// The project root whose sessions the left panel shows: for a local pane in a copy, the main project root.
    pub(super) fn sessions_root(&self) -> Option<PathBuf> {
        let tree_root = self.files.tree.as_ref()?.root();
        if self.machine.is_some() {
            return Some(tree_root.to_path_buf());
        }
        if let Some(found) = self.focused_pane().and_then(|pane| pane.project.as_ref()) {
            return Some(found.root.clone());
        }
        let home = crate::procinfo::home();
        Some(projects::main_project_of(tree_root, home.as_deref()))
    }

    /// Keeps the tree of the project on the folder of the pane in front, for as long as either panel is open: the sessions
    /// are of the project it is in as much as the files are.
    fn follow_files_tree(&mut self, cx: &mut Context<Self>) {
        if !self.card_shown() {
            return;
        }
        if self.files.watch.is_none() {
            self.files.watch = Some(cx.spawn(async move |this, cx| {
                let mut wait = FILES_EVERY;
                let mut looked = None::<Instant>;
                loop {
                    cx.background_executor().timer(wait).await;
                    let Ok((shown, next)) = this.update(cx, |this, cx| {
                        let (listening, waiting) = (this.files.live.listening(), this.files_waiting());
                        if tick_due(looked.map(|at| at.elapsed()), listening, waiting) {
                            looked = Some(Instant::now());
                            this.files_tick(cx);
                        }
                        (this.card_shown(), nap(this.files.live.listening(), this.files_waiting()))
                    }) else {
                        break;
                    };
                    if !shown {
                        break;
                    }
                    wait = next;
                }
            }));
        }
        // What a machine over there has is asked of it.
        if self.machine.is_some() {
            self.follow_files_far(cx);
            return;
        }
        let cwd = self.current_directory(cx);
        if cwd == self.files.following {
            return;
        }
        self.files.following = cwd.clone();
        let Some(cwd) = cwd else {
            self.files.tree = None;
            return;
        };
        let root = if self.machine.is_some() {
            files::root_of(&cwd)
        } else {
            projects::files_root_of(&cwd, self.projects.recents.list(), crate::procinfo::home().as_deref())
        };
        let shown_cwd = if cwd.starts_with(&root) {
            cwd
        } else {
            crate::os_fs::canonical(&cwd).unwrap_or(cwd)
        };
        let mut another = false;
        match self.files.tree.as_mut() {
            Some(tree) if tree.root() == root => tree.reveal(&shown_cwd),
            _ => {
                // What git leaves out is listed or not as the key `show_ignored_files` says (`show_ignored_changed` tells a tree that is already made).
                let mut tree = files::Tree::new_with(root, self.config.show_ignored_files);
                tree.reveal(&shown_cwd);
                self.files.tree = Some(tree);
                // The root row that was folded was another folder's: the tree of this one is open.
                self.files.card.tree_folded = false;
                another = true;
            }
        }
        // What was typed to find a file is looked for in this project now.
        if another {
            self.files.index = None;
            self.files.reading = None;
            self.files.refreshing_local = None;
            self.files.listing_tasks.clear();
            self.search_changed(cx);
            self.files.changes_at = None;
            self.files.changed_only = false;
            self.ask_changes(cx);
        }
        // Where the pane is should be in view.
        if let Some(line) = self.files.tree.as_ref().and_then(|tree| tree.line_of(&shown_cwd)) {
            self.scroll_files_to(line, cx);
        }
    }

    /// The tree of the library the rows of the files are drawn by, made the first time it is wanted. When one of
    /// its folders is opened or shut (by a click, or by the keys) the files are told, and open or shut it.
    fn files_list(&mut self, cx: &mut Context<Self>) -> Entity<TreeState> {
        if let Some(list) = &self.files.list {
            return list.clone();
        }
        let list = cx.new(|cx| TreeState::new(cx));
        cx.subscribe(&list, |this, _, event: &TreeEvent, cx| this.files_list_event(event, cx)).detach();
        self.files.list = Some(list.clone());
        list
    }

    /// A folder was opened or shut in the tree of the library: the files are told, which read what is in it, here
    /// or over there, and the rows are made again from them.
    fn files_list_event(&mut self, event: &TreeEvent, cx: &mut Context<Self>) {
        let (id, open) = match event {
            TreeEvent::Expanded(id) => (id, true),
            TreeEvent::Collapsed(id) => (id, false),
        };
        if !files_list::is_path(id) {
            return;
        }
        let path = PathBuf::from(id.as_ref());
        let needs_local_list = self
            .files
            .tree
            .as_mut()
            .is_some_and(|tree| tree.is_open(&path) != open && tree.toggle_deferred(&path));
        if needs_local_list {
            self.list_dir_in_background(path, cx);
        }
        // What is over there is asked for now, and the folder says so until it has come.
        self.read_far(cx);
        self.sync_files_list(cx);
        cx.notify();
    }

    /// Lists one newly opened local folder on the background executor and fills it into the tree when ready.
    pub(super) fn list_dir_in_background(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        let Some((root, show_ignored)) = self.files.tree.as_ref().map(|tree| (tree.root().to_path_buf(), tree.show_ignored())) else {
            return;
        };
        self.files.listing_tasks.push(cx.spawn(async move |this, cx| {
            let dir_to_list = dir.clone();
            let listing = cx.background_executor().spawn(async move { crate::disk::list_with(&dir_to_list, show_ignored) }).await;
            let _ = this.update(cx, |this, cx| {
                let Some(tree) = this.files.tree.as_mut() else { return };
                if tree.root() != root {
                    return;
                }
                if tree.fill(&dir, listing) {
                    this.sync_files_list(cx);
                    cx.notify();
                }
            });
        }));
    }

    /// Refreshes the open folders and branch of a local project on the background executor.
    pub(super) fn refresh_local_in_background(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some() || self.files.refreshing_local.is_some() {
            return;
        }
        let Some(tree) = self.files.tree.as_ref() else {
            return;
        };
        let root = tree.root().to_path_buf();
        let dirs = tree.wanted();
        let show_ignored = tree.show_ignored();
        self.files.refreshing_local = Some(cx.spawn(async move |this, cx| {
            let root_for_work = root.clone();
            let (branch, listed, removed) = cx
                .background_executor()
                .spawn(async move {
                    let branch = files::branch_of(&root_for_work);
                    let mut listed = Vec::with_capacity(dirs.len());
                    let mut removed = Vec::new();
                    for dir in dirs {
                        if dir.is_dir() {
                            let listing = crate::disk::list_with(&dir, show_ignored);
                            listed.push((dir, listing));
                        } else {
                            removed.push(dir);
                        }
                    }
                    (branch, listed, removed)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.files.refreshing_local = None;
                let Some(tree) = this.files.tree.as_mut() else { return };
                if tree.root() != root {
                    return;
                }
                let mut changed = tree.set_branch(branch);
                for (dir, listing) in listed {
                    changed |= tree.fill(&dir, listing);
                }
                changed |= tree.retain_existing_open_dirs(&removed);
                if changed {
                    this.sync_files_list(cx);
                    cx.notify();
                }
            });
        }));
    }

    /// The key `show_ignored_files` was changed while the window is open: the tree of the Files panel lists what git leaves out, or stops, and the
    /// folders that are open are read again now with the choice. A reading that was under way had the old choice, and is let go.
    pub(super) fn show_ignored_changed(&mut self, cx: &mut Context<Self>) {
        let show = self.config.show_ignored_files;
        let Some(tree) = self.files.tree.as_mut() else {
            return;
        };
        if !tree.set_show_ignored(show) {
            return;
        }
        self.files.refreshing_local = None;
        self.files.listing_tasks.clear();
        self.refresh_local_in_background(cx);
        cx.notify();
    }

    /// Has the tree of the library show the rows of the files as they are now, when they are not as they were:
    /// the row that is picked is the folder of the pane, and stays where a click put it until that moves.
    pub(super) fn sync_files_list(&mut self, cx: &mut Context<Self>) {
        if !self.files.open || self.files.card.view != card::View::Files {
            return;
        }
        let Some(tree) = self.files.tree.as_ref() else {
            return;
        };
        let only = self.files.changed_only && tree.changed() > 0;
        let here = self.files.following.clone();
        let rev_key = (tree.root().to_path_buf(), tree.revision(), here.clone(), only);
        if self.files.list.is_some() && self.files.list_revision.as_ref() == Some(&rev_key) {
            return;
        }
        let rows = if only { tree.changed_rows() } else { tree.rows() };
        let signature = files_list::signature(tree, &rows, here.as_deref(), only);
        self.files.list_revision = Some(rev_key);
        if self.files.list.is_some() && signature == self.files.list_made {
            return;
        }
        self.files.list_rebuilds.set(self.files.list_rebuilds.get() + 1);
        let items = files_list::items(&rows, tree.root());
        *self.files.looks.borrow_mut() = files_list::looks(tree, &rows);
        self.files.list_rows = rows.len();
        self.files.list_made = signature;
        let moved = here != self.files.list_here;
        let here_id = here.as_ref().map(|path| SharedString::from(path.to_string_lossy().into_owned()));
        self.files.list_here = here;
        let list = self.files_list(cx);
        list.update(cx, |list, cx| {
            let kept = list.selected_item().map(|item| item.id.clone());
            list.set_items(items, cx);
            let picked = if moved { here_id.clone().or(kept) } else { kept.or(here_id.clone()) };
            if let Some(id) = picked {
                list.set_selected_item(Some(&TreeItem::new(id, "")), cx);
            }
        });
    }

    /// Takes the tree of the files to a row, the least that shows it.
    pub(super) fn scroll_files_to(&mut self, line: usize, cx: &mut Context<Self>) {
        let list = self.files_list(cx);
        list.update(cx, |list, _| list.scroll_to_item(line, ScrollStrategy::Nearest));
    }

    /// What is done every little while for the files that are shown: the open
    /// folders are read again, here or over there.
    fn files_tick(&mut self, cx: &mut Context<Self>) {
        self.card_follow(cx);
        if self.machine.is_some() {
            // What could not be asked is asked again, a little later.
            if self.files.trouble.is_some() && self.files.finding.is_none() {
                self.files.following = None;
                cx.notify();
            }
            self.read_far(cx);
            self.ask_changes(cx);
            return;
        }
        self.refresh_local_in_background(cx);
        self.ask_changes(cx);
    }

    /// The button of a trouble in reaching the other computer: ask again now, not at the next tick.
    pub(super) fn files_again(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some() && self.files.finding.is_none() {
            self.files.following = None;
            self.files.card.ship.failed_at = None;
            self.files.card.ship.stale = true;
            self.read_far(cx);
            self.ask_changes_now(cx);
            self.card_follow(cx);
            cx.notify();
        }
    }

    /// Whether something that was asked of another computer has not come yet.
    fn files_waiting(&self) -> bool {
        self.machine.is_some()
            && (self.files.finding.is_some()
                || self.files.reading_far.is_some()
                || self.files.changing.is_some()
                || self.files.card.ship.reading.is_some()
                || self.files.card.ship.work.is_some()
                || self.files.tree.as_ref().is_some_and(|tree| tree.is_waiting()))
    }

    // ---- as they change ----------------------------------------------------

    /// Has the folder of the project that is shown listened to while a panel is open, and lets go of it when both are
    /// put away or the project is another: one at a time. Called with every frame; it does something only when
    /// the project is different. A project on another computer is not heard from here (it is asked of, on the timer
    /// and when its agent speaks), nor is a folder that is no clone, or one that the system will not be listened to
    /// in: they are looked at on the timer, as they were. Under `test` the OS watcher thread is not started (`cursio-watch`
    /// would wake GPUI's single-threaded test scheduler from another thread).
    fn follow_live(&mut self, cx: &mut Context<Self>) {
        #[cfg(test)]
        let wanted: Option<&Path> = None;
        #[cfg(not(test))]
        let wanted = if self.files.open && self.machine.is_none() { self.files.tree.as_ref().map(|tree| tree.root()) } else { None };
        if self.files.live.tried.as_deref() == wanted {
            return;
        }
        let wanted = wanted.map(Path::to_path_buf);
        self.files.live.heard = None;
        self.files.live.tried = wanted.clone();
        let Some(root) = wanted else { return };
        match watch::start(&root) {
            Ok((watch, mut woken)) => {
                let task = cx.spawn(async move |this, cx| {
                    use futures::StreamExt as _;
                    while woken.next().await.is_some() {
                        if this.update(cx, |this, cx| this.card_woken(cx)).is_err() {
                            break;
                        }
                    }
                });
                self.files.live.heard = Some(Heard { _watch: watch, _task: task });
            }
            Err(why) => log::info!("the files of {} are not listened to: {why}", root.display()),
        }
    }

    /// How long a thing that is looked at again by itself is believed, when it is looked at because of a wake as well:
    /// what the timer would do, as often, until the folder is listened to, and then only as a net.
    pub(super) fn safety_net(&self, polled: Duration) -> Duration {
        if self.files.live.listening() { FILES_SLOW } else { polled }
    }

    /// Something changed in the project, as the folder was heard to, or as an agent in it said: what the panels show
    /// of it is looked at again now, and not when the timer comes round. The folders that are open are read, and git is
    /// asked what has changed; when it has said, the change that is looked at and the counts of the list follow it
    /// (see `changes_came`).
    pub(super) fn card_woken(&mut self, cx: &mut Context<Self>) {
        if !self.files.open {
            return;
        }
        self.files.card.woke();
        if self.machine.is_some() {
            self.read_far(cx);
        } else {
            self.refresh_local_in_background(cx);
        }
        self.ask_changes_now(cx);
    }

    /// An agent said how it is, or began or ended a conversation, in a pane: when it is in the project that is shown
    /// it may have written to it, and where the files are not heard (a computer over ssh) that is all there is to
    /// tell. The first word wakes the panels at once, and a burst of them is a wake a second.
    pub(super) fn nudge_card(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        if !self.files.open {
            return;
        }
        let Some(root) = self.files.tree.as_ref().map(|tree| tree.root()) else { return };
        let in_front = self.tabs.get(self.active).is_some_and(|tab| tab.focused == pane);
        let in_project = self.panes.get(&pane).is_some_and(|held| super::tasks::pane_in(held.terminal.read(cx).cwd.as_deref(), root));
        if !in_front && !in_project {
            return;
        }
        self.files.live.nudge.event(Instant::now());
        self.nudge_due(cx);
    }

    /// Wakes the panels when what agents said has waited long enough, and has the next wake that is due made when the
    /// time comes.
    fn nudge_due(&mut self, cx: &mut Context<Self>) {
        if self.files.live.nudge.take(Instant::now()) {
            self.card_woken(cx);
        }
        if self.files.live.nudging.is_some() {
            return;
        }
        let Some(due) = self.files.live.nudge.due() else { return };
        self.files.live.nudging = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(due.saturating_duration_since(Instant::now())).await;
            let _ = this.update(cx, |this, cx| {
                this.files.live.nudging = None;
                this.nudge_due(cx);
            });
        }));
    }

    /// The files of a machine over there: the project of the folder of the
    /// pane in front is asked of it, and the folders that are open are read
    /// there, out of the way of the window.
    fn follow_files_far(&mut self, cx: &mut Context<Self>) {
        let Some(far) = self.far.clone() else {
            let said = "This computer is not in the config any more.".to_string();
            if self.files.trouble.as_ref() != Some(&said) {
                self.files.trouble = Some(said);
            }
            return;
        };
        let cwd = self.front_folder(cx);
        if cwd == self.files.following {
            return;
        }
        self.files.following = cwd.clone();
        let Some(cwd) = cwd else {
            self.files.tree = None;
            return;
        };
        // Still in the project that is shown: the tree is only taken to the folder.
        if let Some(tree) = self.files.tree.as_mut()
            && cwd.starts_with(tree.root())
        {
            tree.reveal(&cwd);
            let line = tree.line_of(&cwd);
            if let Some(line) = line {
                self.scroll_files_to(line, cx);
            }
            self.read_far(cx);
            return;
        }
        if self.files.finding.is_some() {
            // What is being asked is for another folder: it is asked again when it is back.
            self.files.following = None;
            return;
        }
        let asked = cwd.clone();
        self.files.finding = Some(cx.spawn(async move |this, cx| {
            let dir = far::text_of(&asked);
            let told = cx.background_executor().spawn(async move { far.ask(Question::Root { dir }) }).await;
            let _ = this.update(cx, |this, cx| {
                this.files.finding = None;
                this.far_found(&asked, told, cx);
            });
        }));
    }

    /// The other computer said which project a folder is in.
    fn far_found(&mut self, asked: &Path, told: Result<far::Told, String>, cx: &mut Context<Self>) {
        // The pane moved on while it was being asked.
        if self.files.following.as_deref() != Some(asked) {
            self.files.following = None;
            cx.notify();
            return;
        }
        let told = match told {
            Ok(told) => told,
            Err(why) => {
                // Asked again after a while, by the look at the files every little while.
                self.files.trouble = Some(why);
                cx.notify();
                return;
            }
        };
        self.files.trouble = None;
        if let Some(home) = told.home.as_deref() {
            self.projects.far_home = Some(PathBuf::from(home));
        }
        let Some(root) = told.root.as_deref().map(PathBuf::from) else {
            return;
        };
        let mut another = false;
        match self.files.tree.as_mut() {
            Some(tree) if tree.root() == root => tree.reveal(asked),
            _ => {
                let mut tree = files::Tree::far(root);
                tree.set_branch(told.branch.clone());
                tree.reveal(asked);
                self.files.tree = Some(tree);
                self.files.card.tree_folded = false;
                another = true;
            }
        }
        if another {
            self.files.index = None;
            self.files.reading = None;
            self.search_changed(cx);
            self.files.changes_at = None;
            self.files.changed_only = false;
            self.ask_changes(cx);
            if self.card_shown() {
                self.card_follow(cx);
            }
        }
        self.read_far(cx);
        cx.notify();
    }

    /// Asks the other computer what the folders that are open have, and the
    /// branch, all at once. What is asked is not asked again while it is on its way.
    fn read_far(&mut self, cx: &mut Context<Self>) {
        let Some(far) = self.far.clone() else { return };
        let Some(tree) = self.files.tree.as_ref() else { return };
        if self.files.reading_far.is_some() {
            return;
        }
        let root = tree.root().to_path_buf();
        let dirs = tree.wanted();
        let mut questions: Vec<Question> = dirs.iter().map(|dir| Question::List { dir: far::text_of(dir) }).collect();
        questions.push(Question::Branch { root: far::text_of(&root) });
        self.files.reading_far = Some(cx.spawn(async move |this, cx| {
            let answers = cx.background_executor().spawn(async move { far.ask_all(questions) }).await;
            let _ = this.update(cx, |this, cx| {
                this.files.reading_far = None;
                this.far_read(&root, &dirs, answers, cx);
            });
        }));
    }

    /// The other computer said what the folders have.
    fn far_read(&mut self, root: &Path, dirs: &[PathBuf], answers: Vec<Result<far::Told, String>>, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_mut() else { return };
        // Another project is shown now.
        if tree.root() != root {
            return;
        }
        let mut changed = false;
        let mut trouble = None;
        for (dir, answer) in dirs.iter().zip(&answers) {
            match answer {
                Ok(told) => changed |= tree.fill(dir, told.listing(dir)),
                Err(why) => trouble = Some(why.clone()),
            }
        }
        if let Some(Ok(told)) = answers.get(dirs.len()) {
            changed |= tree.set_branch(told.branch.clone());
        }
        if self.files.trouble != trouble {
            self.files.trouble = trouble;
            changed = true;
        }
        if changed {
            cx.notify();
        }
    }

    /// The edge of a panel is being taken along: the one at the left is as wide as it is from the sidebar (or the window's
    /// edge) to the pointer, the one at the right as it is from the pointer to the window's right edge, and the files and the changes where they stand at the left of the
    /// panes (the list is at the right) as they are from where they begin to the pointer. Letting go ends it.
    pub(super) fn drag_docks(&mut self, event: &MouseMoveEvent, window_width: f32, cx: &mut Context<Self>) {
        let side = if self.files.sessions.resizing {
            Side::Left
        } else if self.files.resizing {
            Side::Right
        } else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            self.files.sessions.resizing = false;
            self.files.resizing = false;
            self.touch(cx);
            cx.notify();
            return;
        }
        // The sidebar, when there is one, is what the panel beside it is measured from: at the left, the sessions' panel is measured from its edge, and at
        // the right (`tabs_side`) the files' panel is, so the list stands between the panel and the window's edge.
        let edges = self.list_edges(window_width);
        let avail = window_width - edges.list();
        let (sessions, files) = self.docks(window_width);
        let margins = self.margins(window_width);
        let least = self.panes_least(window_width, avail, margins);
        let pointer = crate::scale::design(f32::from(event.position.x));
        match side {
            Side::Left => self.files.sessions.width = Some(dragged_width_with(pointer - edges.left - margins.left, avail, margins, files, Side::Left, least)),
            // The pointer is the panel's left side where it stands at the right, and its right side where it stands at the left of the panes (the list is at the right, `tabs_side::files_width_at`).
            Side::Right => {
                let wanted = tabs_side::files_width_at(self.files_edge(window_width), pointer, window_width, edges, margins, sessions);
                self.files.width = Some(dragged_width_with(wanted, avail, margins, sessions, Side::Right, least))
            }
        }
        cx.notify();
    }

    /// A click on a line of the files: a folder opens or closes, a file that has changed shows what changed in it, and any other
    /// is read over the panes (the name of a file is put on the line of the pane from the menu of the file, and from there).
    pub(super) fn file_clicked(&mut self, path: &Path, dir: bool, window: &mut Window, cx: &mut Context<Self>) {
        if dir {
            let needs_local_list = self.files.tree.as_mut().is_some_and(|tree| tree.toggle_deferred(path));
            if needs_local_list {
                self.list_dir_in_background(path.to_path_buf(), cx);
            }
            // What is over there is asked for now, and the folder says so until it has come.
            self.read_far(cx);
            self.sync_files_list(cx);
            cx.notify();
            return;
        }
        let changed = self.files.tree.as_ref().and_then(|tree| {
            let mark = tree.mark_of(path)?;
            let rel = crate::os_fs::git_name(path.strip_prefix(tree.root()).ok()?);
            Some(crate::disk::Change { path: rel, mark })
        });
        match changed {
            Some(change) => self.card_peek(change, None, window, cx),
            None => self.preview_open(path, window, cx),
        }
    }

    /// Puts the name of a file or a folder on the line of the pane the
    /// keyboard is in, and the keyboard back there: with an `@` for an agent,
    /// and as a shell is told one for a shell. A pane that shows a conversation
    /// takes it in the field that is written in, not on the screen behind it.
    pub(super) fn mention_path(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let base = self.current_directory(cx).unwrap_or_default();
        let text = files::mention(path, &base, self.focused_runs_agent(cx));
        let chat = self.focused_pane().filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone());
        if let Some(chat) = chat {
            chat.update(cx, |chat, cx| chat.add_text(&format!("{text} "), window, cx));
            self.focus_current(window, cx);
        } else if self.paste_into_focused(&text, cx) {
            self.focus_current(window, cx);
        }
    }

    // ---- finding a file ----------------------------------------------------

    /// Puts the keyboard where a file is looked for by a few letters of its
    /// name, with the files shown for it.
    pub fn find_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // What a machine over there has is looked through there.
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        // The search is drawn among the files only: the panel at the right is opened at them.
        if !self.files.open || self.files.card.view != card::View::Files {
            self.card_open(card::View::Files, window, cx);
        }
        let field = self.files_search(window, cx);
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        field.update(cx, |field, cx| field.select_all(window, cx));
        cx.notify();
    }

    /// The place a file is looked for in, made the first time it is wanted.
    fn files_search(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<Field> {
        if let Some(field) = &self.files.search {
            return field.clone();
        }
        let theme = self.theme;
        let field = cx.new(|cx| Field::new("Find a file", theme, 12.5, window, cx));
        cx.subscribe_in(&field, window, |this, _, _: &FieldEvent, _, cx| this.search_changed(cx)).detach();
        self.files.search = Some(field.clone());
        field
    }

    /// What was typed to find a file.
    pub(super) fn files_query(&self, cx: &gpui_kit::App) -> String {
        self.files.search.as_ref().map(|field| field.read(cx).text().trim().to_string()).unwrap_or_default()
    }

    /// What is typed is different: what goes with it is looked for, in the
    /// files of the project that are read first when they have not been, or
    /// not lately.
    fn search_changed(&mut self, cx: &mut Context<Self>) {
        self.files.pick = 0;
        let query = self.files_query(cx);
        if query.is_empty() {
            self.files.found.clear();
            self.files.found_all = 0;
            cx.notify();
            return;
        }
        let Some(root) = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf()) else {
            return;
        };
        let stale = self
            .files
            .index
            .as_ref()
            .is_none_or(|index| index.root != root || index.partial || index.at.elapsed() > INDEX_FRESH);
        if stale && self.files.reading.is_none() {
            self.read_index(root, cx);
        }
        self.search_now(&query);
        cx.notify();
    }

    /// Reads the files of a project, out of the way of the window.
    fn read_index(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        let far = self.far.clone();
        self.files.reading = Some(cx.spawn(async move |this, cx| {
            let listed = {
                let root = root.clone();
                cx.background_executor()
                    .spawn(async move {
                        match far {
                            Some(far) => {
                                far.ask(Question::Index { root: far::text_of(&root) }).map(|told| told.files).unwrap_or_default()
                            }
                            None => files::index(&root),
                        }
                    })
                    .await
            };
            let _ = this.update(cx, |this, cx| {
                this.files.reading = None;
                this.files.index = Some(FilesIndex { root, files: Arc::new(listed), at: Instant::now(), partial: false });
                let query = this.files_query(cx);
                this.search_now(&query);
                cx.notify();
            });
        }));
    }

    /// Looks, in the files that were read, for what goes with the query. Before the files of the project have been read, or
    /// have come from another computer, what the folders that the tree has read hold is looked through instead, so that what
    /// is typed is answered at once (the panel says that the rest is on its way).
    fn search_now(&mut self, query: &str) {
        let Some(root) = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf()) else {
            return;
        };
        if self.files.index.as_ref().is_none_or(|index| index.root != root || index.partial) {
            let known = self.files.tree.as_ref().map(|tree| tree.known_files()).unwrap_or_default();
            self.files.index = Some(FilesIndex { root, files: Arc::new(known), at: Instant::now(), partial: true });
        }
        let (found, all) = match &self.files.index {
            Some(index) => files::find_counted(&index.files, query, FOUND_MOST),
            None => (Vec::new(), 0),
        };
        self.files.found = found;
        self.files.found_all = all;
        self.files.pick = self.files.pick.min(self.files.found.len().saturating_sub(1));
    }

    /// The file the keys are on among those found.
    fn picked_file(&self) -> Option<PathBuf> {
        let index = self.files.index.as_ref()?;
        let at = *self.files.found.get(self.files.pick)?;
        Some(index.root.join(index.files.get(at)?))
    }

    /// What was typed is taken back, and the keyboard goes back to the pane.
    pub(super) fn end_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(field) = self.files.search.clone() {
            field.update(cx, |field, cx| field.clear(window, cx));
        }
        self.focus_current(window, cx);
        cx.notify();
    }

    /// A key in the place where a file is looked for that is not for the
    /// text: Enter names the file that is picked, Esc gives the keyboard
    /// back, and the arrows pick another.
    pub(super) fn search_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => self.end_search(window, cx),
            "enter" => match self.picked_file() {
                Some(path) => {
                    self.mention_path(&path, window, cx);
                    if let Some(field) = self.files.search.clone() {
                        field.update(cx, |field, cx| field.clear(window, cx));
                    }
                }
                None => return,
            },
            "down" | "up" => {
                let last = self.files.found.len().saturating_sub(1);
                self.files.pick = if event.keystroke.key == "down" {
                    (self.files.pick + 1).min(last)
                } else {
                    self.files.pick.saturating_sub(1)
                };
                self.files.results.scroll_to_item(self.files.pick);
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// A file that was found is clicked: it is read over the panes (Enter names it on the line of the pane).
    pub(super) fn found_clicked(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        self.file_clicked(path, false, window, cx);
        if let Some(field) = self.files.search.clone() {
            field.update(cx, |field, cx| field.clear(window, cx));
        }
    }

    /// Opens the Files panel if it is shut and puts the keyboard on the tree's selected row (or the first row), or in the
    /// search box when a file search is active.
    pub fn focus_files_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.card_open(card::View::Files, window, cx);
        self.follow_files(cx);
        if !self.files_query(cx).is_empty() {
            let field = self.files_search(window, cx);
            let focus = field.read(cx).focus.clone();
            window.focus(&focus, cx);
            cx.notify();
            return;
        }
        if self.files.card.tree_folded && self.files.tree.is_some() {
            // A tree folded into its root row has no row to put the keyboard on: it goes to the root row, which Enter and Space open again.
            let focus = self.card_stop_handle("files-root", cx);
            window.focus(&focus, cx);
        } else if self.files.list_rows > 0 {
            let list = self.files_list(cx);
            let focus = self.card_stop_handle("files-tree", cx);
            list.update(cx, |list, cx| {
                if list.selected_index().is_none() {
                    list.set_selected_index(Some(0), cx);
                }
            });
            window.focus(&focus, cx);
        } else {
            let focus = self.card_stop_handle("files-search", cx);
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    /// A letter typed on the Files tree: the pick goes to the next row whose name begins with it (`files_view::letter_pick`, the rule of the Changes list too). True when it did, and
    /// the key is used up; a letter that no row begins with is left to whoever else may use it.
    fn files_tree_letter(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let Some(list) = self.files.list.clone() else { return false };
        let len = self.files.list_rows;
        if len == 0 {
            return false;
        }
        let current = list.read(cx).selected_index().unwrap_or(0).min(len - 1);
        let name_of = |row: usize| {
            let id = list.read(cx).entry(row)?.item().id.clone();
            files_list::is_path(&id).then(|| Path::new(id.as_ref()).file_name().map(|name| name.to_string_lossy().into_owned())).flatten()
        };
        let Some(next) = files_view::letter_pick(&event.keystroke, current, len, name_of) else { return false };
        list.update(cx, |list, cx| {
            list.set_selected_index(Some(next), cx);
            list.scroll_to_item(next, ScrollStrategy::Nearest);
        });
        cx.stop_propagation();
        cx.notify();
        true
    }

    /// Handles keyboard navigation inside the Files tree: Up/Down/Home/End/PageUp/PageDown walk the rows, a letter goes to the next row that begins with it,
    /// Left/Right fold and unfold a folder (or move to the parent folder), Enter and Space open the file or toggle the folder, and Esc
    /// gives the keyboard back to the pane.
    pub(super) fn files_tree_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // A letter that the key typed, whatever the layout (and with AltGr, which is Control and Alt held together), goes to the next file or folder that begins with it.
        if self.files_tree_letter(event, cx) {
            return;
        }
        if event.keystroke.modifiers.platform || event.keystroke.modifiers.control || event.keystroke.modifiers.alt {
            return;
        }
        let Some(list) = self.files.list.clone() else { return };
        let len = self.files.list_rows;
        if len == 0 {
            if event.keystroke.key == "escape" {
                self.focus_current(window, cx);
                cx.stop_propagation();
                cx.notify();
            }
            return;
        }
        let current = list.read(cx).selected_index().unwrap_or(0).min(len - 1);
        let key = event.keystroke.key.as_str();
        if matches!(key, "up" | "down" | "home" | "end")
            && let Some(next) = controls::walk(key, current, len, event.is_held)
        {
            list.update(cx, |list, cx| {
                list.set_selected_index(Some(next), cx);
                list.scroll_to_item(next, ScrollStrategy::Nearest);
            });
            cx.stop_propagation();
            cx.notify();
            return;
        }
        match key {
            "pageup" | "pagedown" => {
                let step = 10usize;
                let next = if key == "pagedown" {
                    (current + step).min(len - 1)
                } else {
                    current.saturating_sub(step)
                };
                list.update(cx, |list, cx| {
                    list.set_selected_index(Some(next), cx);
                    list.scroll_to_item(next, ScrollStrategy::Nearest);
                });
            }
            "enter" | "space" => {
                let picked = list.read(cx).entry(current).and_then(|entry| {
                    let id = entry.item().id.clone();
                    files_list::is_path(&id).then(|| (PathBuf::from(id.as_ref()), entry.is_folder()))
                });
                if let Some((path, dir)) = picked {
                    if !dir {
                        self.file_anchored(&path);
                    }
                    self.file_clicked(&path, dir, window, cx);
                }
            }
            "left" => {
                let action = list.read(cx).entry(current).and_then(|entry| {
                    let id = entry.item().id.clone();
                    if !files_list::is_path(&id) {
                        return None;
                    }
                    let path = PathBuf::from(id.as_ref());
                    Some((path, entry.is_folder(), entry.is_expanded()))
                });
                if let Some((path, dir, expanded)) = action {
                    if dir && expanded {
                        self.file_clicked(&path, true, window, cx);
                    } else if let Some(parent) = path.parent() {
                        let parent_id = SharedString::from(parent.to_string_lossy().into_owned());
                        list.update(cx, |list, cx| {
                            if let Some(ix) = list.index_of(&parent_id) {
                                list.set_selected_index(Some(ix), cx);
                                list.scroll_to_item(ix, ScrollStrategy::Nearest);
                            }
                        });
                    }
                }
            }
            "right" => {
                let action = list.read(cx).entry(current).and_then(|entry| {
                    let id = entry.item().id.clone();
                    if !files_list::is_path(&id) {
                        return None;
                    }
                    Some((PathBuf::from(id.as_ref()), entry.is_folder(), entry.is_expanded()))
                });
                if let Some((path, dir, expanded)) = action {
                    if dir && !expanded {
                        self.file_clicked(&path, true, window, cx);
                    } else if dir && expanded && current + 1 < len {
                        list.update(cx, |list, cx| {
                            list.set_selected_index(Some(current + 1), cx);
                            list.scroll_to_item(current + 1, ScrollStrategy::Nearest);
                        });
                    }
                }
            }
            "escape" => {
                self.focus_current(window, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the panels, the panes and the gaps between them share in a window that has `avail` of width less its sidebar.
    fn room(avail: f32) -> f32 {
        avail - 2.0 * INSET
    }

    #[test]
    fn the_panes_are_given_what_is_left_and_nothing_that_is_closed_takes_room() {
        // Nothing open: the panes have it all.
        assert_eq!(fit_docks(1320.0, None, None), (0.0, 0.0));
        // One open, or both, in a window that has room for them and the panes: as wide as they were wanted.
        assert_eq!(fit_docks(1320.0, Some(244.0), None), (244.0, 0.0));
        assert_eq!(fit_docks(1320.0, None, Some(300.0)), (0.0, 300.0));
        assert_eq!(fit_docks(1320.0, Some(244.0), Some(300.0)), (244.0, 300.0));
        // The panes are left exactly their least when it is just enough.
        let just = PANES_LEAST + 2.0 * INSET + 2.0 * (244.0 + GAP);
        assert_eq!(fit_docks(just, Some(244.0), Some(244.0)), (244.0, 244.0));
    }

    #[test]
    fn a_window_too_narrow_for_the_panes_puts_the_right_panel_away_first_and_then_the_left() {
        // Both are open and the panes would have less than their least, by less than the right panel can give (it begins 4 points wider
        // than the switch of the Changes needs): the right panel is made narrower, so that the panes have what they need and nothing
        // more is taken from the left.
        let a_little_short = PANES_LEAST + 2.0 * INSET + 2.0 * (244.0 + GAP) - 3.0;
        let (left, right) = fit_docks(a_little_short, Some(244.0), Some(244.0));
        assert_eq!(left, 244.0);
        assert!((right - 241.0).abs() < 0.01, "{right}");
        let panes = room(a_little_short) - (left + GAP) - (right + GAP);
        assert!((panes - PANES_LEAST).abs() < 0.01, "{panes}");
        // Short by more than it can give: the right panel is closed, whole, before the left is touched.
        let short = PANES_LEAST + 2.0 * INSET + 244.0 + GAP + CHANGES_LEAST - 1.0;
        assert_eq!(fit_docks(short, Some(244.0), Some(244.0)), (244.0, 0.0));
        // The left gives way next: narrower as far as its least, and then it goes as well.
        let tight = PANES_LEAST + 2.0 * INSET + GAP + 200.0;
        assert_eq!(fit_docks(tight, Some(244.0), Some(244.0)), (200.0, 0.0));
        let none = PANES_LEAST + 2.0 * INSET + GAP + FILES_LEAST - 1.0;
        assert_eq!(fit_docks(none, Some(244.0), Some(244.0)), (0.0, 0.0));
        assert_eq!(fit_docks(none, Some(244.0), None), (0.0, 0.0));
        assert_eq!(fit_docks(none, None, Some(244.0)), (0.0, 0.0));
        // A window with no room for the panes at all has no panel; it never goes below nothing.
        assert_eq!(fit_docks(0.0, Some(244.0), Some(244.0)), (0.0, 0.0));
        assert_eq!(fit_docks(f32::EPSILON, Some(FILES_LEAST), Some(FILES_LEAST)), (0.0, 0.0));
    }

    #[test]
    fn the_column_of_the_tabs_stays_in_a_narrow_window_and_the_files_at_the_right_are_what_gives_way() {
        // (the column, the files) as they are drawn in a window this wide with the tabs in the column and the files open.
        let drawn_at = |window: f32| {
            let column = crate::sidebar::width(window, true, None);
            (column, fit_docks(window - column, None, Some(FILES_WIDTH)).1)
        };
        // 900 points: the column is drawn, the files keep their width and the panes have more than their least.
        let (column, files) = drawn_at(900.0);
        assert_eq!((column, files), (crate::sidebar::WIDTH, FILES_WIDTH));
        assert!(room(900.0 - column) - (files + GAP) >= PANES_LEAST);
        // Narrower, by what the files can give (they begin a few points wider than their switch needs): the files are made as much
        // narrower as the panes are short of their least, and the column is not touched.
        let snug = PANES_LEAST + 2.0 * INSET + FILES_WIDTH + GAP + crate::sidebar::WIDTH - 2.0;
        let (column, files) = drawn_at(snug);
        assert_eq!(column, crate::sidebar::WIDTH);
        let short = PANES_LEAST - (room(snug - column) - (FILES_WIDTH + GAP));
        assert!(short > 0.0 && (files - (FILES_WIDTH - short)).abs() < 0.01 && files >= CHANGES_LEAST, "{files} short by {short}");
        // Narrower than that they are not made narrower than their switch: they go, and the column stays.
        assert_eq!(drawn_at(800.0), (crate::sidebar::WIDTH, 0.0));
        // They cannot be made narrow enough: they go, and the column stays.
        assert_eq!(drawn_at(760.0), (crate::sidebar::WIDTH, 0.0));
        // At no width are the tabs given up for the files (a window under `sidebar::WINDOW_LEAST` has no column at all: the tabs are
        // along its top, and the files are not what took the column).
        for window in (480..1400).step_by(13) {
            assert!(drawn_at(window as f32).0 >= crate::sidebar::LEAST, "{window}");
        }
        assert_eq!(drawn_at(470.0).0, 0.0, "a window too narrow for the column and a pane beside it has the tabs along the top");
    }

    #[test]
    fn the_panels_never_leave_the_panes_less_than_their_least_whatever_is_wanted() {
        for avail in (400..1600).step_by(7) {
            for (left, right) in [(None, None), (Some(244.0), None), (None, Some(244.0)), (Some(244.0), Some(244.0)), (Some(500.0), Some(500.0)), (Some(180.0), Some(380.0))] {
                let (l, r) = fit_docks(avail as f32, left, right);
                // What is drawn is drawn at least as wide as the least of its side, and no wider than it was wanted.
                for (drawn, wanted, side) in [(l, left, Side::Left), (r, right, Side::Right)] {
                    assert!(drawn == 0.0 || (drawn >= side.least() - 0.01 && drawn <= wanted.unwrap_or(0.0) + 0.01), "{avail}: {l} {r}");
                }
                let panes = room(avail as f32) - if l > 0.0 { l + GAP } else { 0.0 } - if r > 0.0 { r + GAP } else { 0.0 };
                assert!(panes >= PANES_LEAST - 0.01 || (l == 0.0 && r == 0.0), "{avail}: {l} {r} leave {panes}");
                // A panel that is not open is never drawn.
                assert!(left.is_some() || l == 0.0);
                assert!(right.is_some() || r == 0.0);
            }
        }
    }

    #[test]
    fn a_panel_is_wanted_as_wide_as_it_was_made_and_never_beyond_its_least_and_half_of_the_window() {
        for side in [Side::Left, Side::Right] {
            assert_eq!(wanted_width(None, FILES_WIDTH, 1320.0, side), FILES_WIDTH);
            assert_eq!(wanted_width(Some(300.0), FILES_WIDTH, 1320.0, side), 300.0);
            assert_eq!(wanted_width(Some(10.0), FILES_WIDTH, 1320.0, side), side.least());
            assert_eq!(wanted_width(Some(2000.0), FILES_WIDTH, 1320.0, side), 660.0);
            // A window so small that half of it is under the least: the least.
            assert_eq!(wanted_width(Some(300.0), FILES_WIDTH, 200.0, side), side.least());
        }
    }

    #[test]
    fn a_panel_that_is_dragged_leaves_the_panes_their_least_and_the_other_panel_what_it_has() {
        for side in [Side::Left, Side::Right] {
            // Plenty of room, nothing on the other side: as far as the pointer, and not beyond half the window.
            assert_eq!(dragged_width(300.0, 1320.0, 0.0, side), 300.0);
            assert_eq!(dragged_width(900.0, 1320.0, 0.0, side), 660.0);
            assert_eq!(dragged_width(5.0, 1320.0, 0.0, side), side.least());
            // With the other panel drawn, the panes keep their least between the two.
            let most = 1000.0 - 2.0 * INSET - PANES_LEAST - GAP - (244.0 + GAP);
            assert_eq!(dragged_width(900.0, 1000.0, 244.0, side), most);
            // In a window that has no room for it, it is the least that the person gets, and never a panic.
            assert_eq!(dragged_width(900.0, 300.0, 244.0, side), side.least());
        }
    }

    #[test]
    fn the_panel_at_the_right_is_never_narrower_than_its_changes_switch_and_the_one_at_the_left_still_goes_narrower() {
        // At 180 the last word of the switch of the Changes was drawn outside the window. The panel as it begins is wide enough for it,
        // so it still begins as it did; a width kept from an older layout or dragged is taken up to the least of its side.
        const { assert!(CHANGES_LEAST <= FILES_WIDTH && CHANGES_LEAST > FILES_LEAST) };
        assert_eq!(wanted_width(None, FILES_WIDTH, 1320.0, Side::Right), FILES_WIDTH);
        assert_eq!(wanted_width(Some(FILES_LEAST), FILES_WIDTH, 1320.0, Side::Right), CHANGES_LEAST);
        assert_eq!(wanted_width(Some(FILES_LEAST), FILES_WIDTH, 1320.0, Side::Left), FILES_LEAST);
        assert_eq!(dragged_width(FILES_LEAST, 1320.0, 0.0, Side::Right), CHANGES_LEAST);
        assert_eq!(dragged_width(FILES_LEAST, 1320.0, 0.0, Side::Left), FILES_LEAST);
        assert_eq!((Side::Left.least(), Side::Right.least()), (FILES_LEAST, CHANGES_LEAST));
    }

    #[test]
    fn the_right_panel_is_taken_away_before_it_is_made_narrower_than_its_changes_switch() {
        // Only the panel at the right is open, and the window is `short` of points short of the room that it and the panes ask for.
        let window = |short: f32| PANES_LEAST + 2.0 * INSET + FILES_WIDTH + GAP - short;
        let can_give = FILES_WIDTH - CHANGES_LEAST;
        for short in [0.0, 1.0, can_give] {
            let right = fit_docks(window(short), None, Some(FILES_WIDTH)).1;
            assert!((right - (FILES_WIDTH - short)).abs() < 0.01 && right >= CHANGES_LEAST - 0.01, "short by {short}: {right}");
        }
        for short in [can_give + 0.5, can_give + 10.0, can_give + 64.0] {
            let right = fit_docks(window(short), None, Some(FILES_WIDTH)).1;
            assert_eq!(right, 0.0, "short by {short}: it goes, it is not drawn {} wide", FILES_WIDTH - short);
        }
        // With the panel at the left open too, the right one still goes first and the left is not touched.
        let both = |short: f32| PANES_LEAST + 2.0 * INSET + 2.0 * (SESSIONS_WIDTH + GAP) - short;
        assert_eq!(fit_docks(both(can_give + 10.0), Some(SESSIONS_WIDTH), Some(FILES_WIDTH)), (SESSIONS_WIDTH, 0.0));
    }

    /// A first head that is at the window's corner needs more of the panes than their least (`Least::at_the_corner`), and what it needs comes off the panel at the right, as the least of the
    /// panes always did: the panel is made narrower by what the head is short of, as far as its switch, and then it goes. With the panel of the sessions drawn the first card is that panel, and the
    /// panes are left what they always were.
    #[test]
    fn a_first_head_that_needs_more_than_the_least_panes_takes_the_room_from_the_panel_at_the_right_and_not_from_the_sessions() {
        use super::super::one_surface::GROUND;
        let at_the_corner = PANES_LEAST + 200.0;
        let least = Least { with_sessions: PANES_LEAST, at_the_corner };
        let panes_of = |avail: f32, files: f32| avail - GROUND.across() - (files + GROUND.between);
        // The room is just enough: Files is as wide as it was wanted, and a point short of it Files is a point narrower, the panes still what the head needs.
        let just = at_the_corner + GROUND.across() + FILES_WIDTH + GROUND.between;
        assert_eq!(fit_docks_for(just, GROUND, None, Some(FILES_WIDTH), least), (0.0, FILES_WIDTH));
        let (_, files) = fit_docks_for(just - 1.0, GROUND, None, Some(FILES_WIDTH), least);
        assert!((files - (FILES_WIDTH - 1.0)).abs() < 0.01, "{files}");
        assert!((panes_of(just - 1.0, files) - at_the_corner).abs() < 0.01);
        // As narrow as its switch lets it be, and then it goes whole.
        let can_give = FILES_WIDTH - CHANGES_LEAST;
        let (_, files) = fit_docks_for(just - can_give, GROUND, None, Some(FILES_WIDTH), least);
        assert!((files - CHANGES_LEAST).abs() < 0.01, "{files}");
        assert_eq!(fit_docks_for(just - can_give - 0.5, GROUND, None, Some(FILES_WIDTH), least), (0.0, 0.0));
        // The sessions drawn: the first card is theirs, so the same windows give the same panels as with the plain least, whatever the head at the corner asks.
        for avail in [just + 100.0, just, just - 40.0, just - 120.0, just - 240.0] {
            assert_eq!(
                fit_docks_for(avail, GROUND, Some(SESSIONS_WIDTH), Some(FILES_WIDTH), least),
                fit_docks_for(avail, GROUND, Some(SESSIONS_WIDTH), Some(FILES_WIDTH), Least::PLAIN),
                "{avail}: with the sessions drawn the first head is not at the corner",
            );
            assert_eq!(fit_docks_for(avail, GROUND, Some(SESSIONS_WIDTH), None, least), fit_docks_for(avail, GROUND, Some(SESSIONS_WIDTH), None, Least::PLAIN), "{avail}: the sessions alone");
        }
        // Nothing open takes nothing, whatever the head asks.
        assert_eq!(fit_docks_for(just - 300.0, GROUND, None, None, least), (0.0, 0.0));
        assert_eq!(Least::PLAIN, Least { with_sessions: PANES_LEAST, at_the_corner: PANES_LEAST });
    }

    #[test]
    fn a_panel_that_is_dragged_leaves_the_first_head_what_it_needs_while_the_sessions_are_not_drawn() {
        use super::super::one_surface::GROUND;
        let least = Least { with_sessions: PANES_LEAST, at_the_corner: PANES_LEAST + 200.0 };
        let avail = 1000.0;
        // Files dragged wide with no sessions drawn: the panes keep what the head at the corner needs.
        let most = avail - GROUND.across() - least.at_the_corner - GROUND.between;
        assert!(most < avail * FILES_MOST, "the room is what limits it here: {most}");
        assert_eq!(dragged_width_with(900.0, avail, GROUND, 0.0, Side::Right, least), most);
        // With the sessions drawn the panes are left the plain least, after the panel at the left.
        let with = avail - GROUND.across() - PANES_LEAST - GROUND.between - (SESSIONS_WIDTH + GROUND.between);
        assert_eq!(dragged_width_with(900.0, avail, GROUND, SESSIONS_WIDTH, Side::Right, least), with.min(avail * FILES_MOST));
        // The panel of the sessions is the left one, drawn while it is dragged: the plain least.
        let sessions = (avail - GROUND.across() - PANES_LEAST - GROUND.between).min(avail * FILES_MOST);
        assert_eq!(dragged_width_with(900.0, avail, GROUND, 0.0, Side::Left, least), sessions);
        // The plain least asks what it always did.
        assert_eq!(dragged_width_with(900.0, avail, GROUND, 0.0, Side::Right, Least::PLAIN), (avail - GROUND.across() - PANES_LEAST - GROUND.between).min(avail * FILES_MOST));
    }

    #[test]
    fn a_layout_from_before_the_sessions_had_a_panel_opens_the_panel_its_card_was_at() {
        let layout = |files: bool, width: Option<f32>, view: Option<&str>, sessions: bool, sessions_width: Option<f32>| State {
            files,
            files_width: width,
            files_view: view.map(str::to_string),
            sessions,
            sessions_width,
            ..State::default()
        };
        let read = |state: &State| {
            let (sessions, files) = docks_saved(state);
            ((sessions.open, sessions.width), (files.open, files.width))
        };
        // Nothing was shown, and nothing is.
        assert_eq!(read(&State::default()), ((false, None), (false, None)));
        // A card that showed the files or the changes is the panel at the right, with its width.
        assert_eq!(read(&layout(true, None, None, false, None)), ((false, None), (true, None)));
        assert_eq!(read(&layout(true, Some(300.0), Some("changes"), false, None)), ((false, None), (true, Some(300.0))));
        // A card that showed the sessions is the panel at the left, with its width, and the right panel is shut.
        assert_eq!(read(&layout(true, Some(300.0), Some("sessions"), false, None)), ((true, Some(300.0)), (false, None)));
        // A card that was shut stays shut, whatever view it had.
        assert_eq!(read(&layout(false, Some(300.0), Some("sessions"), false, None)), ((false, Some(300.0)), (false, None)));
        // A layout of now: each panel has its own, and neither moves the other.
        assert_eq!(read(&layout(true, Some(260.0), Some("changes"), true, Some(300.0))), ((true, Some(300.0)), (true, Some(260.0))));
        assert_eq!(read(&layout(false, None, None, true, None)), ((true, None), (false, None)));
    }

    #[test]
    fn the_fold_and_the_split_of_the_old_sessions_section_are_read_and_change_neither_panel() {
        // `sessions_folded` and `sidebar_split` were the Sessions section's under the tabs. The section is gone (the list ends with the group
        // `Earlier`), so a layout that still says them is read and the panels are what they would be without them.
        let read = |state: &State| {
            let (sessions, files) = docks_saved(state);
            ((sessions.open, sessions.width), (files.open, files.width))
        };
        for (sessions, files) in [(false, false), (true, false), (false, true), (true, true)] {
            let plain = State { sessions, files, sessions_width: Some(300.0), files_width: Some(320.0), ..State::default() };
            let old = State { sessions_folded: true, sidebar_split: Some(0.4), ..plain.clone() };
            assert_eq!(read(&old), read(&plain), "sessions {sessions}, files {files}");
        }
    }

    #[test]
    fn the_timer_is_a_net_under_a_folder_that_is_listened_to_and_as_it_was_for_any_other() {
        // Without a listening (another computer, a folder that is no clone, the system refusing) the look is as often as ever.
        assert_eq!(tick_every(false, false), FILES_EVERY);
        assert_eq!(FILES_EVERY, Duration::from_secs(2));
        // With one it is a net: every half minute.
        assert_eq!(tick_every(true, false), FILES_SLOW);
        assert_eq!(FILES_SLOW, Duration::from_secs(30));
        // What has not come yet from another computer is looked for quickly, whatever else is so.
        assert_eq!(tick_every(false, true), FILES_QUICKLY);
        assert_eq!(tick_every(true, true), FILES_QUICKLY);
    }

    #[test]
    fn the_timer_wakes_often_and_looks_as_often_as_the_folder_that_is_shown_when_it_wakes() {
        let secs = Duration::from_secs;
        // It never sleeps as long as the net: the folder may be another when it wakes.
        assert_eq!(nap(true, false), FILES_EVERY);
        assert_eq!(nap(false, false), FILES_EVERY);
        assert_eq!(nap(false, true), FILES_QUICKLY);
        assert_eq!(nap(true, true), FILES_QUICKLY);
        // The first time it looks, whatever the folder.
        assert!(tick_due(None, true, false));
        assert!(tick_due(None, false, false));
        // A folder that is listened to is looked at as the net, half a minute after the look before.
        assert!(!tick_due(Some(secs(2)), true, false));
        assert!(!tick_due(Some(secs(29)), true, false));
        assert!(tick_due(Some(secs(30)), true, false));
        // Another that is not is looked at after two seconds, though the look before was waiting for the net.
        assert!(tick_due(Some(secs(2)), false, false));
        assert!(!tick_due(Some(Duration::from_millis(1_900)), false, false));
        assert!(tick_due(Some(FILES_QUICKLY), false, true));
    }

    #[test]
    fn what_agents_say_wakes_the_card_at_once_and_then_once_a_second() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut nudge = Live::default().nudge;
        nudge.event(at(0));
        assert!(nudge.take(at(0)), "the first word wakes at once");
        // A burst: a word every 50 ms for a second and a half, in the panels' own debounce.
        let mut wakes = Vec::new();
        for ms in (50..1_500).step_by(50) {
            nudge.event(at(ms));
            if nudge.take(at(ms)) {
                wakes.push(ms);
            }
        }
        assert_eq!(wakes, [1_000]);
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "files_perf_tests.rs"]
mod files_perf_tests;

// The tree of a window lists what git leaves out as `show_ignored_files` says, and follows the key while the panel is open (pack_wv_set_links item 8).
#[cfg(all(test, feature = "offscreen"))]
#[path = "files_ignored_tests.rs"]
mod files_ignored_tests;

