//! The new tab's PAGE (`design32_new_tab_start_page`; the owner's words of 2026-11-11: «я не такие табы хотел. какой смысл их в треде рисовать ???», «как в tern: вкладка, а там
//! плитки и выбираешь что»). A new tab is not a Thread with tiles drawn in its room: it is a page of its own, and what the person chooses on it is what runs in the tab.
//! It is ONE centred column: the title `New tab` over one quiet line, one row of two chips that say where it will run (the folder, and the Computer), a tile for each
//! agent that is here and a last one for the Terminal, and one quiet line of what the keys do. There is no field, no starters and no creature on it: nothing is written
//! yet, and the first message is the person's to write in the Thread that the tab becomes.
//!
//! The tiles are what the window's list of agents knows (`AgentList`, from `Workspace::start_list_for` and `Workspace::start_list_for_new_tab`; the order is the
//! catalogue's and does not follow the choice, so that a tile never moves under the pointer when it is pressed). An agent that is not here has no tile (`Add an agent…`
//! of the list is its way). A tile is the agent's mark, its name and ONE quiet line, `Ready` or the short reason it is not (`Sign in`); the lit tile is the agent that a
//! new tab would take (`agent_for_new_thread`), and the ring of the keyboard stands on it until an arrow moves it.
//!
//! The page is a view of its own, so that the places that show it have ONE implementation: a Thread that is a page (`ChatView::set_page`: the tab the plus, the key
//! and the menu make, the first tab of a window, and the new pane of a split of a Thread) and the window with no tab at all (`Workspace::render_empty`). Each says
//! where the tiles and the chips come from (`Sources`) and hears one event, `PageEvent::Chose`: the tile that was pressed, or that the ring was on at Return, or the Nth that a
//! digit named, or the one that a typed or pasted letter went to, with the letters. What a choice does is the host's: a Thread puts the page away for the agent it is already
//! (and the keyboard goes to its field), switches in its place for another (`Workspace::pick_agent`), or becomes a shell; the window with no tab opens a tab.
//!
//! How it is cut for the pane (`Form`, `form_of`): from `GRID_FROM` points a grid of tiles with their quiet line, in rows that are as even as they can be, five in a row at
//! most and two rows; from `TWO_FROM` two columns of smaller tiles (the name under the mark); under that a list of rows, a mark, the name and the quiet line at the right;
//! under `BARE_FROM` the same rows without the quiet line. That is what the WIDTH gives. A pane that is too low for the whole column in that form has the first of the others that
//! stands in it whole: the smaller tiles in as many to a row as the width holds and three rows at most (`Dense`), then the two columns, then the rows. Where none does, the
//! column scrolls under the title.

use super::agent_list::{self, AgentList, AgentRow};
use super::narrow::AROUND;
use super::*;
use gpui_kit::Keystroke;
use std::cell::Cell;
use std::rc::Rc;

/// What a script knows the page by, and the beginning of the name of each tile (`chat-start-tile-codex`, `chat-start-tile-terminal`).
pub(crate) const PAGE: &str = "chat-start-page";
pub(crate) const TILE_PREFIX: &str = "chat-start-tile-";
/// What the page calls itself, and what its tab, its head and the palette call it until a tile is chosen.
pub(crate) const NEW_TAB: &str = "New tab";

/// The narrowest pane that has the grid of tiles with their quiet line.
pub(super) const GRID_FROM: f32 = 560.0;
/// The narrowest pane that has two columns of smaller tiles; under it a list of rows.
pub(super) const TWO_FROM: f32 = 410.0;
/// The narrowest pane whose rows have their quiet line; under it they are a mark and a name.
pub(super) const BARE_FROM: f32 = 300.0;
/// The widest the column of the page is.
const COLUMN_MOST: f32 = 640.0;

/// How many tiles stand in a row at most, and how many rows: more are not a choice at a glance, and two columns that scroll are what holds the rest.
const MOST_PER_ROW: usize = 5;
const MOST_ROWS: usize = 2;
/// The smaller tiles that a page too low for its form has instead (`Form::Dense`): at least this many in a row (fewer are the two columns, which have their own form) and
/// this many rows at most.
const DENSE_LEAST: usize = 3;
const DENSE_ROWS: usize = 3;
/// A tile of the grid: its mark, its name and its quiet line stand in a box of this size.
const TILE_W: f32 = 112.0;
const TILE_H: f32 = 96.0;
/// A smaller tile of the two columns: the mark and the name under it.
const SMALL_W: f32 = 96.0;
const SMALL_H: f32 = 52.0;
/// A row of the list, and the widest it is.
const LIST_H: f32 = 40.0;
const LIST_MOST: f32 = 360.0;
/// The mark of a tile of the grid, of a smaller one and of a row.
const MARK: f32 = 32.0;
const SMALL_MARK: f32 = 24.0;
const LIST_MARK: f32 = 24.0;
/// The name of a tile and its quiet line, in points: the grid's own sizes (the name of a smaller tile is `ROW`).
const NAME: f32 = 13.0;
const QUIET: f32 = 11.5;
/// The title of the page, and the heights of its two lines (set, so that where the column stands is arithmetic).
const TITLE: f32 = 15.0;
const TITLE_H: f32 = 20.0;
const LINE_H: f32 = 16.0;
/// What stands between two tiles, and how much room the grid keeps at the sides of it.
const TILE_GAP: f32 = S2;
const AIR_SIDE: f32 = S4;
/// How far the middle of the column stands over the middle of the pane: a page looks centred when it is a little above it.
const LIFT: f32 = 24.0;
/// How dim a tile that lacks a sign-in is drawn (its tip says why): the mark and the words together.
const DIM: f32 = 0.6;

/// How the page is drawn in a pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Form {
    /// Tiles of `TILE_W` by `TILE_H`, `per_row` in a row (the last row may hold fewer): the mark, the name and the quiet line.
    Grid { per_row: usize },
    /// Smaller tiles, `per_row` in a row (the last row may hold fewer): the mark with the name under it, as in the two columns but in as many columns as the width holds. The page
    /// that is too low for the grid, or for the two columns, has this.
    Dense { per_row: usize },
    /// Two columns of smaller tiles, the mark with the name under it.
    Two,
    /// Rows: a mark, the name, and the quiet line at the right.
    List,
    /// Rows with no quiet line: a mark and the name.
    Bare,
}

impl Form {
    /// The word a script is told (`describe`).
    fn word(self) -> &'static str {
        match self {
            Form::Grid { .. } => "grid",
            Form::Dense { .. } => "dense",
            Form::Two => "two",
            Form::List => "list",
            Form::Bare => "bare",
        }
    }

    /// How many tiles stand in a row, for the arrows.
    fn per_row(self) -> usize {
        match self {
            Form::Grid { per_row } | Form::Dense { per_row } => per_row.max(1),
            Form::Two => 2,
            Form::List | Form::Bare => 1,
        }
    }

    /// Where the form stands in the order that a page gives them up in when it is too low: the grid, the smaller tiles, the two columns, the rows, the rows with no quiet line.
    fn rank(self) -> u8 {
        match self {
            Form::Grid { .. } => 0,
            Form::Dense { .. } => 1,
            Form::Two => 2,
            Form::List => 3,
            Form::Bare => 4,
        }
    }
}

/// How tall `rows` rows of tiles `each` points tall are, with the gap between the rows.
fn rows_tall(rows: usize, each: f32) -> f32 {
    rows as f32 * each + rows.saturating_sub(1) as f32 * TILE_GAP
}

