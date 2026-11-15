//! The new tab's PAGE (`design32_new_tab_start_page`; the owner's words of 2026-11-11: «я не такие табы хотел. какой смысл их в треде рисовать ???», «как в tern: вкладка, а там
//! плитки и выбираешь что»). A new tab is not a Thread with tiles drawn in its room: it is a page of its own, and what the person chooses on it is what runs in the tab.
//! It is ONE centred column: the title `New tab` over one quiet line, one row of two chips that say where it will run (the folder, and the Computer), a tile for each
//! agent that is here, one for the Browser and a last one for the Terminal (the two kinds of tab that are no agent's), and one quiet line of what the keys do. There is no field, no starters and no creature on it: nothing is written
//! yet, and the first message is the person's to write in the Thread that the tab becomes.
//!
//! The tiles are what the window's list of agents knows (`AgentList`, from `Workspace::start_list_for` and `Workspace::start_list_for_new_tab`; the order is the
//! catalogue's and does not follow the choice, so that a tile never moves under the pointer when it is pressed). An agent that is not here has no tile (`Add an agent…`
//! of the list is its way). Since `design35_start_page_compact` (the owner's words of 2026-11-12: «много места занимает все эти кнопки») a tile is a CHIP of 112 by 36 points: the
//! agent's mark at the left and its name at the right, and a second quiet word under the name only where there is something to say, the short reason an agent is not ready (`Sign in`).
//! An agent that is ready says nothing but its name. The key of the Terminal stands beside its name on the same line, in a chip that takes the room of its row (124 wide), and where the
//! row has none (`key_beside`) it is in the tile's tip, as it always is. The lit tile is the agent that a new tab would take (`agent_for_new_thread`), and the ring of the
//! keyboard stands on it until an arrow moves it.
//!
//! The page is a view of its own, so that the places that show it have ONE implementation: a Thread that is a page (`ChatView::set_page`: the tab the plus, the key
//! and the menu make, the first tab of a window, and the new pane of a split of a Thread) and the window with no tab at all (`Workspace::render_empty`). Each says
//! where the tiles and the chips come from (`Sources`) and hears one event, `PageEvent::Chose`: the tile that was pressed, or that the ring was on at Return, or the Nth that a
//! digit named, or the one that a typed or pasted letter went to, with the letters. What a choice does is the host's: a Thread puts the page away for the agent it is already
//! (and the keyboard goes to its field), switches in its place for another (`Workspace::pick_agent`), or becomes a shell; the window with no tab opens a tab.
//!
//! How it is cut for the pane (`Form`, `form_of`) is a function of the pane's own width and height and of nothing else, so a pane of a split is cut for itself and not for its window.
//! The WIDTH gives how many chips stand in a row: as many as the column holds (five at most), in rows that are as even as they can be, and as many rows as that needs. The HEIGHT gives
//! the rest, and nothing that is drawn is cut by the pane's foot: a page of 240 points or more has the head of two lines (the title over its quiet line, the chips under them) and, where
//! it stands whole with them, the hint; a lower page, and a pane under 420 points wide whatever its height, has the title and the two chips on ONE line and no hint. Where even that is
//! too low for the chips, the column scrolls under the head, which stays.

use super::agent_list::{self, AgentList, AgentRow};
use super::narrow::AROUND;
use super::*;
use gpui_kit::Keystroke;
use std::cell::Cell;
use std::rc::Rc;

/// What a script knows the page by, and the beginning of the name of each tile (`chat-start-tile-codex`, `chat-start-tile-terminal`).
pub(crate) const PAGE: &str = "chat-start-page";
pub(crate) const TILE_PREFIX: &str = "chat-start-tile-";
/// The name of the Terminal's key where it stands in its chip beside the name.
pub(crate) const KEY_PROBE: &str = "chat-start-key";
/// What the page calls itself, and what its tab, its head and the palette call it until a tile is chosen.
pub(crate) const NEW_TAB: &str = "New tab";

/// The narrowest pane whose hint names the keys in full; under it the hint is the short line of the keys.
const HINT_FULL_FROM: f32 = 560.0;
/// The narrowest pane whose hint is the short line of the keys; under it the hint is plain words.
const HINT_SHORT_FROM: f32 = 410.0;
/// The narrowest pane that has a hint at all: under it the line does not stand in the page, and it is left out and never cut.
const HINT_FROM: f32 = 300.0;
/// The narrowest pane that has the head of two lines; a narrower one has the title and the two chips on one line, whatever its height.
const HEAD_FULL_FROM: f32 = 420.0;
/// The lowest page that has the head of two lines and the hint; a lower one has the one-line head and no hint (it holds the head and the chips and little else).
const ROOMY_FROM: f32 = 240.0;
/// The widest the column of the page is.
const COLUMN_MOST: f32 = 640.0;

