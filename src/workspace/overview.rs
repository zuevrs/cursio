//! All the tabs at once, as small cards, each with a live miniature of what its screen shows. With six agents going the
//! one that needs you is found by seeing it, and not by reading names.
//!
//! It is a panel over the panes, under the bar, with the panes dimmed behind it. While it is open the cards are made
//! again every half second (the tabs go on working); closed, there is no timer and no miniature is made. Only the
//! rows of cards that are in view are drawn, so that forty tabs open as quickly as six.

use super::*;
use crate::theme::{mix, to_hsla};
use crate::thumb;
use gpui_kit::{BorderStyle, Bounds, ContentMask, Corners, Div, Pixels, fill, quad, size};

/// The cards of the Board: their facts, their buttons, and what is read for them.
mod board;

/// How wide a card is let be: the grid has as many columns as fit at the least, and the cards fill the width up to the
/// most.
const CARD_MIN: f32 = 220.0;
const CARD_MAX: f32 = 280.0;
const CARD_GAP: f32 = 12.0;
/// The room between the panel's edge and the cards.
const PANEL_PAD: f32 = 24.0;
/// The room under the last row, for the line of keys.
const FOOT_ROOM: f32 = PANEL_PAD + 14.0;
/// The strip the line of keys is on: lower than the room under the last row, so that the last row stands clear of it.
const FOOT_BAR: f32 = 28.0;
/// How much of the panes behind the panel hides: all but a shade.
const VEIL: f32 = 0.95;
/// The row under the picture: the mark, the title, how it stands, the close button.
const TITLE_HEIGHT: f32 = 34.0;
/// The picture of a card is 16 wide to 10 high.
const PICTURE_RATIO: f32 = 0.625;
const CARD_CORNER: f32 = 10.0;
/// How often the miniatures are made again while the overview is open.
const REPAINT_EVERY: Duration = Duration::from_millis(500);
/// How the cards come up: the first few start this far apart (the rest come with the last of them, so that forty tabs are
/// no longer a wait than eight), and each starts a little under its size.
const ENTER_STEP: Duration = Duration::from_millis(20);
const ENTER_STAGGERED: usize = 8;
const ENTER_FROM: f32 = 0.96;
/// How long it takes to go: fast, since a card was just picked and the person wants the tab.
const EXIT: Duration = widgets::Motion::FAST;

/// How far along its way a card is when the overview was opened `entered` ago, or began to close `leaving` ago: 0 is not
/// yet, 1 is whole and in its place. They come one after the other, and go all together. Where motion is not wanted (`on`
/// is false) they are whole from the first frame.
pub(super) fn card_way(on: bool, entered: Duration, leaving: Option<Duration>, ix: usize) -> f32 {
    if !on {
        return 1.0;
    }
    match leaving {
        Some(gone) => 1.0 - (gone.as_secs_f32() / EXIT.as_secs_f32()).min(1.0),
        None => {
            let total = widgets::stagger_total(ENTER_STAGGERED, ENTER_STEP, widgets::FADE);
            let done = (entered.as_secs_f32() / total.as_secs_f32()).min(1.0);
            widgets::stagger(done, ix, ENTER_STAGGERED, ENTER_STEP, widgets::FADE)
        }
    }
}

/// How much of the veil over the panes there is, by the same clock: it is there as the first card comes, and goes with them.
pub(super) fn veil_way(on: bool, entered: Duration, leaving: Option<Duration>) -> f32 {
    if !on {
        return 1.0;
    }
    match leaving {
        Some(gone) => 1.0 - widgets::settle((gone.as_secs_f32() / EXIT.as_secs_f32()).min(1.0)),
        None => widgets::settle((entered.as_secs_f32() / widgets::FADE.as_secs_f32()).min(1.0)),
    }
}

/// Whether the overview is still coming or going, and so wants another frame: nothing else asks for one, and once it
/// has stopped asking there is no timer and no animation left running.
pub(super) fn is_moving(on: bool, entered: Duration, leaving: Option<Duration>) -> bool {
    on && match leaving {
        Some(gone) => gone < EXIT,
        None => entered < widgets::stagger_total(ENTER_STAGGERED, ENTER_STEP, widgets::FADE),
    }
}

/// How many cards lie in a row of a panel `width` wide, and how wide each is: as many as fit at the least width, filling
/// the room up to the most. A window narrower than a card gets one, as wide as the window.
pub(super) fn columns_for(width: f32) -> (usize, f32) {
    let cols = (((width + CARD_GAP) / (CARD_MIN + CARD_GAP)).floor() as usize).max(1);
    let card = (width - CARD_GAP * (cols - 1) as f32) / cols as f32;
    (cols, if width < CARD_MIN { width.max(1.0) } else { card.clamp(CARD_MIN, CARD_MAX) })
}

/// Which way an arrow goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    Left,
    Right,
    Up,
    Down,
}

/// Where an arrow takes the keyboard among `count` cards that lie `cols` to a row. Left and right go card by card and
/// wrap round the whole grid; up and down go by rows and wrap round the column: past the last row it is the first, and
/// where the row that is gone to is short, its last card is.
pub(super) fn step(at: usize, count: usize, cols: usize, way: Way) -> usize {
    if count == 0 {
        return 0;
    }
    let cols = cols.clamp(1, count);
    let at = at.min(count - 1);
    let last_row = (count - 1) / cols;
    match way {
        Way::Left => (at + count - 1) % count,
        Way::Right => (at + 1) % count,
        Way::Down if at + cols < count => at + cols,
        // On the last row: round to the top of the column. Above it, and the row below is short: its last card.
        Way::Down if at / cols == last_row => at % cols,
        Way::Down => count - 1,
        Way::Up if at >= cols => at - cols,
        Way::Up => (last_row * cols + at).min(count - 1),
    }
}

    /// Where an arrow takes the keyboard among the four columns of the agent Kanban board.
    /// Up and down move within the current column and wrap; left and right jump to the nearest non-empty column in that
    /// direction (wrapping around) at the same row index, clamped to that column's length.
    pub(super) fn step_board(by_col: &[Vec<usize>; 4], at: usize, way: Way) -> usize {
        let non_empty: Vec<usize> = (0..4).filter(|&c| !by_col[c].is_empty()).collect();
        if non_empty.is_empty() {
            return 0;
        }
        let (col, row) = (0..4)
            .find_map(|c| by_col[c].iter().position(|&ix| ix == at).map(|r| (c, r)))
            .unwrap_or((non_empty[0], 0));
        match way {
            Way::Up => {
                let members = &by_col[col];
                if members.is_empty() {
                    return by_col[non_empty[0]][0];
                }
                members[(row + members.len() - 1) % members.len()]
            }
            Way::Down => {
                let members = &by_col[col];
                if members.is_empty() {
                    return by_col[non_empty[0]][0];
                }
                members[(row + 1) % members.len()]
            }
            Way::Left => {
                for step_idx in 1..=4 {
                    let next_col = (col + 4 - step_idx) % 4;
                    let members = &by_col[next_col];
                    if !members.is_empty() {
                        return members[row.min(members.len() - 1)];
                    }
                }
                at
            }
            Way::Right => {
                for step_idx in 1..=4 {
                    let next_col = (col + step_idx) % 4;
                    let members = &by_col[next_col];
                    if !members.is_empty() {
                        return members[row.min(members.len() - 1)];
                    }
                }
                at
            }
        }
    }

/// The rows (first, and one past the last) that show in a room `room` high when the grid is scrolled `top` down, with
/// rows of `row_h`: the ones that are even partly in view.
pub(super) fn visible_rows(top: f32, room: f32, row_h: f32, rows: usize) -> (usize, usize) {
    if rows == 0 || row_h <= 0.0 {
        return (0, 0);
    }
    let first = ((top.max(0.0) / row_h).floor() as usize).min(rows - 1);
    let last = (((top + room).max(0.0) / row_h).ceil() as usize).clamp(first + 1, rows);
    (first, last)
}

/// How the overview lays out the tabs: the grid of miniatures, or the four columns of the agent Kanban board.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum ViewMode {
    #[default]
    Grid,
    Board,
}

impl ViewMode {
    /// What the layout of the window keeps of it (`State::overview`): a word for the Board, and nothing for the grid, which is
    /// what a layout without the word is.
    pub(super) fn saved(self) -> Option<String> {
        (self == ViewMode::Board).then(|| "board".to_string())
    }

    /// The layout a kept word stands for. Anything else (no word, or one that a newer Cursio wrote) is the grid.
    pub(super) fn from_saved(word: Option<&str>) -> ViewMode {
        match word {
            Some("board") => ViewMode::Board,
            _ => ViewMode::Grid,
        }
    }
}

thread_local! {
    /// How the overview was last laid out, so that the person who picked the Board finds it there at the next opening, from
    /// the keys as from the bar. It is the person's choice and not a window's, so every window of the program shares it
    /// (they all run on the one thread that draws). It is empty until a layout is chosen or a window that was kept reads its own
    /// in (`seed_mode`), and what the window keeps for next time is this (`State::overview`).
    static LAST_MODE: Cell<Option<ViewMode>> = const { Cell::new(None) };
}

