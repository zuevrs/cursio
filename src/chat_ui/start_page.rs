//! The new tab's PAGE (`design32_new_tab_start_page`; the owner's words of 2026-11-11: «я не такие табы хотел. какой смысл их в треде рисовать ???», «как в tern: вкладка, а там
//! плитки и выбираешь что»). A new tab is not a Thread with tiles drawn in its room: it is a page of its own, and what the person chooses on it is what runs in the tab.
//! It is ONE column: the title `New tab` over one quiet line, a chip that says where it will run (the folder) and stands at the left edge of the grid under them, a cell for
//! each agent that is here, one for the Browser and one for the Terminal (the two kinds of tab that are no agent's), a last one that makes an assistant (`New assistant…`: the sheet of the
//! assistants opens over the page and the tab is the new assistant's Thread once it is made), and one quiet line of what the keys do. There is no field, no
//! starters and no creature on it: nothing is written yet, and the first message is the person's to write in the Thread that the tab becomes.
//!
//! The cells are what the window's list of agents knows (`AgentList`, from `Workspace::start_list_for` and `Workspace::start_list_for_new_tab`; the order is the
//! catalogue's and does not follow the choice, so that a cell never moves under the pointer when it is pressed). An agent that is not here has no cell (`Add an agent…`
//! of the list is its way). Since `design56_new_tab_modern` (the owner's words of 2026-11-15: «дизайн нового таба конечно отвратительный. колхозный и не современный») the page is
//! drawn by ONE table of numbers, the top of this file: the type is a ladder of four steps (a title of 24 over names of 13), every gap is a rung of the spacing scale (8 under the
//! title, 24 to the chips, 16 to the grid, 12 between cells, 24 to the hint), and the grid is of equal cells of 136 by 72 points, four to a row at the most. A cell has the agent's mark at
//! its top left, its name at its bottom left, and at its top right what it waits for (`Sign in`; an agent that is ready says nothing there, and has no tip: b4680), or the key of
//! the Terminal. A cell is seen at rest (its fill and its hairline are held to a contrast over the pane by the tests); the lit cell, the agent that a new tab would take
//! (`agent_for_new_thread`), has the quiet fill of a chosen choice and is the one that Return starts; the ring of the keyboard is drawn only on a cell that a key has moved it to, or
//! that the Tab key came to, and never on a cell that nobody chose. The fill is the look of the cell that Return would start, so an arrow that moves the ring moves the fill with it
//! (`chosen_drawn`): two cells never look chosen at once.
//!
//! The page is a view of its own, so that the places that show it have ONE implementation: a Thread that is a page (`ChatView::set_page`: the tab the plus, the key
//! and the menu make, the first tab of a window, and the new pane of a split of a Thread) and the window with no tab at all (`Workspace::render_empty`). Each says
//! where the cells and the chips come from (`Sources`) and hears `PageEvent::Chose`: the cell that was pressed, or that the ring was on at Return, or the Nth that a
//! digit named, or the one that a typed or pasted letter went to, with the letters. Letters that no agent can take (none is lit and no key has put the ring on one, or the lit tile is the
//! Terminal's) are not lost: `PageEvent::Kept` has them and the host keeps them for the agent that is chosen next, and Backspace takes the last of them back (`PageEvent::TakenBack`,
//! `kept.rs`). What a choice does is the host's: a Thread puts the page away for the agent it is already
//! (and the keyboard goes to its field), switches in its place for another (`Workspace::pick_agent`), or becomes a shell; the window with no tab opens a tab. The chip is a
//! button too (`build321_new_tab_pickers_work`): a press, or Return or Space on it while it has the ring, says `PageEvent::Folder` with the foot of the chip,
//! and the host opens the list under it (`workspace::page_pickers`). The chip stands before the cells in the order of the Tab key, and no digit or letter of the page is its. The page
//! asks nothing about WHERE it runs: a Computer is a place that a person goes to (`New tab on <Computer>`, the plus at its heading in the list of tabs), and its own window makes the tab.
//!
//! How it is cut for the pane (`Form`, `form_of`) is a function of the pane's own width and height and of nothing else, so a pane of a split is cut for itself and not for its window.
//! The WIDTH gives how many cells stand in a row: as many as the column holds (four at most), in rows that are as even as they can be, and as many rows as that needs. The HEIGHT gives
//! the rest, and nothing that is drawn is cut by the pane's foot: a page of 240 points or more has the head of two lines (the title over its quiet line, the chip under them) and, where
//! it stands whole with them, the hint; a lower page, and a pane under 420 points wide whatever its height, has the title and the chip on ONE line and no hint. Where even that is
//! too low for the cells, the column scrolls under the head, which stays.

use super::agent_list::{self, AgentList, AgentRow};
use super::narrow::AROUND;
use super::*;
use gpui_kit::Keystroke;
use std::cell::Cell;
use std::rc::Rc;
use crate::design::Shaped;

mod kept;
use kept::Kept;

/// What a script knows the page by, and the beginning of the name of each cell (`chat-start-tile-codex`, `chat-start-tile-terminal`).
pub(crate) const PAGE: &str = "chat-start-page";
pub(crate) const TILE_PREFIX: &str = "chat-start-tile-";
/// The name of the Terminal's key where it stands at the corner of its cell.
pub(crate) const KEY_PROBE: &str = "chat-start-key";
/// The name of the word that an agent that is not ready says (`chat-start-word-opencode`). An agent that is ready says nothing at its corner.
const WORD_PREFIX: &str = "chat-start-word-";
/// The name of the quiet second action of a cell, with the id of its tile after it (`chat-start-other-claude-code`): a script presses it by this.
pub(crate) const OTHER_PREFIX: &str = "chat-start-other-";
/// What the page calls itself, and what its tab, its head and the palette call it until a cell is chosen.
pub(crate) const NEW_TAB: &str = tr_const!("New tab");
/// What a page calls itself, and what its head and the palette's row of its pane call it, where its pane shares the tab with others (`AgentList::split`): a choice on it makes no tab.
pub(crate) const NEW_PANE: &str = tr_const!("New pane");

// ---- the numbers of the page ----------------------------------------------------------------------------------------------------
//
// Everything that is drawn stands where one of these puts it. The type is a ladder of four steps and every gap is a rung of the spacing scale (`S1` 4, `S2` 8, `S3` 12, `S4` 16,
// `S5` 24 of this module's parent); `the_numbers_of_the_page_are_the_rungs_of_a_ladder_and_add_up_to_its_block` pins them as data, with the block that they add up to.

/// The type, in points: the title (the display step), the body (the names in the cells, the line under the title and the words of the chip), the small (the hint) and the micro (the
/// word or the key at a cell's corner). The title is 1.85 times the body, a step that is seen at once: the page had 15 over 12, 1.25 times, which is not one.
const TITLE: f32 = 24.0;
const BODY: f32 = 13.0;
const SMALL: f32 = 12.0;
const MICRO: f32 = 11.0;
/// The lines that the type is set in, so that where the column stands is arithmetic whatever the font's own leading is. The hint stands in a line as high as the key cap in it.
const TITLE_H: f32 = 28.0;
const BODY_H: f32 = 16.0;
const MICRO_H: f32 = 14.0;
const HINT_H: f32 = crate::controls::CAP;

/// The gaps of the column, from the top: from the title to the chips, from the chips to the grid, between two cells (across and down), and from the grid to the hint.
const GAP_CHIPS: f32 = S5;
const GAP_GRID: f32 = S4;
const GAP_CELLS: f32 = S3;
const GAP_HINT: f32 = S5;
/// Between a chip's own parts (its picture, its words and its caret).
const CHIP_STEP: f32 = design::HALF;

/// A cell of the grid, 136 by 72, with 12 round what is in it: the mark (28) at the top left, the name at the bottom left, what the agent waits for at the top right.
const CELL_W: f32 = 136.0;
const CELL_H: f32 = 72.0;
const CELL_PAD: f32 = S3;
const MARK: f32 = 28.0;
/// How many cells stand in a row at most: more are not a choice at a glance, and the rows that the width needs hold the rest.
const MOST_PER_ROW: usize = 4;
/// A chip: as high as a control of a form (`design::rhythm::CONTROL`), 12 at the sides, and a step of 6 between its parts.
const CHIP_H: f32 = design::rhythm::CONTROL;
const CHIP_SIDE: f32 = S3;
/// How dim a cell that lacks a sign-in is drawn (its tip says why): the mark and the words together.
const DIM: f32 = 0.6;
/// The most letters of a name that a cell holds whole at its size: a longer name may be cut with an ellipsis, so the tip of that cell names it. The longest name of the agents Cursio knows
/// (today `Cursor Agent` and `Hermes Agent`, 12 letters) stands whole in the 112 points that are left of a cell inside its padding.
const NAME_FITS: usize = 16;
/// The most signs of a key that stand at a cell's corner; a longer key (a person's own) is left to the tip of the cell.
const KEY_FITS: usize = 10;

/// The narrowest pane that has a hint at all: under it the line does not stand in the page, and it is left out and never cut. The line of the hint is about 230 points wide.
const HINT_FROM: f32 = 320.0;
/// The narrowest pane that has the head of two lines; a narrower one has the title and the chip on one line, whatever its height.
const HEAD_FULL_FROM: f32 = 420.0;
/// The lowest page that has the head of two lines and the hint; a lower one has the one-line head and no hint (it holds the head and the cells and little else).
const ROOMY_FROM: f32 = 240.0;
/// The widest the column of the page is, and how much room the cells keep at both sides of it.
const COLUMN_MOST: f32 = 640.0;
const AIR_SIDE: f32 = S4;
/// The least room over the title: a page that is too low for its column keeps the title this far from its top.
const PAD_LEAST: f32 = S4;
/// How far the middle of the column stands over the middle of the pane: a page looks centred when it is a little above it.
const LIFT: f32 = 24.0;

/// How the head of the page stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Head {
    /// The title over its quiet line, and under them the row of the chip.
    Full,
    /// The title and the chip on ONE line, with no quiet line: what a low or a narrow pane has.
    Line,
}