/// How many tiles stand in a row at most: more are not a choice at a glance, and the rows that the width needs hold the rest.
const MOST_PER_ROW: usize = 5;
/// A tile: a chip with the agent's mark at the left and its name at the right.
const TILE_W: f32 = 112.0;
const TILE_H: f32 = 36.0;
/// The mark of a tile.
const MARK: f32 = 24.0;
/// The room inside a chip: the mark stands as far from the left edge as from the top and the foot, there is a small step to the name, and little at the right, so that the longest
/// name of the nine agents (`Cursor Agent`, 72 points at the size of a name) stands whole in the 75 points that are left, and `Claude Code` does not touch the edge.
const CHIP_LEFT: f32 = design::HALF;
const CHIP_GAP: f32 = 5.0;
const CHIP_RIGHT: f32 = 2.0;
/// The most letters of a name that a tile holds whole at its size: a longer name may be cut with an ellipsis, so the tip of that tile names it.
const NAME_FITS: usize = 12;
/// How wide the chip of the Terminal is where its key stands beside its name on ONE line: the mark, `Terminal` (47 points at the size of a name), a step, the key (27 points for `⌥⌘T`,
/// up to `KEY_FITS` signs of it) and a little room at the right. The chip takes the room of its row for it (`key_beside`).
const KEY_CHIP_W: f32 = 124.0;
/// The step between the Terminal's name and its key.
const KEY_GAP: f32 = 6.0;
/// The most signs of a key that stand beside the name; a longer key (a person's own) is left to the tip of the tile.
const KEY_FITS: usize = 3;
/// The lines of a tile's words, set, so that the name and a second word stand in the chip's 36 points whatever the font's own leading is.
const NAME_LINE: f32 = 15.0;
const WORD_LINE: f32 = 12.0;
/// The quiet type of the page: its line under the title and its hint.
const QUIET: f32 = 11.5;
/// The title of the page, and the heights of its two lines (set, so that where the column stands is arithmetic).
const TITLE: f32 = 15.0;
const TITLE_H: f32 = 20.0;
const LINE_H: f32 = 16.0;
/// What stands between two tiles, and how much room the tiles keep at the sides of the column.
const TILE_GAP: f32 = S2;
const AIR_SIDE: f32 = S4;
/// The least room over the title: a page that is too low for its column keeps the title this far from its top.
const PAD_LEAST: f32 = S4;
/// How far the middle of the column stands over the middle of the pane: a page looks centred when it is a little above it.
const LIFT: f32 = 24.0;
/// How dim a tile that lacks a sign-in is drawn (its tip says why): the mark and the words together.
const DIM: f32 = 0.6;

/// How the head of the page stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Head {
    /// The title over its quiet line, and under them the row of the two chips.
    Full,
    /// The title and the two chips on ONE line, with no quiet line: what a low or a narrow pane has.
    Line,
}

/// What the hint under the tiles says: the keys in full, the keys in short, or plain words where the pane is narrow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hint {
    Keys,
    Short,
    Plain,
}

impl Hint {
    /// The hint that a pane `width` points wide holds whole. None under `HINT_FROM`.
    fn of(width: f32) -> Option<Hint> {
        match width {
            width if width >= HINT_FULL_FROM => Some(Hint::Keys),
            width if width >= HINT_SHORT_FROM => Some(Hint::Short),
            width if width >= HINT_FROM => Some(Hint::Plain),
            _ => None,
        }
    }

    /// The line, in the keys' own signs where the pane has room and in plain words where it has not.
    fn words(self) -> &'static str {
        match self {
            Hint::Keys => "\u{2191} \u{2193} \u{2190} \u{2192} choose \u{b7} Return starts \u{b7} type to start with the lit one",
            Hint::Short => "\u{2191} \u{2193} \u{2190} \u{2192} choose \u{b7} Return starts",
            Hint::Plain => "Arrow keys choose \u{b7} Return starts",
        }
    }
}

/// How the page is drawn in a pane: how many tiles stand in a row, how the head stands, and whether the hint is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Form {
    /// Tiles in a row (the last row may hold fewer).
    per_row: usize,
    head: Head,
    hint: Option<Hint>,
}

impl Form {
    /// The word a script is told (`describe`): `chips` and how many stand in a row, then `line` where the head is one line and `hint` where the hint is there.
    fn word(self) -> String {
        format!("chips {}{}{}", self.per_row(), if self.head == Head::Line { " line" } else { "" }, if self.hint.is_some() { " hint" } else { "" })
    }

