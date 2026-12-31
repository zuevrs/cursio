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

/// Begins the listening to the folder of a project with `start` (`watch::start`) on a thread of the disk's own and waits for it a blink (`stuck_disk`): starting asks the folder for its real path, its git folder and its ignore
/// files, and a mount that does not answer must not hold the frame that asks. None when the folder did not answer, and at once while an earlier start has not come back: it is asked again at the next look.
fn listen_to_by<T: std::marker::Send + 'static>(root: &Path, start: impl FnOnce(&Path) -> Result<T, String> + std::marker::Send + 'static) -> Option<Result<T, String>> {
    let asked = root.to_path_buf();
    crate::stuck_disk::looked("listening", root, move || start(&asked))
}

/// How long the thread that draws the window waits for the disk to say where the files of a folder are rooted: a blink. A folder that is slower than that is left alone until it has answered. A test waits longer: a thread
/// that is late on a busy machine is no folder that does not answer.
#[cfg(not(test))]
const ROOT_WITHIN: Duration = crate::stuck_disk::PATIENCE;
#[cfg(test)]
const ROOT_WITHIN: Duration = Duration::from_secs(5);

/// A folder as a person is told of it while the disk is not to be asked: the home folder is `~`, by the words of the path alone (`projects::shown` resolves links, which is a question of the disk, and the
/// folder that is spoken of is the one that does not answer).
pub(super) fn said_without_the_disk(folder: &Path) -> String {
    let home = crate::procinfo::home();
    match home.as_deref().and_then(|home| folder.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => crate::os_paths::tilde_form(rest),
        None => crate::os_fs::said(folder),
    }
}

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

/// The panel of files and changes crossing to the other edge of the panes (the list's side was flipped, or the list was put away in a window of a Mac and the panel went back to the
/// right edge), for the moment the panes' own slide takes (`widgets::MOTION`): where its left side stood, its number (a new one starts the glide again) and when it began.
#[derive(Clone, Copy, Debug)]
pub(super) struct Crossing {
    pub(super) from: f32,
    pub(super) serial: u64,
    pub(super) since: Instant,
}

/// Whether a stop of the Tab key made by `card_stop_handle` stands in the panel of files and changes, by its name: every stop is, but the ones that are no panel's: the tabs, the
/// sidebar's tabs, the heads of the panes, and the rows and the head of the sessions, which are rows of the list (or the card of the strip's) and not a panel beside the panes. The file
/// and the change are read in the panel, so the stops of their heads (`preview-`, `peek-`) are the panel's.
pub(super) fn is_files_stop(name: &str) -> bool {
    const CHROME: [&str; 3] = ["tab-", "side-tab-", "pane-head-"];
    !CHROME.iter().any(|prefix| name.starts_with(prefix)) && !name.starts_with("session")
}

/// What the Files tab at rest shows in its width: the tree and the file side by side, or, in a tab under `COLUMNS_LEAST`, one of the two.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Columns {
    /// The tree and the file side by side: the tree is this wide (`tree_width`) and the file has the rest.
    Both(f32),
    /// The tree alone, in all the width: a narrow tab with no file open.
    Tree,
    /// The file alone, in all the width: a narrow tab with a file open. The cross of the file's head, or Esc, puts the file away and the tree is there again.
    File,
}

/// How the Files tab is shared between the tree and the file in a panel `panel` wide, with the tree as the person made it (`made`) and whether a file is open: side by side from
/// `COLUMNS_LEAST`, with the tree as wide as `tree_width` lets it be, and one at a time under it (Cursor folds the tree of a file tab away under the same sum). A file that
/// is open takes the tab in a narrow panel, and the tree is what is there when none is.
pub(super) fn files_columns(panel: f32, made: Option<f32>, file_open: bool) -> Columns {
    if panel >= COLUMNS_LEAST {
        Columns::Both(tree_width(made, panel))
    } else if file_open {
        Columns::File
    } else {
        Columns::Tree
    }
}

/// What a file that is read in the panel was drawn as: the panel's width, the tree's (0 where the tree is folded away for the file) and the file's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ReadSeen {
    pub(super) panel: f32,
    pub(super) tree: f32,
    pub(super) file: f32,
}

/// How wide the switch of the Changes is (Uncommitted, Branch and Staged, each with the room round its word), and what the list that
/// holds it (`card-changes-list`) keeps at each side. The switch does not shrink: a panel narrower than it and its room draws the last
/// word outside the window. Measured in a scripted run (`changes-scope`), as `HEAD_SWITCH` is.
pub(super) const CHANGES_SWITCH: f32 = 226.0;
pub(super) const CHANGES_LIST_PAD: f32 = 6.0;
const _: () = assert!(PANEL_LEAST >= CHANGES_SWITCH + 2.0 * CHANGES_LIST_PAD + 2.0, "the panel's least holds the switch of the Changes and its room");

/// How wide the work panel was asked to be, once anyone asked. It is a share of the room beside the list, as Cursor makes its editor panel (`glass/editorPanelRatio`), so that a window that
/// is made wider or narrower takes the panel along. A layout from before it kept a width in points (`files_width`): that is read once as the width the panel begins at (`Points`), and the first
/// frame that knows the room turns it into a share (`Workspace::settle_made_width`), after which it is no longer written.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Made {
    Share(f32),
    Points(f32),
}

/// Files starts with the same single column in a Bot and an ordinary Thread.
const FILES_INITIAL: f32 = 260.0;

impl Made {
    /// What a layout kept: its share when it has one that is a number above 0 and at most 1, else the width of a layout from before (a number above 0).
    pub(super) fn of_saved(ratio: Option<f32>, width: Option<f32>) -> Option<Made> {
        let number = |value: f32| value.is_finite() && value > 0.0;
        ratio.filter(|ratio| number(*ratio) && *ratio <= 1.0).map(Made::Share).or_else(|| width.filter(|width| number(*width)).map(Made::Points))
    }

    /// A drag to the midpoint is an explicit choice too. Only an untouched panel has no width.
    pub(super) fn saved(made: Option<Made>) -> (Option<f32>, Option<f32>) {
        match made {
            Some(Made::Share(share)) => (Some(share), None),
            Some(Made::Points(points)) => (None, Some(points)),
            _ => (None, None),
        }
    }
}

/// Files can show just its tree. Changes and plugins need room for their controls.
fn panel_width(made: Option<Made>, room: f32, files: bool) -> f32 {
    let least = if files { FILES_INITIAL } else { PANEL_LEAST };
    let wide = match made {
        Some(Made::Share(share)) => share * room,
        Some(Made::Points(points)) => points,
        None if files => FILES_INITIAL,
        None => PANEL_SHARE * room,
    };
    wide.round().max(least)
}

/// Changes and plugins retain the proportional default.
pub(super) fn wanted_width(made: Option<Made>, room: f32) -> f32 {
    panel_width(made, room, false)
}

/// The share of `room` that a panel `width` wide is, for the layout to keep: a share is a number between 0 and 1, and a room that is nothing has none to give.
pub(super) fn share_of(width: f32, room: f32) -> Option<f32> {
    (room >= 1.0).then(|| (width / room).clamp(0.0, 1.0))
}

/// How wide the tree of the Files tab is drawn inside a panel `panel` wide: as the person made it by its edge or else `TREE_WIDTH`, kept between `TREE_LEAST` and `TREE_MOST`, and never so wide that less
/// than `TREE_BESIDE_LEAST` is left at its right for the file that is read beside it (a panel that is too narrow for the least of both has the tree at its least and the rest is what it is; under
/// `COLUMNS_LEAST` the two do not stand side by side at all, `files_columns`).
pub(super) fn tree_width(made: Option<f32>, panel: f32) -> f32 {
    let most = TREE_MOST.min(panel - TREE_BESIDE_LEAST).max(TREE_LEAST);
    made.unwrap_or(TREE_WIDTH).clamp(TREE_LEAST, most)
}

/// How much short of the panes' least the room of the panes may be before the panel is asked to give way. The widths are fractions (a window in points at a scale of 110%, the place of a
/// pointer) and a sum of them is a hair off in its last digit, so a panel just made as narrow as the room needed was read as still short by that hair and went (found by the model walk:
/// seed 4, step 3058 of its walk of 5,000 steps).
const ROOM_SLACK: f32 = 0.001;

/// How wide the card at the top left of a layout is: the first pane that stands in the top row, the one that wears the window's corner in one row.
fn first_card_width(layout: &Layout) -> f32 {
    let top = layout.panes.iter().map(|(_, rect)| rect.y).fold(f32::INFINITY, f32::min);
    layout.panes.iter().filter(|(_, rect)| rect.y <= top + 0.5).min_by(|a, b| a.1.x.total_cmp(&b.1.x)).map_or(f32::INFINITY, |(_, rect)| rect.w)
}