/// How many tiles `tile_w` points wide stand in a row of the page of a pane `width` points wide, whose page is `around` points narrower than it: the column is `COLUMN_MOST` at
/// the widest and keeps its air at both sides. At least one, at most `MOST_PER_ROW`.
fn most_in_a_row(width: f32, around: f32, tile_w: f32) -> usize {
    let line = (width - around).min(COLUMN_MOST) - 2.0 * AIR_SIDE;
    (((line + TILE_GAP) / (tile_w + TILE_GAP)).floor() as usize).clamp(1, MOST_PER_ROW)
}

/// `tiles` tiles in rows of `most` at the most, as even as they can be: seven are four and three, not five and two. How many rows, and how many tiles in a row.
fn even_rows(tiles: usize, most: usize) -> (usize, usize) {
    let rows = tiles.div_ceil(most).max(1);
    (rows, tiles.div_ceil(rows).max(1))
}

/// What the pane's WIDTH gives: the roomiest form that the page can stand in. A measure that no frame has made yet is not a reason to draw less: a page that is not measured is
/// whole, and it takes its form from the second frame. The grid is cut by what it needs, never by what it would like: where its tiles do not stand in two rows of five at
/// most, it is the two columns that stand, and they scroll.
fn form_by_width(pane: Option<f32>, around: f32, tiles: usize) -> Form {
    let width = pane.unwrap_or(f32::MAX);
    if width < BARE_FROM {
        return Form::Bare;
    }
    if width < TWO_FROM {
        return Form::List;
    }
    if width < GRID_FROM {
        return Form::Two;
    }
    // The grid keeps its air at both sides of the column that the page is.
    let (rows, per_row) = even_rows(tiles, most_in_a_row(width, around, TILE_W));
    if rows <= MOST_ROWS {
        return Form::Grid { per_row };
    }
    Form::Two
}

/// The smaller tiles in as many to a row as a pane `width` points wide holds. None where fewer than `DENSE_LEAST` stand in a row (that is the two columns, which have their own
/// form) or where the tiles would need more than `DENSE_ROWS` rows.
fn dense_of(width: f32, around: f32, tiles: usize) -> Option<Form> {
    let most = most_in_a_row(width, around, SMALL_W);
    let (rows, per_row) = even_rows(tiles, most);
    (most >= DENSE_LEAST && rows <= DENSE_ROWS).then_some(Form::Dense { per_row })
}

/// Whether the column in `form` stands whole in a page `tall` points high: the title is `top_pad` from the top (a step at the least) and the hint under the tiles ends within the
/// page. The column's own foot of air under the hint is not asked for: it may scroll, and nothing that is drawn is cut.
fn fits(form: Form, tiles: usize, tall: f32) -> bool {
    let stack = stack_tall(form, tiles);
    top_pad(Some(tall), stack) + stack <= tall
}

/// The form of the page for `tiles` tiles in a pane `pane` points wide, whose page is `around` points narrower than it (`AROUND` for a page in a pane, which keeps its
/// border and its body's side round it; none for the window with no tab) and `tall` points high. The width gives the form (`form_by_width`); a page too low for the whole
/// column in it has the first that stands whole of the smaller tiles in rows (`Dense`, where the width holds three in a row), the two columns and the rows, in that order and
/// never one that is roomier than the width's own. Where none stands whole the width's form is kept, and the column scrolls under the title. A height that no frame has
/// measured is whole, as the width is.
pub(crate) fn form_of(pane: Option<f32>, tall: Option<f32>, around: f32, tiles: usize) -> Form {
    let by_width = form_by_width(pane, around, tiles);
    let Some(tall) = tall else { return by_width };
    let barer = [Form::Two, Form::List, Form::Bare].into_iter().filter(|form| form.rank() > by_width.rank());
    std::iter::once(by_width)
        .chain(dense_of(pane.unwrap_or(f32::MAX), around, tiles))
        .chain(barer)
        .find(|form| fits(*form, tiles, tall))
        .unwrap_or(by_width)
}

/// How tall the tiles are as the form stands them.
fn tiles_tall(form: Form, tiles: usize) -> f32 {
    match form {
        Form::Grid { per_row } => rows_tall(tiles.div_ceil(per_row.max(1)), TILE_H),
        Form::Dense { per_row } => rows_tall(tiles.div_ceil(per_row.max(1)), SMALL_H),
        Form::Two => rows_tall(tiles.div_ceil(2), SMALL_H),
        Form::List | Form::Bare => rows_tall(tiles, LIST_H),
    }
}

/// How tall the whole column is: the title and its line, the chips, the tiles and the hint, with the room between them.
fn stack_tall(form: Form, tiles: usize) -> f32 {
    (TITLE_H + LINE_H) + S4 + crate::controls::HIT + S5 + tiles_tall(form, tiles) + S5 + LINE_H
}

/// How far the title stands from the top of a pane `tall` points high: the column's middle is `LIFT` over the pane's, and a pane that is too low for the column keeps
/// the title a step from its top and scrolls what is under it. None before a frame has measured the pane: the column is a step from the top for that one frame.
fn top_pad(tall: Option<f32>, stack: f32) -> f32 {
    tall.map_or(S5, |tall| ((tall - stack) / 2.0 - LIFT).max(S5))
}

/// A way of the arrows over the tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dir {
    Left,
    Right,
    Up,
    Down,
}

/// The tile the ring goes to from tile `at` of `tiles` that stand `per_row` in a row (the last row may hold fewer), one step in `dir`. Left and right walk the tiles in
/// the order they are drawn in and come round at the ends; up and down keep the column and come round from the last row to the first (a row that is shorter is
/// reached at its last tile); in one row they stay where they are.
pub(super) fn step(at: usize, tiles: usize, per_row: usize, dir: Dir) -> usize {
    if tiles == 0 {
        return 0;
    }
    let per_row = per_row.clamp(1, tiles);
    let at = at.min(tiles - 1);
    let (rows, row, column) = (tiles.div_ceil(per_row), at / per_row, at % per_row);
    match dir {
        Dir::Left => (at + tiles - 1) % tiles,
        Dir::Right => (at + 1) % tiles,
        Dir::Down => {
            let to = if row + 1 < rows { (row + 1) * per_row + column } else { column };
            to.min(tiles - 1)
        }
        Dir::Up => {
            let to = if row > 0 { (row - 1) * per_row + column } else { (rows - 1) * per_row + column };
            to.min(tiles - 1)
        }
    }
}

/// One tile of the page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Tile {
    /// What a choice is told (`PageEvent::Chose`): the id of the agent in the catalogue, `agent_list::TERMINAL` for the shell. The probe name ends in it.
    pub id: String,
    pub name: String,
    /// The tab has this agent now, or would take it: the first message goes to it.
    pub lit: bool,
    /// The agent is here but waits for something that the person does (a sign-in) or its last check failed: the tile is dim, and its tip says why.
    pub dim: bool,
    /// The one quiet line under the name: `Ready`, or the word that the list of agents says (`Sign in`, `Failed`); for the shell its key.
    pub status: String,
    /// What the tip says, one row for each, and where the tile has a key of its own the key at the right of the last one.
    pub says: Vec<String>,
    /// What is known of the agent besides: the default, how much of its plan is left, why its check failed (`AgentRow::note`). Empty where nothing is.
    pub note: String,
    /// The key that does the same as the tile (`Terminal` only: New Terminal's), as a hint.
    pub keys: Option<&'static str>,
    /// The shell's tile, which has the mark of a shell and no agent behind it.
    pub shell: bool,
}