/// The layout the overview opens in: the one it was last left in.
pub(super) fn remembered_mode() -> ViewMode {
    LAST_MODE.with(Cell::get).unwrap_or_default()
}

fn remember_mode(mode: ViewMode) {
    LAST_MODE.with(|last| last.set(Some(mode)));
}

/// A window that was kept begins with the layout it was left in. The first to say wins: a second window (another computer's) that
/// opens after the person has chosen is not to take the choice back, and a choice made since is the one that is kept.
pub(super) fn seed_mode(saved: Option<&str>) {
    LAST_MODE.with(|last| {
        if last.get().is_none() {
            last.set(Some(ViewMode::from_saved(saved)));
        }
    });
}

/// Which column of the agent Kanban board a tab belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Column {
    NeedsInput,
    Working,
    ReviewReady,
    IdleDone,
}

impl Column {
    pub(super) const ALL: [Column; 4] = [
        Column::NeedsInput,
        Column::Working,
        Column::ReviewReady,
        Column::IdleDone,
    ];

    pub(super) fn label(self) -> &'static str {
        match self {
            Column::NeedsInput => "Needs Input",
            Column::Working => "Working",
            Column::ReviewReady => "Review Ready",
            Column::IdleDone => "Idle / Done",
        }
    }

    pub(super) fn probe_name(self) -> &'static str {
        match self {
            Column::NeedsInput => "overview-col-needs-input",
            Column::Working => "overview-col-working",
            Column::ReviewReady => "overview-col-review-ready",
            Column::IdleDone => "overview-col-idle-done",
        }
    }
}

/// Places a tab into one of the four Kanban columns from its panes' agent looks, whether any pane asks for attention,
/// and how many uncommitted files its project has.
pub(super) fn classify_tab(looks: &[rail::Look], attention: bool, dirty_files: usize) -> Column {
    if attention || looks.iter().any(|look| matches!(look, rail::Look::Waiting | rail::Look::Error)) {
        Column::NeedsInput
    } else if looks.contains(&rail::Look::Working) {
        Column::Working
    } else if dirty_files > 0 {
        Column::ReviewReady
    } else {
        Column::IdleDone
    }
}

/// What the Board button of the bar counts: how many tabs wait for the person (an agent asks, or failed) and how many have
/// work to look over (the agent is done and the folder has changes), so that the bar says without the Board being open
/// whether anything wants a person.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Alerts {
    pub(super) asking: usize,
    pub(super) review: usize,
}

impl Alerts {
    /// The tabs, counted by the column each is in.
    pub(super) fn of(columns: impl IntoIterator<Item = Column>) -> Alerts {
        columns.into_iter().fold(Alerts::default(), |mut found, column| {
            match column {
                Column::NeedsInput => found.asking += 1,
                Column::ReviewReady => found.review += 1,
                Column::Working | Column::IdleDone => {}
            }
            found
        })
    }

    pub(super) fn total(self) -> usize {
        self.asking + self.review
    }

    /// Whether one of them is a question: that is a louder badge than work that waits to be looked at.
    pub(super) fn urgent(self) -> bool {
        self.asking > 0
    }

    /// The number on the badge: none when nothing waits, `99+` when it is a great many.
    pub(super) fn badge(self) -> Option<String> {
        (self.total() > 0).then(|| notify::badge_text(self.total()))
    }

    /// What the button says of them when it is rested on.
    pub(super) fn words(self) -> String {
        let asks = match self.asking {
            0 => None,
            1 => Some("1 tab asks for you".to_string()),
            many => Some(format!("{many} tabs ask for you")),
        };
        let looks = (self.review > 0).then(|| format!("{} to review", self.review));
        match (asks, looks) {
            (None, None) => "Nothing waits for you".to_string(),
            (Some(asks), None) => asks,
            (None, Some(looks)) => looks,
            (Some(asks), Some(looks)) => format!("{asks}, {looks}"),
        }
    }
}

/// What a pane of a card shows.
enum Show {
    Screen(thumb::Picture),
    Chat(Vec<thumb::Block>),
}

/// A pane's place in the picture of a card, and what is drawn there.
pub(super) struct Art {
    rect: Rect,
    show: Show,
}

/// Builds the miniature art of one pane from its terminal.
pub(super) fn art_from_terminal(terminal: &Terminal, shows_chat: bool, rect: Rect, theme: Theme) -> Art {
    let show = match terminal.chat().filter(|_| shows_chat) {
        Some(log) => Show::Chat(thumb::blocks(&thumb::messages(&log.items), rect.w, rect.h)),
        None => {
            // The lock is held for the copy, and no longer.
            let screen = {
                let term = terminal.term.lock();
                thumb::Screen::of(&term, &theme.term)
            };
            Show::Screen(screen.picture(thumb::RUNS_PER_ROW))
        }
    };
    Art { rect, show }
}

/// The overview, while it is open.
pub(super) struct Overview {
    /// Whether the overview shows the miniature grid or the four-column Kanban board.
    mode: ViewMode,
    /// The card the keys are on: a tab's, or the one after them all, which makes a new tab.
    cursor: usize,
    /// The tab in front when it was last looked at: when another comes to the front from somewhere else, it is over.
    front: usize,
    focus: FocusHandle,
    scroll: ScrollHandle,
    /// How the cards lie, as the last frame worked it out: the arrows and the scrolling are by it.
    cols: usize,
    card_w: f32,
    room: f32,
    /// What the last frame cost, for a script to see that a long list is not drawn whole and what a repaint takes: how
    /// many cards it drew, how many runs those were, how long the cards took to make, and how long to paint.
    drawn: Cell<usize>,
    runs: Cell<usize>,
    /// How many runs or blocks each card that was drawn was made of, by its place.
    marks: std::cell::RefCell<Vec<(usize, usize)>>,
    built: Cell<Duration>,
    painted: Rc<Cell<Duration>>,
    /// Makes the miniatures again every little while. It ends with the overview.
    _tick: Task<()>,
    /// When it was opened, and when it began to go (it stays, fading, for the moment that takes).
    opened: Instant,
    closing: Option<Instant>,
    /// What the Board has going while it is open: what it reads for its cards, and what their buttons are doing.
    board: board::Board,
}

impl Overview {
    /// Scrolls so that the card the keys are on is in view, with some room round it. How far the grid can go is worked
    /// out here from how the cards lie, and not asked of the scroll area, which does not know it until it has been laid
    /// out once: and the card of the tab in front has to be in view from the first frame, with forty tabs.
    fn reveal(&self, cards: usize) {
        let cols = self.cols.max(1);
        let card_h = self.card_w * PICTURE_RATIO + TITLE_HEIGHT;
        let row_h = card_h + CARD_GAP;
        let top = PANEL_PAD + (self.cursor / cols) as f32 * row_h;
        let bottom = top + card_h;
        let seen = -f32::from(self.scroll.offset().y);
        let seen = if top - PANEL_PAD < seen {
            top - PANEL_PAD
        } else if bottom + FOOT_ROOM > seen + self.room {
            bottom + FOOT_ROOM - self.room
        } else {
            seen
        };
        let most = (PANEL_PAD + cards.div_ceil(cols) as f32 * row_h - CARD_GAP + FOOT_ROOM - self.room).max(0.0);
        self.scroll.set_offset(point(px(0.0), px(-seen.clamp(0.0, most))));
    }
}

/// How a tab stands, as its card tells it: what its panes are doing, which pane that is about, and the mark and the word the
/// title shows for it.
struct Stand {
    /// The mark of the agent of the pane in front, ringed by how it stands.
    disc: Option<Div>,
    /// The word for what the tab's panes do, and its colours: what asks, else what failed, else what is at work.
    chip: Option<(&'static str, Hsla, Hsla)>,
    /// What the panes do, as that word says it, and the pane that does it.
    look: Option<rail::Look>,
    pane: Option<PaneId>,
    /// A pane asks the person something: the outline of the card says so.
    asks: bool,
}

impl Workspace {
    pub(super) fn on_show_all_tabs(&mut self, _: &ShowAllTabs, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::ShowAllTabs, window, cx);
    }