/// How the page is drawn in a pane: how many cells stand in a row, how the head stands, and whether the hint is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Form {
    /// Cells in a row (the last row may hold fewer).
    per_row: usize,
    head: Head,
    hint: bool,
}

impl Form {
    /// The word a script is told (`describe`): `chips` and how many stand in a row, then `line` where the head is one line and `hint` where the hint is there.
    fn word(self) -> String {
        format!("chips {}{}{}", self.per_row(), if self.head == Head::Line { " line" } else { "" }, if self.hint { " hint" } else { "" })
    }

    /// How many cells stand in a row, for the arrows.
    fn per_row(self) -> usize {
        self.per_row.max(1)
    }
}

/// How tall `rows` rows of cells are, with the gap between the rows.
fn rows_tall(rows: usize) -> f32 {
    rows as f32 * CELL_H + rows.saturating_sub(1) as f32 * GAP_CELLS
}

/// How wide a row of `per_row` cells is, with the gaps between them.
fn grid_wide(per_row: usize) -> f32 {
    per_row as f32 * CELL_W + per_row.saturating_sub(1) as f32 * GAP_CELLS
}

/// How wide one cell is: `CELL_W`, except where the one-line head stands over a single column (a pane of under 342 points). A cell of `CELL_W` is narrower than the title and the chip of that head, so the
/// cell is as wide as the grid of two cells is: the page keeps its width where the second cell comes in beside the first, the column is a list of rows, and the rows begin where the title does.
fn cell_wide(form: Form) -> f32 {
    if form.per_row() == 1 && form.head == Head::Line { grid_wide(2) } else { CELL_W }
}

/// How wide the grid of the page is, and so the one-line head over it: the cells of a row and the gaps between them. The title and the first column of cells begin at ONE left edge (at 410 points the head
/// was a fixed 360 over a grid of 284, and the title stood 25 points left of the cells).
fn grid_of(form: Form) -> f32 {
    let per_row = form.per_row();
    per_row as f32 * cell_wide(form) + per_row.saturating_sub(1) as f32 * GAP_CELLS
}

/// How many cells stand in a row of the page of a pane `width` points wide, whose page is `around` points narrower than it: the column is `COLUMN_MOST` at the widest and keeps its air
/// at both sides. At least one, at most `MOST_PER_ROW`.
fn most_in_a_row(width: f32, around: f32) -> usize {
    let line = (width - around).min(COLUMN_MOST) - 2.0 * AIR_SIDE;
    (((line + GAP_CELLS) / (CELL_W + GAP_CELLS)).floor() as usize).clamp(1, MOST_PER_ROW)
}

/// `tiles` cells in rows of `most` at the most, as even as they can be: seven are four and three, not five and two. How many rows, and how many cells in a row.
fn even_rows(tiles: usize, most: usize) -> (usize, usize) {
    let rows = tiles.div_ceil(most).max(1);
    (rows, tiles.div_ceil(rows).max(1))
}

/// Whether the column in `form` stands whole in a page `tall` points high: the title is `PAD_LEAST` from the top at the least and the end of the column (the hint, where it is there)
/// ends within the page. The column's own foot of air is not asked for: it may scroll, and nothing that is drawn is cut.
fn fits(form: Form, tiles: usize, tall: f32) -> bool {
    top_pad(Some(tall), stack_tall(form, tiles)) + stack_tall(form, tiles) <= tall
}

/// The form of the page for `tiles` cells in a pane `pane` points wide, whose page is `around` points narrower than it (`AROUND` for a page in a pane, which keeps its
/// border and its body's side round it; none for the window with no tab) and `tall` points high. It is a function of the pane's own box, so that each pane of a split is cut for
/// itself. The width gives how many cells stand in a row, and whether there is a hint. The height gives the head and whether there is a hint: from `ROOMY_FROM` points, and from
/// `HEAD_FULL_FROM` points of width, the head of two lines with the hint where all of it stands whole, or without it where that does; and the one-line head, with no hint, in a
/// lower page and in a narrower pane, where it is kept even if the cells do not stand in the page whole, which then scrolls under the head. A measure that no frame has made
/// yet is not a reason to draw less: a page that is not measured is whole, and it takes its form from the second frame.
pub(crate) fn form_of(pane: Option<f32>, tall: Option<f32>, around: f32, tiles: usize) -> Form {
    let width = pane.unwrap_or(f32::MAX);
    let per_row = even_rows(tiles, most_in_a_row(width, around)).1;
    let (full, hint) = (width >= HEAD_FULL_FROM, width >= HINT_FROM);
    let form = |head, hint| Form { per_row, head, hint };
    let slim = form(Head::Line, false);
    let Some(tall) = tall else { return form(if full { Head::Full } else { Head::Line }, hint) };
    if tall < ROOMY_FROM {
        return slim;
    }
    let head = if full { Head::Full } else { Head::Line };
    [form(head, hint), form(head, false)].into_iter().find(|form| fits(*form, tiles, tall)).unwrap_or(slim)
}

/// How tall the cells are as the form stands them.
fn tiles_tall(form: Form, tiles: usize) -> f32 {
    rows_tall(tiles.div_ceil(form.per_row()))
}

/// How tall the whole column is, from the title to the end of what it holds: the head (the title, the room to the chips, the chips and the room to the grid; or
/// the chips' own line and the room under it), the cells and, where it is there, the hint with the room between.
fn stack_tall(form: Form, tiles: usize) -> f32 {
    let head = match form.head {
        Head::Full => TITLE_H + GAP_CHIPS + CHIP_H + GAP_GRID,
        Head::Line => CHIP_H + GAP_GRID,
    };
    head + tiles_tall(form, tiles) + if form.hint { GAP_HINT + HINT_H } else { 0.0 }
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
    /// What a choice is told (`PageEvent::Chose`): the id of the agent in the catalogue, `agent_list::TERMINAL` for the shell, `agent_list::BROWSER` for the browser, `agent_list::ASSISTANT` for
    /// the tile that makes an assistant. The probe name ends in it.
    pub id: String,
    pub name: String,
    /// The tab has this agent now, or would take it: the first message goes to it.
    pub lit: bool,
    /// The agent is here but waits for something that the person does (a sign-in) or its last check failed: the mark and the name are dim, and its tip says why.
    pub dim: bool,
    /// The word that the list of agents says of an agent that is not ready (`Sign in`, `Failed`, `Not installed`), which stands at the cell's corner (`corner_of`).
    /// Empty for an agent that is ready, which says nothing there, and for the shell and the Browser, which have no state to say.
    pub status: String,
    /// What the tip says, one row for each, and where the tile has a key of its own the key at the right of the last one. Empty for an agent that is ready: there is nothing in it that a
    /// person does something about (the start line and what the agent lacks are the list's and the page of the agent in Settings'), and a tile that has nothing to say has no tip.
    pub says: Vec<String>,
    /// What is known of the agent besides, for an agent that waits: the default, how much of its plan is left, why its check failed (`AgentRow::note`). Empty where nothing is.
    pub note: String,
    /// The key that does the same as the tile (`Terminal` only: New Terminal's): at the cell's corner where it is short enough (`corner_of`), and always in the tip.
    pub keys: Option<&'static str>,
    /// The shell's tile, which has the mark of a shell and no agent behind it.
    pub shell: bool,
    /// The Browser's tile, which has the globe and no agent behind it either: what it makes is the other kind of tab that is no agent's (`Workspace::open_browser_tab`).
    pub browser: bool,
    /// The tile that makes an assistant: its mark is the assistants' own and no agent is behind it. A press opens the sheet over the page and makes no tab (`Workspace::page_pick`).
    pub assistant: bool,
    /// A press on the tile opens the agent's own screen in a Terminal and not its Thread: its person said so (`AgentList::opens`).
    pub opens_screen: bool,
    /// The tile offers the form that it does not open in as its quiet second action (`other_element`): the agent has a screen that can be started here. Never on a tile that waits for something.
    pub offers_other: bool,
}

/// What a quiet word of a row of the list of agents means, said as the first row of the tile's tip: the one thing that the person could do about the dim tile.
fn reason_of(word: &str) -> Option<&'static str> {
    // The word is as the list says it: in the window's language where the list asks the layer for it, and else as the agent's health words it first.
    if word == "Sign in" || word == tr!("Sign in") {
        Some(tr!("Needs a sign-in before it can answer"))
    } else if word == "Failed" || word == tr!("Failed") {
        Some(tr!("The last check of it failed"))
    } else if word == "Not installed" || word == tr!("Not installed") {
        Some(tr!("It is not installed any more"))
    } else {
        None
    }
}