/// What a quiet word of a row of the list of agents means, said as the first row of the tile's tip: the one thing that the person could do about the dim tile.
fn reason_of(word: &str) -> Option<&'static str> {
    match word {
        "Sign in" => Some("Needs a sign-in before it can answer"),
        "Failed" => Some("The last check of it failed"),
        "Not installed" => Some("It is not installed any more"),
        _ => None,
    }
}

/// A sentence that begins with a capital: `TERMINAL_NOTE` is the second line of a row of the list, in lower case.
fn sentence(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

impl Tile {
    fn of_agent(row: &AgentRow) -> Tile {
        let says = reason_of(&row.word).map(str::to_string).into_iter().chain(row.tip_lines()).collect();
        // The list says a word only where there is something to do or something wrong; an agent that it says nothing of can be started, and that is `Ready`.
        let status = if row.word.is_empty() { "Ready".to_string() } else { row.word.clone() };
        Tile { id: row.id.clone(), name: row.name.clone(), lit: row.in_use, dim: !row.word.is_empty(), status, says, note: row.note.clone(), keys: None, shell: false }
    }

    fn of_shell() -> Tile {
        let keys = agent_list::terminal_keys();
        Tile {
            id: agent_list::TERMINAL.to_string(),
            name: "Terminal".to_string(),
            lit: false,
            dim: false,
            status: keys.map_or_else(|| "Plain shell".to_string(), str::to_string),
            says: vec![sentence(agent_list::TERMINAL_NOTE)],
            note: String::new(),
            keys,
            shell: true,
        }
    }

    /// The rows of the tile's tip: the name leads them where the tile has no room for it (`shows_name` is false), then what is known of the agent. Empty where
    /// a tile that shows its name has nothing to say.
    pub(super) fn tip_rows(&self, shows_name: bool) -> Vec<(String, Option<String>)> {
        let lines: Vec<String> = (!shows_name).then(|| self.name.clone()).into_iter().chain(self.says.iter().cloned()).collect();
        let last = lines.len().saturating_sub(1);
        lines.into_iter().enumerate().map(|(at, line)| (line, if at == last { self.keys.map(str::to_string) } else { None })).collect()
    }
}

/// The tiles of the page for `list`: the agents that are here, in the order the list has them, then `Terminal` where the list has it. None where no agent is here:
/// with nothing to choose from there is no page to draw tiles on, and the row over the field and the list say what there is to do.
pub(crate) fn tiles(list: &AgentList) -> Vec<Tile> {
    // An agent in use that no card of the catalogue is stands first in the list with no id (a program of the person's own): there is nothing to switch back to.
    let agents: Vec<Tile> = list.rows.iter().filter(|row| !row.id.is_empty()).map(Tile::of_agent).collect();
    if agents.is_empty() {
        return Vec::new();
    }
    agents.into_iter().chain(list.terminal.then(Tile::of_shell)).collect()
}

/// What the page shows of where it will run: the name of the folder, its branch where it is known, and the Computer (none for this Mac, which `this_mac` names).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Chips {
    pub folder: String,
    pub branch: Option<String>,
    pub computer: Option<String>,
    pub this_mac: String,
}

/// The chips for a folder as the head says it (`~` for the home folder, the last word of the path otherwise): what the window with no tab gives the page.
pub(crate) fn chips_for(dir: Option<&Path>, branch: Option<String>, computer: Option<String>, this_mac: String) -> Chips {
    let home = crate::os_paths::home_var().and_then(|home| home.into_string().ok());
    let full = dir.map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default();
    let folder = super::newroom::folder_of(&super::newroom::shown_path(&full, home.as_deref()));
    Chips { folder, branch, computer, this_mac }
}

/// Where a page gets what it draws. The host says, and the page asks at every frame (a closure over the window or over the Thread that holds it): the tiles (none where
/// there is nothing to choose), the chips, and whether a menu of the pane is open (a tip that is on its way when one opens is not taken back by GPUI).
#[derive(Clone)]
pub(crate) struct Sources {
    pub tiles: agent_list::AgentsSource,
    pub chips: Rc<dyn Fn(&App) -> Chips>,
    pub menu_open: Rc<dyn Fn(&App) -> bool>,
}

/// What the page says to its host.
pub(crate) enum PageEvent {
    /// A tile was chosen: pressed, or had the ring at Return, or was named by a digit, or a letter was typed (or pasted) and the ring was on it, in which case `text` holds the
    /// letters, for the Thread that the tab becomes to have them in its field. `alt` asks for the choice to open in a new tab and leave this page as it is.
    Chose { id: String, alt: bool, text: String },
}

impl EventEmitter<PageEvent> for StartPage {}

/// The tiles and the form they stand in, in one frame: what is drawn, and what the keys walk.
struct Current {
    tiles: Vec<Tile>,
    form: Form,
}

impl Current {
    /// The place of the lit tile.
    fn lit(&self) -> Option<usize> {
        self.tiles.iter().position(|tile| tile.lit)
    }
}

pub(crate) struct StartPage {
    theme: Theme,
    /// Where the keyboard is while the page has it: the Thread's own field handle for a Thread that is a page (nothing else draws it then), the window's for the window with no tab.
    focus: FocusHandle,
    sources: Sources,
    /// How much narrower the page is than the pane that the forms are named by (`form_of`).
    around: f32,
    /// The tile that the arrows put the ring on, by its id; none while the ring is on the lit one.
    ring: Option<String>,
    /// The stops of the Tab key: one handle for each tile, kept from one frame to the next so that the keyboard stays on the tile.
    stops: RefCell<HashMap<String, FocusHandle>>,
    /// How wide and how tall the page was in the last frame, in real points; zero before one.
    span: Rc<Cell<(f32, f32)>>,
}

impl StartPage {
    /// A page whose pane is `around` points wider than it (`form_of`).
    pub(crate) fn new(theme: Theme, focus: FocusHandle, sources: Sources, around: f32) -> StartPage {
        StartPage { theme, focus, sources, around, ring: None, stops: RefCell::default(), span: Rc::default() }
    }