/// How wide the panel of files and changes is drawn when a window has `avail` of width (the window less its sidebar), and it is wanted at `files` (`None`: it is not open). A panel
/// that is not drawn is 0. It is the only panel beside the panes: the sessions are the last group of the list of tabs (`sessions_door.rs`).
///
/// The panes are left at least `least` (`PANES_LEAST` unless a head at the window's corner asks for more) between the two margins and the panel's gap. A window too narrow for that
/// makes the panel narrower, as far as its least (`PANEL_LEAST`), and then puts it away. What the person opened stays opened: a panel that has no room comes back when the window is
/// wide enough. `avail` is the window less the column of the tabs, which is not asked to give way: in a narrow window it is the files that are made narrower, and then go, and the
/// column stays (`sidebar::width`).
///
/// `margins` is the ground the cards leave at the window's edges and beside a panel (`one_surface.rs`): 12 points at each side and 8 beside a panel on a ground, none beside a
/// panel and none at a side with no list in the Glass, where the cards are one surface.
pub(super) fn fit_docks_for(avail: f32, margins: Margins, files: Option<f32>, least: f32) -> f32 {
    fit_panel(avail, margins, files, least, PANEL_LEAST)
}

fn fit_panel(avail: f32, margins: Margins, files: Option<f32>, least: f32, minimum: f32) -> f32 {
    let Some(width) = files else { return 0.0 };
    let room = (avail - margins.across()).max(0.0);
    // The panel is never wider than the room, which is also what keeps the sum below exact: a width that nobody limits (a layout that a hand wrote says 1e9) is a number whose last digits are
    // larger than a point, and the difference of it and the shortfall came out 12 points wider than the room allows.
    let width = width.min(room);
    let short = least - (room - width - margins.between);
    if short <= ROOM_SLACK {
        return width;
    }
    if width - short >= minimum { width - short } else { 0.0 }
}

/// The width of the panel with the panes left `PANES_LEAST`, for the tests that pin it.
#[cfg(test)]
pub(super) fn fit_docks_with(avail: f32, margins: Margins, files: Option<f32>) -> f32 {
    fit_docks_for(avail, margins, files, PANES_LEAST)
}

/// The width of the panel on a ground (what every look but the Glass has), for the tests that pin Classic's numbers.
#[cfg(test)]
pub(super) fn fit_docks(avail: f32, files: Option<f32>) -> f32 {
    fit_docks_with(avail, super::one_surface::GROUND, files)
}

/// How wide the panel is made when its edge is taken to `edge` (how far the pointer is from the side of the window it is on, less the margin), in a window with `avail` of width: the
/// panes keep what they are given least (`least`: the first head's too, in a window in one row), and the panel is never narrower than its least. It has no most but what the panes leave.
pub(super) fn dragged_width_with(edge: f32, avail: f32, margins: Margins, least: f32) -> f32 {
    drag_panel(edge, avail, margins, least, PANEL_LEAST)
}

fn drag_panel(edge: f32, avail: f32, margins: Margins, least: f32, minimum: f32) -> f32 {
    let by_room = avail - margins.across() - least - margins.between;
    edge.clamp(minimum, by_room.max(minimum))
}

/// The panels as a layout kept them: the sessions, and the files and the changes at the right. The sessions are shut at every start (his A1089a):
/// they are plain rows of the list and the card of the strip is for the moment it is asked for, so the keys `sessions` and `sessions_width` of a layout from the days of their own panel or of
/// the group `Earlier` are read without a word and let go. A layout from before the sessions had a panel of their own has the one card, open as `files`, with the view it showed in
/// `files_view`: a card that showed the sessions is no panel at the right, and any other is.
pub(super) fn docks_saved(state: &State) -> (Group, Dock) {
    let was_sessions = state.files_view.as_deref() == Some("sessions");
    let sessions = Group { open: false };
    let files = Dock {
        open: state.files && !was_sessions,
        width: Made::of_saved(state.files_ratio, state.files_width).filter(|_| !was_sessions),
        tree_width: state.files_tree_width.filter(|width| width.is_finite() && *width > 0.0).filter(|_| !was_sessions),
    };
    (sessions, files)
}

/// How long after the program began that what agents say does not wake the panels of the files.
const NUDGE_CALM_AT_START: Duration = Duration::from_secs(30);

impl Workspace {
    // ---- the panels --------------------------------------------------------

    /// How wide the panel of files and changes is drawn in a window `window_width` wide: 0 when it is not open, or has no room (see `fit_docks_with`). What it has to share with the panes is the
    /// window less its sidebar, and less the ground the cards leave at its sides (`margins`: the Glass leaves none beside a panel). It is the only panel beside the panes: the sessions are the last
    /// group of the list of the tabs, in the list, in its drawer or in the card of the strip (`sessions_door.rs`).
    pub(super) fn files_dock(&self, window_width: f32) -> f32 {
        // Zen mode keeps the panes alone: a panel that is open stays open and has no room until Zen ends (`zen.rs`).
        if self.zen_on() {
            return 0.0;
        }
        let avail = window_width - self.list_edges(window_width).list();
        let margins = self.margins(window_width);
        let room = (avail - margins.across()).max(0.0);
        let least = self.panes_least(window_width, avail, margins);
        if self.files_column() {
            let wanted = self.files.open.then(|| panel_width(self.files.width, room, true));
            fit_panel(avail, margins, wanted, least, FILES_INITIAL)
        } else {
            let wanted = self.files.open.then(|| wanted_width(self.files.width, room));
            fit_docks_for(avail, margins, wanted, least)
        }
    }

    fn files_column(&self) -> bool {
        self.files.card.view == card::View::Files || self.files.card.assistant.is_some()
    }