    /// The key that opens the overview closes it too.
    pub(super) fn toggle_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.overview.is_some() {
            self.close_overview(window, cx);
        } else {
            self.open_overview(window, cx);
        }
    }

    fn open_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_overview_in(remembered_mode(), window, cx);
    }

    /// The Board button of the bar: the overview opens as the Board; when it is open as the grid it becomes the Board, and when
    /// it is the Board already the button puts it away, as the key does.
    pub(super) fn open_board(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.overview.as_ref().filter(|overview| overview.closing.is_none()).map(|overview| overview.mode) {
            Some(ViewMode::Board) => self.close_overview(window, cx),
            Some(ViewMode::Grid) => self.set_overview_mode(ViewMode::Board, window, cx),
            None => self.open_overview_in(ViewMode::Board, window, cx),
        }
    }

    /// `mode` is what the overview opens in from now on, and what the window keeps for the next time the program is started.
    fn keep_mode(&mut self, mode: ViewMode, cx: &mut Context<Self>) {
        let changed = remembered_mode() != mode;
        remember_mode(mode);
        if changed {
            self.touch(cx);
        }
    }

    /// The overview, open in `mode`, which is also what the next opening starts from.
    fn open_overview_in(&mut self, mode: ViewMode, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.is_empty() {
            return;
        }
        self.keep_mode(mode, cx);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        // The tick is the only thing that runs while it is open, and it goes with it.
        let tick = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(REPAINT_EVERY).await;
                let open = this.update(cx, |this, cx| {
                    let open = this.overview.is_some();
                    if open {
                        cx.notify();
                    }
                    open
                });
                if !open.unwrap_or(false) {
                    break;
                }
            }
        });
        self.overview = Some(Overview {
            mode,
            cursor: self.active,
            front: self.active,
            focus,
            scroll: ScrollHandle::new(),
            cols: 1,
            card_w: CARD_MIN,
            room: 0.0,
            drawn: Cell::new(0),
            runs: Cell::new(0),
            marks: Default::default(),
            built: Cell::new(Duration::ZERO),
            painted: Rc::default(),
            _tick: tick,
            opened: Instant::now(),
            closing: None,
            board: Default::default(),
        });
        cx.notify();
    }

    /// The overview is over: it goes in a moment, the veil and the cards fading, and at once where motion is not wanted.
    fn end_overview(&mut self, cx: &mut Context<Self>) {
        let Some(overview) = self.overview.as_mut() else {
            return;
        };
        if !widgets::moves() {
            self.overview = None;
        } else if overview.closing.is_none() {
            overview.closing = Some(Instant::now());
            // The frame that finds it gone is drawn though no animation asks for one.
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(EXIT + Duration::from_millis(40)).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
    }

    pub(super) fn close_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.overview.as_ref().is_some_and(|overview| overview.closing.is_none()) {
            self.end_overview(cx);
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// The overview is laid out another way, and stays so at the next opening. The keys stay in it.
    fn set_overview_mode(&mut self, mode: ViewMode, window: &mut Window, cx: &mut Context<Self>) {
        self.keep_mode(mode, cx);
        let tabs = self.tabs.len();
        let Some(overview) = self.overview.as_mut() else {
            return;
        };
        overview.mode = mode;
        if mode == ViewMode::Board {
            // The board has no card after the tabs for a new one.
            overview.cursor = overview.cursor.min(tabs.saturating_sub(1));
        }
        let focus = overview.focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// A card is taken: its tab comes to the front, or the "+" card makes a new one; and the overview is over.
    fn pick_card(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.end_overview(cx);
        if ix < self.tabs.len() {
            self.select_tab_at(ix, window, cx);
        } else {
            let cwd = self.current_directory(cx);
            self.open_tab(cwd, None, window, cx);
        }
        self.focus_current(window, cx);
        cx.notify();
    }

    /// The tab of a card is closed, and the overview stays, with the keyboard still in it.
    fn close_card(&mut self, ix: usize, repeated: bool, window: &mut Window, cx: &mut Context<Self>) {
        if ix >= self.tabs.len() {
            return;
        }
        // A pinned tab asks first: the card stays until it is asked again (and not by the second click of a double click).
        let before = self.tabs.len();
        self.request_close_tab_with(ix, repeated, window, cx);
        if self.tabs.len() == before {
            return;
        }
        let (count, front) = (self.tabs.len(), self.active);
        let Some(overview) = self.overview.as_mut() else {
            return;
        };
        overview.front = front;
        if ix < overview.cursor {
            overview.cursor -= 1;
        }
        let max_cursor = match overview.mode {
            ViewMode::Grid => count,
            ViewMode::Board => count.saturating_sub(1),
        };
        overview.cursor = overview.cursor.min(max_cursor);
        overview.reveal(count + 1);
        let focus = overview.focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The keys of the overview: the arrows move, Return takes the card, Escape puts it away.
    pub(super) fn overview_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some((mode, cursor)) = self
            .overview
            .as_ref()
            .filter(|overview| overview.closing.is_none())
            .map(|overview| (overview.mode, overview.cursor))
        else {
            return;
        };
        let way = match event.keystroke.key.as_str() {
            "escape" => {
                cx.stop_propagation();
                self.close_overview(window, cx);
                return;
            }
            "enter" => {
                cx.stop_propagation();
                let at = match mode {
                    ViewMode::Grid => cursor,
                    ViewMode::Board => cursor.min(self.tabs.len().saturating_sub(1)),
                };
                self.pick_card(at, window, cx);
                return;
            }
            "left" => Way::Left,
            "right" => Way::Right,
            "up" => Way::Up,
            "down" => Way::Down,
            _ => return,
        };
        cx.stop_propagation();
        match mode {
            ViewMode::Grid => {
                let count = self.tabs.len() + 1;
                if let Some(overview) = self.overview.as_mut() {
                    overview.cursor = step(overview.cursor, count, overview.cols, way);
                    overview.reveal(count);
                }
            }
            ViewMode::Board => {
                let agents = self.agents(cx);
                let by_col = self.board_columns(&agents, cx);
                let next = step_board(&by_col, cursor, way);
                if let Some(overview) = self.overview.as_mut() {
                    overview.cursor = next;
                }
            }
        }
        cx.notify();
    }

    /// Looked at before each frame: whether it is to go on, and how the cards lie in the room there is.
    pub(super) fn overview_settle(&mut self, viewport: (f32, f32), window: &mut Window, cx: &mut Context<Self>) {
        let bar_h = self.bar_height();
        let Some(overview) = self.overview.as_mut() else {
            return;
        };
        // One that is going stays for the moment that takes; nothing it looked at matters now.
        if let Some(since) = overview.closing {
            if since.elapsed() >= EXIT {
                self.overview = None;
            } else {
                window.request_animation_frame();
            }
            return;
        }
        // The palette has the keyboard when it is open; the keyboard gone somewhere else, or another tab in front by
        // a click on the strip, means the person has moved on.
        let moved_on = self.palette.is_some() || overview.front != self.active || !overview.focus.is_focused(window);
        if moved_on {
            self.overview = None;
            if self.palette.is_none() {
                cx.notify();
            }
            return;
        }
        let (cols, card_w) = columns_for((viewport.0 - 2.0 * PANEL_PAD).max(1.0));
        let room = (viewport.1 - bar_h).max(0.0);
        let moved = (overview.cols, overview.card_w, overview.room) != (cols, card_w, room);
        (overview.cols, overview.card_w, overview.room) = (cols, card_w, room);
        if is_moving(widgets::moves(), overview.opened.elapsed(), None) {
            window.request_animation_frame();
        }
        let max_cursor = match overview.mode {
            ViewMode::Grid => self.tabs.len(),
            ViewMode::Board => self.tabs.len().saturating_sub(1),
        };
        overview.cursor = overview.cursor.min(max_cursor);
        // The first frame, and a window that was made another size: the card the keys are on stays in view.
        if moved && overview.mode == ViewMode::Grid {
            overview.reveal(self.tabs.len() + 1);
        }
        // The Board reads, away from the window, what its cards say of the tabs' folders.
        self.board_keep(cx);
    }

    /// The picture a pane has in a card.
    fn art_of(&self, id: PaneId, rect: Rect, cx: &gpui_kit::App) -> Option<Art> {
        let pane = self.panes.get(&id)?;
        let terminal = pane.terminal.read(cx);
        Some(art_from_terminal(terminal, pane.shows_chat(), rect, self.theme))
    }

    /// Which Kanban column the tab at `ix` belongs to.
    fn tab_column(&self, ix: usize, agents: &[rail::Agent], cx: &gpui_kit::App) -> Column {
        let Some(tab) = self.tabs.get(ix) else {
            return Column::IdleDone;
        };
        let leaves = tab.root.leaves();
        let badges = self.badges(&leaves, agents);
        let looks: Vec<rail::Look> = badges.iter().map(|b| b.look).collect();
        let attention = leaves.iter().any(|id| {
            self.panes.get(id).is_some_and(|pane| pane.attention || pane.seen == Some(Seen::Asking))
        });
        let found = self.tab_facts(ix, cx);
        let mut dirty = found.branch.as_ref().map_or(0, |b| b.dirty as usize);
        if dirty == 0
            && let Some(root) = self.tab_root_at(ix)
            && self.files.following.as_deref() == Some(root.as_path())
        {
            dirty = self.files.card.ship.read.as_ref().map_or(0, |s| s.status.files.len());
        }
        classify_tab(&looks, attention, dirty)
    }

    /// Whether the Board is on the screen: the bar's button for it stays lit while it is.
    pub(super) fn board_is_open(&self) -> bool {
        self.overview.as_ref().is_some_and(|overview| overview.closing.is_none() && overview.mode == ViewMode::Board)
    }

    /// What waits for the person among the tabs, counted as the Board's columns put them: the number on the bar's button.
    pub(super) fn board_alerts(&self, agents: &[rail::Agent], cx: &gpui_kit::App) -> Alerts {
        Alerts::of((0..self.tabs.len()).map(|ix| self.tab_column(ix, agents, cx)))
    }

    /// Groups tab indices into the four Kanban board columns (`NeedsInput`, `Working`, `ReviewReady`, `IdleDone`).
    fn board_columns(&self, agents: &[rail::Agent], cx: &gpui_kit::App) -> [Vec<usize>; 4] {
        let mut by_col: [Vec<usize>; 4] = Default::default();
        for ix in 0..self.tabs.len() {
            let col = self.tab_column(ix, agents, cx);
            let slot = match col {
                Column::NeedsInput => 0,
                Column::Working => 1,
                Column::ReviewReady => 2,
                Column::IdleDone => 3,
            };
            by_col[slot].push(ix);
        }
        by_col
    }

    /// Renders the four-column Agent Kanban Board inside the overview scroll area.
    fn render_board(
        &self,
        viewport: (f32, f32),
        overview: &Overview,
        agents: &[rail::Agent],
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let inner_w = (viewport.0 - 2.0 * PANEL_PAD).max(320.0);
        let col_w = ((inner_w - 3.0 * CARD_GAP) / 4.0).clamp(180.0, CARD_MAX);
        let card_w = (col_w - 16.0).max(160.0);
        let room = (viewport.1 - self.bar_height()).max(0.0);
        let top = -f32::from(overview.scroll.offset().y) - (PANEL_PAD + 20.0 + 34.0);
        let by_col = self.board_columns(agents, cx);
        let mut drawn = 0usize;
        let cols: Vec<gpui_kit::AnyElement> = Column::ALL
            .into_iter()
            .enumerate()
            .map(|(slot, col)| {
                let members = &by_col[slot];
                let dot_colour = match col {
                    Column::NeedsInput => theme.waiting,
                    Column::Working => theme.accent,
                    Column::ReviewReady => theme.warn,
                    Column::IdleDone => theme.text_dim,
                };
                // A column's cards are as high as one another (what a card has under its title is what its column
                // asks of it), which is what lets the rows that are not on the screen go undrawn.
                let row_h = board::card_height(col) + 10.0;
                let (first, last) = visible_rows(top, room, row_h, members.len());
                drawn += last.saturating_sub(first);
                let mut cards: Vec<gpui_kit::AnyElement> = Vec::new();
                if first > 0 {
                    cards.push(div().h(px(first as f32 * row_h - 10.0)).flex_none().into_any_element());
                }
                cards.extend(
                    members[first..last]
                        .iter()
                        .map(|&ix| self.board_card(ix, card_w, col, overview, agents, cx)),
                );
                if last < members.len() {
                    cards.push(div().h(px((members.len() - last) as f32 * row_h - 10.0)).flex_none().into_any_element());
                }
                if members.is_empty() {
                    let empty_hint = match col {
                        Column::NeedsInput => "No agents waiting on you",
                        Column::Working => "No agents running right now",
                        Column::ReviewReady => "No changes waiting for review",
                        Column::IdleDone => "No idle tabs",
                    };
                    cards.push(
                        div()
                            .flex_1()
                            .min_h(px(150.0))
                            .w_full()
                            .rounded(px(8.0))
                            .bg(to_hsla(theme.term.bg).opacity(0.32))
                            .border_1()
                            .border_color(theme.card_border.opacity(0.45))
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(6.0))
                            .px(px(12.0))
                            .child(div().size(px(8.0)).rounded_full().bg(dot_colour.opacity(0.35)))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(theme.text_faint)
                                    .child(empty_hint),
                            )
                            .into_any_element(),
                    );
                }
                let col_min_h = (room - 120.0).clamp(240.0, 500.0);
                let column_box = div()
                    .id(col.probe_name())
                    .w(px(col_w))
                    .min_h(px(col_min_h))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .p(px(8.0))
                    .rounded(px(12.0))
                    .bg(mix(to_hsla(theme.term.bg), theme.card, 0.58).opacity(0.88))
                    .border_1()
                    .border_color(theme.card_border.opacity(0.85))
                    .child(
                        div()
                            .w_full()
                            .h(px(2.0))
                            .flex_none()
                            .rounded_full()
                            .bg(dot_colour.opacity(if members.is_empty() { 0.28 } else { 0.85 })),
                    )
                    .child(
                        div()
                            .h(px(24.0))
                            .px(px(4.0))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.5))
                                    .child(div().size(px(7.0)).rounded_full().bg(dot_colour))
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                            .text_color(theme.text)
                                            .child(col.label()),
                                    ),
                            )
                            .child(
                                div()
                                    .px(px(6.5))
                                    .py(px(1.0))
                                    .rounded_full()
                                    .bg(if members.is_empty() { theme.pill_hover } else { dot_colour.opacity(0.18) })
                                    .text_size(px(10.5))
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                    .text_color(if members.is_empty() { theme.text_faint } else { dot_colour })
                                    .child(SharedString::from(members.len().to_string())),
                            ),
                    )
                    .children(cards);
                probe::named(column_box, move || col.probe_name().to_string()).into_any_element()
            })
            .collect();
        overview.drawn.set(drawn);
        div()
            .w_full()
            .flex()
            .justify_center()
            .pt(px(PANEL_PAD + 20.0))
            .pb(px(FOOT_ROOM))
            .child(div().flex().items_start().gap(px(CARD_GAP)).children(cols))
            .into_any_element()
    }

    /// The whole overview: the panel over the panes, with the grid of cards or the four-column Kanban board in it.
    pub(super) fn render_overview(&self, viewport: (f32, f32), cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let Some(overview) = self.overview.as_ref() else {
            return div().into_any_element();
        };
        let theme = self.theme;
        let mode = overview.mode;
        let (cols, card_w) = (overview.cols, overview.card_w);
        let card_h = card_w * PICTURE_RATIO + TITLE_HEIGHT;
        let row_h = card_h + CARD_GAP;
        let count = self.tabs.len() + 1;
        let rows = count.div_ceil(cols);
        let bar_h = self.bar_height();
        let room = (viewport.1 - bar_h).max(0.0);
        // The rows start under the panel's padding.
        let top = -f32::from(overview.scroll.offset().y) - PANEL_PAD;
        let (first, last) = visible_rows(top, room, row_h, rows);
        let began = Instant::now();
        let on = widgets::moves();
        let (entered, leaving) = (overview.opened.elapsed(), overview.closing.map(|since| since.elapsed()));
        let veil = veil_way(on, entered, leaving);
        overview.runs.set(0);
        overview.marks.borrow_mut().clear();
        overview.painted.set(Duration::ZERO);
        let agents = self.agents(cx);
        let body = match mode {
            ViewMode::Grid => {
                let mut drawn = 0;
                let mut lines: Vec<gpui_kit::AnyElement> = Vec::new();
                for row in first..last {
                    let cards: Vec<gpui_kit::AnyElement> = (row * cols..((row + 1) * cols).min(count))
                        .map(|ix| {
                            drawn += 1;
                            // A card that is on its way is a little smaller than its place, and clearer as it comes.
                            let way = card_way(on, entered, leaving, ix);
                            let size = widgets::scaled(1.0, ENTER_FROM, way);
                            let card = if ix < self.tabs.len() {
                                self.overview_card(ix, card_w * size, overview, &agents, cx)
                            } else {
                                self.new_card(card_w * size, card_h * size, overview.cursor == ix, cx)
                            };
                            if way >= 1.0 {
                                return card;
                            }
                            div()
                                .w(px(card_w))
                                .h(px(card_h))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .opacity(widgets::settle(way))
                                .child(card)
                                .into_any_element()
                        })
                        .collect();
                    lines.push(div().h(px(row_h)).flex_none().flex().gap(px(CARD_GAP)).children(cards).into_any_element());
                }
                overview.drawn.set(drawn);
                let grid = div()
                    .w(px(cols as f32 * card_w + (cols - 1) as f32 * CARD_GAP))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .child(div().h(px(first as f32 * row_h)).flex_none())
                    .children(lines)
                    .child(div().h(px((rows - last) as f32 * row_h)).flex_none());
                div().w_full().flex().justify_center().pt(px(PANEL_PAD)).pb(px(FOOT_ROOM)).child(grid).into_any_element()
            }
            ViewMode::Board => self.render_board(viewport, overview, &agents, cx),
        };
        overview.built.set(began.elapsed());
        let area = div()
            .id("overview-scroll")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&overview.scroll)
            .child(body);
        // The panes stay, dimmed so far that their text does not run between the cards: what is behind is still what the
        // tabs are doing. Black does that on a dark window, but not on a light one, where dark text stays dark: there it
        // is the paper, a little greyed so that the cards stand out of it. At 92 percent the prompt of the pane behind
        // could still be read in the gaps; at 95 it is a shade.
        let dim = match theme.appearance {
            Appearance::Dark => gpui_kit::black().opacity(VEIL),
            Appearance::Light => mix(to_hsla(theme.term.bg), gpui_kit::black(), 0.07).opacity(VEIL),
        };
        let mode_pill = |target: ViewMode, label: &'static str, name: &'static str, cx: &mut Context<Self>| {
            let active = mode == target;
            probe::named(
                div()
                    .id(name)
                    .px(px(8.0))
                    .h(px(20.0))
                    .flex()
                    .items_center()
                    .rounded(px(5.0))
                    .cursor_pointer()
                    .text_size(px(11.0))
                    .font_weight(if active { gpui_kit::FontWeight::SEMIBOLD } else { gpui_kit::FontWeight::NORMAL })
                    .text_color(if active { theme.text } else { theme.text_dim })
                    .when(active, |d| d.bg(theme.pill_active))
                    .when(!active, |d| d.hover(|s| s.bg(theme.pill_hover)))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.set_overview_mode(target, window, cx);
                    }))
                    .child(label),
                move || name.to_string(),
            )
        };
        let header = div()
            .absolute()
            .top(px(4.0))
            .right(px(PANEL_PAD))
            .flex()
            .items_center()
            .gap(px(2.0))
            .p(px(2.0))
            .rounded(px(7.0))
            .bg(theme.overlay)
            .border_1()
            .border_color(theme.overlay_border)
            .opacity(veil)
            .child(mode_pill(ViewMode::Grid, "Grid", "overview-grid", cx))
            .child(mode_pill(ViewMode::Board, "Board", "overview-board", cx));
        let content = div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .child(widgets::scrolling(area, &overview.scroll))
            .child(header)
            // The Board is where a task is wanted from: the button for it is on the other side of the strip from the Grid and Board pills.
            .children((mode == ViewMode::Board).then(|| self.board_new_task_button(veil, cx)))
            // The line of keys is on a strip of its own, so that the cards that scroll under it do not run behind its words.
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .w_full()
                    .h(px(FOOT_BAR))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(Hsla { a: veil, ..dim })
                    .opacity(veil)
                    .text_size(px(11.0))
                    .text_color(theme.text_dim)
                    .child("Arrows to move  \u{b7}  Return to go to it  \u{b7}  Esc to close  \u{b7}  middle click closes a tab"),
            );
        div()
            .id("overview")
            .absolute()
            .top(px(bar_h))
            .left_0()
            .w(px(viewport.0))
            .h(px(room))
            // One that is going lets what is under it be reached.
            .when(leaving.is_none(), |this| this.occlude())
            .bg(Hsla { a: dim.a * veil, ..dim })
            .track_focus(&overview.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.overview_key(event, window, cx)))
            .child(content)
            .into_any_element()
    }

    /// The outline of a card: the accent when the keys are on it, else a hairline. It lies over the card and takes no room.
    fn card_outline(&self, picked: bool, asks: bool) -> Div {
        let theme = self.theme;
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .rounded(px(CARD_CORNER))
            .border(px(if picked || asks { 1.5 } else { 1.0 }))
            .border_color(if picked {
                theme.accent
            } else if asks {
                theme.waiting.opacity(0.85)
            } else {
                mix(theme.overlay_border, theme.text, 0.08)
            })
            .child(
                div()
                    .w_full()
                    .h(px(1.0))
                    .rounded_t(px(CARD_CORNER))
                    .bg(if picked {
                        theme.accent.opacity(0.45)
                    } else {
                        mix(theme.overlay_border, theme.text, 0.14).opacity(0.55)
                    }),
            )
    }

    /// How the tab at `ix` stands, as the list of tabs puts it: what asks, else what failed, else what is at work. Both the card
    /// of the grid and the card of the board tell it in their title.
    fn card_stand(&self, ix: usize, agents: &[rail::Agent]) -> Stand {
        let theme = self.theme;
        let tab = &self.tabs[ix];
        let mut badges = self.badges(&tab.root.leaves(), agents);
        badges.sort_by_key(|badge| badge.pane != tab.focused);
        // What it asks, then what failed, then what is at work, as the list of tabs puts them.
        let stands = badges
            .iter()
            .find(|badge| badge.look == rail::Look::Waiting)
            .or_else(|| badges.iter().find(|badge| badge.look == rail::Look::Error))
            .or_else(|| badges.iter().find(|badge| badge.look == rail::Look::Working))
            .map(|badge| (badge.look, badge.pane));
        let look = stands.map(|(look, _)| look);
        let chip = look.map(|look| match look {
            rail::Look::Waiting => (look.word(), theme.warn, theme.waiting.opacity(0.2)),
            rail::Look::Error => (look.word(), theme.danger, theme.danger.opacity(0.16)),
            _ => (look.word(), theme.accent, theme.accent.opacity(0.16)),
        });
        let disc = badges.into_iter().next().map(|badge| {
            let ring = match badge.look {
                rail::Look::Working => Some(theme.accent),
                rail::Look::Waiting => Some(theme.waiting),
                rail::Look::Error => Some(theme.danger),
                _ => None,
            };
            widgets::brand_tile(20.0, 5.5, badge.tint, badge.face, ring, theme)
        });
        Stand { disc, chip, look, pane: stands.map(|(_, pane)| pane), asks: look == Some(rail::Look::Waiting) }
    }

    /// The title of a card: the mark of the pane in front, the name of the tab and its folder, how it stands, and a button to
    /// close it. It is the same on the card of the grid and on the card of the board.
    fn card_title(
        &self,
        ix: usize,
        picked: bool,
        group: SharedString,
        label: (String, Option<String>),
        stand: Stand,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = self.theme;
        let (name, folder) = label;
        let Stand { disc, chip, .. } = stand;
        div()
            .h(px(TITLE_HEIGHT))
            .flex_none()
            .pl(px(9.0))
            .pr(px(5.0))
            .flex()
            .items_center()
            .gap(px(7.0))
            .children(disc)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_baseline()
                    .gap(px(6.0))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(
                        div()
                            .min_w_0()
                            .flex_shrink(1.0)
                            .overflow_hidden()
                            .text_ellipsis()
                            .text_size(px(12.5))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(SharedString::from(name)),
                    )
                    .when_some(folder, |this, folder| {
                        this.child(
                            div()
                                .min_w_0()
                                .flex_shrink(2.0)
                                .overflow_hidden()
                                .text_ellipsis()
                                .text_size(px(11.0))
                                .text_color(theme.text_faint)
                                .child(SharedString::from(folder)),
                        )
                    }),
            )
            .when_some(chip, |this, (word, colour, fill)| {
                this.child(
                    div()
                        .flex_none()
                        .px(px(7.0))
                        .py(px(1.0))
                        .rounded_full()
                        .bg(fill)
                        .text_size(px(11.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(colour)
                        .child(word),
                )
            })
            .child(probe::named(
                div()
                    .id(("overview-close", ix))
                    .size(px(18.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .opacity(if picked { 0.7 } else { 0.0 })
                    .group_hover(group, |style| style.opacity(0.9))
                    .hover(|style| style.bg(theme.pill_hover))
                    .active(|style| style.bg(theme.pill_active))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.close_card(ix, event.click_count() > 1, window, cx);
                    }))
                    .child(glyph(assets::CLOSE, controls::ICON_SMALL, theme.text_dim)),
                move || format!("overview-close-{ix}"),
            ))
    }

    /// The card of the tab at `ix`: the miniature of its panes, and under it the mark, the title, how it stands, and a
    /// button to close it.
    fn overview_card(&self, ix: usize, card_w: f32, overview: &Overview, agents: &[rail::Agent], cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let picked = overview.cursor == ix;
        let tab = &self.tabs[ix];
        let label = self.tab_label(ix, cx);
        let caption = self.facts_caption(ix, card_w, cx);
        let picture_h = card_w * PICTURE_RATIO;
        // The panes as they are split, a hairline between them; a tab with a zoomed pane is the picture of that one.
        let arts: Vec<Art> = tab
            .root
            .layout_zoomed(Rect::new(0.0, 0.0, card_w, picture_h), 1.0, tab.zoomed)
            .panes
            .into_iter()
            .filter_map(|(id, rect)| self.art_of(id, rect, cx))
            .collect();
        let made: usize = arts
            .iter()
            .map(|art| match &art.show {
                Show::Screen(picture) => picture.runs(),
                Show::Chat(blocks) => blocks.len(),
            })
            .sum();
        overview.runs.set(overview.runs.get() + made);
        overview.marks.borrow_mut().push((ix, made));
        let stand = self.card_stand(ix, agents);
        let asks = stand.asks;
        let group = SharedString::from(format!("overview-{ix}"));
        let ground = to_hsla(theme.term.bg);
        let card = div()
            .id(("overview-card", ix))
            .group(group.clone())
            .relative()
            .w(px(card_w))
            .h(px(picture_h + TITLE_HEIGHT))
            .flex_none()
            .flex()
            .flex_col()
            .rounded(px(CARD_CORNER))
            .overflow_hidden()
            .bg(mix(theme.overlay, theme.text, if picked { 0.04 } else { 0.015 }))
            .shadow(soft_shadow(gpui_kit::black().opacity(0.28), 14.0))
            .cursor_pointer()
            .hover(|style| style.bg(mix(theme.overlay, theme.text, 0.06)))
            // What is on a card is not "anywhere else".
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.pick_card(ix, window, cx)))
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.close_card(ix, event.click_count > 1, window, cx);
                }),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(picture_h))
                    .flex_none()
                    // The card's corners are round and an overflow that is hidden is clipped square: the picture is
                    // round at the top itself, or its corners would stand out of the card's.
                    .rounded_t(px(CARD_CORNER))
                    .bg(ground)
                    .child(thumbnail(arts, theme, overview.painted.clone()))
                    // Its branch and its last message, on the bottom of the picture, where a prompt waits.
                    .when(!caption.is_empty(), |this| {
                        this.child(
                            div()
                                .absolute()
                                .left_0()
                                .right_0()
                                .bottom_0()
                                .px(px(9.0))
                                .py(px(3.0))
                                .bg(theme.overlay.opacity(0.88))
                                .child(super::tab_facts::facts_line(caption, theme, 11.0)),
                        )
                    }),
            )
            .child(self.card_title(ix, picked, group, label, stand, cx))
            .child(self.card_outline(picked, asks && !picked));
        let card = probe::named(card, move || format!("overview-card-{ix}"));
        probe::named(card, move || format!("overview-tab-{ix}")).into_any_element()
    }

    /// The card after the others: a click on it makes a new tab.
    fn new_card(&self, card_w: f32, card_h: f32, picked: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let card = div()
            .id("overview-new-card")
            .relative()
            .w(px(card_w))
            .h(px(card_h))
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(6.0))
            .rounded(px(CARD_CORNER))
            .cursor_pointer()
            // Solid: what is under the panel must not show through a card.
            .bg(mix(theme.overlay, gpui_kit::black(), if theme.appearance == Appearance::Dark { 0.3 } else { 0.04 }))
            .hover(|style| style.bg(theme.overlay))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                let at = this.tabs.len();
                this.pick_card(at, window, cx);
            }))
            .child(glyph(assets::PLUS, controls::ICON_LARGE, theme.text_dim))
            .child(div().text_size(px(12.0)).text_color(theme.text_dim).child("New tab"))
            .child(self.card_outline(picked, false));
        probe::named(card, || "overview-new".to_string()).into_any_element()
    }

    /// What the overview says of itself, for a script: whether it is open, how the cards lie, where the keys are, how
    /// many cards were drawn, and a line for each card.
    pub(super) fn overview_describe(&self, out: &mut String, cx: &gpui_kit::App) {
        let Some(overview) = &self.overview else {
            return;
        };
        out.push_str(&format!(
            "overview: open, {} tabs, {} to a row, cards {:.0} wide, on {}, drawn {}\n",
            self.tabs.len(),
            overview.cols,
            overview.card_w,
            if overview.cursor < self.tabs.len() { format!("card {}", overview.cursor) } else { "the new card".to_string() },
            overview.drawn.get(),
        ));
        out.push_str(&format!(
            "overview cost: {} runs, made in {:.2} ms, painted in {:.2} ms\n",
            overview.runs.get(),
            overview.built.get().as_secs_f64() * 1000.0,
            overview.painted.get().as_secs_f64() * 1000.0,
        ));
        let agents = self.agents(cx);
        for (ix, tab) in self.tabs.iter().enumerate() {
            let badges = self.badges(&tab.root.leaves(), &agents);
            let word = [rail::Look::Waiting, rail::Look::Error, rail::Look::Working]
                .into_iter()
                .find(|look| badges.iter().any(|badge| badge.look == *look))
                .map(|look| format!(" [{}]", look.word()))
                .unwrap_or_default();
            let marks = overview
                .marks
                .borrow()
                .iter()
                .find(|(card, _)| *card == ix)
                .map(|(_, made)| format!(" ({made} marks)"))
                .unwrap_or_default();
            out.push_str(&format!(
                "  {} card {ix}: {}{word}{marks}\n",
                if overview.cursor == ix { ">" } else { " " },
                self.tab_label(ix, cx).0
            ));
            // What a card of the Board says under its title, in the words it uses, for a script to read.
            if overview.mode == ViewMode::Board {
                let column = self.tab_column(ix, &agents, cx);
                let glance = self.board_glance(ix, column, &self.card_stand(ix, &agents), &agents, overview, cx);
                out.push_str(&format!("      board: {}\n", glance.describe(column)));
            }
        }
        out.push_str(&format!("  {} card +\n", if overview.cursor >= self.tabs.len() { ">" } else { " " }));
    }
}