    pub(crate) fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        if self.theme != theme {
            self.theme = theme;
            cx.notify();
        }
    }

    /// The handle of the Tab stop called `name`, made on the first ask and the same on every later one.
    fn stop_handle(&self, name: &str, cx: &App) -> FocusHandle {
        self.stops.borrow_mut().entry(name.to_string()).or_insert_with(|| cx.focus_handle().tab_stop(true)).clone()
    }

    /// The width the form is cut by (the pane's, which is `around` wider than the page) and the height of the page, in points of the design; none before a frame has
    /// measured it.
    fn measure(&self) -> (Option<f32>, Option<f32>) {
        let (wide, tall) = self.span.get();
        ((wide > 0.0).then(|| crate::scale::design(wide) + self.around), (tall > 0.0).then(|| crate::scale::design(tall)))
    }

    /// The tiles as the host gives them now and the form they stand in. None where there is no list or no tile.
    fn current(&self, cx: &App) -> Option<Current> {
        let tiles = tiles(&(self.sources.tiles)(cx)?);
        if tiles.is_empty() {
            return None;
        }
        let (pane, tall) = self.measure();
        let form = form_of(pane, tall, self.around, tiles.len());
        Some(Current { tiles, form })
    }

    /// The tile that has the ring: the one that the arrows put it on, or else the lit one. None where no tile is lit and the arrows have not moved it.
    fn ring_at(&self, current: &Current) -> Option<usize> {
        self.ring.as_ref().and_then(|id| current.tiles.iter().position(|tile| &tile.id == id)).or(current.lit())
    }

    /// Whether there is a tile to choose: a page with none is no page, and its host takes it away.
    pub(crate) fn has_tiles(&self, cx: &App) -> bool {
        self.current(cx).is_some()
    }

    /// The id of the lit tile: the agent that the tab is with, or would be with.
    pub(crate) fn lit_id(&self, cx: &App) -> Option<String> {
        let current = self.current(cx)?;
        current.lit().map(|at| current.tiles[at].id.clone())
    }

    /// What a script reads of the page (the line `start page:` of the Thread's report): how it is cut for the pane (`grid`, `dense`, `two`, `list` or `bare`) and then the tiles in
    /// order, each by the end of its probe name, the lit one, the one that has the ring and a dim one said. None where there is nothing to choose.
    pub(crate) fn describe(&self, cx: &App) -> Option<String> {
        let current = self.current(cx)?;
        let ring = self.ring_at(&current);
        let words: Vec<String> = current
            .tiles
            .iter()
            .enumerate()
            .map(|(ix, tile)| format!("{}{}{}{}", tile.id, if tile.lit { " lit" } else { "" }, if ring == Some(ix) { " ring" } else { "" }, if tile.dim { " dim" } else { "" }))
            .collect();
        Some(format!("{} | {}", current.form.word(), words.join(" | ")))
    }

    /// An arrow: the ring moves over the tiles. Whether the key was the page's.
    fn move_ring(&mut self, dir: Dir, cx: &mut Context<Self>) -> bool {
        let Some(current) = self.current(cx) else { return false };
        let last = current.tiles.len() - 1;
        let to = match self.ring_at(&current) {
            Some(at) => step(at, current.tiles.len(), current.form.per_row(), dir),
            None if matches!(dir, Dir::Left | Dir::Up) => last,
            None => 0,
        };
        self.ring = Some(current.tiles[to].id.clone());
        cx.notify();
        true
    }

    /// Return: the tile that has the ring is chosen, as a press on it is. Whether the key was the page's (it is not where no tile has the ring).
    fn choose_ringed(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(current) = self.current(cx) else { return false };
        let Some(at) = self.ring_at(&current) else { return false };
        let id = current.tiles[at].id.clone();
        self.chose(id, false, String::new(), cx);
        true
    }

    /// A digit: the Nth tile is chosen. Whether there is one.
    fn choose_nth(&mut self, nth: usize, cx: &mut Context<Self>) -> bool {
        let Some(current) = self.current(cx) else { return false };
        let Some(tile) = current.tiles.get(nth) else { return false };
        let id = tile.id.clone();
        self.chose(id, false, String::new(), cx);
        true
    }

    /// Letters typed or pasted: the conversation starts with the agent that has the ring, with the letters in its field. The shell is no agent that a letter goes to, so a ring
    /// on `Terminal` is let go and the letters go to the lit agent. Whether anything was taken: words that are only space start nothing, and a page with no lit tile and no
    /// ring has no agent to give them to.
    pub(crate) fn typed(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        if text.trim().is_empty() {
            return false;
        }
        let Some(current) = self.current(cx) else { return false };
        let at = self.ring_at(&current).filter(|at| !current.tiles[*at].shell).or(current.lit());
        let Some(at) = at else { return false };
        let id = current.tiles[at].id.clone();
        self.chose(id, false, text.to_string(), cx);
        true
    }

    fn chose(&mut self, id: String, alt: bool, text: String, cx: &mut Context<Self>) {
        self.ring = None;
        cx.emit(PageEvent::Chose { id, alt, text });
        cx.notify();
    }

    /// The words on the clipboard start the conversation, as typed ones do, and the key that pasted them is taken. Where the clipboard has no words, or only space, nothing
    /// is taken and the key goes on as it did.
    fn paste(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) && self.typed(&text, cx) {
            cx.stop_propagation();
        }
    }

    /// A key that went down while the page has the keyboard (or one of its tiles has). The arrows, Return and the digits are the page's; a letter starts the conversation; a
    /// paste key (Command-V, and on a PC Control-V and Shift-Insert) pastes; and everything else with Command, Control or Option is the keymap's and the terminal's, as ever.
    /// Escape is nobody's here: the page has nothing to leave.
    fn key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        let modifiers = keys.modifiers;
        // The keys that a PC person presses to paste come before the rule for Control, which lets every other chord of it go on to the keymap.
        if crate::keymap::windows::windows_keys() && pastes_as_a_pc(keys) {
            self.paste(cx);
            return;
        }
        if modifiers.control || modifiers.alt || modifiers.function {
            return;
        }
        if modifiers.platform {
            if keys.key == "v" && !modifiers.shift {
                self.paste(cx);
            }
            return;
        }
        let dir = match keys.key.as_str() {
            "left" => Some(Dir::Left),
            "right" => Some(Dir::Right),
            "up" => Some(Dir::Up),
            "down" => Some(Dir::Down),
            _ => None,
        };
        let taken = if let Some(dir) = dir {
            !modifiers.shift && self.move_ring(dir, cx)
        } else if keys.key == "enter" {
            !modifiers.shift && self.choose_ringed(cx)
        } else if let Some(digit) = keys.key.chars().next().filter(|digit| keys.key.len() == 1 && ('1'..='9').contains(digit)) {
            !modifiers.shift && self.choose_nth(digit as usize - '1' as usize, cx)
        } else if let Some(text) = super::letter_on_words::letter_of(keys).filter(|_| !super::letter_on_words::ime_in_use()) {
            // The first key of an input method that composes is the method's: its letters are not taken from under it (the arrows, Return and the tiles still work).
            self.typed(&text, cx)
        } else {
            false
        };
        if taken {
            cx.stop_propagation();
        }
    }

    /// A press on a tile: it is chosen (⌥ for a new tab).
    fn pressed(&mut self, id: &str, alt: bool, cx: &mut Context<Self>) {
        self.chose(id.to_string(), alt, String::new(), cx);
    }
}

/// Whether this key is the paste of a PC: Control-V, or Shift-Insert, each with nothing else held. Control-Shift-V is the Terminal's paste (`keymap::windows`), and it and every
/// other chord of these keys are the keymap's, as they were. Command-V is a Mac's, and the page reads it apart.
fn pastes_as_a_pc(keys: &Keystroke) -> bool {
    let held = &keys.modifiers;
    if held.function {
        return false;
    }
    match keys.key.as_str() {
        "v" => crate::keymap::windows::secondary_alone_as(true, held),
        "insert" => held.shift && !held.control && !held.alt && !held.platform,
        _ => false,
    }
}