    /// What the panes are left beside the panel in this window: `PANES_LEAST`, and in a window in one row, where the first pane's head wears the corner (the room of the window's buttons and the
    /// first two buttons), what that head needs to keep its tile and its `...` and close buttons inside its card (`one_row::corner_head_least`). Nothing is asked while the panel is not open, nor while it
    /// stands at the left of the panes: it is the first card there and wears the corner itself (`one_row::corner_of_files`).
    pub(super) fn panes_least(&self, window_width: f32, avail: f32, margins: Margins) -> f32 {
        if self.files.open && self.one_row(window_width) && !self.files_edge(window_width).left() {
            return self.first_card_least(window_width, (avail - margins.across()).max(0.0));
        }
        PANES_LEAST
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
        let first = |width: f32| first_card_width(&tab.root.layout_zoomed(Rect::new(0.0, 0.0, width, 1000.0), pane_gap(), tab.zoomed));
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

    /// What the panel and the sessions were in the last frame, as text for a scripted run: the panel as wide as it was drawn, or that it is shut, or that it is open and has no room; the
    /// sessions as not asked for, or as asked for in the list, in its drawer, or in the card that the strip opens (`sessions_door.rs`).
    pub(super) fn describe_panels(&self) -> String {
        let files = self.files.drawn.get();
        let say = |open: bool, drawn: f32| match (open, drawn > 0.0) {
            (false, _) => "closed".to_string(),
            (true, false) => "no room".to_string(),
            (true, true) => format!("{drawn:.0} wide"),
        };
        let sessions = self.describe_sessions();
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
        if was == now || !crate::design::springs::chrome_moves() {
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

    /// Whether the panel at the right is open or the sessions are drawn (`sessions_shown`): the project of the pane in front is followed while one is.
    pub(super) fn card_shown(&self) -> bool {
        self.files.open || self.sessions_shown()
    }

    /// Whether the panel of files and changes is open and is drawn, in the window as it is now.
    pub(super) fn dock_drawn(&self, window: &Window) -> bool {
        self.files_dock(f32::from(crate::scale::viewport(window).width)) > 0.0
    }

    /// The keyboard does not stay in a panel that is not drawn. A stop of the Tab key inside the panel (the Files tree, the list of changes)
    /// is a handle that lives only while its element is drawn, and a key pressed while the keyboard is on a handle
    /// that is not in the frame is heard by nothing at all, shortcuts included. `Cmd-B` on the tree, the button, the palette, and a window
    /// made too narrow for the panel (`fit_docks`) all take the panel out of the frame under the keyboard: the pane in front has it back.
    /// The stops of the chrome that is no panel's (the tabs, the heads of the panes, the rows and the head of the sessions) are not asked. The file that is read and the change that is looked
    /// at in the panel are the panel's: their stops and the handle that holds their keys (`peek_focus`) go with it. Called with every frame.
    pub(super) fn panels_keep_keyboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dock_drawn(window) {
            // A change that has the whole tab has no list drawn: the keyboard that was on the list's handle (a window made lower while it was there) goes to the change, which is what is there. The picture
            // is the last frame's, so a change that was put away since (the key that shows what changed does it and takes the keyboard to the list) is not what is there any more.
            let alone = self.card_peeking() && self.files.change_seen.get().is_some_and(|seen| seen.how == card::diff_columns::Changes::Diff);
            if alone && self.files.card.stops.borrow().get("changes-list").is_some_and(|stop| stop.contains_focused(window, cx)) {
                window.focus(&self.peek_focus, cx);
            }
            return;
        }
        let in_read = (self.previewing() || self.card_peeking()) && self.peek_focus.contains_focused(window, cx);
        let lost = in_read || self.files.card.stops.borrow().iter().any(|(name, stop)| is_files_stop(name) && stop.contains_focused(window, cx));
        if lost {
            self.focus_current(window, cx);
        }
    }

    /// Whether the file that is looked at is one that the next frame draws in the panel: the panel is open with room, on its Files tab. What holds the keyboard for it (`peek_focus`) is kept
    /// only while this is so; a window that has not drawn it yet (a file that was just asked for) counts, because this reads the state and not the last picture.
    pub(super) fn file_is_in_panel(&self, window: &Window) -> bool {
        self.previewing() && self.files.open && self.files.card.view == card::View::Files && self.dock_drawn(window)
    }

    /// A file is asked for (`preview_open`): the panel is where it is read, so the panel is shown on its Files tab, and the tree is taken to the file (`follow_reveal`). A panel that is shut
    /// opens, one that shows the Changes or a plugin's page turns to the files, and nothing else is put away. A window that has no room for the panel says so, as the key that opens it does:
    /// the file waits in the state and is drawn when the window is wide enough.
    pub(super) fn files_for_file(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        self.files.revealing = Some(path.to_path_buf());
        let was_open = self.files.open;
        self.card_open(card::View::Files, window, cx);
        if was_open {
            self.say_if_no_room(window, cx);
        }
    }

    /// The tree is taken to the file that was asked for, once the tree of its project is there: the folders down to it are opened, its row is the one that is picked and it is brought into
    /// view (the least that shows it). A file that lies outside the project that the tree shows has no row and leaves the tree as it is. Called with every frame; it does something once
    /// for each file.
    pub(super) fn follow_reveal(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.files.revealing.clone() else { return };
        if !self.files.open || self.files.card.view != card::View::Files {
            return;
        }
        // The tree of another computer's project is asked for and comes a moment later: the file waits for it.
        if self.machine.is_some() && self.files.finding.is_some() {
            return;
        }
        let Some(tree) = self.files.tree.as_mut() else { return };
        // The tree is of the project that the pane in front is in; the file's own project may be another, and then `reveal` finds no folder to open and there is no row to show.
        tree.reveal(&path);
        self.files.revealing = None;
        self.sync_files_list(cx);
        let Some(line) = self.files.tree.as_ref().and_then(|tree| tree.line_of(&path)) else { return };
        let id = SharedString::from(path.to_string_lossy().into_owned());
        let list = self.files_list(cx);
        list.update(cx, |list, cx| list.set_selected_item(Some(&TreeItem::new(id, "")), cx));
        self.scroll_files_to(line, cx);
        cx.notify();
    }

    /// The panel was just opened and is not drawn: there is no room for it. The person is told, as nothing else shows it.
    pub(super) fn say_if_no_room(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.dock_drawn(window) {
            return;
        }
        self.say_here(tr!("Too narrow for the files").to_string(), true, cx);
    }

    /// Something that the panels looked after is left when neither is open.
    pub(super) fn docks_closed(&mut self) {
        if !self.card_shown() {
            self.files.watch = None;
        }
    }

    /// The bar opens Files as a sheet where the window can host one.
    /// Keep a bot's private files on their own access-controlled path.
    pub(super) fn files_from_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let opening = !self.files.open;
        self.toggle_files(window, cx);
        if opening && self.files.open && self.files.card.assistant.is_none() && self.dock_drawn(window)
            && !self.one_row(f32::from(crate::scale::viewport(window).width)) {
            self.follow_files(cx);
            self.toggle_files_fill(window, cx);
        }
    }

    pub(super) fn refresh_files_panel(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            self.files_again(cx);
        } else {
            self.refresh_local_in_background(cx);
            self.ask_changes_now(cx);
            self.card_follow(cx);
        }
    }