/// A sentence that begins with a capital: `TERMINAL_NOTE` is the second line of a row of the list, in lower case.
fn sentence(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

impl Tile {
    fn of_agent(row: &AgentRow) -> Tile {
        // The list says a word only where there is something to do or something wrong; an agent that it says nothing of can be started, and the tile says nothing of it either: no dot and no
        // tip (b4680, his words: «какая польза для юзера?»). What it would have said is kept where a person looks for it: the start line and what the agent lacks are in the tip of its row in the
        // list of agents, and its page in Settings has the command and the way to make it the default.
        let waits = !row.word.is_empty();
        let says = if waits { reason_of(&row.word).map(str::to_string).into_iter().chain(row.tip_lines()).collect() } else { Vec::new() };
        let note = if waits { row.note.clone() } else { String::new() };
        Tile { id: row.id.clone(), name: row.name.clone(), lit: row.in_use, dim: waits, status: row.word.clone(), says, note, keys: None, shell: false, browser: false, assistant: false, opens_screen: false, offers_other: false }
    }

    /// The tile `Browser`: a globe, the name, and one sentence in its tip. It has no key of its own (the palette's `New Browser tab` is its other way in) and is never lit: it is no
    /// agent that a new Thread would take, and a split of a Browser is the page of the Terminal's kind (`Workspace::split_terminal_page`).
    fn of_browser() -> Tile {
        Tile {
            id: agent_list::BROWSER.to_string(),
            name: tr!("Browser").to_string(),
            lit: false,
            dim: false,
            status: String::new(),
            says: vec![sentence(agent_list::browser_note())],
            note: String::new(),
            keys: None,
            shell: false,
            browser: true,
            assistant: false,
            opens_screen: false,
            offers_other: false,
        }
    }

    /// The tile `New assistant…`: the assistants' mark, the name, and one sentence in its tip. It has no key of its own (the palette's `New assistant` is its other way in) and is never lit: it is
    /// no agent that a new Thread would take. A press makes no tab and starts nothing: the sheet that makes an assistant opens over the page, which stays as it is until the assistant's Thread
    /// takes its tab (`Workspace::page_pick`).
    fn of_assistant() -> Tile {
        Tile {
            id: agent_list::ASSISTANT.to_string(),
            name: tr!("New assistant\u{2026}").to_string(),
            lit: false,
            dim: false,
            status: String::new(),
            says: vec![sentence(agent_list::assistant_note())],
            note: String::new(),
            keys: None,
            shell: false,
            browser: false,
            assistant: true,
            opens_screen: false,
            offers_other: false,
        }
    }

    /// Whether the tile is an agent's: the Terminal, the Browser and the tile that makes an assistant are the three that are not, and a letter that is typed on the page is never theirs.
    fn is_agent(&self) -> bool {
        !self.shell && !self.browser && !self.assistant
    }

    fn of_shell() -> Tile {
        let keys = agent_list::terminal_keys();
        Tile {
            id: agent_list::TERMINAL.to_string(),
            name: tr!("Terminal").to_string(),
            lit: false,
            dim: false,
            status: String::new(),
            says: vec![sentence(agent_list::terminal_note())],
            note: String::new(),
            keys,
            shell: true,
            browser: false,
            assistant: false,
            opens_screen: false,
            offers_other: false,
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
/// two that are no agent's stand together after them (the Terminal's key stands at its corner, `corner_of`), and `New assistant…` where the list has it is the last: a tile that makes
/// something new, which adds a place at the end and moves no digit of the tiles before it. None where no agent is here: with nothing to choose from there is no page to draw tiles on,
/// and the row over the field and the list say what there is to do.
pub(crate) fn tiles(list: &AgentList) -> Vec<Tile> {
    // An agent in use that no card of the catalogue is stands first in the list with no id (a program of the person's own): there is nothing to switch back to.
    let agents: Vec<Tile> = list
        .rows
        .iter()
        .filter(|row| !row.id.is_empty())
        .map(|row| {
            let opens = list.opens.get(&row.id).copied().unwrap_or_default();
            Tile { opens_screen: opens.terminal, offers_other: opens.other && row.word.is_empty(), ..Tile::of_agent(row) }
        })
        .collect();
    if agents.is_empty() {
        return Vec::new();
    }
    // The shell is lit where the page is that of a split of a Terminal (`AgentList::shell_lit`): Return gives what the split gave before.
    agents
        .into_iter()
        .chain(list.browser.then(Tile::of_browser))
        .chain(list.terminal.then(|| Tile { lit: list.shell_lit, ..Tile::of_shell() }))
        .chain(list.assistant.then(Tile::of_assistant))
        .collect()
}

/// What the page shows of where it will run: the name of the folder, and its branch where it is known.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Chips {
    pub folder: String,
    pub branch: Option<String>,
}

/// The chip for a folder as the head says it (`~` for the home folder, the last word of the path otherwise): what the window with no tab gives the page.
pub(crate) fn chips_for(dir: Option<&Path>, branch: Option<String>) -> Chips {
    let home = crate::os_paths::home_var().and_then(|home| home.into_string().ok());
    let full = dir.map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default();
    let folder = super::newroom::folder_of(&super::newroom::shown_path(&full, home.as_deref()));
    Chips { folder, branch }
}

/// Where a page gets what it draws. The host says, and the page asks at every frame (a closure over the window or over the Thread that holds it): the tiles (none where
/// there is nothing to choose), the chip, and whether a menu of the pane is open (a tip that is on its way when one opens is not taken back by GPUI).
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
    /// The quiet second action of a tile was pressed (`other_element`): the agent opens in `form` this once, the one that its tile does not open in.
    ChoseIn { id: String, form: crate::agents::Form },
    /// The chip with the folder was pressed, or Return or Space came to it: the host opens the list of recent folders under it. `at` is the foot of the chip, in the window, where the
    /// list hangs from; the host keeps the list inside the pane (`Workspace::open_picker`).
    Folder { at: gpui_kit::Point<gpui_kit::Pixels> },
    /// Words came that no agent could take: none is lit and no key has put the ring on one, or the lit tile is the Terminal's. The host keeps them, after any that it holds already, for the
    /// agent that is chosen next (`ChatView::keep_words`), and they are not lost with a key that the page took.
    Kept { text: String },
    /// Backspace: the last of the words that were kept is taken back (`kept.rs`). The host takes `text` from the end of what it holds, and nothing that the page did not tell it.
    TakenBack { text: String },
}

impl EventEmitter<PageEvent> for StartPage {}

/// The tiles and the form they stand in, in one frame: what is drawn, and what the keys walk.
struct Current {
    tiles: Vec<Tile>,
    form: Form,
    /// What the title says: `NEW_TAB`, or `NEW_PANE` for the page of a pane that shares its tab.
    name: &'static str,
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
    /// The tile that the arrows put the ring on, by its id; none while no key has moved it (Return then starts the lit one, which is what `ring_at` says).
    ring: Option<String>,
    /// The stops of the Tab key: one handle for each tile, kept from one frame to the next so that the keyboard stays on the tile.
    stops: RefCell<HashMap<String, FocusHandle>>,
    /// How wide and how tall the page was in the last frame, in real points; zero before one.
    span: Rc<Cell<(f32, f32)>>,
    /// Where the chip stood in the last frame: its foot, where the list hangs from, for the mouse and for the keyboard alike.
    at: Rc<ChipsAt>,
    /// What the page told its host to keep since the last choice, so that Backspace can take the last of it back.
    kept: Kept,
}

/// The foot of the chip of the page as the last frame drew it, in the window (`corner`): where the list of folders hangs from.
#[derive(Default)]
struct ChipsAt {
    folder: Cell<Option<gpui_kit::Point<gpui_kit::Pixels>>>,
}

impl StartPage {
    /// A page whose pane is `around` points wider than it (`form_of`).
    pub(crate) fn new(theme: Theme, focus: FocusHandle, sources: Sources, around: f32) -> StartPage {
        StartPage { theme, focus, sources, around, ring: None, stops: RefCell::default(), span: Rc::default(), at: Rc::default(), kept: Kept::default() }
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
        let list = (self.sources.tiles)(cx)?;
        let tiles = tiles(&list);
        if tiles.is_empty() {
            return None;
        }
        let (pane, tall) = self.measure();
        let form = form_of(pane, tall, self.around, tiles.len());
        Some(Current { tiles, form, name: if list.split { NEW_PANE } else { NEW_TAB } })
    }

    /// The tile that Return starts, and that a letter goes to: the one that the arrows put the ring on, or else the lit one. None where no tile is lit and the arrows have not moved it.
    fn ring_at(&self, current: &Current) -> Option<usize> {
        self.ring.as_ref().and_then(|id| current.tiles.iter().position(|tile| &tile.id == id)).or(current.lit())
    }

    /// The tile that wears the RING of the keyboard in a frame: the one that a key has moved it to, and only while the page has the keyboard. A page that no key has touched draws
    /// no ring on any tile: its lit tile has the fill of a chosen choice, Return starts it, and a ring on a tile that nobody chose (it read 5.4 : 1 on the first page) says that
    /// something was pressed when nothing was. The Tab key's own ring is the tile's (`controls::key_stop`).
    fn ring_drawn(&self, current: &Current, keyboard: bool) -> Option<usize> {
        self.ring.as_ref().filter(|_| keyboard).and_then(|id| current.tiles.iter().position(|tile| &tile.id == id))
    }

    /// The tile that has the look of a chosen choice (the quiet fill) in a frame: the one that Return would start. That is the lit tile until a key has moved the ring, and the ringed one after,
    /// so that the fill does not stay behind on the lit tile while the ring and Return are on another: two tiles that look chosen at once, one of them not what Return does.
    fn chosen_drawn(&self, current: &Current, keyboard: bool) -> Option<usize> {
        self.ring_drawn(current, keyboard).or_else(|| current.lit())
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
    /// line and `hint` where the hint is there) and then the tiles in order, each by the end of its probe name, the lit one, the one that Return would start (`ring`: the lit one until
    /// an arrow moves it, so it says where the keys are and not whether a ring is drawn, which `ring_drawn` says) and a dim one said. None where there is nothing to choose.
    pub(crate) fn describe(&self, cx: &App) -> Option<String> {
        let current = self.current(cx)?;
        let ring = self.ring_at(&current);
        let words: Vec<String> = current
            .tiles
            .iter()
            .enumerate()
            .map(|(ix, tile)| {
                format!(
                    "{}{}{}{}{}",
                    tile.id,
                    if tile.lit { " lit" } else { "" },
                    if ring == Some(ix) { " ring" } else { "" },
                    if tile.dim { " dim" } else { "" },
                    if tile.opens_screen { " terminal" } else { "" }
                )
            })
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

    /// Words that came by a key or as text (an input method's, or a paste): the agent that has the ring or the light is given them (`typed`). Where there is none they are kept for the agent that
    /// is chosen next (`PageEvent::Kept`), and the key is taken all the same, so that what a person typed is not lost while the page seems to hear it. `window` says whether a tile or the chip
    /// has the keyboard, where a space presses it and is no letter (`Kept::keep`). Whether the words were taken: words that are only space are taken by nobody.
    pub(crate) fn typed_or_kept(&mut self, text: &str, window: &Window, cx: &mut Context<Self>) -> bool {
        if self.typed(text, cx) {
            return true;
        }
        self.keep(text, crate::controls::stop_here(window).is_some(), cx)
    }

    /// Words that no agent could take are told to the host, which keeps them for the agent that is chosen next. `presses` is whether a tile or the chip has the keyboard. Whether anything was kept.
    pub(crate) fn keep(&mut self, text: &str, presses: bool, cx: &mut Context<Self>) -> bool {
        let Some(text) = self.kept.keep(text, presses) else { return false };
        cx.emit(PageEvent::Kept { text });
        true
    }

    /// Backspace: the last letter that was kept is taken back. Whether the key was the page's: where nothing is kept it goes on as it did.
    fn take_back(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(text) = self.kept.take_back() else { return false };
        cx.emit(PageEvent::TakenBack { text });
        true
    }

    fn chose(&mut self, id: String, alt: bool, text: String, cx: &mut Context<Self>) {
        self.ring = None;
        self.kept.clear();
        cx.emit(PageEvent::Chose { id, alt, text });
        cx.notify();
    }

    /// The second action of a tile: the agent opens in `form`, whatever its tile opens in.
    fn chose_in(&mut self, id: String, form: crate::agents::Form, cx: &mut Context<Self>) {
        self.ring = None;
        self.kept.clear();
        cx.emit(PageEvent::ChoseIn { id, form });
        cx.notify();
    }

    /// Whether the tile `id` opens its agent in the agent's own screen (`Tile::opens_screen`): the host decides what a choice of it is by this.
    pub(crate) fn opens_screen(&self, id: &str, cx: &App) -> bool {
        self.current(cx).is_some_and(|current| current.tiles.iter().any(|tile| tile.id == id && tile.opens_screen))
    }

    /// The words on the clipboard start the conversation, as typed ones do, and the key that pasted them is taken. Where no agent can take them they are kept for the agent that is chosen
    /// next, as typed ones are (`typed_or_kept`): a paste is not lost. Where the clipboard has no words, or only space, nothing is taken and the key goes on as it did.
    fn paste(&mut self, window: &Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) && self.typed_or_kept(&text, window, cx) {
            cx.stop_propagation();
        }
    }

    /// A key that went down while the page has the keyboard (or one of its tiles has). The arrows, Return and the digits are the page's; a letter starts the conversation (or, where no agent can
    /// take it, is kept for the agent that is chosen next: `typed_or_kept`) and Backspace takes the last kept letter back; a paste key (Command-V, and on a PC Control-V and Shift-Insert)
    /// pastes; and everything else with Command, Control or Option is the keymap's and the terminal's, as ever. Escape is nobody's here: the page has nothing to leave.
    fn key_down(&mut self, event: &KeyDownEvent, window: &Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        let modifiers = keys.modifiers;
        // The chip, while it has the keyboard (the Tab key came to it), is pressed by Return and Space as a click is, when the key comes up (`controls::key_stop`): the page does not take
        // Return for the lit tile then, which would start an agent when a list was asked for.
        if (keys.key == "enter" || keys.key == "space") && crate::controls::stop_here(window).is_some_and(|stop| stop == FOLDER_CHIP) {
            return;
        }
        // The keys that a PC person presses to paste come before the rule for Control, which lets every other chord of it go on to the keymap.
        if crate::keymap::windows::windows_keys() && pastes_as_a_pc(keys) {
            self.paste(window, cx);
            return;
        }
        // The AltGr key of a PC keyboard types a character, and says Control and Alt to do it: that is text, which the page takes as a letter, and the digit of its key is no tile's.
        let altgr = super::field_keys::altgr_types(crate::keymap::windows::windows_keys(), keys);
        if !altgr && (modifiers.control || modifiers.alt || modifiers.function) {
            return;
        }
        if modifiers.platform {
            if keys.key == "v" && !modifiers.shift {
                self.paste(window, cx);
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
        } else if let Some(digit) = keys.key.chars().next().filter(|digit| !altgr && keys.key.len() == 1 && ('1'..='9').contains(digit)) {
            !modifiers.shift && self.choose_nth(digit as usize - '1' as usize, cx)
        } else if keys.key == "backspace" {
            self.take_back(cx)
        } else if let Some(text) = super::letter_on_words::letter_of(keys).filter(|_| !super::letter_on_words::ime_in_use()) {
            // The first key of an input method that composes is the method's: its letters are not taken from under it (the arrows, Return and the tiles still work).
            self.typed_or_kept(&text, window, cx)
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

/// The name of the chip, which is also what `controls::stop_here` says while the Tab key has it: the page leaves Return and Space to such a chip.
pub(crate) const FOLDER_CHIP: &str = "chat-new-folder";

/// What the chip of a frame needs to be a control: the page that hears it, the handle of its stop of the Tab key (the same from one frame to the next, so that the keyboard stays on
/// the chip) and where it stood in the last frame. The chip has no tip: a tip that is on its way when the list under it opens is not taken back by GPUI, and the caret says what a chip is.
struct Wires<'a> {
    me: &'a WeakEntity<StartPage>,
    at: &'a Rc<ChipsAt>,
    folder: FocusHandle,
}

/// The chip that says where it will run, as the row over the field of an empty Thread says it, with the names that row has (`chat-new-folder`, `chat-new-branch`).
/// It has a hairline and a caret, as a control that opens a choice has, and is one: a press opens the list of recent folders under it (`PageEvent::Folder`), and the Tab
/// key comes to it before the cells. A chip that is wider than the room shrinks and cuts its words, so none of it leaves a narrow pane.
fn pickers_row(chips: &Chips, theme: Theme, wires: Wires) -> Div {
    let (ink, faint) = (dim(theme), theme.text_faint);
    let word = |text: String| div().min_w_0().truncate().child(SharedString::from(text)).into_any_element();
    let mut folder = vec![glyph(assets::FOLDER, crate::controls::ICON_SMALL, ink).into_any_element(), word(chips.folder.clone())];
    if let Some(branch) = chips.branch.clone() {
        folder.push(named(div().min_w_0().max_w(px(90.0)).truncate().text_color(faint).child(SharedString::from(branch)), || "chat-new-branch".to_string()).into_any_element());
    }
    let Wires { me, at, folder: folder_handle } = wires;
    let folder_chip = picker(FOLDER_CHIP, folder, theme, Wire { me: me.clone(), foot: Foot::of(at, |at| &at.folder), handle: folder_handle, event: |at| PageEvent::Folder { at } });
    div().min_w_0().flex().items_center().child(folder_chip)
}

/// Where one chip stood in the last frame: a handle on its cell of `ChipsAt`, which the chip's own canvas writes and its press reads.
#[derive(Clone)]
struct Foot {
    at: Rc<ChipsAt>,
    cell: fn(&ChipsAt) -> &Cell<Option<gpui_kit::Point<gpui_kit::Pixels>>>,
}

impl Foot {
    fn of(at: &Rc<ChipsAt>, cell: fn(&ChipsAt) -> &Cell<Option<gpui_kit::Point<gpui_kit::Pixels>>>) -> Foot {
        Foot { at: at.clone(), cell }
    }

    fn get(&self) -> Option<gpui_kit::Point<gpui_kit::Pixels>> {
        (self.cell)(&self.at).get()
    }

    fn set(&self, at: gpui_kit::Point<gpui_kit::Pixels>) {
        (self.cell)(&self.at).set(Some(at));
    }
}

/// What one chip is wired to: the page it tells, where it stands, the handle of its stop of the Tab key and the event that a press makes of the place.
struct Wire {
    me: WeakEntity<StartPage>,
    foot: Foot,
    handle: FocusHandle,
    event: fn(gpui_kit::Point<gpui_kit::Pixels>) -> PageEvent,
}

/// One chip of that row: a card's fill and its hairline over the pane, the words in the quiet ink and the caret of a choice at the end, 28 points high. It is a stop of the Tab key with
/// the one ring of the others, the pointer's wash is a step of the card's fill, and a press (or Return or Space, which GPUI makes a click of when the key comes up) tells the page where the
/// chip's foot is, so that the list hangs from it for the keyboard as for the mouse.
fn picker(name: &'static str, parts: Vec<AnyElement>, theme: Theme, wire: Wire) -> AnyElement {
    let fill = design::fill(&theme, Tone::Card);
    let (over, down) = (design::hover(&theme, Tone::Card), design::pressed(&theme, Tone::Card));
    let Wire { me, foot, handle, event } = wire;
    let drawn = foot.clone();
    let element = div()
        .id(name)
        .relative()
        .h(px(CHIP_H))
        // A part of the chip that is wider than its line shrinks to it and cuts its words (`min_w_0`): the pictures keep their size (`flex_none` in themselves), the words give.
        .flex_shrink_1()
        .min_w_0()
        .overflow_hidden()
        .px(px(CHIP_SIDE))
        .flex()
        .items_center()
        .gap(px(CHIP_STEP))
        .shaped(crate::design::Form::Chip)
        .bg(fill)
        .edged(design::edge_on(&theme, fill))
        .text_size(px(BODY))
        .line_height(px(BODY_H))
        .text_color(dim(theme))
        .cursor_pointer()
        .map(|chip| crate::controls::fade_fill_with_press(chip, over))
        .active(move |style| style.bg(down))
        .children(parts)
        .child(glyph(assets::CHEVRON_DOWN, crate::controls::ICON_SMALL, theme.text_faint))
        // Where its foot is, as laid out: the list opens under it whether it was pressed with the mouse or with Return.
        .child(super::newroom::corner_mark(move |bounds| drawn.set(bounds.bottom_left() + gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(2.0)))))
        .on_click(move |click, _, cx| {
            let at = foot.get().unwrap_or_else(|| click.position());
            me.update(cx, |_, cx| cx.emit(event(at))).ok();
        });
    named(crate::controls::key_stop(element, &handle, name, &theme), move || name.to_string()).into_any_element()
}

/// What stands at the top right of a cell: what the agent waits for, or the key that does the same as the cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Corner<'a> {
    /// An agent that waits for something that the person does, or whose check failed: the word that the list of agents says of it (`Sign in`, `Failed`, `Not installed`).
    Waits(&'a str),
    /// The key that does the same as the cell (the Terminal's), where it is short enough to stand there; a longer one is left to the tip.
    Key(&'a str),
    /// Nothing: an agent that is ready has nothing to say that a person does something about (b4680), the Browser has no key of its own, and a Terminal whose key is too long has it in its tip.
    Empty,
}

/// What `tile` says at its corner: the word of what an agent waits for, the Terminal's key, or nothing.
pub(crate) fn corner_of(tile: &Tile) -> Corner<'_> {
    if !tile.status.is_empty() {
        Corner::Waits(&tile.status)
    } else if let Some(keys) = tile.keys.filter(|keys| keys.chars().count() <= KEY_FITS) {
        Corner::Key(keys)
    } else {
        Corner::Empty
    }
}

/// What every cell of one frame is drawn against: the colours, and whether a menu of the pane is open (no tip comes then).
#[derive(Clone, Copy)]
struct Setting {
    theme: Theme,
    menu_open: bool,
}

/// What marks one cell out: whether it is the chosen one, and whether the ring of the keyboard is on it.
#[derive(Clone, Copy)]
struct Marks {
    chosen: bool,
    ringed: bool,
}

/// The corner of a cell, drawn: the word or the key, each with a name that a script knows it by (`chat-start-word-opencode`, `chat-start-key`). The word is the warning's colour moved only
/// as far as it needs to read on the cell's own fill.
fn corner_element(tile: &Tile, fill: gpui_kit::Hsla, theme: Theme) -> Option<AnyElement> {
    let quiet = || div().flex_none().whitespace_nowrap().text_size(px(MICRO)).line_height(px(MICRO_H));
    match corner_of(tile) {
        Corner::Waits(word) => {
            let name = format!("{WORD_PREFIX}{}", tile.id);
            Some(named(quiet().text_color(legible_on(theme.warn, fill, theme)).child(SharedString::from(word.to_string())), move || name).into_any_element())
        }
        Corner::Key(keys) => Some(named(quiet().text_color(theme.text_faint).child(SharedString::from(keys.to_string())), || KEY_PROBE.to_string()).into_any_element()),
        Corner::Empty => None,
    }
}

/// The quiet second action of a cell: the form that the agent does not open in, as a small button at the cell's top right that shows while the cell is pointed at
/// (`IconButton::shown_with`) and says in its tip what it does, `Open in Terminal` where the cell opens a Thread and `Open as Thread` where it opens the Terminal. A press opens the
/// agent that way this once (`PageEvent::ChoseIn`) and keeps what the person chose for the agent as it was; the press does not reach the cell under it.
fn other_element(ix: usize, tile: &Tile, group: &str, theme: Theme, me: &WeakEntity<StartPage>) -> AnyElement {
    let (to, icon, words) = if tile.opens_screen {
        (crate::agents::Form::Chat, assets::CHAT, tr!("Open as Thread"))
    } else {
        (crate::agents::Form::Terminal, assets::TERMINAL, tr!("Open in Terminal"))
    };
    let (me, id) = (me.clone(), tile.id.clone());
    let name = format!("{OTHER_PREFIX}{}", tile.id);
    let button = crate::controls::small_button(("chat-start-other", ix), icon, theme).shown_with(group.to_string()).tip(words, None).on_click(move |_, _, cx| {
        cx.stop_propagation();
        me.update(cx, |page, cx| page.chose_in(id.clone(), to, cx)).ok();
    });
    named(div().flex_none().size(px(crate::controls::ICON_BUTTON_SMALL)).child(button), move || name).into_any_element()
}

/// One cell: its mark at the top left, what the agent waits for at the top right (nothing, where it is ready) and its name at the bottom left. At rest it has the fill of a card and its hairline, so that it is a cell on the
/// pane; the chosen one (`StartPage::chosen_drawn`: the lit one, or the one that the ring was moved to) has the quiet fill of a chosen choice, the pointer's wash is for the others, and the ring of the
/// keyboard is for the one that a key has moved it to. Each is a stop of the Tab key. One that waits says in its tip why; one that is ready has no tip, but for the name that its cell cuts.
fn tile_element(ix: usize, tile: &Tile, cell_w: f32, setting: Setting, marks: Marks, handle: &FocusHandle, me: &WeakEntity<StartPage>) -> AnyElement {
    let Setting { theme, menu_open } = setting;
    let Marks { chosen, ringed } = marks;
    let probe = format!("{TILE_PREFIX}{}", tile.id);
    // A name that the cell may cut is told by the first row of its tip.
    let shows_name = tile.name.chars().count() <= NAME_FITS;
    let ink = if chosen { theme.text } else { dim(theme) };
    // A cell is a card on the pane with the one hairline edge that every surface of the ladder has (a cell at rest is a cell on a pane that is nearly its own colour: the tests hold its
    // fill to 1.10 : 1 and its hairline to 1.25 : 1 over the pane); the lit one has the quiet fill of a chosen choice and its hairline is read off that fill.
    let rest = design::fill(&theme, Tone::Card);
    let fill = if chosen { design::selected(&theme, Tone::Card) } else { rest };
    // The holder of the mark is the quiet tile, a square one step off a resting cell. The lit cell is filled as light as that tile, so there the holder is kept off the cell as far as it
    // stands off a resting one (`Painted::off`), and the mark does not stand bare.
    let holder = |tint: widgets::Tint, face: widgets::Face| {
        if chosen { widgets::brand_tile_off(MARK, tint, face, fill, rest, theme) } else { widgets::disc(MARK, tint, face, None, theme) }
    };
    let mark = if tile.shell {
        let shell = crate::mark::head_tile(None, None);
        holder(shell.tint, shell.face)
    } else if tile.browser {
        let globe = crate::mark::browser_tile();
        holder(globe.tint, globe.face)
    } else if tile.assistant {
        let bot = crate::mark::assistant_tile();
        holder(bot.tint, bot.face)
    } else {
        holder(crate::mark::auto_rgb(&tile.name).into(), agent_list::face_of(&tile.name))
    };
    let (me, id) = (me.clone(), tile.id.clone());
    let (over, down) = (design::hover(&theme, Tone::Card), design::pressed(&theme, Tone::Card));
    let rows: Vec<widgets::TipRow> = tile.tip_rows(shows_name).into_iter().map(|(line, key)| (SharedString::from(line), key.map(SharedString::from))).collect();
    let note = (!tile.note.is_empty()).then(|| SharedString::from(tile.note.clone()));
    let name = div().w_full().min_w_0().truncate().text_size(px(BODY)).line_height(px(BODY_H)).font_weight(crate::theme::medium()).text_color(ink).child(SharedString::from(tile.name.clone()));
    // What the agent waits for is dimmed with its mark and its name, but the word that says it is not: it is what there is to read on a cell that cannot be started yet.
    let group = format!("chat-start-cell-{}", tile.id);
    let other = tile.offers_other.then(|| other_element(ix, tile, &group, theme, &me));
    let top = div()
        .w_full()
        .h(px(MARK))
        .flex()
        .items_center()
        .justify_between()
        .child(mark.when(tile.dim, |this| this.opacity(DIM)))
        .children(corner_element(tile, fill, theme))
        .children(other);
    let element = div()
        .id(("chat-start-tile", ix))
        .group(group)
        .flex_shrink_1()
        .min_w_0()
        .w(px(cell_w))
        .h(px(CELL_H))
        .p(px(CELL_PAD))
        .flex()
        .flex_col()
        .justify_between()
        .shaped(crate::design::Form::Tile)
        .bg(fill)
        .edged(design::edge_on(&theme, fill))
        .text_color(ink)
        // The pointer's wash is the first child of the cell, so it is said before the cell's own children are added.
        .when(chosen, |this| this.cursor_default())
        .when(!chosen, |this| crate::controls::fade_fill_with_press(this.cursor_pointer(), over).active(move |style| style.bg(down)))
        .child(top)
        .child(name.when(tile.dim, |this| this.opacity(DIM)))
        .when(ringed, |this| this.shadow(design::focus_ring(&theme)))
        .on_click(move |event, _, cx| {
            let alt = event.modifiers().alt;
            me.update(cx, |page, cx| page.pressed(&id, alt, cx)).ok();
        });
    // A tip that was on its way when a menu of the pane opened is not taken back by GPUI, so the tip is not on the cell in the frames while one is open.
    let element = crate::controls::key_stop(element, handle, probe.clone(), &theme).when(!menu_open && !rows.is_empty(), |this| this.tooltip(widgets::tip_rows_of(rows, note, theme)));
    named(element, move || probe.clone()).into_any_element()
}

/// The one line of the hint under the grid: the arrows choose, Return starts. The keys are key caps and the words the quiet ink; the line is about 230 points wide, so a pane that has it
/// has the room (`HINT_FROM`).
fn hint_element(theme: Theme) -> Div {
    let cap = |text: &'static str| crate::controls::key_cap(text, &theme);
    let word = |text: &'static str| div().flex_none().child(text);
    named(
        div()
            .w_full()
            .h(px(HINT_H))
            .mt(px(GAP_HINT))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(S2))
            .text_size(px(SMALL))
            .line_height(px(HINT_H))
            .text_color(dim(theme))
            .child(div().flex_none().flex().gap(px(S1)).children(["\u{2191}", "\u{2193}", "\u{2190}", "\u{2192}"].map(cap)))
            .child(word(tr!("choose")))
            .child(div().flex_none().text_color(theme.text_faint).child("\u{b7}"))
            .child(cap(tr!("Return")))
            .child(word(tr!("starts"))),
        || "chat-start-hint".to_string(),
    )
}

impl Render for StartPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The page and each cell are drawn again at every frame, and one that is gone leaves no box behind.
        forget_named("chat-start-");
        for name in ["chat-new-folder", "chat-new-branch"] {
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
        let ringed = current.as_ref().and_then(|current| self.ring_drawn(current, keyboard));
        let chosen = current.as_ref().and_then(|current| self.chosen_drawn(current, keyboard));
        let cells: Vec<AnyElement> = current
            .iter()
            .flat_map(|current| current.tiles.iter().enumerate())
            .map(|(ix, tile)| {
                let marks = Marks { chosen: chosen == Some(ix), ringed: ringed == Some(ix) };
                tile_element(ix, tile, cell_wide(form), Setting { theme, menu_open }, marks, &self.stop_handle(&format!("{TILE_PREFIX}{}", tile.id), cx), &me)
            })
            .collect();
        // The cells stand in rows of `per_row`, every row from the grid's left edge and the last one holding what is left: one grid of equal columns, and no row is centred on its own.
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut cells = cells.into_iter();
        loop {
            let line: Vec<AnyElement> = cells.by_ref().take(form.per_row()).collect();
            if line.is_empty() {
                break;
            }
            rows.push(div().flex().gap(px(GAP_CELLS)).children(line).into_any_element());
        }
        let grid_w = grid_of(form);
        let grid = div().flex_none().w(px(grid_w)).max_w_full().flex().flex_col().gap(px(GAP_CELLS)).children(rows);
        let wires = Wires { me: &me, at: &self.at, folder: self.stop_handle(FOLDER_CHIP, cx) };
        let title_words = current.as_ref().map_or(NEW_TAB, |current| current.name);
        let title = named(
            div().h(px(TITLE_H)).whitespace_nowrap().text_size(px(TITLE)).line_height(px(TITLE_H)).font_weight(FontWeight::SEMIBOLD).text_color(theme.text).child(tr!(title_words)),
            || "chat-start-title".to_string(),
        );
        // The head stands where it is, whatever the column does: the title, and in the one-line head the chip beside it. The row of the chip under the quiet line is the
        // first thing of the column that scrolls. Both heads stand at the grid's own left edge where the chip is, so that the chip and the first column of cells are one line.
        let (head, chips_under) = match form.head {
            Head::Full => (
                div().flex_none().flex().flex_col().items_center().child(title),
                Some(pickers_row(&chips, theme, wires).w(px(grid_w)).max_w_full().mb(px(GAP_GRID)).into_any_element()),
            ),
            Head::Line => (
                div().flex_none().w_full().max_w(px(COLUMN_MOST)).px(px(AIR_SIDE)).flex().justify_center().child(
                    div()
                        .w(px(grid_w))
                        .max_w_full()
                        .h(px(CHIP_H))
                        .flex()
                        .items_center()
                        .gap(px(S3))
                        .child(div().flex_none().child(title))
                        .child(pickers_row(&chips, theme, wires).flex_1()),
                ),
                None,
            ),
        };
        let hint = form.hint.then(|| hint_element(theme).into_any_element());
        let column = div()
            .w_full()
            .max_w(px(COLUMN_MOST))
            .px(px(AIR_SIDE))
            .pt(px(if form.head == Head::Full { GAP_CHIPS } else { GAP_GRID }))
            .pb(px(S5))
            .flex()
            .flex_col()
            .items_center()
            .children(chips_under)
            .child(grid)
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
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.key_down(event, window, cx)))
                // A press on the page that is on no cell takes the keyboard to it, so that the arrows and the letters are its own again.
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
            PageEvent::ChoseIn { id, form } => this.page_chose_in(id.clone(), *form, window, cx),
            // The chip is the window's to answer, as the same chip in the row over the field is (`newroom`): the list opens under the chip, in this pane.
            PageEvent::Folder { at } => cx.emit(ChatEvent::FolderMenu(*at)),
            PageEvent::Kept { text } => this.keep_words(text, window, cx),
            PageEvent::TakenBack { text } => this.take_words_back(text, window, cx),
        });
        self.page = Some(PageState { page, _heard: heard });
        cx.notify();
        true
    }

    /// What the page shows of where the tab runs (`Chips`): the Thread's own folder and branch, as the row over its field says them.
    pub(crate) fn page_chips(&self, cx: &App) -> Chips {
        let facts = self.room_facts(cx);
        Chips { folder: facts.folder, branch: facts.branch }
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

    /// The id of the tile that wears the ring of the keyboard in a frame, none while no key has moved it (`StartPage::ring_drawn`): what a test of the look reads, where a script's
    /// report says only where the keys are.
    #[cfg(test)]
    pub(crate) fn page_ring(&self, window: &Window, cx: &App) -> Option<String> {
        let page = self.page.as_ref()?.page.read(cx);
        let current = page.current(cx)?;
        page.ring_drawn(&current, self.focus.is_focused(window)).map(|at| current.tiles[at].id.clone())
    }

    /// The id of the tile that has the look of a chosen choice in a frame (`StartPage::chosen_drawn`): what a test of the look reads, where a script's report says only which tile is lit.
    #[cfg(test)]
    pub(crate) fn page_chosen(&self, window: &Window, cx: &App) -> Option<String> {
        let page = self.page.as_ref()?.page.read(cx);
        let current = page.current(cx)?;
        page.chosen_drawn(&current, self.focus.is_focused(window)).map(|at| current.tiles[at].id.clone())
    }

    /// Words typed (or put in by an input method) while the Thread is a page: they start the conversation with the agent that has the ring. Whether the page took them: it
    /// takes every word while it is shown, and words that are only space start nothing. The page asks the window for its tiles, and the window may be the one that is being
    /// updated now (a script's `type` comes through it), so the words are given to the page when that update is over. Where the page has no agent to give them to (none is lit and no key has
    /// put the ring on one, or the lit tile is the Terminal's) they are not lost: the page has them kept (`PageEvent::Kept`), and they stay in the field of the Thread, as words typed in a
    /// Thread are, for the agent that is chosen next. A second commit of an input method joins the first and does not take its place.
    pub(super) fn page_typed(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(page) = self.page.as_ref().map(|state| state.page.clone()) else { return false };
        let text = text.to_string();
        window.defer(cx, move |window, cx| {
            page.update(cx, |page, cx| page.typed_or_kept(&text, window, cx));
        });
        true
    }

    /// The words that began a conversation on a page (typed there, or pasted) are in the field of the Thread that results. A long text is the paste that it was: ONE chip over the field,
    /// as the paste key makes it in the field (`paste_chip`), and not words in it (a text of 20 MB in the field costs a quarter of a second a frame).
    pub(crate) fn begin_with_words(&mut self, words: String, window: &mut Window, cx: &mut Context<Self>) {
        self.put_words(words, window, cx);
    }

    /// Words that the page could give to no agent stay in the field of the Thread for the agent that is chosen next (`page_chose` carries the field over), after what is in it: the letters that
    /// came by keys one at a time, the words of an input method and a paste (`PageEvent::Kept`) are ONE draft, and a later word does not take an earlier one's place. The field writes where its
    /// caret is, so the caret goes to the end first: what is in the field is never written again.
    pub(crate) fn keep_words(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        let held = self.composer.read(cx).value().to_string();
        self.caret_to_end_quietly(&held, window, cx);
        self.put_words(words.to_string(), window, cx);
    }

    /// Backspace on the page: the last letter that it kept is taken from the end of the field. What the field holds that the page did not tell (a draft that stood there, a chip) is not touched:
    /// where the field does not end with the letter there is nothing to take.
    pub(crate) fn take_words_back(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        let held = self.composer.read(cx).value().to_string();
        if words.is_empty() || !held.ends_with(words) {
            return;
        }
        // The field counts in UTF-16 units.
        let end = held.encode_utf16().count();
        let range = end - words.encode_utf16().count()..end;
        self.composer.update(cx, |input, cx| input.replace_text_in_range(Some(range), "", window, cx));
        self.words_put(cx);
    }

    /// `words` in the field where its caret is; a long text is a chip of its own and leaves the field as it is.
    fn put_words(&mut self, words: String, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(words) = self.chip_of_long_words(words, cx) {
            self.composer.update(cx, |input, cx| input.replace(words, window, cx));
        }
        self.words_put(cx);
    }

    /// What the field says of itself after words were put in it or taken out: whether it is empty, and the draft that is kept.
    fn words_put(&mut self, cx: &mut Context<Self>) {
        self.empty = self.composer.read(cx).value().trim().is_empty();
        self.draft_edited = true;
        self.draft_save_now(cx);
        cx.notify();
    }

    /// A tile was chosen on the page of this Thread. What was typed is in the field before anything else, whichever Thread it ends up in (`replace_pane` carries a draft over).
    /// The agent that this Thread is with already is no change: the page goes, and the keyboard is in the field. Any other choice, and ⌥ for the same one, is the window's.
    fn page_chose(&mut self, id: String, alt: bool, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let lit = self.page.as_ref().and_then(|state| state.page.read(cx).lit_id(cx));
        // Whether the tile opens its agent in the agent's own screen (its person's choice), and whether the Thread under the page is a Thread of an agent: a cold page has none (`Pane::cold_page`).
        let screen = self.page.as_ref().is_some_and(|state| state.page.read(cx).opens_screen(&id, cx));
        let warm = self.terminal.read(cx).chat().is_some_and(|log| !log.agentless);
        let typed = !text.is_empty();
        // What the page kept before the choice is in the field already: the words of the choice come after them.
        if typed {
            self.keep_words(&text, window, cx);
        }
        // The Terminal is never "the agent that this Thread is with": where it is the lit tile, its choice is the window's (a plain shell in the pane). Nor is the Browser. Nor is an agent
        // that opens in its own screen where nothing was typed: the Thread under the page is not what its tile makes, and the window replaces it.
        if !alt && lit.as_deref() == Some(id.as_str()) && id != agent_list::TERMINAL && id != agent_list::BROWSER && warm && (typed || !screen) {
            self.page = None;
            window.focus(&self.focus, cx);
            cx.emit(ChatEvent::PageDone);
            cx.notify();
            return;
        }
        // Words that were typed begin a conversation, and that needs a Thread's field: the agent opens as a Thread for them, whatever its tile says.
        if typed && screen && !alt {
            cx.emit(ChatEvent::PagePickIn { id, form: crate::agents::Form::Chat });
            return;
        }
        cx.emit(ChatEvent::PagePick { id, alt });
    }

    /// The second action of a tile was pressed: the agent opens in `form` this once. Where the Thread under the page is the agent's own and the form is the Thread, the page goes, as a press on
    /// the lit tile makes it go; any other is the window's (`Workspace::page_pick_in`).
    fn page_chose_in(&mut self, id: String, form: crate::agents::Form, window: &mut Window, cx: &mut Context<Self>) {
        let lit = self.page.as_ref().and_then(|state| state.page.read(cx).lit_id(cx));
        let warm = self.terminal.read(cx).chat().is_some_and(|log| !log.agentless);
        if form == crate::agents::Form::Chat && warm && lit.as_deref() == Some(id.as_str()) {
            self.page = None;
            window.focus(&self.focus, cx);
            cx.emit(ChatEvent::PageDone);
            cx.notify();
            return;
        }
        cx.emit(ChatEvent::PagePickIn { id, form });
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
    fn the_width_gives_how_many_cells_stand_in_a_row_and_the_head_and_the_hint_it_holds() {
        // 1024 and 700 are the widths of the pictures; 638, 490, 420, 342 and 320 are the first points of each form and the numbers over them (637.9, 489.9, 419.9, 341.9, 319.9) the last
        // points of the one before. A pane of 638 has a page of 612 and a line of 580 inside its air: four cells and the three gaps between them, to the point. Eight tiles, no height measured.
        for (pane, per_row, head, hint) in [
            (1024.0, 4, Head::Full, true),
            (700.0, 4, Head::Full, true),
            (638.0, 4, Head::Full, true),
            (637.9, 3, Head::Full, true),
            (490.0, 3, Head::Full, true),
            (489.9, 2, Head::Full, true),
            (420.0, 2, Head::Full, true),
            (419.9, 2, Head::Line, true),
            (342.0, 2, Head::Line, true),
            (341.9, 1, Head::Line, true),
            (320.0, 1, Head::Line, true),
            (319.9, 1, Head::Line, false),
            (140.0, 1, Head::Line, false),
        ] {
            assert_eq!(form_of(Some(pane), None, AROUND, 8), Form { per_row, head, hint }, "eight tiles in a pane of {pane} points");
        }
    }

    #[test]
    fn a_pane_that_no_frame_has_measured_is_whole() {
        assert_eq!(
            form_of(None, None, AROUND, 7),
            Form { per_row: 4, head: Head::Full, hint: true },
            "the first frame is drawn whole, and takes its form from the second"
        );
    }

    #[test]
    fn a_cell_says_at_its_corner_what_an_agent_waits_for_or_the_key_of_the_terminal_and_nothing_for_an_agent_that_is_ready() {
        let rows = vec![row("claude-code", "Claude Code", "", true), row("opencode", "OpenCode", "Sign in", false), row("gemini", "Gemini CLI", "Failed", false), row("grok", "Grok", "Not installed", false)];
        let tiles = tiles(&AgentList { browser: true, ..list(rows, true) });
        let corners: Vec<Corner> = tiles.iter().map(corner_of).collect();
        // Mended to the new fact (b4680, his words «какая польза для юзера?»): the dot of a ready agent is gone, an agent that is ready says nothing at its corner and one that waits says what for.
        assert_eq!(corners[..4], [Corner::Empty, Corner::Waits("Sign in"), Corner::Waits("Failed"), Corner::Waits("Not installed")], "an agent that is ready says nothing, and one that waits says what for");
        assert_eq!(corners[4], Corner::Empty, "the Browser has no key of its own and no state to say");
        assert_eq!(corners[5], agent_list::terminal_keys().map_or(Corner::Empty, Corner::Key), "the Terminal carries its key where the key is bound");
        assert_eq!((tiles[5].keys, tiles[5].status.as_str()), (agent_list::terminal_keys(), ""), "and keeps it for the tip too");
        // A key of up to ten signs stands at the corner (`Ctrl+Alt+T` of a PC); a longer one, a person's own, is left to the tip, and a Terminal with no key says nothing there.
        assert_eq!(corner_of(&Tile { keys: Some("Ctrl+Alt+T"), ..Tile::of_shell() }), Corner::Key("Ctrl+Alt+T"));
        assert_eq!(corner_of(&Tile { keys: Some("Ctrl+Shift+Alt+T"), ..Tile::of_shell() }), Corner::Empty);
        assert_eq!(corner_of(&Tile { keys: None, ..Tile::of_shell() }), Corner::Empty);
    }

    #[test]
    fn the_one_line_head_begins_where_the_grid_does_whatever_stands_in_a_row() {
        // The head is as wide as the grid under it (`grid_of` is both), so the title and the first column of cells share a left edge; this holds for the one-cell column too, where the cell is as wide
        // as the grid of two (`cell_wide`) and the page does not change its width at the pane where the second cell comes in beside the first.
        for width in [140.0, 300.0, 341.9, 342.0, 410.0, 419.9] {
            let form = form_of(Some(width), None, AROUND, 8);
            assert_eq!(form.head, Head::Line, "a pane of {width} points has the one-line head");
            assert!(cell_wide(form) >= CELL_W, "{width}: a cell is never narrower than it is");
        }
        assert_eq!(grid_of(form_of(Some(341.9), None, AROUND, 8)), grid_of(form_of(Some(342.0), None, AROUND, 8)), "one cell in a row and two have the page of one width");
        assert_eq!(cell_wide(Form { per_row: 1, head: Head::Full, hint: true }), CELL_W, "a page with the head of two lines keeps its cell, also where only one tile stands");
        // Every pane that has the one-line head and two cells or more in a row is one that has them: the rule is for the forms the page really takes.
        let form = form_of(Some(410.0), None, AROUND, 8);
        assert_eq!((form.head, form.per_row()), (Head::Line, 2), "a pane of 410 points has the one-line head and two cells in a row");
    }

    #[test]
    fn the_window_with_no_tab_has_no_border_round_its_page() {
        // A page in a pane is `AROUND` narrower than the pane; the window's page is as wide as the window. The column is 640 wide at most, 608 inside its air: four cells stand in a row
        // where the line is 580 (4 * 136 + 3 * 12), so a pane of 612 points holds four as the window's page and three as a tab's, which needs 638.
        assert_eq!(form_of(Some(612.0), None, 0.0, 8).per_row(), 4);
        assert_eq!(form_of(Some(611.9), None, 0.0, 8).per_row(), 3, "eight cells are three rows of three where only three stand in a row");
        assert_eq!(form_of(Some(612.0), None, AROUND, 8).per_row(), 3);
        assert_eq!(form_of(Some(638.0), None, AROUND, 8).per_row(), 4);
        assert_eq!(form_of(Some(700.0), None, 0.0, 6).per_row(), 3, "six are two rows of three");
    }

    #[test]
    fn the_cells_stand_in_rows_that_are_as_even_as_they_can_be_four_in_a_row_and_as_many_rows_as_the_width_needs() {
        for (tiles, per_row) in [(1, 1), (2, 2), (3, 3), (4, 4), (5, 3), (6, 3), (7, 4), (8, 4), (9, 3), (10, 4), (11, 4), (12, 4)] {
            assert_eq!(form_of(Some(1024.0), None, AROUND, tiles).per_row(), per_row, "{tiles} tiles at 1024 points");
        }
        // Nine are three rows of three and not four, four and one: nine tiles are a square. More than twelve are not a
        // row of more: the rows that the width needs hold them, and the page scrolls where they are too many for its height.
        assert_eq!((form_of(Some(1024.0), None, AROUND, 11).per_row(), tiles_tall(form_of(Some(1024.0), None, AROUND, 11), 11)), (4, 3.0 * CELL_H + 2.0 * GAP_CELLS));
        // At 560 points three fit in a row (a page of 534 has a line of 502 inside its air, and a cell and its gap are 148), at 410 two, at 300 one.
        for (pane, per_row, rows) in [(560.0, 3, 3), (410.0, 2, 4), (300.0, 1, 8)] {
            let form = form_of(Some(pane), None, AROUND, 8);
            assert_eq!((form.per_row(), 8_usize.div_ceil(form.per_row())), (per_row, rows), "eight tiles at {pane} points");
        }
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
                    let lowest = Form { head: Head::Line, hint: false, ..form };
                    assert_eq!(form, lowest, "{tiles} tiles, a pane of {pane}, a page of {tall}: the page is cut and has a roomier form than the lowest");
                    assert!(!fits(lowest, tiles, tall), "{tiles} tiles, a pane of {pane}, a page of {tall}");
                }
            }
        }
    }

    #[test]
    fn each_pane_of_a_split_is_cut_for_its_own_box_and_not_for_the_window() {
        // Two panes of one window, one over the other, 800 points wide: the page of a pane depends on that pane's height alone.
        let heights = [90.0, 450.0];
        let words: Vec<String> = heights.iter().map(|tall| word_of(800.0, *tall, 8)).collect();
        assert_eq!(words, ["chips 4 line", "chips 4 hint"]);
        // A pane that is split beside another is narrower and has fewer in a row, the height being the same.
        assert_eq!((word_of(800.0, 450.0, 8), word_of(400.0, 450.0, 8)), ("chips 4 hint".to_string(), "chips 2 line hint".to_string()));
    }

    #[test]
    fn the_column_stands_a_little_over_the_middle_and_a_pane_that_is_too_low_keeps_the_title_a_step_from_its_top() {
        let stack = stack_tall(Form { per_row: 4, head: Head::Full, hint: true }, 7);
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
    fn the_assistant_is_the_last_tile_where_the_list_has_it_and_it_is_no_agents_and_moves_no_other_tile() {
        let rows = vec![row("claude-code", "Claude Code", "", true), row("codex", "Codex", "", false)];
        let with = tiles(&AgentList { browser: true, assistant: true, ..list(rows.clone(), true) });
        let ids = |tiles: &[Tile]| tiles.iter().map(|tile| tile.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&with), ["claude-code", "codex", "browser", "terminal", "assistant"], "after the Terminal, so that no tile that was there has moved");
        let assistant = &with[4];
        assert_eq!(assistant.id, agent_list::ASSISTANT);
        assert!(assistant.assistant && !assistant.shell && !assistant.browser && !assistant.is_agent(), "it is none of the other kinds, and no letter that is typed on the page is its own");
        assert!(!assistant.lit && !assistant.dim, "never lit, since no agent that a new Thread would take is behind it, and never dim, since nothing waits");
        assert_eq!((assistant.keys, assistant.status.as_str(), assistant.note.as_str()), (None, "", ""), "no key of its own and nothing to say under its name");
        assert_eq!(assistant.says.len(), 1, "one sentence for the tip");
        // The tiles before it are what they were: the digits of a person who has learnt them stand.
        let without = tiles(&AgentList { browser: true, ..list(rows, true) });
        assert_eq!(ids(&with[..4]), ids(&without), "a list that does not have it has the tiles it always had");
        assert!(without.iter().all(|tile| !tile.assistant));
    }

    #[test]
    fn the_assistant_alone_is_no_choice_and_a_list_that_cannot_be_a_shell_may_still_have_it() {
        assert!(tiles(&AgentList { assistant: true, ..list(Vec::new(), true) }).is_empty(), "no agent is here: there is no page, whatever else the list has");
        let tiles = tiles(&AgentList { assistant: true, ..list(vec![row("codex", "Codex", "", true)], false) });
        assert_eq!(tiles.iter().map(|tile| tile.id.as_str()).collect::<Vec<_>>(), ["codex", "assistant"], "the assistant does not need the Terminal beside it");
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
    fn a_ready_agent_has_no_tip_whatever_is_known_of_it_but_for_its_name_where_the_cell_cuts_it_and_one_that_waits_keeps_its_own() {
        // b4680, his words «зачем еще кстати показывать при наведении на карточку вот это и ставить зеленую точку? какая польза для юзера?»: the start line and the sentences of what an agent lacks,
        // which a ready agent's cell used to say, are the list's (the tip of its row) and the page of the agent in Settings'; the cell of an agent that is ready says nothing a person does something about.
        let mut ready = row("pi", "pi", "", false);
        ready.note = "The default \u{b7} 40% of the plan is left".into();
        ready.lacks = "no side questions \u{b7} stops to send".into();
        let tile = Tile::of_agent(&ready);
        assert_eq!((tile.status.as_str(), tile.note.as_str(), tile.says.len(), tile.dim), ("", "", 0, false), "nothing to say of an agent that is ready, and it is not dimmed");
        assert!(tile.tip_rows(true).is_empty(), "a cell that holds its name has no tip at all");
        assert_eq!(tile.tip_rows(false), [("pi".to_string(), None)], "a cell that cuts its name has the name and nothing else");
        // An agent that waits keeps its word at the corner and the reason first in its tip, as it had them.
        let mut waits = row("opencode", "OpenCode", "Sign in", false);
        waits.lacks = ready.lacks.clone();
        let tile = Tile::of_agent(&waits);
        assert_eq!(corner_of(&tile), Corner::Waits("Sign in"));
        assert_eq!(tile.tip_rows(true)[0].0, "Needs a sign-in before it can answer");
        assert!(tile.dim);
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
    fn the_numbers_of_the_page_are_the_rungs_of_a_ladder_and_add_up_to_its_block() {
        // The type: four steps, and a title over names that is one step the eye sees at once. The first page had 15 over 12, which is 1.25 times and no step at all.
        assert_eq!((TITLE, BODY, SMALL, MICRO), (24.0, 13.0, 12.0, 11.0));
        let steps = [TITLE, BODY, SMALL, MICRO];
        assert!(steps.windows(2).all(|pair| pair[0] > pair[1]), "four steps of type, each smaller than the one before");
        let step = TITLE / BODY;
        assert!((1.8..=2.1).contains(&step), "the title is 1.8 to 2.1 times the names: {step:.2}");
        for (size, line) in [(TITLE, TITLE_H), (BODY, BODY_H), (SMALL, HINT_H), (MICRO, MICRO_H)] {
            assert!(line >= size && line.fract() == 0.0, "a line of {line} holds type of {size} with room and is a whole number of points");
        }
        // Every gap of the column is a rung of the spacing scale (4, 8, 12, 16, 24); the first page had gaps of 6, 25, 31, 8 and 29 between the ink of its parts, which follow no rule.
        let ladder = [S1, S2, S3, S4, S5];
        for (what, gap) in [
            ("from the title to the chips", GAP_CHIPS),
            ("from the chips to the grid", GAP_GRID),
            ("between two cells", GAP_CELLS),
            ("from the grid to the hint", GAP_HINT),
            ("round a cell's contents", CELL_PAD),
            ("at the side of a chip", CHIP_SIDE),
            ("at the side of the column", AIR_SIDE),
        ] {
            assert!(ladder.contains(&gap), "the gap {what} is {gap}, which is no rung of 4 8 12 16 24");
        }
        assert_eq!((GAP_CHIPS, GAP_GRID, GAP_CELLS, GAP_HINT), (24.0, 16.0, 12.0, 24.0));
        // The cell and the chip: one size for every cell, the mark of 28 and the name of 16 inside its padding, and a chip as high as a control of a form.
        assert_eq!((CELL_W, CELL_H, MARK, CHIP_H, MOST_PER_ROW), (136.0, 72.0, 28.0, 28.0, 4));
        // What stands in a room is read through a function, so that the numbers are data here and a change of one says which rule it broke.
        let has_room = |room: f32, need: f32| room >= need;
        assert!(has_room(CELL_H, 2.0 * CELL_PAD + MARK + BODY_H), "the mark over the name stands in a cell: {} of {CELL_H}", 2.0 * CELL_PAD + MARK + BODY_H);
        assert_eq!(CHIP_H, design::rhythm::CONTROL);
        // The block that those numbers add up to, in the form of a wide pane: four cells and three gaps are 580 wide.
        let roomy = form_of(None, None, AROUND, 8);
        assert_eq!(grid_wide(roomy.per_row()), 580.0);
        assert!(grid_wide(MOST_PER_ROW) <= COLUMN_MOST - 2.0 * AIR_SIDE, "four cells stand in the widest column");
        // Words that stand in a cell's corner have the room: the cell's own width less its padding, less the mark, less a gap of 8 (`Not installed` is the longest word that an agent says).
        assert!(has_room(CELL_W - 2.0 * CELL_PAD - MARK - S2, 76.0), "the corner has 76 points for its word");
        // The hint line needs about 230 points; the narrowest pane that has it has more inside its page's air.
        assert!(has_room(HINT_FROM - AROUND - 2.0 * AIR_SIDE, 250.0), "the least pane that has the hint holds it with room");
    }

    #[test]
    fn a_cell_is_seen_at_rest_by_its_fill_and_its_hairline_and_what_it_says_is_read_in_every_scheme() {
        use crate::theme::{FOCUS_LEAST, contrast, over, schemes};
        // The pane is the Thread's own colour (`pane`). A cell is a card on it (`Tone::Card`: the ground one step toward the text) with the hairline of the ladder read off its fill. The
        // first page had its tiles on `Tone::Panel`, which is the pane's own colour: 1.01 : 1 for the fill and 1.24 : 1 for the hairline in Cursio Dark, so that a tile at rest was nearly not
        // there, and a ring of 5.4 : 1 stood on a tile that nobody had chosen. Here the fill is held to 1.10 : 1 and the hairline to 1.25 : 1, at rest, pointed at and lit; the ring to the theme's own
        // 3 : 1 (`FOCUS_LEAST`) on the cell at rest, which is a tone of its ladder, and on the pane round it, where the ring's outer edge lies in every state. On the lifted fill of the pointer and
        // of the choice the ring reads a step less (2.66 at the lowest, Nord's lit cell) and is held to 2.5: a ring is drawn only where a key moved it, and no second ring colour is made for it. A
        // name is held to 4.5 : 1 in the ink it is drawn in, the key of the Terminal to 3 : 1, the word of what an agent waits for to 4.5 : 1.
        const FILL_LEAST: f32 = 1.10;
        const RIM_LEAST: f32 = 1.25;
        const RING_ON_LIFTED_FILL_LEAST: f32 = 2.5;
        let solid = |colour: gpui_kit::Hsla| gpui_kit::Hsla { a: 1.0, ..colour };
        let mut misses = String::new();
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let ground = solid(pane(theme));
            let rest = solid(design::fill(&theme, Tone::Card));
            for (what, fill) in [("at rest", rest), ("pointed at", solid(design::hover(&theme, Tone::Card))), ("lit", solid(design::selected(&theme, Tone::Card)))] {
                let rim = solid(design::edge_on(&theme, fill));
                let ring = contrast(over(theme.focus, fill), fill);
                let name = if what == "lit" { theme.text } else { dim(theme) };
                let readings = [
                    ("the fill over the pane", contrast(fill, ground), FILL_LEAST),
                    ("the hairline over the pane", contrast(rim, ground), RIM_LEAST),
                    ("the ring on the cell", ring, if what == "at rest" { FOCUS_LEAST } else { RING_ON_LIFTED_FILL_LEAST }),
                    ("the ring on the pane round the cell", contrast(over(theme.focus, ground), ground), FOCUS_LEAST),
                    ("the name", contrast(over(name, fill), fill), 4.5),
                    ("the word of what an agent waits for", contrast(legible_on(theme.warn, fill, theme), fill), 4.5),
                ];
                for (reading, got, least) in readings {
                    if got < least {
                        misses.push_str(&format!("{:<18} {reading} on a cell {what} reads {got:.2}:1 (least {least})\n", scheme.name));
                    }
                }
            }
            // The key of the Terminal is drawn on a cell at rest in the faint ink of the theme: a mark, not a word.
            let got = contrast(over(theme.text_faint, rest), rest);
            if got < 3.0 {
                misses.push_str(&format!("{:<18} the key of the Terminal on a cell at rest reads {got:.2}:1 (least 3)\n", scheme.name));
            }
            // The chip is a card too: its words in the quiet ink, its caret a mark, its hairline the same 1.25 : 1; and the hint's words are on the pane itself.
            for (reading, got, least) in [
                ("the words of a chip", contrast(over(dim(theme), rest), rest), 4.5),
                ("the caret of a chip", contrast(over(theme.text_faint, rest), rest), 3.0),
                ("the words of the hint", contrast(over(dim(theme), ground), ground), 4.5),
                ("the line under the title", contrast(over(dim(theme), ground), ground), 4.5),
            ] {
                if got < least {
                    misses.push_str(&format!("{:<18} {reading} reads {got:.2}:1 (least {least})\n", scheme.name));
                }
            }
        }
        assert!(misses.is_empty(), "what is not seen or not read on the page (scheme, reading):\n{misses}");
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