/// A mark with nothing to see, at the corner of the page and as big as it, that says how big the page is, so that the form is cut by it from the next frame.
fn measured(span: &Rc<Cell<(f32, f32)>>, me: &WeakEntity<StartPage>) -> AnyElement {
    let (span, me) = (span.clone(), me.clone());
    gpui_kit::canvas(
        move |bounds, _, cx| {
            let now = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            let was = span.replace(now);
            if (now.0 - was.0).abs() > 0.5 || (now.1 - was.1).abs() > 0.5 {
                let me = me.clone();
                cx.defer(move |cx| {
                    me.update(cx, |_, cx| cx.notify()).ok();
                });
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// The hint line under the tiles: what the keys do, in the keys' own signs where the pane has room and in plain words where it has not.
fn hint_words(form: Form) -> &'static str {
    match form {
        Form::Grid { .. } => "\u{2191} \u{2193} \u{2190} \u{2192} choose \u{b7} Return starts \u{b7} type to start with the lit one",
        Form::Dense { .. } | Form::Two => "\u{2191} \u{2193} \u{2190} \u{2192} choose \u{b7} Return starts",
        Form::List | Form::Bare => "Arrow keys choose \u{b7} Return starts",
    }
}

/// The row of the two chips: where it will run, as the row over the field of an empty Thread says it, and with the names that row has (`chat-new-folder`, `chat-new-branch`,
/// `chat-new-where`). They are plain words: nothing is pressed here.
fn chips_row(chips: &Chips, theme: Theme) -> AnyElement {
    let (ink, faint) = (dim(theme), theme.text_faint);
    let word = |text: String| div().min_w_0().truncate().child(SharedString::from(text)).into_any_element();
    let (place_glyph, place_words) = match &chips.computer {
        Some(name) => (assets::SERVER, name.clone()),
        None => (assets::LAPTOP, chips.this_mac.clone()),
    };
    let mut folder = vec![glyph(assets::FOLDER, crate::controls::ICON_SMALL, ink).into_any_element(), word(chips.folder.clone())];
    if let Some(branch) = chips.branch.clone() {
        folder.push(named(div().min_w_0().max_w(px(90.0)).truncate().text_color(faint).child(SharedString::from(branch)), || "chat-new-branch".to_string()).into_any_element());
    }
    let place = vec![glyph(place_glyph, crate::controls::ICON_SMALL, ink).into_any_element(), word(place_words)];
    div()
        .w_full()
        .flex()
        .flex_wrap()
        .justify_center()
        .items_center()
        .gap(px(S1))
        .child(super::newroom::plain_words("chat-new-folder", folder, ink))
        .child(super::newroom::plain_words("chat-new-where", place, ink))
        .into_any_element()
}

/// What every tile of one frame is drawn against: the cut of the page for the pane, the colours, and whether a menu of the pane is open (no tip comes then).
#[derive(Clone, Copy)]
struct Setting {
    form: Form,
    theme: Theme,
    menu_open: bool,
}

/// One tile in the form of the page: its mark and its words as the form says, the fill of a chosen choice for the lit one, the ring of the keyboard for the one that has
/// it, the pointer's wash for the others. Each is a stop of the Tab key, and says in its tip what it is not told by its words.
fn tile_element(ix: usize, tile: &Tile, setting: Setting, ringed: bool, handle: &FocusHandle, me: &WeakEntity<StartPage>) -> AnyElement {
    let Setting { form, theme, menu_open } = setting;
    let probe = format!("{TILE_PREFIX}{}", tile.id);
    let shows_name = true;
    let ink = if tile.lit { theme.text } else { dim(theme) };
    let mark = |size: f32| {
        if tile.shell {
            let shell = crate::mark::head_tile(None, None);
            widgets::disc(size, shell.tint, shell.face, None, theme)
        } else {
            widgets::disc(size, crate::mark::auto_rgb(&tile.name), agent_list::face_of(&tile.name), None, theme)
        }
    };
    let (me, id) = (me.clone(), tile.id.clone());
    // A tile is a card on the tone of the field's own, with the one hairline edge that every surface of the ladder has (a tile at rest is still a tile on a pane that is
    // nearly its own colour); the lit one has the quiet fill of a chosen choice.
    let lit_fill = design::selected(&theme, Tone::Panel);
    let (over, down) = (design::hover(&theme, Tone::Panel), design::pressed(&theme, Tone::Panel));
    let rows: Vec<widgets::TipRow> = tile.tip_rows(shows_name).into_iter().map(|(line, key)| (SharedString::from(line), key.map(SharedString::from))).collect();
    let note = (!tile.note.is_empty()).then(|| SharedString::from(tile.note.clone()));
    let name = |size: f32, ink: gpui_kit::Hsla| div().max_w_full().min_w_0().truncate().text_size(px(size)).text_color(ink).child(SharedString::from(tile.name.clone()));
    let body = div().id(("chat-start-tile", ix)).flex_none().flex().text_color(ink);
    let body = match form {
        Form::Grid { .. } => body
            .w(px(TILE_W))
            .h(px(TILE_H))
            .px(px(S2))
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(S2))
            .rounded(px(design::R_PANEL))
            .child(mark(MARK))
            .child(
                div()
                    .max_w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(1.0))
                    .child(name(NAME, ink))
                    .child(div().max_w_full().min_w_0().truncate().text_size(px(QUIET)).text_color(theme.text_faint).child(SharedString::from(tile.status.clone()))),
            ),
        Form::Dense { .. } | Form::Two => body
            .w(px(SMALL_W))
            .h(px(SMALL_H))
            .px(px(S1))
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(S1 - 1.0))
            .rounded(px(design::R_PANEL))
            .child(mark(SMALL_MARK))
            .child(name(ROW, ink)),
        Form::List | Form::Bare => body
            .w_full()
            .h(px(LIST_H))
            .px(px(S3))
            .items_center()
            .gap(px(S3))
            .rounded(px(design::R_CONTROL))
            .child(mark(LIST_MARK))
            .child(name(NAME, ink).flex_1())
            .when(form == Form::List, |this| {
                this.child(div().flex_none().max_w(px(120.0)).truncate().text_size(px(QUIET)).text_color(theme.text_faint).child(SharedString::from(tile.status.clone())))
            }),
    };
    let element = body
        .when(tile.dim, |this| this.opacity(DIM))
        .tone(&theme, Tone::Panel)
        .edge(&theme, Tone::Panel)
        .when(tile.lit, |this| this.bg(lit_fill).cursor_default())
        .when(!tile.lit, |this| this.cursor_pointer().hover(move |style| style.bg(over)).active(move |style| style.bg(down)))
        .when(ringed, |this| this.shadow(design::focus_ring(&theme)))
        .on_click(move |event, _, cx| {
            let alt = event.modifiers().alt;
            me.update(cx, |page, cx| page.pressed(&id, alt, cx)).ok();
        });
    // A tip that was on its way when a menu of the pane opened is not taken back by GPUI, so the tip is not on the tile in the frames while one is open.
    let element = crate::controls::key_stop(element, handle, probe.clone(), &theme).when(!menu_open && !rows.is_empty(), |this| this.tooltip(widgets::tip_rows_of(rows, note, theme)));
    named(element, move || probe.clone()).into_any_element()
}