/// Paints the miniature of a tab inside its hover card.
pub(super) fn hover_thumbnail(arts: Vec<Art>, theme: Theme) -> impl IntoElement {
    thumbnail(arts, theme, Rc::new(Cell::new(Duration::ZERO)))
}

/// The miniature of a tab, painted straight to the screen: the bars of text, the blocks, the cursor, over the pane's own
/// colour. Nothing is shaped, so a card is a few hundred rectangles.
fn thumbnail(arts: Vec<Art>, theme: Theme, painted: Rc<Cell<Duration>>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let began = Instant::now();
            let width = crate::scale::design(f32::from(bounds.size.width));
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                for art in &arts {
                    let corners = corners_of(&art.rect, width);
                    let area = Bounds::new(
                        point(bounds.origin.x + px(art.rect.x), bounds.origin.y + px(art.rect.y)),
                        size(px(art.rect.w), px(art.rect.h)),
                    );
                    match &art.show {
                        Show::Screen(picture) => paint_screen(window, area, picture, corners),
                        Show::Chat(blocks) => paint_chat(window, area, blocks, theme, corners),
                    }
                }
            });
            painted.set(painted.get() + began.elapsed());
        },
    )
    .absolute()
    .size_full()
}

/// How much of its colour the bars of text are painted in: enough to read as text from a distance, not as lines.
const TEXT_ALPHA: f32 = 0.72;