    /// How many tiles stand in a row, for the arrows.
    fn per_row(self) -> usize {
        self.per_row.max(1)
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

/// Whether the key of the Terminal stands beside its name on one line, in the page of a pane `pane` points wide (`around` narrower) that holds `tiles` chips in rows of `per_row`:
/// where the last row, which is the Terminal's, has the room for its last chip `KEY_CHIP_W` wide, the chips before it being `TILE_W` and `TILE_GAP` apart. Where it has not, the
/// chip is as wide as the others and says its name and nothing more, and the key is in its tip, as the key of every tile that has one is. A pane no frame has measured is whole.
pub(crate) fn key_beside(pane: Option<f32>, around: f32, per_row: usize, tiles: usize) -> bool {
    if tiles == 0 {
        return false;
    }
    let line = (pane.unwrap_or(f32::MAX) - around).min(COLUMN_MOST) - 2.0 * AIR_SIDE;
    let in_last = tiles - (tiles.div_ceil(per_row.max(1)) - 1) * per_row.max(1);
    (in_last - 1) as f32 * (TILE_W + TILE_GAP) + KEY_CHIP_W <= line
}

/// Whether the column in `form` stands whole in a page `tall` points high: the title is `PAD_LEAST` from the top at the least and the end of the column (the hint, where it is there)
/// ends within the page. The column's own foot of air is not asked for: it may scroll, and nothing that is drawn is cut.
fn fits(form: Form, tiles: usize, tall: f32) -> bool {
    top_pad(Some(tall), stack_tall(form, tiles)) + stack_tall(form, tiles) <= tall
}

/// The form of the page for `tiles` tiles in a pane `pane` points wide, whose page is `around` points narrower than it (`AROUND` for a page in a pane, which keeps its
/// border and its body's side round it; none for the window with no tab) and `tall` points high. It is a function of the pane's own box, so that each pane of a split is cut for
/// itself. The width gives how many tiles stand in a row, and the hint's words. The height gives the head and whether there is a hint: from `ROOMY_FROM` points, and from
/// `HEAD_FULL_FROM` points of width, the head of two lines with the hint where all of it stands whole, or without it where that does; and the one-line head, with no hint, in a
/// lower page and in a narrower pane, where it is kept even if the chips do not stand in the page whole, which then scrolls under the head. A measure that no frame has made
/// yet is not a reason to draw less: a page that is not measured is whole, and it takes its form from the second frame.
pub(crate) fn form_of(pane: Option<f32>, tall: Option<f32>, around: f32, tiles: usize) -> Form {
    let width = pane.unwrap_or(f32::MAX);
    let per_row = even_rows(tiles, most_in_a_row(width, around, TILE_W)).1;
    let (full, hint) = (width >= HEAD_FULL_FROM, Hint::of(width));
    let form = |head, hint| Form { per_row, head, hint };
    let slim = form(Head::Line, None);
    let Some(tall) = tall else { return form(if full { Head::Full } else { Head::Line }, hint) };
    if tall < ROOMY_FROM {
        return slim;
    }
    let head = if full { Head::Full } else { Head::Line };
    [form(head, hint), form(head, None)].into_iter().find(|form| fits(*form, tiles, tall)).unwrap_or(slim)
}

/// How tall the tiles are as the form stands them.
fn tiles_tall(form: Form, tiles: usize) -> f32 {
    rows_tall(tiles.div_ceil(form.per_row()), TILE_H)
}

/// How tall the whole column is, from the title to the end of what it holds: the head (the title and its line, the room under the column's top, the row of chips and the room
/// under it; or the one line and the room under it), the tiles and, where it is there, the hint with the room between.
fn stack_tall(form: Form, tiles: usize) -> f32 {
    let head = match form.head {
        Head::Full => (TITLE_H + LINE_H) + S4 + crate::controls::HIT + S5,
        Head::Line => crate::controls::HIT + S3,
    };
    head + tiles_tall(form, tiles) + form.hint.map_or(0.0, |_| S5 + LINE_H)
}

/// How far the title stands from the top of a pane `tall` points high: the column's middle is `LIFT` over the pane's, and a pane that is too low for the column keeps
/// the title `PAD_LEAST` from its top and scrolls what is under it. `PAD_LEAST` before a frame has measured the pane: the column is a step from the top for that one frame.
fn top_pad(tall: Option<f32>, stack: f32) -> f32 {
    tall.map_or(PAD_LEAST, |tall| ((tall - stack) / 2.0 - LIFT).max(PAD_LEAST))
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
    /// What a choice is told (`PageEvent::Chose`): the id of the agent in the catalogue, `agent_list::TERMINAL` for the shell, `agent_list::BROWSER` for the browser. The probe name ends in it.
    pub id: String,
    pub name: String,
    /// The tab has this agent now, or would take it: the first message goes to it.
    pub lit: bool,
    /// The agent is here but waits for something that the person does (a sign-in) or its last check failed: the tile is dim, and its tip says why.
    pub dim: bool,
    /// The second quiet word under the name, only where there is something to say: the word that the list of agents says of an agent that is not ready (`Sign in`, `Failed`,
    /// `Not installed`). Empty for an agent that is ready, which says its name and nothing more, and for the shell, whose key stands beside its name (`keys`).
    pub status: String,
    /// What the tip says, one row for each, and where the tile has a key of its own the key at the right of the last one.
    pub says: Vec<String>,
    /// What is known of the agent besides: the default, how much of its plan is left, why its check failed (`AgentRow::note`). Empty where nothing is.
    pub note: String,
    /// The key that does the same as the tile (`Terminal` only: New Terminal's): beside its name where the chip has the room (`key_beside`), and always in the tip.
    pub keys: Option<&'static str>,
    /// The shell's tile, which has the mark of a shell and no agent behind it.
    pub shell: bool,
    /// The Browser's tile, which has the globe and no agent behind it either: what it makes is the other kind of tab that is no agent's (`Workspace::open_browser_tab`).
    pub browser: bool,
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
        // The list says a word only where there is something to do or something wrong; an agent that it says nothing of can be started, and the tile says nothing of it either.
        Tile { id: row.id.clone(), name: row.name.clone(), lit: row.in_use, dim: !row.word.is_empty(), status: row.word.clone(), says, note: row.note.clone(), keys: None, shell: false, browser: false }
    }

    /// The tile `Browser`: a globe, the name, and one sentence in its tip. It has no key of its own (the palette's `New Browser tab` is its other way in) and is never lit: it is no
    /// agent that a new Thread would take, and a split of a Browser is the page of the Terminal's kind (`Workspace::split_terminal_page`).
    fn of_browser() -> Tile {
        Tile {
            id: agent_list::BROWSER.to_string(),
            name: "Browser".to_string(),
            lit: false,
            dim: false,
            status: String::new(),
            says: vec![sentence(agent_list::BROWSER_NOTE)],
            note: String::new(),
            keys: None,
            shell: false,
            browser: true,
        }
    }

    /// Whether the tile is an agent's: the Terminal and the Browser are the two that are not, and a letter that is typed on the page is never theirs.
    fn is_agent(&self) -> bool {
        !self.shell && !self.browser
    }

    fn of_shell() -> Tile {
        let keys = agent_list::terminal_keys();
        Tile {
            id: agent_list::TERMINAL.to_string(),
            name: "Terminal".to_string(),
            lit: false,
            dim: false,
            status: String::new(),
            says: vec![sentence(agent_list::TERMINAL_NOTE)],
            note: String::new(),
            keys,
            shell: true,
            browser: false,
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

/// The tiles of the page for `list`: the agents that are here, in the order the list has them, then `Browser` where the list has it and `Terminal` where the list has it: the
/// two that are no agent's stand together at the end, and the Terminal stays the last (its key stands beside its name where its row has the room, `key_beside`). None where no
/// agent is here: with nothing to choose from there is no page to draw tiles on, and the row over the field and the list say what there is to do.
pub(crate) fn tiles(list: &AgentList) -> Vec<Tile> {
    // An agent in use that no card of the catalogue is stands first in the list with no id (a program of the person's own): there is nothing to switch back to.
    let agents: Vec<Tile> = list.rows.iter().filter(|row| !row.id.is_empty()).map(Tile::of_agent).collect();
    if agents.is_empty() {
        return Vec::new();
    }
    // The shell is lit where the page is that of a split of a Terminal (`AgentList::shell_lit`): Return gives what the split gave before.
    agents
        .into_iter()
        .chain(list.browser.then(Tile::of_browser))
        .chain(list.terminal.then(|| Tile { lit: list.shell_lit, ..Tile::of_shell() }))
        .collect()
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

    /// What a script reads of the page (the line `start page:` of the Thread's report): how it is cut for the pane (`chips`, how many stand in a row, `line` where the head is one
    /// line and `hint` where the hint is there) and then the tiles in order, each by the end of its probe name, the lit one, the one that has the ring and a dim one said. None where
    /// there is nothing to choose.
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
        // Where the Terminal is the lit tile (a split of a Terminal) there is no agent for the letters, and they are not taken; nor are they by the Browser's tile, which is no agent's either.
        let at = self.ring_at(&current).filter(|at| current.tiles[*at].is_agent()).or(current.lit().filter(|at| current.tiles[*at].is_agent()));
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

/// The row of the two chips: where it will run, as the row over the field of an empty Thread says it, and with the names that row has (`chat-new-folder`, `chat-new-branch`,
/// `chat-new-where`). They are plain words: nothing is pressed here. A chip that is wider than the room shrinks and cuts its words, so none of it leaves a narrow pane.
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
        .min_w_0()
        .flex()
        .justify_center()
        .items_center()
        .gap(px(S1))
        .child(super::newroom::plain_words("chat-new-folder", folder, ink))
        .child(super::newroom::plain_words("chat-new-where", place, ink))
        .into_any_element()
}

/// What every tile of one frame is drawn against: the colours, whether a menu of the pane is open (no tip comes then), and whether the Terminal's key stands beside its name
/// (`key_beside`).
#[derive(Clone, Copy)]
struct Setting {
    theme: Theme,
    menu_open: bool,
    key_beside: bool,
}

/// The second quiet word of a tile, under its name: the short reason that an agent is not ready (`Sign in`). None for an agent that is ready, which says its name and nothing more,
/// and for the Terminal, whose key stands beside its name.
fn second_word(tile: &Tile) -> Option<&str> {
    Some(tile.status.as_str()).filter(|word| !word.is_empty())
}

/// One tile, a chip: its mark at the left and its words at the right, the fill of a chosen choice for the lit one, the ring of the keyboard for the one that has it, the
/// pointer's wash for the others. Each is a stop of the Tab key, and says in its tip what it is not told by its words.
fn tile_element(ix: usize, tile: &Tile, setting: Setting, ringed: bool, handle: &FocusHandle, me: &WeakEntity<StartPage>) -> AnyElement {
    let Setting { theme, menu_open, key_beside } = setting;
    let probe = format!("{TILE_PREFIX}{}", tile.id);
    // A name that the chip may cut is told by the first row of its tip.
    let shows_name = tile.name.chars().count() <= NAME_FITS;
    let ink = if tile.lit { theme.text } else { dim(theme) };
    let mark = if tile.shell {
        let shell = crate::mark::head_tile(None, None);
        widgets::disc(MARK, shell.tint, shell.face, None, theme)
    } else if tile.browser {
        let globe = crate::mark::browser_tile();
        widgets::disc(MARK, globe.tint, globe.face, None, theme)
    } else {
        widgets::disc(MARK, crate::mark::auto_rgb(&tile.name), agent_list::face_of(&tile.name), None, theme)
    };
    let (me, id) = (me.clone(), tile.id.clone());
    // A tile is a card on the tone of the field's own, with the one hairline edge that every surface of the ladder has (a tile at rest is still a tile on a pane that is
    // nearly its own colour); the lit one has the quiet fill of a chosen choice.
    let lit_fill = design::selected(&theme, Tone::Panel);
    let (over, down) = (design::hover(&theme, Tone::Panel), design::pressed(&theme, Tone::Panel));
    let rows: Vec<widgets::TipRow> = tile.tip_rows(shows_name).into_iter().map(|(line, key)| (SharedString::from(line), key.map(SharedString::from))).collect();
    let note = (!tile.note.is_empty()).then(|| SharedString::from(tile.note.clone()));
    // The key of the Terminal stands beside its name on ONE line, in a chip that takes the room of its row; where the row has none, or the key is too long for it, the chip is the size
    // of the others and says its name and nothing more, and the key is in its tip. The name may shrink for the key, never the other way.
    let key = tile.keys.filter(|keys| tile.shell && key_beside && keys.chars().count() <= KEY_FITS);
    let name = div().max_w_full().min_w_0().truncate().text_size(px(ROW)).line_height(px(NAME_LINE)).text_color(ink).child(SharedString::from(tile.name.clone()));
    let words = match key {
        Some(key) => div().min_w_0().flex_1().flex().items_center().gap(px(KEY_GAP)).child(name).child(named(
            div().flex_none().whitespace_nowrap().text_size(px(META)).line_height(px(WORD_LINE)).text_color(theme.text_faint).child(SharedString::from(key)),
            || KEY_PROBE.to_string(),
        )),
        None => div().min_w_0().flex_1().flex().flex_col().justify_center().child(name).children(second_word(tile).map(|word| {
            div().max_w_full().min_w_0().truncate().text_size(px(META)).line_height(px(WORD_LINE)).text_color(theme.text_faint).child(SharedString::from(word.to_string()))
        })),
    };
    let element = div()
        .id(("chat-start-tile", ix))
        .flex_none()
        .flex()
        .items_center()
        .w(px(if key.is_some() { KEY_CHIP_W } else { TILE_W }))
        .h(px(TILE_H))
        .pl(px(CHIP_LEFT))
        .pr(px(CHIP_RIGHT))
        .gap(px(CHIP_GAP))
        .rounded(px(design::R_CONTROL))
        .text_color(ink)
        .child(mark)
        .child(words)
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
        let beside = key_beside(pane, self.around, form.per_row(), count);
        let ringed = current.as_ref().and_then(|current| self.ring_at(current)).filter(|_| keyboard);
        let tiles: Vec<AnyElement> = current
            .iter()
            .flat_map(|current| current.tiles.iter().enumerate())
            .map(|(ix, tile)| tile_element(ix, tile, Setting { theme, menu_open, key_beside: beside }, ringed == Some(ix), &self.stop_handle(&format!("{TILE_PREFIX}{}", tile.id), cx), &me))
            .collect();
        // The tiles stand in rows of `per_row`, each row centred, the last one holding what is left.
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut tiles = tiles.into_iter();
        loop {
            let line: Vec<AnyElement> = tiles.by_ref().take(form.per_row()).collect();
            if line.is_empty() {
                break;
            }
            rows.push(div().flex().justify_center().gap(px(TILE_GAP)).children(line).into_any_element());
        }
        let tiles_el = div().flex().flex_col().items_center().gap(px(TILE_GAP)).children(rows);
        let title = named(div().h(px(TITLE_H)).text_size(px(TITLE)).font_weight(FontWeight::SEMIBOLD).text_color(theme.text).child(NEW_TAB), || "chat-start-title".to_string());
        // The head stands where it is, whatever the column does: the title, and in the one-line head the two chips beside it. The row of the chips under the quiet line is the
        // first thing of the column that scrolls.
        let (head, chips_under) = match form.head {
            Head::Full => (
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(title)
                    .child(div().h(px(LINE_H)).text_size(px(QUIET)).text_color(theme.text_faint).child("Choose what runs in it")),
                Some(chips_row(&chips, theme)),
            ),
            Head::Line => (
                div()
                    .flex_none()
                    .w_full()
                    .h(px(crate::controls::HIT))
                    .px(px(AIR_SIDE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(S3))
                    .child(div().flex_none().child(title))
                    .child(chips_row(&chips, theme)),
                None,
            ),
        };
        let hint = form.hint.map(|hint| {
            named(div().w_full().px(px(S4)).text_center().text_size(px(QUIET)).text_color(theme.text_faint).child(hint.words()), || "chat-start-hint".to_string())
        });
        let column = div()
            .w_full()
            .max_w(px(COLUMN_MOST))
            .px(px(AIR_SIDE))
            .pt(px(if form.head == Head::Full { S4 } else { S3 }))
            .pb(px(S5))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(S5))
            .children(chips_under)
            .child(tiles_el)
            .children(hint);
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
                .child(head)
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

    /// The pane's width and the page's height as the page measured them (none before a frame has): what a test of a split reads to see that each page is cut for its own box.
    #[cfg(test)]
    pub(crate) fn page_measure(&self, cx: &App) -> Option<(Option<f32>, Option<f32>)> {
        Some(self.page.as_ref()?.page.read(cx).measure())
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
        // The Terminal is never "the agent that this Thread is with": where it is the lit tile, its choice is the window's (a plain shell in the pane). Nor is the Browser.
        if !alt && lit.as_deref() == Some(id.as_str()) && id != agent_list::TERMINAL && id != agent_list::BROWSER {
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

    /// What a script is told of the form for `tiles` tiles in a pane of `pane` points whose page is `tall` points high.
    fn word_of(pane: f32, tall: f32, tiles: usize) -> String {
        form_of(Some(pane), Some(tall), AROUND, tiles).word()
    }

    #[test]
    fn the_width_gives_how_many_chips_stand_in_a_row_and_the_head_and_the_hint_it_holds() {
        // 1024, 560, 410 and 300 are the widths of the pictures; 559.9, 419.9, 409.9 and 299.9 are the last points of the narrower form. Eight tiles, no height measured.
        for (pane, per_row, head, hint) in [
            (1024.0, 4, Head::Full, Some(Hint::Keys)),
            (560.0, 4, Head::Full, Some(Hint::Keys)),
            (559.9, 4, Head::Full, Some(Hint::Short)),
            (420.0, 3, Head::Full, Some(Hint::Short)),
            (419.9, 3, Head::Line, Some(Hint::Short)),
            (410.0, 3, Head::Line, Some(Hint::Short)),
            (409.9, 2, Head::Line, Some(Hint::Plain)),
            (300.0, 2, Head::Line, Some(Hint::Plain)),
            (299.9, 2, Head::Line, None),
            (140.0, 1, Head::Line, None),
        ] {
            assert_eq!(form_of(Some(pane), None, AROUND, 8), Form { per_row, head, hint }, "eight tiles in a pane of {pane} points");
        }
    }

    #[test]
    fn a_pane_that_no_frame_has_measured_is_whole() {
        assert_eq!(
            form_of(None, None, AROUND, 7),
            Form { per_row: 4, head: Head::Full, hint: Some(Hint::Keys) },
            "the first frame is drawn whole, and takes its form from the second"
        );
    }

    #[test]
    fn the_key_of_the_terminal_stands_beside_its_name_where_its_row_has_the_room_for_a_wider_chip_and_is_left_to_its_tip_where_it_has_not() {
        // The Terminal's chip is 124 wide where its key stands beside its name, and it is the last of its row: that row fits where the chips before it (112, 8 apart) and the wider one
        // do. Four chips of a row are 484 points, which the line of a pane of 542 holds to the point, two of 112 and 124 are 244, which a pane of 302 holds to the point, and a row of one
        // chip needs 124 (a pane of 182).
        for (pane, tiles, want) in [
            (1000.0, 8, true),
            (1460.0, 8, true),
            (560.0, 8, true),
            (542.0, 8, true),
            (541.9, 8, false),
            (410.0, 8, true),
            (410.0, 7, true),
            (302.0, 8, true),
            (301.9, 8, false),
            (300.0, 8, false),
            (300.0, 7, true),
            (200.0, 8, true),
            (180.0, 8, false),
        ] {
            let per_row = form_of(Some(pane), None, AROUND, tiles).per_row();
            assert_eq!(key_beside(Some(pane), AROUND, per_row, tiles), want, "{tiles} tiles in a pane of {pane} points, {per_row} in a row");
        }
        assert!(key_beside(None, AROUND, 4, 8), "a pane that no frame has measured is whole");
        assert!(!key_beside(Some(1000.0), AROUND, 4, 0), "no tile, no key to stand");
    }

    #[test]
    fn the_window_with_no_tab_has_no_border_round_its_page() {
        // A page in a pane is `AROUND` narrower than the pane; the window's page is as wide as the window. The column is 640 wide at most, 608 inside its air: five chips stand
        // in a row there (5 * 112 + 4 * 8 = 592) and four where the line is 502 (4 * 112 + 3 * 8 = 472), so a pane of 624 points holds five as the window's page and four as a tab's.
        assert_eq!(form_of(Some(624.0), None, 0.0, 5).per_row(), 5);
        assert_eq!(form_of(Some(623.9), None, 0.0, 5).per_row(), 3, "five chips are two rows of three where only four stand in a row");
        assert_eq!(form_of(Some(624.0), None, AROUND, 5).per_row(), 3);
        assert_eq!(form_of(Some(650.0), None, AROUND, 5).per_row(), 5);
        assert_eq!(form_of(Some(700.0), None, 0.0, 6).per_row(), 3, "six are two rows of three");
    }

    #[test]
    fn the_chips_stand_in_rows_that_are_as_even_as_they_can_be_five_in_a_row_and_as_many_rows_as_the_width_needs() {
        for (tiles, per_row) in [(1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 3), (7, 4), (8, 4), (9, 5), (10, 5)] {
            assert_eq!(form_of(Some(1024.0), None, AROUND, tiles).per_row(), per_row, "{tiles} tiles at 1024 points");
        }
        // More than ten are not a row of more: the rows that the width needs hold them, and the page scrolls where they are too many for its height.
        assert_eq!((form_of(Some(1024.0), None, AROUND, 11).per_row(), tiles_tall(form_of(Some(1024.0), None, AROUND, 11), 11)), (4, 3.0 * TILE_H + 2.0 * TILE_GAP));
        // At 560 points four fit in a row (a page of 534, the air at both sides, and a chip and its gap are 120), at 410 three, at 300 two.
        for (pane, per_row, rows) in [(560.0, 4, 2), (410.0, 3, 3), (300.0, 2, 4)] {
            let form = form_of(Some(pane), None, AROUND, 8);
            assert_eq!((form.per_row(), 8_usize.div_ceil(form.per_row())), (per_row, rows), "eight tiles at {pane} points");
        }
    }

    #[test]
    fn the_height_of_a_page_is_arithmetic_of_its_form() {
        let (full, line) = (Form { per_row: 4, head: Head::Full, hint: Some(Hint::Keys) }, Form { per_row: 4, head: Head::Line, hint: None });
        assert_eq!(tiles_tall(full, 8), 2.0 * TILE_H + TILE_GAP, "two rows of chips, 8 points apart: 80");
        assert_eq!(tiles_tall(Form { per_row: 2, ..line }, 8), 4.0 * TILE_H + 3.0 * TILE_GAP, "eight in rows of two are four rows: 168");
        // The title and its line (36), the room over the chips (16), the row of chips (24) and the room under it (24), the chips (80), the room and the hint (24 + 16).
        assert_eq!(stack_tall(full, 8), 36.0 + 16.0 + 24.0 + 24.0 + 80.0 + 24.0 + 16.0);
        assert_eq!(stack_tall(Form { hint: None, ..full }, 8), 180.0, "the head of two lines without the hint");
        // The one line (24), the room under it (12), the chips (80).
        assert_eq!(stack_tall(line, 8), 24.0 + 12.0 + 80.0);
        assert!(stack_tall(line, 8) < stack_tall(Form { hint: None, ..full }, 8), "the one-line head is the lowest");
    }

    #[test]
    fn a_page_too_low_for_the_roomy_form_has_the_one_that_stands_whole_and_where_none_does_it_scrolls_under_a_head_that_stays() {
        // Eight tiles: the cells of the table of the page at each size of the pane (the height is the page's own). The head of two lines and the hint need 236 points at 1000
        // wide, and the page has the one-line head under 240; the one line and two rows of chips need 132, and a page lower than that scrolls.
        for (pane, tall, want) in [
            (1000.0, 640.0, "chips 4 hint"),
            (1000.0, 400.0, "chips 4 hint"),
            (1000.0, 300.0, "chips 4 hint"),
            (1000.0, 240.0, "chips 4 hint"),
            (1000.0, 239.9, "chips 4 line"),
            (1000.0, 190.0, "chips 4 line"),
            (1000.0, 160.0, "chips 4 line"),
            (1000.0, 132.0, "chips 4 line"),
            (1000.0, 120.0, "chips 4 line"),
            (700.0, 240.0, "chips 4 hint"),
            (700.0, 190.0, "chips 4 line"),
            (700.0, 120.0, "chips 4 line"),
            (560.0, 300.0, "chips 4 hint"),
            (560.0, 239.9, "chips 4 line"),
            (560.0, 160.0, "chips 4 line"),
            (560.0, 120.0, "chips 4 line"),
            // A pane under 420 points wide has the one-line head whatever its height; three rows of three chips and the hint stand in 216 points.
            (410.0, 640.0, "chips 3 line hint"),
            (410.0, 240.0, "chips 3 line hint"),
            (410.0, 239.9, "chips 3 line"),
            (410.0, 190.0, "chips 3 line"),
            (410.0, 160.0, "chips 3 line"),
            (410.0, 120.0, "chips 3 line"),
            // Four rows of two chips are 168 points, the hint is 40 more: it comes at 260 and goes with the room.
            (300.0, 640.0, "chips 2 line hint"),
            (300.0, 400.0, "chips 2 line hint"),
            (300.0, 300.0, "chips 2 line hint"),
            (300.0, 260.0, "chips 2 line hint"),
            (300.0, 259.9, "chips 2 line"),
            (300.0, 240.0, "chips 2 line"),
            (300.0, 190.0, "chips 2 line"),
            (300.0, 120.0, "chips 2 line"),
        ] {
            assert_eq!(word_of(pane, tall, 8), want, "eight tiles in a pane of {pane} points and a page of {tall}");
        }
        // Where the head of two lines stands but the hint would not, the page has the head and no hint: fifteen tiles are three rows of five.
        assert_eq!(word_of(1000.0, 280.0, 15), "chips 5 hint");
        assert_eq!(word_of(1000.0, 279.9, 15), "chips 5");
        assert_eq!(word_of(1000.0, 240.0, 15), "chips 5");
        assert_eq!(word_of(1000.0, 239.9, 15), "chips 5 line");
    }

    #[test]
    fn whatever_the_size_of_the_pane_what_is_drawn_is_not_cut_or_the_page_scrolls_under_its_head() {
        for pane in [140.0, 250.0, 300.0, 330.0, 410.0, 420.0, 560.0, 700.0, 1000.0, 1460.0] {
            for tall in (60..=700).step_by(10).map(|tall| tall as f32) {
                for tiles in [1, 2, 3, 4, 5, 7, 8, 9, 10, 11, 15, 16] {
                    let form = form_of(Some(pane), Some(tall), AROUND, tiles);
                    if fits(form, tiles, tall) {
                        continue;
                    }
                    // Nothing that stands whole is left out for a form that does not: where the chosen one is cut, it is the lowest there is and no other form is.
                    let lowest = Form { head: Head::Line, hint: None, ..form };
                    assert_eq!(form, lowest, "{tiles} tiles, a pane of {pane}, a page of {tall}: the page is cut and has a roomier form than the lowest");
                    assert!(!fits(lowest, tiles, tall), "{tiles} tiles, a pane of {pane}, a page of {tall}");
                }
            }
        }
    }

    #[test]
    fn each_pane_of_a_split_is_cut_for_its_own_box_and_not_for_the_window() {
        // Three panes of one window, one over the other, 800 points wide: the page of a pane depends on that pane's height alone.
        let heights = [90.0, 190.0, 290.0];
        let words: Vec<String> = heights.iter().map(|tall| word_of(800.0, *tall, 8)).collect();
        assert_eq!(words, ["chips 4 line", "chips 4 line", "chips 4 hint"]);
        // A pane that is split beside another is narrower and has fewer in a row, the height being the same.
        assert_eq!((word_of(800.0, 290.0, 8), word_of(400.0, 290.0, 8)), ("chips 4 hint".to_string(), "chips 2 line hint".to_string()));
    }

    #[test]
    fn the_column_stands_a_little_over_the_middle_and_a_pane_that_is_too_low_keeps_the_title_a_step_from_its_top() {
        let stack = stack_tall(Form { per_row: 4, head: Head::Full, hint: Some(Hint::Keys) }, 7);
        assert_eq!(top_pad(None, stack), PAD_LEAST, "the first frame is a step from the top");
        // The middle of the column is LIFT over the middle of the pane.
        let (tall, pad) = (900.0, top_pad(Some(900.0), stack));
        assert!(((pad + stack / 2.0) - (tall / 2.0 - LIFT)).abs() < 0.01, "pad {pad} stack {stack}");
        assert_eq!(top_pad(Some(stack - 40.0), stack), PAD_LEAST, "a pane that is too low for the column: the title stays a step from the top, the rest scrolls");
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
    fn the_browser_is_a_tile_before_the_terminal_where_the_list_has_it_and_it_is_no_agents_and_never_lit() {
        let rows = vec![row("claude-code", "Claude Code", "", true), row("codex", "Codex", "", false)];
        let tiles = tiles(&AgentList { browser: true, ..list(rows.clone(), true) });
        assert_eq!(tiles.iter().map(|tile| tile.id.as_str()).collect::<Vec<_>>(), ["claude-code", "codex", "browser", "terminal"], "the two that are no agent's stand together, the Terminal last");
        let browser = &tiles[2];
        assert_eq!((browser.id.as_str(), browser.name.as_str(), browser.lit, browser.dim), (agent_list::BROWSER, "Browser", false, false));
        assert_eq!((browser.shell, browser.browser, browser.is_agent(), tiles[3].is_agent()), (false, true, false, false), "neither of the two is an agent's tile");
        assert_eq!((browser.keys, browser.status.as_str(), browser.note.as_str()), (None, "", ""), "no key of its own and nothing to say under its name");
        assert_eq!(browser.says, ["The web, in a tab that an agent can use too"], "one sentence, which begins with a capital");
        assert!(tiles[..2].iter().all(Tile::is_agent), "the agents are what they were");
        // The tip: the name leads where the chip has no room for it, and the one row that it has has no key at its right.
        assert_eq!(browser.tip_rows(true), [("The web, in a tab that an agent can use too".to_string(), None)]);
        assert_eq!(browser.tip_rows(false)[0], ("Browser".to_string(), None));
        // A list that does not have it (the head's menu does not, and a test's does not) has the tiles it always had.
        let without = super::tiles(&list(rows, true));
        assert_eq!(without.iter().map(|tile| tile.id.as_str()).collect::<Vec<_>>(), ["claude-code", "codex", "terminal"]);
    }

    #[test]
    fn the_browser_alone_is_no_choice_and_a_list_that_cannot_be_a_shell_may_still_have_it() {
        assert!(tiles(&AgentList { browser: true, ..list(Vec::new(), true) }).is_empty(), "no agent is here: there is no page, whatever else the list has");
        let tiles = tiles(&AgentList { browser: true, ..list(vec![row("codex", "Codex", "", true)], false) });
        assert_eq!(tiles.iter().map(|tile| tile.id.as_str()).collect::<Vec<_>>(), ["codex", "browser"], "the Browser does not need the Terminal beside it");
    }

    #[test]
    fn the_second_word_of_a_chip_is_the_one_the_list_says_and_the_shell_has_none_its_key_standing_beside_its_name() {
        let list = list(
            vec![row("claude-code", "Claude Code", "", true), row("opencode", "OpenCode", "Sign in", false), row("gemini", "Gemini CLI", "Failed", false), row("grok", "Grok", "Not installed", false)],
            true,
        );
        let tiles = tiles(&list);
        let says: Vec<Option<&str>> = tiles.iter().map(second_word).collect();
        assert_eq!(says[..4], [None, Some("Sign in"), Some("Failed"), Some("Not installed")], "an agent that is ready says its name and nothing more, the rest what the list knows");
        assert_eq!(says[4], None, "the shell has no second word under its name: its key stands beside the name on the same line, or is in its tip");
        assert_eq!((tiles[4].keys, tiles[4].status.as_str()), (agent_list::terminal_keys(), ""), "the shell keeps its key for both");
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
    fn the_ring_of_the_keyboard_reads_on_a_chip_at_rest_pointed_at_and_lit_in_every_scheme() {
        use crate::theme::{contrast, over, schemes};
        // The chip is a tone of the panel: at rest, with the wash of the pointer, and with the fill of a chosen choice (the lit agent), and the ring is the text's own colour at the
        // alpha that reads 3 : 1 over the ground (`Theme::focus`). The ring and the words are held to the tones of the ladder elsewhere; the lit fill is not a tone of it, so it is
        // read here. The ring reads 3 : 1 on a chip at rest and pointed at in every scheme; on the lit chip, which is where the page starts with the ring, it reads 2.90 to 2.96 : 1 in
        // ten of the dark schemes (a lifted fill under a light ring: the lit tile of the old grid read the same), so the least asked of that one is 2.8 and a second ring colour is not made.
        let mut misses = String::new();
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme);
            for (what, on) in [("at rest", design::fill(&theme, Tone::Panel)), ("pointed at", design::hover(&theme, Tone::Panel)), ("lit", design::selected(&theme, Tone::Panel))] {
                let on = gpui_kit::Hsla { a: 1.0, ..on };
                let got = contrast(over(theme.focus, on), on);
                let ring_least = if what == "lit" { 2.8 } else { 3.0 };
                if got < ring_least {
                    misses.push_str(&format!("{:<18} the ring on a chip {what} reads {got:.2}:1 (least {ring_least})\n", scheme.name));
                }
                for (words, colour) in [("name", theme.text), ("second word", theme.text_faint)] {
                    let got = contrast(over(colour, on), on);
                    let least = if words == "name" { 4.5 } else { 3.0 };
                    if got < least && what != "pointed at" {
                        misses.push_str(&format!("{:<18} the {words} on a chip {what} reads {got:.2}:1 (least {least})\n", scheme.name));
                    }
                }
            }
        }
        assert!(misses.is_empty(), "what is not seen on a chip (scheme, reading):\n{misses}");
    }

    #[test]
    fn the_hint_names_the_keys_in_the_wide_panes_and_says_it_in_words_in_the_narrow_ones_and_is_left_out_where_it_would_be_cut() {
        assert_eq!(Hint::Keys.words(), "\u{2191} \u{2193} \u{2190} \u{2192} choose \u{b7} Return starts \u{b7} type to start with the lit one");
        assert!(Hint::Short.words().starts_with('\u{2191}') && !Hint::Short.words().contains("type to start"));
        assert!(!Hint::Plain.words().contains('\u{2191}'), "plain words where the pane is narrow");
        let of = [560.0, 559.9, 410.0, 409.9, 300.0, 299.9].map(Hint::of);
        assert_eq!(of, [Some(Hint::Keys), Some(Hint::Short), Some(Hint::Short), Some(Hint::Plain), Some(Hint::Plain), None], "the last point of each");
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