impl Render for StartPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The page and each tile are drawn again at every frame, and one that is gone leaves no box behind.
        forget_named("chat-start-");
        for name in ["chat-new-folder", "chat-new-branch", "chat-new-where"] {
            forget_named(name);
        }
        let theme = self.theme;
        let me = cx.entity().downgrade();
        let (pane, tall) = self.measure();
        let current = self.current(cx);
        let keyboard = self.focus.is_focused(window);
        let menu_open = (self.sources.menu_open)(cx);
        let chips = (self.sources.chips)(cx);
        let (form, count) = current.as_ref().map_or((form_of(pane, tall, self.around, 0), 0), |current| (current.form, current.tiles.len()));
        let ringed = current.as_ref().and_then(|current| self.ring_at(current)).filter(|_| keyboard);
        let tiles: Vec<AnyElement> = current
            .iter()
            .flat_map(|current| current.tiles.iter().enumerate())
            .map(|(ix, tile)| tile_element(ix, tile, Setting { form, theme, menu_open }, ringed == Some(ix), &self.stop_handle(&format!("{TILE_PREFIX}{}", tile.id), cx), &me))
            .collect();
        let tiles_el = match form {
            Form::Grid { per_row } | Form::Dense { per_row } => {
                let mut rows: Vec<AnyElement> = Vec::new();
                let mut tiles = tiles.into_iter();
                loop {
                    let line: Vec<AnyElement> = tiles.by_ref().take(per_row.max(1)).collect();
                    if line.is_empty() {
                        break;
                    }
                    rows.push(div().flex().justify_center().gap(px(TILE_GAP)).children(line).into_any_element());
                }
                div().flex().flex_col().items_center().gap(px(TILE_GAP)).children(rows).into_any_element()
            }
            Form::Two => div().w(px(2.0 * SMALL_W + TILE_GAP)).flex().flex_wrap().gap(px(TILE_GAP)).children(tiles).into_any_element(),
            Form::List | Form::Bare => div().w_full().max_w(px(LIST_MOST)).flex().flex_col().gap(px(TILE_GAP)).children(tiles).into_any_element(),
        };
        let title = div()
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .child(named(div().h(px(TITLE_H)).text_size(px(TITLE)).font_weight(FontWeight::SEMIBOLD).text_color(theme.text).child(NEW_TAB), || "chat-start-title".to_string()))
            .child(div().h(px(LINE_H)).text_size(px(QUIET)).text_color(theme.text_faint).child("Choose what runs in it"));
        let hint = named(
            div().w_full().px(px(S4)).text_center().text_size(px(QUIET)).text_color(theme.text_faint).child(hint_words(form)),
            || "chat-start-hint".to_string(),
        );
        let column = div()
            .w_full()
            .max_w(px(COLUMN_MOST))
            .px(px(AIR_SIDE))
            .pt(px(S4))
            .pb(px(S5))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(S5))
            .child(chips_row(&chips, theme))
            .child(tiles_el)
            .child(hint);
        let scroll = div().id("chat-start-scroll").w_full().flex_1().min_h_0().flex().flex_col().items_center().overflow_y_scroll().child(column);
        let focus = self.focus.clone();
        named(
            div()
                .size_full()
                .min_h_0()
                .relative()
                .flex()
                .flex_col()
                .items_center()
                .track_focus(&self.focus)
                .key_context("StartPage")
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| this.key_down(event, cx)))
                // A press on the page that is on no tile takes the keyboard to it, so that the arrows and the letters are its own again.
                .on_mouse_down(MouseButton::Left, move |_, window, cx| window.focus(&focus, cx))
                .child(measured(&self.span, &me))
                .child(div().flex_none().h(px(top_pad(tall, stack_tall(form, count)))))
                .child(title)
                .child(scroll),
            || PAGE.to_string(),
        )
    }
}

/// What a Thread holds while it is a page.
pub(super) struct PageState {
    pub(super) page: Entity<StartPage>,
    _heard: Subscription,
}

impl ChatView {
    /// The Thread is the page now, if it can be. A page takes the place of everything the Thread draws, and the Thread under it is the one that a new tab opens today: its agent is
    /// started and its field is the page's keyboard, so that the page costs what the Thread cost, and the first message is as quick (`Workspace::show_page`). `list` is what the
    /// window says the tiles are NOW: the window asks for it itself, because it is the window that is being updated when a tab opens, and the page's own source reads the window
    /// (which it may not while it is updated; the page asks it again at every frame, when it may). A page with no tile on it is no page: where no agent is here there is nothing to
    /// choose, and the Thread says so and has its list open, as it always has. Whether it is a page now: not where the window has not said where the tiles come from.
    pub fn set_page(&mut self, list: &AgentList, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.page.is_some() {
            return true;
        }
        let Some(source) = self.start_source() else { return false };
        if tiles(list).is_empty() {
            return false;
        }
        let (view, theme) = (cx.entity().downgrade(), self.theme);
        let chips_of = view.clone();
        let menu_of = view.clone();
        let sources = Sources {
            tiles: source,
            chips: Rc::new(move |cx: &App| {
                chips_of.upgrade().map(|view| view.read(cx).page_chips(cx)).unwrap_or_default()
            }),
            menu_open: Rc::new(move |cx: &App| menu_of.upgrade().is_some_and(|view| view.read(cx).pane_menu_open(cx))),
        };
        let focus = self.focus.clone();
        let page = cx.new(|_| StartPage::new(theme, focus, sources, AROUND));
        let heard = cx.subscribe_in(&page, window, |this, _, event: &PageEvent, window, cx| match event {
            PageEvent::Chose { id, alt, text } => this.page_chose(id.clone(), *alt, text.clone(), window, cx),
        });
        self.page = Some(PageState { page, _heard: heard });
        cx.notify();
        true
    }

    /// What the page shows of where the tab runs (`Chips`): the Thread's own folder, branch and Computer, as the row over its field says them.
    fn page_chips(&self, cx: &App) -> Chips {
        let facts = self.room_facts(cx);
        Chips { folder: facts.folder, branch: facts.branch, computer: facts.computer, this_mac: facts.this_mac }
    }

    /// What a script reads of the page: see `StartPage::describe`. None where the Thread is no page.
    pub fn page_describe(&self, cx: &App) -> Option<String> {
        self.page.as_ref()?.page.read(cx).describe(cx)
    }

    /// Words typed (or put in by an input method) while the Thread is a page: they start the conversation with the agent that has the ring. Whether the page took them: it
    /// takes every word while it is shown, and words that are only space start nothing. The page asks the window for its tiles, and the window may be the one that is being
    /// updated now (a script's `type` comes through it), so the words are given to the page when that update is over.
    pub(super) fn page_typed(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        let Some(page) = self.page.as_ref().map(|state| state.page.clone()) else { return false };
        let text = text.to_string();
        cx.defer(move |cx| {
            page.update(cx, |page, cx| {
                page.typed(&text, cx);
            });
        });
        true
    }

    /// A tile was chosen on the page of this Thread. What was typed is in the field before anything else, whichever Thread it ends up in (`replace_pane` carries a draft over).
    /// The agent that this Thread is with already is no change: the page goes, and the keyboard is in the field. Any other choice, and ⌥ for the same one, is the window's.
    fn page_chose(&mut self, id: String, alt: bool, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let lit = self.page.as_ref().and_then(|state| state.page.read(cx).lit_id(cx));
        if !text.is_empty() {
            self.composer.update(cx, |input, cx| input.replace(text, window, cx));
            self.empty = self.composer.read(cx).value().trim().is_empty();
            self.draft_edited = true;
            self.draft_save_now(cx);
        }
        if !alt && lit.as_deref() == Some(id.as_str()) {
            self.page = None;
            window.focus(&self.focus, cx);
            cx.emit(ChatEvent::PageDone);
            cx.notify();
            return;
        }
        cx.emit(ChatEvent::PagePick { id, alt });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, name: &str, word: &str, in_use: bool) -> AgentRow {
        AgentRow { id: id.into(), name: name.into(), word: word.into(), command: format!("{id} --acp"), note: String::new(), lacks: String::new(), in_use, open: 0 }
    }

    fn list(rows: Vec<AgentRow>, terminal: bool) -> AgentList {
        let current = rows.iter().find(|row| row.in_use).map(|row| row.name.clone()).unwrap_or_default();
        AgentList { rows, current, terminal, ..AgentList::default() }
    }

    #[test]
    fn the_page_has_a_form_for_each_width_of_the_pane() {
        // 1024, 560 and 410 are the widths of the pictures; 559.9, 409.9 and 299.9 are the last points of the narrower form.
        for (pane, want) in [
            (1024.0, Form::Grid { per_row: 4 }),
            (560.0, Form::Grid { per_row: 4 }),
            (559.9, Form::Two),
            (410.0, Form::Two),
            (409.9, Form::List),
            (300.0, Form::List),
            (299.9, Form::Bare),
            (140.0, Form::Bare),
        ] {
            assert_eq!(form_of(Some(pane), None, AROUND, 7), want, "seven tiles in a pane of {pane} points");
        }
    }