    /// Shows the work panel at the right of the panes, or puts it away. A panel that is shut opens on the Files tab (Cursor's `Cmd+B` is its file tree; the Changes are what `Review`,
    /// `Cmd+E` and `Alt+Cmd+C` open it on); one that is open is put away from whichever tab it shows.
    pub fn toggle_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.files.open {
            if let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused)
                && self.space_tie(pane, cx).is_some() {
                return self.assistant_files(pane, window, cx);
            }
            self.card_open(card::View::Files, window, cx);
            return;
        }
        self.board_gives_way(window, cx);
        self.board_gives_way(window, cx);
        self.files.open = false;
        let floating = std::mem::take(&mut self.files.fills);
        // Nothing is listened to where nothing is looked at.
        self.files.live = Live::default();
        self.files_menu = None;
        self.close_panel_menu();
        // The file is read in the panel, so it goes with the panel: nothing stays open that nothing draws, and the panel opens again on its tree.
        self.files.card.put_away();
        self.files.revealing = None;
        // The keyboard does not stay in a place that is not there.
        if floating || self.files.search.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window)) {
            self.focus_current(window, cx);
        }
        if self.browser_has_keyboard(window) || self.browser_address_has_keyboard(window, cx) {
            self.focus_current(window, cx);
        }
        self.docks_closed();
        self.touch(cx);
        cx.notify();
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
        if self.follow_assistant_files(cx) {
            self.earlier_follow(cx);
            return;
        }
        // The Threads are told which files are open, for the list of an `@` (`open_files.rs`).
        self.follow_open_files(cx);
        self.follow_files_tree(cx);
        self.follow_page(cx);
        self.follow_live(cx);
        self.sync_files_list(cx);
        self.follow_reveal(cx);
        self.browser_follow(cx);
        // The file that is read in the panel is the file as it is now: `card_follow` looks at it with the panel's other readers, and a file is never open with the panel shut.
        if self.card_shown() {
            self.card_follow(cx);
        }
        // The list of the tabs has the project's past sessions as rows, which it reads for itself while no door to the sessions asked for them.
        self.earlier_follow(cx);
    }

    /// The project root whose sessions the list shows: for a local pane in a copy, the main project root.
    pub(super) fn sessions_root(&self) -> Option<PathBuf> {
        // A local pane that is in a project names it itself, with or without a tree of files: the tree is followed only while a panel is open, and the past rows of the list are drawn
        // (and walked with the keys) in a window where none ever was (`earlier_root` reads the same).
        if self.machine.is_none()
            && let Some(found) = self.focused_pane().and_then(|pane| pane.project.as_ref())
        {
            return Some(found.root.clone());
        }
        let tree_root = self.files.tree.as_ref()?.root();
        if self.machine.is_some() {
            return Some(tree_root.to_path_buf());
        }
        let home = crate::procinfo::home();
        // Asked in every frame of the card, so the disk is asked for it on a thread of its own and what it said is kept for a few seconds (`projects::main_project_kept`).
        Some(projects::main_project_kept(tree_root, home.as_deref()))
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
        let cwd = self.panel_directory(cx);
        // The panel waits for the folder of the pane that it waited for, and for no other (`files_rooted` says it again when a look is turned away).
        if self.files.unanswered.is_some() && self.files.unanswered != cwd {
            self.files.unanswered = None;
            cx.notify();
        }
        if cwd == self.files.following {
            return;
        }
        // Where the project's files are rooted is asked of the disk on a thread of its own and waited for a blink (`stuck_disk`): a folder on a mount that does not answer holds no window. The files stay as they were
        // and the next look asks again.
        let rooted = match cwd.as_deref() {
            Some(folder) => match self.files_rooted(folder, cx) {
                Some(rooted) => Some(rooted),
                None => return,
            },
            None => None,
        };
        // The folder that is left keeps how far its list was scrolled, and the tree it had, for the Tab that comes back to it (`files_memory`).
        self.remember_files_scroll(cx);
        let scrolled = cwd.as_deref().and_then(|folder| self.files.tree_memory.scroll_of(folder));
        self.files.following = cwd;
        let Some((root, shown_cwd)) = rooted else {
            if let Some(left) = self.files.tree.take() {
                self.files.tree_memory.keep_tree(left);
            }
            return;
        };
        let (mut another, mut taken_back) = (false, false);
        match self.files.tree.as_mut() {
            Some(tree) if tree.root() == root => tree.follow_directory(&shown_cwd),
            _ => {
                // What git leaves out is listed or not as the key `show_ignored_files` says (`show_ignored_changed` tells a tree that is already made). The tree of a folder that was left a moment ago is
                // taken back as it stood, with the folders it had open (`files_memory`), and read again below: nothing heard the disk while it was away.
                let show_ignored = self.config.show_ignored_files;
                if let Some(left) = self.files.tree.take() {
                    self.files.tree_memory.keep_tree(left);
                }
                let kept = self.files.tree_memory.take_tree(&root, show_ignored);
                taken_back = kept.is_some();
                let mut tree = kept.unwrap_or_else(|| files::Tree::new_with(root, show_ignored));
                tree.follow_directory(&shown_cwd);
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
            self.files.reading_slow = None;
            self.files.index_failed = None;
            self.files.refreshing_local = None;
            self.files.refresh_again = false;
            self.files.listing_tasks.clear();
            self.search_changed(cx);
            self.files.changes_at = None;
            self.files.changed_only = false;
            self.ask_changes(cx);
            // A tree that was put away is as old as the time it was away, and the files that were made or renamed meanwhile are found now, not when the slow timer comes (the list is made again
            // around the row that is looked at, so what comes in does not move it).
            if taken_back {
                self.refresh_local_in_background(cx);
            }
        }
        // The list is where the person left it for this folder, when the tree is the one that was left: a tree that was made again from nothing (the one that was left was let go of, or was made with
        // the other choice of what the ignore files leave out) has its folders shut, and the place that was kept is of rows that it does not have. Where he never left it, the pane's own folder should
        // be in view, and a folder with no row to show (the root) begins at its top and not where the list of the folder before it was left.
        if let Some(offset) = scrolled.filter(|_| !another || taken_back) {
            self.put_back_files_scroll(offset, cx);
        } else if let Some(line) = self.files.tree.as_ref().and_then(|tree| tree.line_of(&shown_cwd)) {
            self.scroll_files_to(line, cx);
        } else {
            self.put_back_files_scroll(0.0, cx);
        }
    }

    /// The root of the project whose files are shown when the pane is in `folder`, and `folder` as the files name it (as the system spells it when it is not under the root), asked of the disk on a thread of its own and waited
    /// for a blink (`stuck_disk`). None when the folder did not answer; once it has been out for a while that is said, once and quietly, until it has answered.
    fn files_rooted(&mut self, folder: &Path, cx: &mut Context<Self>) -> Option<(PathBuf, PathBuf)> {
        let (asked, known, home) = (folder.to_path_buf(), self.projects.recents.list().to_vec(), crate::procinfo::home());
        let found = crate::stuck_disk::within(folder, ROOT_WITHIN, move || {
            let root = projects::files_root_of(&asked, &known, home.as_deref());
            let shown = if asked.starts_with(&root) { asked } else { crate::os_fs::canonical(&asked).unwrap_or(asked) };
            (root, shown)
        });
        if found.is_some() {
            self.files.silent.remove(folder);
            if self.files.unanswered.take().is_some() {
                cx.notify();
            }
        } else {
            // The panel does not go on showing the files of the folder that was before this one: it says that it waits for this one (`files_waiting_for`), and what it says is made again when the words change.
            if self.files.unanswered.as_deref() != Some(folder) {
                self.files.unanswered = Some(folder.to_path_buf());
                cx.notify();
            }
            if crate::stuck_disk::not_answering(folder) && self.files.silent.insert(folder.to_path_buf()) {
                cx.emit(WorkspaceEvent::Tell(tr_f!("{shown} is not answering.", shown = said_without_the_disk(folder))));
                cx.notify();
            }
        }
        found
    }

    /// The tree of the library the rows of the files are drawn by, made the first time it is wanted. When one of
    /// its folders is opened or shut (by a click, or by the keys) the files are told, and open or shut it.
    pub(super) fn files_list(&mut self, cx: &mut Context<Self>) -> Entity<TreeState> {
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
        let changed = self.files.tree.as_ref().is_some_and(|tree| tree.is_open(&path) != open);
        if changed {
            // The rows that this makes are one folder's run, which comes or goes over a moment (`files_view_unfold`).
            self.files.unfold_hint = Some((path.clone(), Some(open)));
        }
        let needs_local_list = changed && self.files.tree.as_mut().is_some_and(|tree| tree.toggle_deferred(&path));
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
                    // A folder that holds one folder alone has that one opened for the line `a/b/c` (`Tree::follow_chain`): each is listed as it comes.
                    let chain = tree.take_opened();
                    // The files of a folder that was waiting for them come in over the move that it began with, or after it (`files_view_unfold`).
                    this.files.unfold_hint = Some((dir.clone(), None));
                    this.sync_files_list(cx);
                    cx.notify();
                    for next in chain {
                        this.list_dir_in_background(next, cx);
                    }
                }
            });
        }));
    }

    /// Refreshes the open folders and branch of a local project on the background executor.
    pub(super) fn refresh_local_in_background(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        if self.files.refreshing_local.is_some() {
            // A wake while the folders are being read is not answered by that reading, which began before what woke it: it is read once more when it lands, so that the end of a burst of
            // new files is never left for the slow timer.
            self.files.refresh_again = true;
            return;
        }
        let Some(tree) = self.files.tree.as_ref() else {
            return;
        };
        let root = tree.root().to_path_buf();
        let dirs = tree.wanted();
        let show_ignored = tree.show_ignored();
        // The files that are picked to be added to a prompt as the reading begins: the disk is asked of them with the folders, and the ones that are gone are let go of when it lands (a file that is picked
        // after it began is not asked about).
        let picked = self.files_chosen();
        self.files.local_readings.set(self.files.local_readings.get() + 1);
        self.files.refreshing_local = Some(cx.spawn(async move |this, cx| {
            let root_for_work = root.clone();
            let (branch, listed, removed, gone) = cx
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
                    let gone = super::files_choice::gone_among(picked);
                    (branch, listed, removed, gone)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.files.refreshing_local = None;
                let again = std::mem::take(&mut this.files.refresh_again);
                let Some(tree) = this.files.tree.as_mut() else { return };
                if tree.root() != root {
                    return;
                }
                let mut changed = tree.set_branch(branch);
                for (dir, listing) in listed {
                    changed |= tree.fill(&dir, listing);
                }
                changed |= tree.retain_existing_open_dirs(&removed);
                let chain = tree.take_opened();
                // What was picked and is not on the disk any more is not offered to a prompt: the others stay picked, in the order they were picked in.
                let picks = this.files.card.chosen.len();
                if !gone.is_empty() {
                    this.files.card.chosen.retain(|path| !gone.contains(path));
                }
                let forgotten = this.files.card.chosen.len() != picks;
                if changed {
                    this.sync_files_list(cx);
                    cx.notify();
                } else if forgotten {
                    cx.notify();
                }
                for next in chain {
                    this.list_dir_in_background(next, cx);
                }
                if again {
                    this.refresh_local_in_background(cx);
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
        self.files.refresh_again = false;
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
        // A folder that is opening or shutting has its rows made again with every frame, as far as its move has got (`files_view_unfold`).
        let moving = self.files.unfold.is_some() || self.files.unfold_hint.is_some();
        if self.files.list.is_some() && self.files.list_revision.as_ref() == Some(&rev_key) && !moving {
            return;
        }
        let target = if only { tree.changed_rows() } else { tree.rows() };
        let (now, hint) = (widgets::now(), self.files.unfold_hint.take());
        let hint = hint.as_ref().map(|(folder, opening)| (folder.as_path(), *opening));
        let rows = files_view_unfold::step(&mut self.files.unfold, &mut self.files.list_target, hint, target, now, widgets::moves() && !only);
        self.files.moving = self.files.unfold.as_ref().map(|unfold| unfold.moving(now));
        let signature = files_list::signature(tree, &rows, here.as_deref(), only);
        self.files.list_revision = Some(rev_key);
        if self.files.list.is_some() && signature == self.files.list_made {
            return;
        }
        self.files.list_rebuilds.set(self.files.list_rebuilds.get() + 1);
        let items = files_list::items(&rows, tree.root());
        // What the rows are marked with and whether a folder is being read is told from the rows as the files have them, not from the part of them that a move has reached.
        *self.files.looks.borrow_mut() = files_list::looks(tree, &self.files.list_target);
        self.files.list_rows = self.files.list_target.len();
        self.files.list_made = signature;
        let moved = here != self.files.list_here;
        // The folder of the pane may be in the middle of a chain (`a/b/c`): its row is the line of the chain.
        let here_id = here.as_ref().map(|path| SharedString::from(tree.shown_as(path).to_string_lossy().into_owned()));
        self.files.list_here = here;
        let list = self.files_list(cx);
        list.update(cx, |list, cx| {
            let kept = list.selected_item().map(|item| item.id.clone());
            // What is looked at stays where it is on the screen when rows come in above it; the move to the folder of the pane is the one thing that takes the list somewhere else.
            let anchor = if moved { None } else { files_list::Anchor::of(list) };
            list.set_items(items, cx);
            let picked = if moved { here_id.clone().or(kept) } else { kept.or(here_id.clone()) };
            if let Some(id) = picked {
                list.set_selected_item(Some(&TreeItem::new(id, "")), cx);
            }
            if let Some(anchor) = anchor {
                anchor.keep(list);
            }
        });
    }

    /// Takes the tree of the files to a row, the least that shows it (and not under the folders that stick for it, `files_list::reveal`). The row is a line of the tree, whose rows the list may not have yet:
    /// how deep it is, is read from the tree.
    pub(super) fn scroll_files_to(&mut self, line: usize, cx: &mut Context<Self>) {
        let depth = self.files.tree.as_ref().map_or(0, |tree| match tree.rows().get(line) {
            Some(files::Row::Item { depth, .. }) => *depth,
            _ => 0,
        });
        let list = self.files_list(cx);
        list.update(cx, |list, _| files_list::reveal(list, line, depth));
    }

    /// What is done every little while for the files that are shown: the open
    /// folders are read again, here or over there.
    fn files_tick(&mut self, cx: &mut Context<Self>) {
        self.card_follow(cx);
        self.index_retry_if_due(cx);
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
            // A connection that was given up on, for a login that a person has to see to, is made again by this press and by nothing else.
            if let Some(far) = &self.far {
                far.try_again();
            }
            self.files.following = None;
            self.files.card.ship.failed_at = None;
            self.files.card.ship.stale = true;
            self.read_far(cx);
            self.ask_changes_now(cx);
            self.card_follow(cx);
            cx.notify();
        }
    }

    /// Whether the files of this Computer could not be read for what a login by hand mends (a login that is refused, a host key never trusted: `Needs::asks_by_hand`) and the file has the line to type for it:
    /// the two things that the menu of the Computer's heading asks before it offers `Set up in a Terminal tab`. The files have a connection of their own, so the Thread can be well while they are refused,
    /// and the heading, which speaks for the Thread, then offers nothing: the block of the files offers it (`files_view.rs`).
    pub(super) fn files_ask_a_login(&self, trouble: &str) -> bool {
        self.machine.as_deref().is_some_and(|name| self.has_setup_line(name)) && crate::remote::needs_of(trouble).is_some_and(crate::remote::Needs::asks_by_hand)
    }

    /// `Set up in a Terminal tab` of the block of the files that a refused login keeps from showing: what the row of the heading's menu asks (`ComputerRow::SetUp`), which the shell answers by typing the line into
    /// a Terminal tab of this Mac and leaving the Return to the person. Nothing is asked of the Computer's session.
    pub(super) fn files_sign_in(&mut self, cx: &mut Context<Self>) {
        let Some(name) = self.machine.clone() else { return };
        self.machines.update(cx, |machines, cx| {
            if let Some(ix) = machines.position(&name) {
                machines.set_up(ix, cx);
            }
        });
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
        match listen_to_by(&root, watch::start) {
            // The folder did not answer in a blink: it is asked again at the next look, and not while this question is out.
            None => self.files.live.tried = None,
            Some(Ok((watch, mut woken))) => {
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
            Some(Err(why)) => log::info!("the files of {} are not listened to: {why}", root.display()),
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
        // Two hundred agents that are brought back one after another each say how they are, and none of them has written anything yet: the panels are not woken for that (a file that is
        // written is heard by the listening to the folder, and the timer looks as it always did).
        if !crate::start_log::calm_left(NUDGE_CALM_AT_START).is_zero() {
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
            let said = tr!("This computer is not in the settings file any more.").to_string();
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
            tree.follow_directory(&cwd);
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
            Some(tree) if tree.root() == root => tree.follow_directory(asked),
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
            self.files.reading_slow = None;
            self.files.index_failed = None;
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
        // The files that are picked to be added to a prompt as the folders are asked: what the folders say is held against them when it comes, and a file that is picked after that is not judged by it. When one of them sits in
        // a folder that is asked, the computer is asked in the same breath which of those files are not on its disk (after the branch, `far_read`), which no folder's list can say, as it leaves out what an ignore file hides.
        let picked = self.files_chosen();
        let questions = super::files_choice::far_questions(&root, &dirs, &picked);
        let asked_at = Instant::now();
        self.files.reading_far = Some(cx.spawn(async move |this, cx| {
            let answers = cx.background_executor().spawn(async move { far.ask_all(questions) }).await;
            let took = asked_at.elapsed();
            let _ = this.update(cx, |this, cx| {
                this.files.reading_far = None;
                this.far_read(&root, &dirs, &picked, answers, took, cx);
            });
        }));
    }

    /// The other computer said what the folders have. `picked` is what was picked in the project when they were asked, and `took` how long the asking took, to the last answer.
    fn far_read(&mut self, root: &Path, dirs: &[PathBuf], picked: &[PathBuf], answers: Vec<Result<far::Told, String>>, took: Duration, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_mut() else { return };
        // Another project is shown now.
        if tree.root() != root {
            return;
        }
        let mut changed = false;
        let mut trouble = None;
        let mut read = Vec::with_capacity(dirs.len());
        for (dir, answer) in dirs.iter().zip(&answers) {
            match answer {
                Ok(told) => read.push((dir.as_path(), told.listing(dir))),
                Err(why) => trouble = Some(why.clone()),
            }
        }
        // What was picked and sits in a folder that is open and said what it has, and is not among its names, and that the other computer says is not on its disk, is gone from it: it is not offered to a prompt, and the others
        // stay picked, in the order they were picked in. What a folder says is no proof alone (it leaves out what the ignore files leave out, and one that cannot be opened looks empty), and nor is what git says of a file (it says
        // "deleted" of one that was only taken out of the index, and nothing of one that it never knew): the word is the computer's that it looked for the file and nothing is there (`Told::gone`), in the same asking as the folders, the
        // one after the branch's, as what the tree holds of an asking before was said at another time. Only a file that was asked about is let go, and only when the asking was not slow (`FRESH_FOR`). With no word of it (it was
        // not asked, it failed, it did not answer, the computer is older) nothing is let go (`gone_from_far`).
        let asked: std::collections::HashSet<String> = super::files_choice::names_to_look_for(root, picked, dirs).into_iter().collect();
        let off_the_disk: std::collections::HashSet<&str> = answers
            .get(dirs.len() + 1)
            .and_then(|said| said.as_ref().ok())
            .filter(|_| took <= super::files_choice::FRESH_FOR)
            .map(|told| told.gone.iter().map(String::as_str).filter(|name| asked.contains(*name)).collect())
            .unwrap_or_default();
        let gone = super::files_choice::gone_from_far(
            picked,
            read.iter().filter(|one| tree.is_open(one.0)).map(|one| (one.0, &one.1)),
            |file| file.strip_prefix(root).ok().map(crate::os_fs::git_name).is_some_and(|name| off_the_disk.contains(name.as_str())),
        );
        for (dir, listing) in read {
            changed |= tree.fill(dir, listing);
        }
        // The folders that a chain opened (`Tree::follow_chain`) are asked for now, and not at the next turn of the clock.
        let chain_opened = !tree.take_opened().is_empty();
        if let Some(Ok(told)) = answers.get(dirs.len()) {
            changed |= tree.set_branch(told.branch.clone());
        }
        if self.files.trouble != trouble {
            self.files.trouble = trouble;
            changed = true;
        }
        if !gone.is_empty() {
            let picks = self.files.card.chosen.len();
            self.files.card.chosen.retain(|path| !gone.contains(path));
            changed |= self.files.card.chosen.len() != picks;
        }
        if changed {
            cx.notify();
        }
        if chain_opened {
            self.read_far(cx);
        }
    }

    /// The edge of the panel is being taken along: the panel at the right is as wide as it is from the pointer to the window's right edge, and where it stands at the left of the panes (the list is at the
    /// right) as it is from where it begins to the pointer. Letting go ends it.
    pub(super) fn drag_docks(&mut self, event: &MouseMoveEvent, window_width: f32, cx: &mut Context<Self>) {
        if !self.files.resizing {
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            self.files.resizing = false;
            self.touch(cx);
            cx.notify();
            return;
        }
        // The sidebar, when there is one at the right (`tabs_side`), is what the panel is measured from, so the list stands between the panel and the window's edge.
        let edges = self.list_edges(window_width);
        let avail = window_width - edges.list();
        let margins = self.margins(window_width);
        let least = self.panes_least(window_width, avail, margins);
        let pointer = crate::scale::design(f32::from(event.position.x));
        // The pointer is the panel's left side where it stands at the right, and its right side where it stands at the left of the panes (the list is at the right, `tabs_side::files_width_at`).
        let wanted = tabs_side::files_width_at(self.files_edge(window_width), pointer, window_width, edges, margins);
        let width = if self.files_column() {
            drag_panel(wanted, avail, margins, least, FILES_INITIAL)
        } else {
            dragged_width_with(wanted, avail, margins, least)
        };
        if let Some(share) = share_of(width, (avail - margins.across()).max(0.0)) {
            self.files.width = Some(Made::Share(share));
        }
        cx.notify();
    }

    /// The edge of the tree inside the Files tab is being taken along: the tree is as wide as the pointer is from the panel's left side, kept in the tree's range (`tree_width`). Letting go ends it.
    pub(super) fn drag_tree(&mut self, event: &MouseMoveEvent, window_width: f32, cx: &mut Context<Self>) {
        if !self.files.tree_resizing {
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            self.files.tree_resizing = false;
            self.touch(cx);
            cx.notify();
            return;
        }
        let (left, panel) = if let Some((true, sheet)) = self.files.fill_stood {
            (sheet.x, sheet.w)
        } else {
            let Some(left) = self.files_left(window_width) else { return };
            (left, self.files.drawn.get())
        };
        let pointer = crate::scale::design(f32::from(event.position.x));
        self.files.tree_width = Some(tree_width(Some(pointer - left), panel));
        cx.notify();
    }

    /// Where the panel's left side is across the window, as the last frame drew it: none while it is not drawn.
    pub(super) fn files_left(&self, window_width: f32) -> Option<f32> {
        let width = self.files.drawn.get();
        (width > 0.0).then(|| {
            tabs_side::room((window_width, 1000.0), self.list_edges(window_width), 0.0, width, self.margins(window_width), self.files_edge(window_width)).files.map_or(0.0, |rect| rect.x)
        })
    }

    /// A width in points that a layout from before the share kept is turned into a share of the room, once there is a room to measure it by: the first frame of the window does it, and the layout
    /// keeps the share from then on.
    pub(super) fn settle_made_width(&mut self, window_width: f32) {
        let Some(Made::Points(points)) = self.files.width else { return };
        // A width that is no number above nothing says no width: the panel begins as it does.
        if !(points.is_finite() && points > 0.0) {
            self.files.width = None;
            return;
        }
        let avail = window_width - self.list_edges(window_width).list();
        let room = (avail - self.margins(window_width).across()).max(0.0);
        if let Some(share) = share_of(points, room) {
            self.files.width = Some(Made::Share(share));
        }
    }

    /// A click on a line of the files: a folder opens or closes, and a file is read in the panel, at the right of the tree, whether it has changed or not: what changed in a file is the Changes
    /// tab's to show (the name of a file is put on the line of the pane from the menu of the file, and from there).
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
        self.preview_open(path, window, cx);
    }

    /// The copy of an open folder at the top of the list was pressed (b5188): the folder is shut as its own row shuts it, and the list comes back to the folder's row, under the folders it is in, with the
    /// row picked as a press of the row itself picks it. The rows that stood under the copy are gone, and the place where the list stood would show rows that were never near it.
    pub(super) fn files_fold_from_top(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        self.file_clicked(path, true, window, cx);
        if let Some(line) = self.files.tree.as_ref().and_then(|tree| tree.line_of(path)) {
            self.scroll_files_to(line, cx);
            let list = self.files_list(cx);
            list.update(cx, |list, cx| list.set_selected_index(Some(line), cx));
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
        if self.find_assistant_file(window, cx) { return }
        // What a machine over there has is looked through there: until the link is up there is nothing to look through, and the key says so.
        if self.machine.is_some() && self.far.is_none() {
            self.say_plain_here(crate::reasons::Reason::FindFileNotConnected.at(crate::reasons::Spot::Notice).to_string(), cx);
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
        let field = cx.new(|cx| Field::new(tr!("Find a file"), theme, 12.5, window, cx));
        cx.subscribe_in(&field, window, |this, _, _: &FieldEvent, _, cx| this.search_changed(cx)).detach();
        // The ends and the pages of the files that were found are the keys of the list under the line, which the line has no use for (`Field::list_keys`); the arrows are `search_key`'s.
        let this = cx.weak_entity();
        field.update(cx, |field, _| field.list_keys(move |key, _, cx| this.update(cx, |this, cx| this.found_list_key(key, cx)).unwrap_or(false)));
        self.files.search = Some(field.clone());
        field
    }

    /// The pick goes to an end of the files that were found, or a page on, from the line they were looked for in. Not used where nothing was found: the key is the line's then.
    fn found_list_key(&mut self, key: &'static str, cx: &mut Context<Self>) -> bool {
        if self.files.found.is_empty() {
            return false;
        }
        self.files.pick = controls::step(self.files.pick, key, self.files.found.len(), controls::PAGE);
        self.files.results.scroll_to_item(self.files.pick);
        cx.notify();
        true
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
        // A read that failed is asked for again when its time is up, and not at every key.
        let due = self.files.index_failed.as_ref().filter(|failed| failed.root == root).is_none_or(files_read::IndexFailure::is_due);
        if stale && due && self.files.reading.is_none() {
            self.read_index(root, cx);
        }
        self.search_now(&query);
        cx.notify();
    }

    /// Reads the files of a project, out of the way of the window.
    pub(super) fn read_index(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        let far = self.far.clone();
        self.files.reading_slow = Some(crate::controls::SlowWatch::begin(cx));
        self.files.reading = Some(cx.spawn(async move |this, cx| {
            let listed = files_read::read_files_later(cx.background_executor(), far, root.clone()).await;
            let _ = this.update(cx, |this, cx| this.index_read(root, listed, cx));
        }));
    }

    /// The button of a search whose read of the files takes too long, or did not come back with a list: the read that stands still is let go of, so that what it finds lands on nothing, what was told of
    /// a failure is forgotten, and the files are read once more.
    pub(super) fn search_again(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf()) else {
            return;
        };
        self.files.reading = None;
        self.forget_files_failure(&root);
        self.read_index(root, cx);
        cx.notify();
    }

    /// Looks, in the files that were read, for what goes with the query. Before the files of the project have been read, or
    /// have come from another computer, what the folders that the tree has read hold is looked through instead, so that what
    /// is typed is answered at once (the panel says that the rest is on its way).
    pub(super) fn search_now(&mut self, query: &str) {
        let Some(root) = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf()) else {
            return;
        };
        if self.files.index.as_ref().is_none_or(|index| index.root != root || index.partial) {
            let known = self.files.tree.as_ref().map(|tree| tree.known_files()).unwrap_or_default();
            self.files.index = Some(FilesIndex { root, files: Arc::new(known), at: Instant::now(), partial: true });
        }
        self.files.find_in_index(query);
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
    /// text: Enter names the file that is picked, Esc takes the words back
    /// (with none, it gives the keyboard back to the pane, as the tree's does),
    /// and the arrows pick another.
    pub(super) fn search_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => {
                let typed = self.files.search.as_ref().is_some_and(|field| !field.read(cx).text().is_empty());
                if typed {
                    self.end_search(window, cx);
                } else {
                    self.escape_from_the_panel(event, window, cx);
                }
            }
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

    /// A file that was found is clicked: it is read in the panel, as in the tree, and the words that found it are cleared so that the tree is there
    /// with the file's row (Enter names it on the line of the pane).
    pub(super) fn found_clicked(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        self.file_clicked(path, false, window, cx);
        if let Some(field) = self.files.search.clone() {
            field.update(cx, |field, cx| field.clear(window, cx));
        }
    }

    /// Opens the Files panel if it is shut and puts the keyboard on the tree's selected row (or the first row), or in the
    /// search box when a file search is active.
    pub fn focus_files_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.card.assistant.is_some() {
            window.focus(&self.card_stop_handle("assistant-files-folder", cx), cx);
            return;
        }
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

    /// A letter typed on the Files tree: the letters that come within half a second of each other are a word, and the pick goes to the first row from the one that is picked whose name begins with it (the row that
    /// is picked counts; the same letter again goes to the next, `files_view::type_ahead_pick`; b5201). True when it did, and the key is used up; a word that no row begins with is left to whoever else may use the key.
    fn files_tree_letter(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let Some(letter) = files_view::typed_letter(&event.keystroke) else { return false };
        let Some(list) = self.files.list.clone() else { return false };
        let len = self.files.list_rows;
        if len == 0 {
            return false;
        }
        let current = list.read(cx).selected_index().unwrap_or(0).min(len - 1);
        // The name of a row is what its line says (a chain of folders is `a/b/c`), and a stop that is no file or folder has none.
        let name_of = |row: usize| {
            let entry = list.read(cx).entry(row)?;
            files_list::is_path(&entry.item().id).then(|| entry.item().label.to_string())
        };
        let typed = self.files.typed.hear(letter, crate::widgets::now()).to_string();
        let Some(next) = files_view::type_ahead_pick(&typed, current, len, name_of) else { return false };
        list.update(cx, |list, cx| {
            list.set_selected_index(Some(next), cx);
            files_list::reveal_row(list, next);
        });
        cx.stop_propagation();
        cx.notify();
        true
    }

    /// Handles keyboard navigation inside the Files tree: Up/Down/Home/End/PageUp/PageDown walk the rows, a letter goes to the next row that begins with it,
    /// Left/Right fold and unfold a folder (or move to the parent folder), Enter and Space open the file or toggle the folder, and Esc
    /// gives the keyboard back to the pane (`escape_from_the_panel`: where the panel fills the window it puts the panel back).
    pub(super) fn files_tree_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // A letter that the key typed, whatever the layout (and with AltGr, which is Control and Alt held together), goes to the next file or folder that begins with it.
        if self.files_tree_letter(event, cx) {
            return;
        }
        // ⌘A (Ctrl+A on a PC) picks every file of the tree, to be added to a prompt together (b5202). The other chords are the keymap's.
        let held = event.keystroke.modifiers;
        if event.keystroke.key == "a" && held.secondary(cx) && !held.shift && !held.alt && self.files.list_rows > 0 {
            self.files_pick_all(cx);
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if held.platform || held.control || held.alt {
            return;
        }
        let Some(list) = self.files.list.clone() else { return };
        let len = self.files.list_rows;
        if len == 0 {
            if event.keystroke.key == "escape" {
                self.escape_from_the_panel(event, window, cx);
                cx.stop_propagation();
                cx.notify();
            }
            return;
        }
        let current = list.read(cx).selected_index().unwrap_or(0).min(len - 1);
        let key = event.keystroke.key.as_str();
        // Shift with Home or End goes to that end as the key does, and picks the files on the way, as a Shift-click picks a run (b5202).
        if held.shift && matches!(key, "home" | "end") {
            let picked = list.read(cx).entry(current).and_then(|entry| {
                let id = entry.item().id.clone();
                (files_list::is_path(&id) && !entry.is_folder()).then(|| PathBuf::from(id.as_ref()))
            });
            self.files_pick_to_end(picked, key == "end", cx);
        }
        if matches!(key, "up" | "down" | "home" | "end")
            && let Some(next) = controls::walk(key, current, len, event.is_held)
        {
            list.update(cx, |list, cx| {
                list.set_selected_index(Some(next), cx);
                files_list::reveal_row(list, next);
            });
            cx.stop_propagation();
            cx.notify();
            return;
        }
        match key {
            "pageup" | "pagedown" => {
                let next = crate::controls::walk_page(key, current, len, crate::controls::PAGE).unwrap_or(current);
                list.update(cx, |list, cx| {
                    list.set_selected_index(Some(next), cx);
                    files_list::reveal_row(list, next);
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
                                files_list::reveal_row(list, ix);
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
                            files_list::reveal_row(list, current + 1);
                        });
                    }
                }
            }
            // What is picked is let go first, and the keyboard stays on the tree; the next Esc gives it back to the pane (b5202), or puts the panel back where it fills the window.
            "escape" if !self.files_chosen().is_empty() => self.choice_clear(cx),
            "escape" => {
                self.escape_from_the_panel(event, window, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl FilesPanel {
    /// What goes with `query` among the files of the index, the best first, and how many went in all. The search is asked again at every key, over a list that may hold hundreds of thousands of paths, so what the last
    /// key's words went with is kept for this key's (`file_find::Narrowing`): a key that adds a letter looks at those paths and not at the whole list.
    fn find_in_index(&mut self, query: &str) {
        let (found, all) = match &self.index {
            Some(index) => {
                self.narrowing.is_for(&index.files);
                self.narrowing.find_counted(&index.files, query, FOUND_MOST)
            }
            None => (Vec::new(), 0),
        };
        self.found = found;
        self.found_all = all;
        self.pick = self.pick.min(self.found.len().saturating_sub(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_keep_an_explicit_midpoint_when_reopened() {
        let room = 1000.0;
        let (ratio, points) = Made::saved(Some(Made::Share(0.5)));
        let saved = Made::of_saved(ratio, points);
        assert_eq!(panel_width(saved, room, true), room / 2.0);
        assert_eq!(panel_width(saved, room * 2.0, true), room);
        assert_eq!(panel_width(None, room, true), panel_width(None, room * 2.0, true));
    }

    /// What the panel, the panes and the gaps between them share in a window that has `avail` of width less its sidebar.
    fn room(avail: f32) -> f32 {
        avail - 2.0 * INSET
    }

    /// A width that the panel is wanted at in the sums below: more than its least, so that it has width to give up. The sums do not depend on which (`panel_width_tests` has the rule's own numbers).
    const WANTED: f32 = 400.0;

    #[test]
    fn the_panes_are_given_what_is_left_and_a_panel_that_is_closed_takes_no_room() {
        // Nothing open: the panes have it all.
        assert_eq!(fit_docks(1320.0, None), 0.0);
        // Open, in a window that has room for it and the panes: as wide as it was wanted.
        assert_eq!(fit_docks(1320.0, Some(WANTED)), WANTED);
        // The panes are left exactly their least when it is just enough.
        let just = PANES_LEAST + 2.0 * INSET + WANTED + GAP;
        assert_eq!(fit_docks(just, Some(WANTED)), WANTED);
    }

    // The table that said how wide the panes are left in three windows with the panel at the right as it began (280) and at its least (240) is gone (his A1089a, rule 8): it pinned the size of the old
    // panel in every window. The panel is half of the room now, and `panel_width_tests` has the table of the new rule for the same three windows.

    #[test]
    fn a_window_too_narrow_for_the_panes_makes_the_panel_narrower_and_then_puts_it_away() {
        // The panes would have less than their least, by less than the panel can give (what it was wanted at, less its least): the panel is made narrower, so that the panes have what they need.
        let a_little_short = PANES_LEAST + 2.0 * INSET + WANTED + GAP - 3.0;
        let right = fit_docks(a_little_short, Some(WANTED));
        assert!((right - (WANTED - 3.0)).abs() < 0.01, "{right}");
        let panes = room(a_little_short) - (right + GAP);
        assert!((panes - PANES_LEAST).abs() < 0.01, "{panes}");
        // Short by more than it can give: it is put away, whole.
        let short = PANES_LEAST + 2.0 * INSET + GAP + PANEL_LEAST - 1.0;
        assert_eq!(fit_docks(short, Some(WANTED)), 0.0);
        // A window with no room for the panes at all has no panel; it never goes below nothing.
        assert_eq!(fit_docks(0.0, Some(WANTED)), 0.0);
        assert_eq!(fit_docks(f32::EPSILON, Some(PANEL_LEAST)), 0.0);
    }

    #[test]
    fn the_column_of_the_tabs_stays_in_a_narrow_window_and_the_files_at_the_right_are_what_gives_way() {
        // (the column, the files) as they are drawn in a window this wide with the tabs in the column and the files open.
        let drawn_at = |window: f32| {
            let column = crate::sidebar::width(window, true, None);
            (column, fit_docks(window - column, Some(WANTED)))
        };
        // 1100 points: the column is drawn, the files keep their width and the panes have more than their least.
        let (column, files) = drawn_at(1100.0);
        assert_eq!((column, files), (crate::sidebar::WIDTH, WANTED));
        assert!(room(1100.0 - column) - (files + GAP) >= PANES_LEAST);
        // Narrower, by what the files can give (what they were wanted at, less their least): the files are made as much
        // narrower as the panes are short of their least, and the column is not touched.
        let snug = PANES_LEAST + 2.0 * INSET + WANTED + GAP + crate::sidebar::WIDTH - 2.0;
        let (column, files) = drawn_at(snug);
        assert_eq!(column, crate::sidebar::WIDTH);
        let short = PANES_LEAST - (room(snug - column) - (WANTED + GAP));
        assert!(short > 0.0 && (files - (WANTED - short)).abs() < 0.01 && files >= PANEL_LEAST, "{files} short by {short}");
        // Narrower than that they are not made narrower than their least: they go, and the column stays.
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
    fn the_panel_never_leaves_the_panes_less_than_their_least_whatever_is_wanted() {
        for avail in (400..1600).step_by(7) {
            for wanted in [None, Some(PANEL_LEAST), Some(500.0), Some(380.0), Some(900.0)] {
                let drawn = fit_docks(avail as f32, wanted);
                // What is drawn is drawn at least as wide as its least, and no wider than it was wanted.
                assert!(drawn == 0.0 || (drawn >= PANEL_LEAST - 0.01 && drawn <= wanted.unwrap_or(0.0) + 0.01), "{avail}: {drawn}");
                let panes = room(avail as f32) - if drawn > 0.0 { drawn + GAP } else { 0.0 };
                assert!(panes >= PANES_LEAST - 0.01 || drawn == 0.0, "{avail}: {drawn} leaves {panes}");
                // A panel that is not open is never drawn.
                assert!(wanted.is_some() || drawn == 0.0);
            }
        }
    }

    // The tests of the width that is wanted and of the edge that is dragged, with the half of the window as their most, are gone (his A1089a, rule 8): the panel has no most now but what the panes
    // leave, and what is wanted is a share of the room. `panel_width_tests` has both rules.

    #[test]
    fn the_panel_is_taken_away_before_it_is_made_narrower_than_its_least() {
        // The window is `short` of points short of the room that the panel and the panes ask for.
        let window = |short: f32| PANES_LEAST + 2.0 * INSET + WANTED + GAP - short;
        let can_give = WANTED - PANEL_LEAST;
        for short in [0.0, 1.0, can_give] {
            let right = fit_docks(window(short), Some(WANTED));
            assert!((right - (WANTED - short)).abs() < 0.01 && right >= PANEL_LEAST - 0.01, "short by {short}: {right}");
        }
        for short in [can_give + 0.5, can_give + 10.0, can_give + 64.0] {
            let right = fit_docks(window(short), Some(WANTED));
            assert_eq!(right, 0.0, "short by {short}: it goes, it is not drawn {} wide", WANTED - short);
        }
    }

    /// A first head that is at the window's corner needs more of the panes than their least (`panes_least`), and what it needs comes off the panel, as the least of the panes always did: the
    /// panel is made narrower by what the head is short of, as far as its least, and then it goes.
    #[test]
    fn a_first_head_that_needs_more_than_the_least_panes_takes_the_room_from_the_panel() {
        use super::super::one_surface::GROUND;
        let at_the_corner = PANES_LEAST + 200.0;
        let panes_of = |avail: f32, files: f32| avail - GROUND.across() - (files + GROUND.between);
        // The room is just enough: Files is as wide as it was wanted, and a point short of it Files is a point narrower, the panes still what the head needs.
        let just = at_the_corner + GROUND.across() + WANTED + GROUND.between;
        assert_eq!(fit_docks_for(just, GROUND, Some(WANTED), at_the_corner), WANTED);
        let files = fit_docks_for(just - 1.0, GROUND, Some(WANTED), at_the_corner);
        assert!((files - (WANTED - 1.0)).abs() < 0.01, "{files}");
        assert!((panes_of(just - 1.0, files) - at_the_corner).abs() < 0.01);
        // As narrow as its least lets it be, and then it goes whole.
        let can_give = WANTED - PANEL_LEAST;
        let files = fit_docks_for(just - can_give, GROUND, Some(WANTED), at_the_corner);
        assert!((files - PANEL_LEAST).abs() < 0.01, "{files}");
        assert_eq!(fit_docks_for(just - can_give - 0.5, GROUND, Some(WANTED), at_the_corner), 0.0);
        // Nothing open takes nothing, whatever the head asks.
        assert_eq!(fit_docks_for(just - 300.0, GROUND, None, at_the_corner), 0.0);
    }

    #[test]
    fn a_panel_that_is_dragged_leaves_the_first_head_what_it_needs() {
        use super::super::one_surface::GROUND;
        let at_the_corner = PANES_LEAST + 200.0;
        let avail = 1000.0;
        // Files dragged wide: the panes keep what the head at the corner needs.
        let most = avail - GROUND.across() - at_the_corner - GROUND.between;
        assert_eq!(dragged_width_with(900.0, avail, GROUND, at_the_corner), most);
        // The plain least asks what it always did, and the panel is wider where the head asks for less.
        let plain = avail - GROUND.across() - PANES_LEAST - GROUND.between;
        assert_eq!(dragged_width_with(900.0, avail, GROUND, PANES_LEAST), plain);
        assert!(plain > most);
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
            (sessions.open, (files.open, files.width))
        };
        // The width of a layout from before the share is a width in points, until a frame makes it a share.
        let points = |width: f32| Some(Made::Points(width));
        // Nothing was shown, and nothing is.
        assert_eq!(read(&State::default()), (false, (false, None)));
        // A card that showed the files or the changes is the panel at the right, with its width.
        assert_eq!(read(&layout(true, None, None, false, None)), (false, (true, None)));
        assert_eq!(read(&layout(true, Some(300.0), Some("changes"), false, None)), (false, (true, points(300.0))));
        // A card that showed the sessions is no panel at the right (the width it had is let go), and the sessions open at no start. Mended to the new fact (his A1089a, rule 8):
        // they were open, as the group `Earlier` was.
        assert_eq!(read(&layout(true, Some(300.0), Some("sessions"), false, None)), (false, (false, None)));
        // A card that was shut stays shut, whatever view it had.
        assert_eq!(read(&layout(false, Some(300.0), Some("sessions"), false, None)), (false, (false, None)));
        // A layout of now: the files keep theirs, and the key of the sessions (the group is gone) moves nothing.
        assert_eq!(read(&layout(true, Some(260.0), Some("changes"), true, None)), (false, (true, points(260.0))));
        assert_eq!(read(&layout(false, None, None, true, None)), (false, (false, None)));
    }

    /// His A1089a: the sessions had a panel of their own with a width, and a layout that still says `sessions_width` is read without a word and the width changes nothing: the panel at the
    /// right is what it would be without it, and the sessions are open or shut as the layout said.
    #[test]
    fn the_width_of_the_old_sessions_panel_is_read_and_let_go() {
        let read = |state: &State| {
            let (sessions, files) = docks_saved(state);
            (sessions.open, (files.open, files.width))
        };
        for (sessions, files) in [(false, false), (true, false), (false, true), (true, true)] {
            let plain = State { sessions, files, files_width: Some(320.0), ..State::default() };
            let old = State { sessions_width: Some(300.0), ..plain.clone() };
            assert_eq!(read(&old), read(&plain), "sessions {sessions}, files {files}");
        }
        let text = r#"{"server_id":7,"active":0,"tabs":[],"sessions":true,"sessions_width":290.0,"files":true,"files_width":333.0}"#;
        let state: State = serde_json::from_str(text).expect("a layout with the old width is read");
        // Mended to the new fact (rule 8): the key `sessions` is read and let go with the group it opened, so the sessions are shut at the start whatever it said.
        assert_eq!(read(&state), (false, (true, Some(Made::Points(333.0)))));
    }

    /// His A1089a: a `state.json` of a window that had the group `Earlier` open (the keys `sessions` and `earlier_open`, and the width of the panel
    /// before it) loads without a word, the sessions are shut at its start, and the layout the window writes after it says none of those keys.
    #[test]
    fn a_layout_that_had_the_group_earlier_open_is_read_without_a_word_and_written_without_its_keys() {
        let text = r#"{"server_id":7,"active":0,"tabs":[],"sessions":true,"earlier_open":true,"sessions_width":290.0,"sessions_folded":true,"sidebar_split":0.4}"#;
        let state: State = serde_json::from_str(text).expect("a layout with the old keys is read");
        assert!(state.sessions && state.earlier_open, "the keys are read");
        assert!(!docks_saved(&state).0.open, "and the sessions are shut at the start");
        let written = serde_json::to_string(&State { sessions: false, sessions_width: None, sessions_folded: false, earlier_open: false, sidebar_split: None, ..state }).unwrap();
        for gone in ["\"sessions\"", "earlier_open", "sessions_width", "sessions_folded", "sidebar_split", "list_past_off"] {
            assert!(!written.contains(gone), "{gone} is not written any more: {written}");
        }
    }

    #[test]
    fn the_fold_and_the_split_of_the_old_sessions_section_are_read_and_change_neither_panel() {
        // `sessions_folded` and `sidebar_split` were the Sessions section's under the tabs. The section is gone (the list ends with the group
        // `Earlier`), so a layout that still says them is read and the panels are what they would be without them.
        let read = |state: &State| {
            let (sessions, files) = docks_saved(state);
            (sessions.open, (files.open, files.width))
        };
        for (sessions, files) in [(false, false), (true, false), (false, true), (true, true)] {
            let plain = State { sessions, files, files_width: Some(320.0), ..State::default() };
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

// The tree through a burst of new and renamed files: what a wake in the middle of a reading is answered with, and what stays where it was.
#[cfg(all(test, feature = "offscreen"))]
#[path = "files_burst_tests.rs"]
mod files_burst_tests;

// The same in a big project, in a window that is drawn: the picked row kept in sight, a project left while it is read, and the files of each Thread through both.
#[cfg(all(test, feature = "offscreen"))]
#[path = "files_burst_large_tests.rs"]
mod files_burst_large_tests;

// A folder that a person opens or shuts moves over a moment while the tree itself stays whole, and where motion is not wanted it opens at once.
#[cfg(all(test, feature = "offscreen"))]
#[path = "files_unfold_window_tests.rs"]
mod files_unfold_window_tests;

// The tree of a window lists what git leaves out as `show_ignored_files` says, and follows the key while the panel is open (pack_wv_set_links item 8).
#[cfg(all(test, feature = "offscreen"))]
#[path = "files_ignored_tests.rs"]
mod files_ignored_tests;

// A pane in a folder on a mount that does not answer holds no window (`files_rooted`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "files_stuck_tests.rs"]
mod files_stuck_tests;

// What a key of the panel's search looks at: the paths that went with the words of the key before.
#[cfg(test)]
#[path = "files_search_narrowing_tests.rs"]
mod files_search_narrowing_tests;

// The listening to the folder of a project is begun on a thread of the disk's own: a frame does not wait for a folder that does not answer.
#[cfg(test)]
#[path = "files_listen_tests.rs"]
mod files_listen_tests;

// The files that are picked in a project on another computer, when its folders are read again: the ones that are gone from a folder that said what it has are let go of, and no other.
#[cfg(all(test, feature = "offscreen"))]
#[path = "files_far_picks_tests.rs"]
mod files_far_picks_tests;