/// A bar, with its ends round.
fn bar(window: &mut Window, at: Bounds<Pixels>, colour: Hsla) {
    let round = f32::from(at.size.height.min(at.size.width)) / 2.0;
    window.paint_quad(quad(at, px(round), colour, 0.0, gpui_kit::transparent_black(), BorderStyle::Solid));
}

/// The corners of a pane's quad in the picture, which is `width` wide: a small round, but where the pane is at a top
/// corner of the card they are the card's own, so that the pane does not stand out of them.
fn corners_of(rect: &Rect, width: f32) -> Corners<Pixels> {
    let (small, big) = (px(3.0), px(CARD_CORNER));
    let top = rect.y < 0.5;
    Corners {
        top_left: if top && rect.x < 0.5 { big } else { small },
        top_right: if top && width - (rect.x + rect.w) < 0.5 { big } else { small },
        bottom_right: small,
        bottom_left: small,
    }
}

fn paint_screen(window: &mut Window, area: Bounds<Pixels>, picture: &thumb::Picture, corners: Corners<Pixels>) {
    window.paint_quad(quad(area, corners, to_hsla(picture.bg), 0.0, gpui_kit::transparent_black(), BorderStyle::Solid));
    if picture.cols == 0 || picture.lines == 0 {
        return;
    }
    // The screen is drawn a little in from the edge of the pane, as a terminal does, so that the text does not touch the
    // card.
    let pad = (f32::from(area.size.width).min(f32::from(area.size.height)) * 0.025).clamp(1.5, 6.0);
    let (left, top) = (f32::from(area.origin.x) + pad, f32::from(area.origin.y) + pad);
    let (inner_w, inner_h) = ((f32::from(area.size.width) - 2.0 * pad).max(1.0), (f32::from(area.size.height) - 2.0 * pad).max(1.0));
    let (cell_w, cell_h) = (inner_w / picture.cols as f32, inner_h / picture.lines as f32);
    let place = |col: f32, row: f32, w: f32, h: f32, down: f32| {
        Bounds::new(point(px(left + col * cell_w), px(top + row * cell_h + down)), size(px(w), px(h)))
    };
    // The text is a bar a little over half as high as a row, in the middle of it.
    let height = (cell_h * 0.55).max(1.0);
    // The backgrounds first, so that the text is painted over them.
    for back in [true, false] {
        for (row, runs) in picture.rows.iter().enumerate() {
            for run in runs.iter().filter(|run| run.back == back) {
                let (col, width) = (f32::from(run.col), f32::from(run.len) * cell_w);
                if back {
                    window.paint_quad(fill(place(col, row as f32, width, cell_h, 0.0), to_hsla(run.colour).opacity(0.92)));
                } else {
                    // A hair off each bar, so that two next to one another are two.
                    let width = (width - (cell_w * 0.3).min(0.8)).max(1.0);
                    bar(window, place(col, row as f32, width, height, (cell_h - height) / 2.0), to_hsla(run.colour).opacity(TEXT_ALPHA));
                }
            }
        }
    }
    if let Some((row, col)) = picture.cursor {
        window.paint_quad(fill(place(col as f32, row as f32, cell_w.max(2.0), cell_h, 0.0), to_hsla(picture.cursor_colour).opacity(0.9)));
    }
}