    #[test]
    fn a_pane_that_no_frame_has_measured_is_whole() {
        assert_eq!(form_of(None, None, AROUND, 7), Form::Grid { per_row: 4 }, "the first frame is drawn whole, and takes its form from the second");
    }

    #[test]
    fn the_window_with_no_tab_has_no_border_round_its_page() {
        // A page in a pane is `AROUND` narrower than the pane; the window's page is as wide as the window.
        assert_eq!(form_of(Some(560.0), None, 0.0, 7), Form::Grid { per_row: 4 });
        assert_eq!(form_of(Some(559.9), None, 0.0, 7), Form::Two);
        // The line of the grid is the page's less its air: 560 - 32 = 528 holds four tiles of 112 with their gaps (4 * 112 + 3 * 8 = 472) and not five (592).
        assert_eq!(form_of(Some(560.0), None, 0.0, 5), Form::Grid { per_row: 3 }, "five tiles are two rows of three where only four stand in a row");
        // The column is 640 wide at most, 608 inside its air: five tiles stand in a row (592).
        assert_eq!(form_of(Some(700.0), None, 0.0, 5), Form::Grid { per_row: 5 });
        assert_eq!(form_of(Some(700.0), None, 0.0, 6), Form::Grid { per_row: 3 }, "six are two rows of three");
    }

    #[test]
    fn the_tiles_stand_in_rows_that_are_as_even_as_they_can_be_five_in_a_row_and_two_rows_at_most() {
        for (tiles, per_row) in [(1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 3), (7, 4), (8, 4), (9, 5), (10, 5)] {
            assert_eq!(form_of(Some(1024.0), None, AROUND, tiles), Form::Grid { per_row }, "{tiles} tiles at 1024 points");
        }
        assert_eq!(form_of(Some(1024.0), None, AROUND, 11), Form::Two, "eleven would be three rows: two columns that scroll hold that many");
        // At 560 points four fit in a row (a page of 534, the air at both sides, and a tile and its gap are 120).
        assert_eq!(form_of(Some(560.0), None, AROUND, 8), Form::Grid { per_row: 4 });
        assert_eq!(form_of(Some(560.0), None, AROUND, 9), Form::Two, "nine are three rows of four there");
    }

    #[test]
    fn a_page_too_low_for_the_form_its_width_gives_has_the_first_that_stands_whole_and_where_none_does_it_keeps_its_own() {
        // The column is 140 points and its tiles (the title and its line, the chips, the hint, the room between them), and it stands whole where the page is a step (24) more.
        for (pane, tall, tiles, want) in [
            // Eight tiles in a pane of 826: the grid is two rows of four (200 tall, so 364 for the page), the smaller tiles two rows of four (112, so 276), the two columns four rows (232, so 396).
            (826.0, 700.0, 8, Form::Grid { per_row: 4 }),
            (826.0, 364.0, 8, Form::Grid { per_row: 4 }),
            (826.0, 363.9, 8, Form::Dense { per_row: 4 }),
            (826.0, 276.0, 8, Form::Dense { per_row: 4 }),
            (826.0, 275.9, 8, Form::Grid { per_row: 4 }),
            // The two columns of a pane of 466 keep their form while they stand whole, then four to a row (a page of 440 holds four), and under that they scroll.
            (466.0, 396.0, 8, Form::Two),
            (466.0, 395.9, 8, Form::Dense { per_row: 4 }),
            (466.0, 276.0, 8, Form::Dense { per_row: 4 }),
            (466.0, 275.9, 8, Form::Two),
            // A pane of 440 holds three to a row: three rows of three, 172 tall, so 336 for the page.
            (440.0, 336.0, 8, Form::Dense { per_row: 3 }),
            (440.0, 335.9, 8, Form::Two),
            // The rows of a pane of 380 give way to three to a row, where that is a page of 276, and keep their form under it.
            (380.0, 444.0, 6, Form::List),
            (380.0, 443.9, 6, Form::Dense { per_row: 3 }),
            (380.0, 275.9, 6, Form::List),
            // Under 362 points of pane three smaller tiles do not stand in a row: the rows are the rows, however low the page is.
            (250.0, 100.0, 6, Form::Bare),
            (330.0, 100.0, 6, Form::List),
            // Three rows of the smaller tiles at the most: fifteen are three rows of five, sixteen are four rows and the two columns that scroll.
            (1050.0, 400.0, 15, Form::Dense { per_row: 5 }),
            (1050.0, 700.0, 15, Form::Two),
            (1050.0, 400.0, 16, Form::Two),
        ] {
            assert_eq!(form_of(Some(pane), Some(tall), AROUND, tiles), want, "{tiles} tiles in a pane of {pane} points and a page of {tall}");
            assert_eq!(form_of(Some(pane), None, AROUND, tiles), form_of(Some(pane), Some(10_000.0), AROUND, tiles), "a height that no frame has measured is a page with room for the width's own form");
        }
    }

    #[test]
    fn the_smaller_tiles_in_rows_are_a_form_of_their_own_as_low_as_their_rows_and_with_the_hint_of_the_two_columns() {
        let dense = Form::Dense { per_row: 4 };
        assert_eq!((dense.word(), dense.per_row()), ("dense", 4), "a script reads `dense`, and the arrows walk four in a row");
        assert_eq!(tiles_tall(dense, 8), 2.0 * SMALL_H + TILE_GAP, "two rows of the smaller tiles, 8 points apart");
        assert_eq!(tiles_tall(Form::Dense { per_row: 3 }, 8), 3.0 * SMALL_H + 2.0 * TILE_GAP, "eight in rows of three are three rows");
        assert!(stack_tall(dense, 8) < stack_tall(Form::Grid { per_row: 4 }, 8) && stack_tall(dense, 8) < stack_tall(Form::Two, 8), "lower than the grid's two rows and the two columns' four");
        assert!(hint_words(dense).starts_with('\u{2191}') && !hint_words(dense).contains("type to start"), "the keys, in a line that fits the narrowest pane that has the form");
    }

    #[test]
    fn the_column_stands_a_little_over_the_middle_and_a_pane_that_is_too_low_keeps_the_title_a_step_from_its_top() {
        let stack = stack_tall(Form::Grid { per_row: 4 }, 7);
        assert_eq!(top_pad(None, stack), S5, "the first frame is a step from the top");
        // The middle of the column is LIFT over the middle of the pane.
        let (tall, pad) = (900.0, top_pad(Some(900.0), stack));
        assert!(((pad + stack / 2.0) - (tall / 2.0 - LIFT)).abs() < 0.01, "pad {pad} stack {stack}");
        assert_eq!(top_pad(Some(stack - 40.0), stack), S5, "a pane that is too low for the column: the title stays a step from the top, the rest scrolls");
        assert!(stack_tall(Form::Bare, 7) > stack_tall(Form::Grid { per_row: 4 }, 7), "seven rows of 40 are taller than two rows of tiles");
    }

    #[test]
    fn the_arrows_walk_the_tiles_in_the_order_they_are_drawn_in_and_come_round_at_the_ends() {
        // Seven tiles, four and three: 0 1 2 3 / 4 5 6.
        for (at, dir, to) in [
            (0, Dir::Right, 1),
            (3, Dir::Right, 4),
            (6, Dir::Right, 0),
            (0, Dir::Left, 6),
            (4, Dir::Left, 3),
            (1, Dir::Down, 5),
            (3, Dir::Down, 6),
            (5, Dir::Down, 1),
            (6, Dir::Down, 2),
            (5, Dir::Up, 1),
            (1, Dir::Up, 5),
            (3, Dir::Up, 6),
            (2, Dir::Up, 6),
        ] {
            assert_eq!(step(at, 7, 4, dir), to, "{dir:?} from {at}");
        }
        // One row: up and down stay where they are.
        for at in 0..4 {
            assert_eq!(step(at, 4, 4, Dir::Up), at);
            assert_eq!(step(at, 4, 4, Dir::Down), at);
        }
        // A list is one column: up and down walk it, round at the ends.
        assert_eq!((step(0, 4, 1, Dir::Down), step(3, 4, 1, Dir::Down), step(0, 4, 1, Dir::Up)), (1, 0, 3));
        assert_eq!(step(0, 0, 4, Dir::Right), 0, "no tile, no step");
        assert_eq!(step(9, 3, 3, Dir::Right), 0, "a place past the end is the last tile");
    }

    #[test]
    fn the_tiles_are_the_agents_that_are_here_and_then_the_terminal() {
        let list = list(vec![row("claude-code", "Claude Code", "", false), row("codex", "Codex", "", true), row("opencode", "OpenCode", "Sign in", false)], true);
        let tiles = tiles(&list);
        let words: Vec<(&str, bool, bool, bool)> = tiles.iter().map(|tile| (tile.id.as_str(), tile.lit, tile.dim, tile.shell)).collect();
        assert_eq!(
            words,
            [("claude-code", false, false, false), ("codex", true, false, false), ("opencode", false, true, false), ("terminal", false, false, true)],
            "the lit one is the tab's agent, the one that waits for a sign-in is dim and never left out, and the shell is the last"
        );
    }

    #[test]
    fn the_quiet_line_is_ready_or_the_word_the_list_says_and_the_shells_is_its_key() {
        let list = list(vec![row("claude-code", "Claude Code", "", true), row("opencode", "OpenCode", "Sign in", false), row("gemini", "Gemini CLI", "Failed", false)], true);
        let says: Vec<String> = tiles(&list).into_iter().map(|tile| tile.status).collect();
        assert_eq!(says[..3].iter().map(String::as_str).collect::<Vec<_>>(), ["Ready", "Sign in", "Failed"], "what the list of agents knows, never a word of the page's own");
        assert_eq!(says[3], agent_list::terminal_keys().unwrap_or("Plain shell"), "the shell says the key that does the same");
    }

    #[test]
    fn a_list_with_no_agent_in_it_has_no_tiles_and_one_that_cannot_be_a_shell_has_no_terminal() {
        assert!(tiles(&list(Vec::new(), true)).is_empty(), "the Terminal alone is no choice: the row over the field and the list say what there is to do");
        let tiles = tiles(&list(vec![row("codex", "Codex", "", true)], false));
        assert_eq!(tiles.len(), 1, "a Thread that has said something is no page to choose on, and its list has no Terminal");
        assert!(tiles.iter().all(|tile| !tile.shell));
    }

    #[test]
    fn an_agent_that_is_in_use_and_in_no_card_of_the_catalogue_is_not_a_tile() {
        // The list puts such an agent first with no id, because it is a program of the person's own: there is nothing to switch back to by an id.
        let mut own = row("", "my-agent", "", true);
        own.command.clear();
        let tiles = tiles(&list(vec![own, row("codex", "Codex", "", false)], true));
        assert_eq!(tiles.iter().map(|tile| tile.id.as_str()).collect::<Vec<_>>(), ["codex", "terminal"]);
        assert!(tiles.iter().all(|tile| !tile.lit), "no tile is lit then: the tab's agent is not one of them");
    }

    #[test]
    fn the_tip_of_a_tile_says_why_it_is_dim_and_leads_with_the_name_only_where_the_tile_has_none() {
        let mut dim = row("opencode", "OpenCode", "Sign in", false);
        dim.note = "The default".into();
        let tile = Tile::of_agent(&dim);
        let named: Vec<String> = tile.tip_rows(true).into_iter().map(|(line, _)| line).collect();
        assert_eq!(named, ["Needs a sign-in before it can answer", "opencode --acp"], "the reason leads, then the command that starts it");
        let marks: Vec<String> = tile.tip_rows(false).into_iter().map(|(line, _)| line).collect();
        assert_eq!(marks, ["OpenCode", "Needs a sign-in before it can answer", "opencode --acp"], "a tile of a mark alone is named by its tip");
        assert_eq!(tile.note, "The default");
        assert!(!Tile::of_agent(&row("codex", "Codex", "", false)).dim);
    }

    #[test]
    fn a_tile_that_says_nothing_has_no_tip() {
        let mut quiet = row("codex", "Codex", "", false);
        quiet.command.clear();
        assert!(Tile::of_agent(&quiet).tip_rows(true).is_empty(), "a tile that has its name and nothing known of the agent has no tip");
        assert_eq!(Tile::of_agent(&quiet).tip_rows(false).len(), 1, "a mark alone still says its name");
    }

    #[test]
    fn the_terminal_tile_says_what_it_is_and_its_own_key_is_at_the_right_of_the_last_row() {
        let shell = Tile::of_shell();
        assert_eq!((shell.id.as_str(), shell.name.as_str(), shell.lit, shell.dim), ("terminal", "Terminal", false, false));
        let rows = shell.tip_rows(true);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].0, "A plain shell, no agent");
        assert_eq!(rows[0].1.as_deref(), agent_list::terminal_keys(), "the key that does the same, as a hint");
        let rows = shell.tip_rows(false);
        assert_eq!((rows[0].0.as_str(), rows[0].1.as_deref()), ("Terminal", None));
        assert_eq!(rows[1].1.as_deref(), agent_list::terminal_keys());
    }

    #[test]
    fn what_a_sentence_begins_with_is_a_capital() {
        assert_eq!(sentence("a plain shell, no agent"), "A plain shell, no agent");
        assert_eq!(sentence(""), "");
        assert_eq!(sentence("\u{e9}cole"), "\u{c9}cole");
    }

    #[test]
    fn the_hint_names_the_keys_in_the_wide_forms_and_says_it_in_words_in_the_narrow_ones() {
        assert_eq!(hint_words(Form::Grid { per_row: 4 }), "\u{2191} \u{2193} \u{2190} \u{2192} choose \u{b7} Return starts \u{b7} type to start with the lit one");
        assert!(hint_words(Form::Two).starts_with('\u{2191}') && !hint_words(Form::Two).contains("type to start"));
        assert!(!hint_words(Form::List).contains('\u{2191}') && !hint_words(Form::Bare).contains('\u{2191}'), "plain words where the pane is narrow");
    }

    #[test]
    fn the_paste_of_a_pc_is_control_v_and_shift_insert_and_no_other_chord_of_those_keys() {
        let pastes = |text: &str| pastes_as_a_pc(&crate::testkit::keys::parse(text).expect("a key"));
        for key in ["ctrl-v", "shift-insert"] {
            assert!(pastes(key), "{key} pastes on a PC");
        }
        // The Terminal's paste, the copy of a PC, a Mac's paste, the letter itself and the keys that carry another modifier too are the keymap's or the page's own.
        for key in ["ctrl-shift-v", "ctrl-insert", "ctrl-shift-insert", "cmd-v", "ctrl-alt-v", "alt-shift-insert", "ctrl-cmd-v", "shift-cmd-insert", "v", "shift-v", "insert", "ctrl-c"] {
            assert!(!pastes(key), "{key} does not paste on a PC");
        }
    }
}