fn paint_chat(window: &mut Window, area: Bounds<Pixels>, blocks: &[thumb::Block], theme: Theme, corners: Corners<Pixels>) {
    window.paint_quad(quad(area, corners, to_hsla(theme.term.bg), 0.0, gpui_kit::transparent_black(), BorderStyle::Solid));
    for block in blocks {
        let at = Bounds::new(point(area.origin.x + px(block.x), area.origin.y + px(block.y)), size(px(block.w), px(block.h)));
        match block.shape {
            thumb::Shape::User => bar(window, at, theme.accent.opacity(0.85)),
            thumb::Shape::Agent => bar(window, at, theme.text.opacity(0.5)),
            thumb::Shape::Tool => bar(window, at, theme.text_dim.opacity(0.6)),
            thumb::Shape::Ask => bar(window, at, theme.waiting.opacity(0.9)),
            thumb::Shape::Square => {
                window.paint_quad(quad(at, px(1.0), theme.accent.opacity(0.75), 0.0, gpui_kit::transparent_black(), BorderStyle::Solid))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_width_has_as_many_columns_as_fit_at_the_least_and_the_cards_fill_it_up_to_the_most() {
        // 1000 wide: four at 241 (a fifth would be 188).
        let (cols, card) = columns_for(1000.0);
        assert_eq!(cols, 4);
        assert!((card - 241.0).abs() < 0.5, "{card}");
        // The cards are never narrower than the least, nor wider than the most, wherever the width falls.
        for width in (220..3000).step_by(7) {
            let (cols, card) = columns_for(width as f32);
            assert!((CARD_MIN..=CARD_MAX).contains(&card), "{width}: {cols} of {card}");
            assert!(cols as f32 * card + (cols - 1) as f32 * CARD_GAP <= width as f32 + 0.01, "{width}: {cols} of {card}");
        }
        // Few columns would be wider than the most: they stop there.
        assert_eq!(columns_for(300.0), (1, CARD_MAX));
        // Just enough for two, and just short of it.
        assert_eq!(columns_for(2.0 * CARD_MIN + CARD_GAP).0, 2);
        assert_eq!(columns_for(2.0 * CARD_MIN + CARD_GAP - 1.0).0, 1);
        // A window narrower than a card gets one, as wide as the window.
        assert_eq!(columns_for(180.0), (1, 180.0));
    }

    #[test]
    fn left_and_right_go_card_by_card_and_wrap_round_the_whole_grid() {
        // Seven cards, three to a row: 0 1 2 / 3 4 5 / 6.
        assert_eq!(step(0, 7, 3, Way::Right), 1);
        assert_eq!(step(2, 7, 3, Way::Right), 3, "the end of a row goes on to the next");
        assert_eq!(step(6, 7, 3, Way::Right), 0, "the last wraps to the first");
        assert_eq!(step(0, 7, 3, Way::Left), 6, "the first wraps to the last");
        assert_eq!(step(4, 7, 3, Way::Left), 3);
    }

    #[test]
    fn up_and_down_go_by_rows_and_wrap_round_the_column() {
        assert_eq!(step(1, 7, 3, Way::Down), 4);
        assert_eq!(step(4, 7, 3, Way::Up), 1);
        // Down from the last row is the top of the column; up from the top is the bottom of it.
        assert_eq!(step(6, 7, 3, Way::Down), 0);
        assert_eq!(step(0, 7, 3, Way::Up), 6);
        // The last row is short: below the second column there is nothing, and its last card is what is gone to.
        assert_eq!(step(5, 7, 3, Way::Down), 6);
        assert_eq!(step(1, 7, 3, Way::Up), 6);
        assert_eq!(step(2, 7, 3, Way::Up), 6);
        // A full last row keeps the column.
        assert_eq!(step(4, 6, 3, Way::Down), 1);
        assert_eq!(step(1, 6, 3, Way::Up), 4);
    }

    #[test]
    fn the_arrows_are_safe_with_one_card_none_and_a_cursor_past_the_end() {
        for way in [Way::Left, Way::Right, Way::Up, Way::Down] {
            assert_eq!(step(0, 1, 4, way), 0);
            assert_eq!(step(0, 0, 4, way), 0);
            assert!(step(99, 5, 2, way) < 5);
            // One column is a list: left and right are as up and down but for the wrap.
            assert!(step(2, 5, 1, way) < 5);
        }
        assert_eq!(step(2, 5, 1, Way::Down), 3);
        assert_eq!(step(4, 5, 1, Way::Down), 0);
    }

    #[test]
    fn a_pane_has_the_cards_corner_only_where_it_meets_the_cards_top_corners() {
        let (small, big) = (px(3.0), px(CARD_CORNER));
        // The one pane of a tab fills the picture: round at the top as the card is, a small round below, where the title row is.
        let whole = corners_of(&Rect::new(0.0, 0.0, 200.0, 125.0), 200.0);
        assert_eq!((whole.top_left, whole.top_right, whole.bottom_left, whole.bottom_right), (big, big, small, small));
        // Split in two side by side, a hairline between: each has one of the card's corners.
        let left = corners_of(&Rect::new(0.0, 0.0, 99.5, 125.0), 200.0);
        let right = corners_of(&Rect::new(100.5, 0.0, 99.5, 125.0), 200.0);
        assert_eq!((left.top_left, left.top_right), (big, small));
        assert_eq!((right.top_left, right.top_right), (small, big));
        // A pane that is under another is at no top corner at all.
        let below = corners_of(&Rect::new(0.0, 62.5, 200.0, 62.5), 200.0);
        assert_eq!((below.top_left, below.top_right), (small, small));
    }

    #[test]
    fn the_cards_come_up_one_after_the_other_and_are_whole_when_the_last_is_in() {
        let total = widgets::stagger_total(ENTER_STAGGERED, ENTER_STEP, widgets::FADE);
        // At the start none has come; at the end, and after it, all are whole: forty of them as well as eight.
        for ix in [0, 1, 7, 8, 39] {
            assert_eq!(card_way(true, Duration::ZERO, None, ix), 0.0, "card {ix}");
            assert_eq!(card_way(true, total, None, ix), 1.0, "card {ix}");
            assert_eq!(card_way(true, total * 3, None, ix), 1.0, "card {ix}");
        }
        // A card starts a step after the one before it: 30 ms in, the first has gone on and the third has just begun.
        let at = Duration::from_millis(30);
        assert!(card_way(true, at, None, 0) > card_way(true, at, None, 1));
        assert!(card_way(true, at, None, 1) > 0.0);
        assert_eq!(card_way(true, at, None, 2), 0.0);
        // It never goes back while it comes, and it is quicker to be whole than the whole is.
        for ix in 0..10 {
            let mut last = 0.0;
            for ms in (0..=total.as_millis() as u64).step_by(5) {
                let way = card_way(true, Duration::from_millis(ms), None, ix);
                assert!(way >= last, "card {ix} at {ms} ms");
                last = way;
            }
        }
        assert!(is_moving(true, total - Duration::from_millis(1), None));
        assert!(!is_moving(true, total, None));
    }

    #[test]
    fn the_overview_goes_all_at_once_in_a_hundred_and_twenty_milliseconds() {
        for ix in [0, 3, 20] {
            assert_eq!(card_way(true, Duration::from_secs(5), Some(Duration::ZERO), ix), 1.0);
            assert_eq!(card_way(true, Duration::from_secs(5), Some(EXIT), ix), 0.0);
            // All together: the cards of every place are at the same point of the way out.
            let half = card_way(true, Duration::from_secs(5), Some(EXIT / 2), ix);
            assert!((half - 0.5).abs() < 1e-5, "{ix}: {half}");
        }
        assert_eq!(veil_way(true, Duration::from_secs(5), Some(Duration::ZERO)), 1.0);
        assert_eq!(veil_way(true, Duration::from_secs(5), Some(EXIT)), 0.0);
        assert!(is_moving(true, Duration::from_secs(5), Some(EXIT - Duration::from_millis(1))));
        assert!(!is_moving(true, Duration::from_secs(5), Some(EXIT)));
        // The veil comes with the first card and is whole before the last is.
        assert_eq!(veil_way(true, Duration::ZERO, None), 0.0);
        assert_eq!(veil_way(true, widgets::FADE, None), 1.0);
        let mut last = 0.0;
        for ms in 0..=150 {
            let way = veil_way(true, Duration::from_millis(ms), None);
            assert!(way >= last);
            last = way;
        }
    }

    #[test]
    fn where_motion_is_not_wanted_the_overview_is_whole_at_once_and_asks_for_nothing() {
        for (entered, leaving) in [(Duration::ZERO, None), (Duration::from_millis(40), None), (Duration::ZERO, Some(Duration::from_millis(30)))] {
            assert_eq!(card_way(false, entered, leaving, 0), 1.0);
            assert_eq!(card_way(false, entered, leaving, 5), 1.0);
            assert_eq!(veil_way(false, entered, leaving), 1.0);
            assert!(!is_moving(false, entered, leaving));
        }
        // The size of a card that is whole is its own, so that the plain card is built, not a wrapper round it.
        assert_eq!(widgets::scaled(1.0, ENTER_FROM, card_way(false, Duration::ZERO, None, 0)), 1.0);
    }

    #[test]
    fn only_the_rows_in_view_are_drawn() {
        let row = 196.0;
        // At the top of a room that holds two rows and a bit: three rows touch it.
        assert_eq!(visible_rows(0.0, 500.0, row, 10), (0, 3));
        // Scrolled a row and a half down: the second row is half in view, and three more follow.
        assert_eq!(visible_rows(1.5 * row, 500.0, row, 10), (1, 5));
        // At the end there is no more than there is.
        assert_eq!(visible_rows(9.0 * row, 500.0, row, 10), (9, 10));
        // Forty tabs, four to a row: eleven rows, and a room of five of them draws five or six, not all.
        let (first, last) = visible_rows(0.0, 5.0 * row, row, 11);
        assert_eq!((first, last), (0, 5));
        assert_eq!(visible_rows(0.0, 500.0, row, 0), (0, 0));
        // Always at least the row it is at.
        assert_eq!(visible_rows(0.0, 0.0, row, 3), (0, 1));
    }

    #[test]
    fn classify_tab_places_tabs_in_needs_input_working_review_ready_and_idle_done_columns() {
        assert_eq!(classify_tab(&[rail::Look::Waiting], false, 0), Column::NeedsInput);
        assert_eq!(classify_tab(&[rail::Look::Error], false, 0), Column::NeedsInput);
        assert_eq!(classify_tab(&[rail::Look::Idle], true, 0), Column::NeedsInput);
        assert_eq!(
            classify_tab(&[rail::Look::Working, rail::Look::Waiting], false, 5),
            Column::NeedsInput,
            "Needs Input takes priority over Working and dirty files"
        );
        assert_eq!(classify_tab(&[rail::Look::Working], false, 0), Column::Working);
        assert_eq!(
            classify_tab(&[rail::Look::Working, rail::Look::Done], false, 3),
            Column::Working,
            "Working takes priority over dirty files"
        );
        assert_eq!(classify_tab(&[rail::Look::Done], false, 2), Column::ReviewReady);
        assert_eq!(classify_tab(&[rail::Look::Idle], false, 1), Column::ReviewReady);
        assert_eq!(classify_tab(&[], false, 4), Column::ReviewReady);
        assert_eq!(classify_tab(&[rail::Look::Done], false, 0), Column::IdleDone);
        assert_eq!(classify_tab(&[rail::Look::Idle], false, 0), Column::IdleDone);
        assert_eq!(classify_tab(&[], false, 0), Column::IdleDone);
    }

    #[test]
    fn step_board_navigates_within_and_across_kanban_columns_and_never_selects_new_tab() {
        let by_col = [vec![2, 5], vec![1], Vec::new(), vec![0, 3, 4]];
        // Up and down wrap within the column.
        assert_eq!(step_board(&by_col, 2, Way::Down), 5);
        assert_eq!(step_board(&by_col, 5, Way::Down), 2);
        assert_eq!(step_board(&by_col, 0, Way::Up), 4);
        assert_eq!(step_board(&by_col, 4, Way::Down), 0);
        // Right jumps to the next non-empty column, clamping row index.
        assert_eq!(step_board(&by_col, 5, Way::Right), 1);
        assert_eq!(step_board(&by_col, 1, Way::Right), 0, "skips empty ReviewReady column");
        assert_eq!(step_board(&by_col, 4, Way::Right), 5, "wraps from IdleDone row 2 to NeedsInput clamped row 1");
        // Left jumps to the previous non-empty column.
        assert_eq!(step_board(&by_col, 0, Way::Left), 1, "skips empty ReviewReady column going left");
        assert_eq!(step_board(&by_col, 2, Way::Left), 0, "wraps left from NeedsInput row 0 to IdleDone row 0");
        // Out-of-bounds cursor (e.g. tabs.len() from Grid '+' card) snaps into the first non-empty column.
        assert_eq!(step_board(&by_col, 6, Way::Down), 5);
    }

    #[test]
    fn the_overview_opens_in_the_layout_it_was_last_left_in() {
        // Every test has a thread of its own, and so a memory of its own.
        assert_eq!(remembered_mode(), ViewMode::Grid, "the grid is where it begins");
        remember_mode(ViewMode::Board);
        assert_eq!(remembered_mode(), ViewMode::Board);
        remember_mode(ViewMode::Grid);
        assert_eq!(remembered_mode(), ViewMode::Grid);
    }

    #[test]
    fn the_board_is_kept_for_the_next_start_as_a_word_and_the_grid_as_none() {
        assert_eq!(ViewMode::Board.saved().as_deref(), Some("board"));
        assert_eq!(ViewMode::Grid.saved(), None, "the grid is what a layout without the word reads as");
        for mode in [ViewMode::Grid, ViewMode::Board] {
            assert_eq!(ViewMode::from_saved(mode.saved().as_deref()), mode, "{mode:?} comes back as it went");
        }
        // A word that this version does not know is the grid, not an error that loses the rest of the layout.
        assert_eq!(ViewMode::from_saved(Some("matrix")), ViewMode::Grid);
        assert_eq!(ViewMode::from_saved(Some("")), ViewMode::Grid);
    }

    #[test]
    fn a_window_that_was_kept_opens_the_overview_as_it_was_left_and_the_first_to_say_wins() {
        // Every test has a thread of its own, and so a memory of its own: nothing was chosen on it yet.
        assert_eq!(remembered_mode(), ViewMode::Grid);
        seed_mode(Some("board"));
        assert_eq!(remembered_mode(), ViewMode::Board, "what the layout says is where the overview opens");
        // A window that opens after that (another computer's) does not take the choice back.
        seed_mode(None);
        assert_eq!(remembered_mode(), ViewMode::Board);
        // A choice made since is the one that is kept.
        remember_mode(ViewMode::Grid);
        seed_mode(Some("board"));
        assert_eq!(remembered_mode(), ViewMode::Grid);
        assert_eq!(remembered_mode().saved(), None);
    }

    #[test]
    fn a_run_that_keeps_nothing_starts_at_the_grid_whatever_a_layout_says() {
        // `Workspace::new` hides the word from `seed_mode` when the session does not persist (a script, a test).
        seed_mode(Some("board").filter(|_| false));
        assert_eq!(remembered_mode(), ViewMode::Grid);
        seed_mode(Some("board"));
        assert_eq!(remembered_mode(), ViewMode::Grid, "the grid was the first to say");
    }

    #[test]
    fn the_bar_counts_the_tabs_that_ask_and_the_ones_with_work_to_look_over() {
        use Column::*;
        let none = Alerts::of([Working, IdleDone, IdleDone]);
        assert_eq!(none, Alerts::default());
        assert_eq!((none.total(), none.badge(), none.urgent()), (0, None, false));
        assert_eq!(none.words(), "Nothing waits for you");

        let review = Alerts::of([ReviewReady, Working, ReviewReady]);
        assert_eq!(review, Alerts { asking: 0, review: 2 });
        assert_eq!((review.badge().as_deref(), review.urgent()), (Some("2"), false));
        assert_eq!(review.words(), "2 to review");

        let asks = Alerts::of([NeedsInput, IdleDone]);
        assert_eq!((asks.badge().as_deref(), asks.urgent()), (Some("1"), true));
        assert_eq!(asks.words(), "1 tab asks for you");

        let both = Alerts::of([NeedsInput, ReviewReady, NeedsInput, Working]);
        assert_eq!(both, Alerts { asking: 2, review: 1 });
        assert_eq!(both.badge().as_deref(), Some("3"));
        assert_eq!(both.words(), "2 tabs ask for you, 1 to review");
    }

    #[test]
    fn the_badge_of_the_bar_does_not_grow_past_two_digits() {
        let many = Alerts { asking: 70, review: 40 };
        assert_eq!(many.badge().as_deref(), Some("99+"));
    }
}
