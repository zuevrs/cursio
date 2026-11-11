//! The start screen of an EMPTY Thread (`design29_new_tab_start_screen`; the owner's words of 2026-11-10: «я думал как в tern. вкладка а там плитки и выбираешь что»). It
//! took the place of the quiet row that `design28_new_tab_choice` hung under the field: in the room over the field one centred grid of tiles, a tile for each agent that
//! is here and a last one for the Terminal. A tile is the agent's mark, its name and ONE quiet line, `Ready` or the short reason it is not (`Sign in`), all of it what
//! the window's list of agents already knows (`AgentList`, from `Workspace::start_list_for`: the order is the catalogue's and does not follow the choice, so that a
//! tile never moves under the pointer when it is pressed). An agent that is not here has no tile (`Add an agent…` of the list is its way).
//!
//! The Thread's own agent is lit (the quiet fill of a chosen choice) and ringed (the ring of the keyboard, drawn while the field has the keyboard). A press on another
//! tile makes THIS empty Thread that agent in the same pane, as the row `Agent` of the model's menu does (the same `ChatEvent::PickAgent`; holding ⌥ opens a tab as it
//! always did) and puts the cursor in the field; a press on the lit one only puts the cursor in the field. With the field EMPTY the arrows move the ring over the tiles
//! and Return picks the ringed one; a letter that is typed (or pasted) starts the conversation with the ringed agent, so a person who moved the ring and typed has the
//! agent they pointed at. The first message goes to the ringed tile, which is the lit one until the ring is moved.
//!
//! How it is cut for the pane (`Form`, `form_of`): from `GRID_FROM` points a grid of tiles with their quiet line, in rows that are as even as they can be, five in a row at
//! most and two rows; from `TWO_FROM` two columns of smaller tiles (the name under the mark); under that, or in a pane under `TALL_FROM` points tall, or where the tiles
//! do not fit the room over the field, the quiet row of marks under the field (the lit one keeps its name); under `ROW_FROM` points nothing, and the agent is chosen in
//! the row over the field. The grid is laid over the room and takes none of it, so the field, the row over it and the corner creature stand where they stood.

use super::agent_list::{self, AgentList, AgentRow};
use super::narrow::AROUND;
use super::*;

/// What a script knows the screen by, and the beginning of the name of each tile (`chat-start-tile-codex`, `chat-start-tile-terminal`).
pub(crate) const START_GRID: &str = "chat-start-grid";
pub(crate) const TILE_PREFIX: &str = "chat-start-tile-";

/// The narrowest pane that has the grid of tiles with their quiet line.
pub(super) const GRID_FROM: f32 = 560.0;
/// The narrowest pane that has two columns of smaller tiles; under it the quiet row of marks.
pub(super) const TWO_FROM: f32 = 410.0;
/// The narrowest pane that has the screen at all: under it the row over the field is the agent's way, and nothing else is drawn.
pub(super) const ROW_FROM: f32 = 300.0;
/// The lowest pane that has a grid or two columns: under it the room over the field is too low for tiles, and the quiet row is what stands.
pub(super) const TALL_FROM: f32 = 460.0;

/// How many tiles stand in a row at most, and how many rows: more are not a choice at a glance, and a list that long is the model's menu's.
const MOST_PER_ROW: usize = 5;
const MOST_ROWS: usize = 2;
/// A tile of the grid: its mark, its name and its quiet line stand in a box of this size.
const TILE_W: f32 = 112.0;
const TILE_H: f32 = 96.0;
/// A smaller tile of the two columns: the mark and the name under it.
const SMALL_W: f32 = 96.0;
const SMALL_H: f32 = 52.0;
/// The mark of a tile of the grid and of a smaller one, and the mark of the quiet row (the one of the door in the row over the field).
const MARK: f32 = 32.0;
const SMALL_MARK: f32 = 24.0;
const ROW_MARK: f32 = 16.0;
/// The name of a tile and its quiet line, in points: the grid's own sizes (the name of a smaller tile and of the quiet row is `ROW`).
const NAME: f32 = 13.0;
const QUIET: f32 = 11.5;
/// What stands between two tiles, and how much room the grid keeps at the sides and over and under itself, in the room that it is laid in.
const TILE_GAP: f32 = S2;
const AIR_SIDE: f32 = S4;
const AIR_OVER: f32 = S3;
/// How dim a tile that lacks a sign-in is drawn (its tip says why): the mark and the words together.
const DIM: f32 = 0.6;
/// How far the mark of a tile of the quiet row stands from the edge, and how far its name stands from the mark: the numbers of the door in the row over the field.
const ROW_SIDE: f32 = S2;
const ROW_GAP: f32 = S1 + 2.0;

/// How the screen is drawn in a pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Form {
    /// Tiles of `TILE_W` by `TILE_H`, `per_row` in a row (the last row may hold fewer): the mark, the name and the quiet line.
    Grid { per_row: usize },
    /// Two columns of smaller tiles, the mark with the name under it.
    Two,
    /// The quiet row under the field: marks only, and the lit one keeps its name.
    Marks,
    /// Nothing: the pane has no room for it.
    Gone,
}

impl Form {
    /// The word a script is told (`start_describe`).
    fn word(self) -> &'static str {
        match self {
            Form::Grid { .. } => "grid",
            Form::Two => "two",
            Form::Marks => "marks",
            Form::Gone => "gone",
        }
    }

    /// How many tiles stand in a row, for the arrows: the quiet row is one line.
    fn per_row(self, tiles: usize) -> usize {
        match self {
            Form::Grid { per_row } => per_row.max(1),
            Form::Two => 2,
            Form::Marks | Form::Gone => tiles.max(1),
        }
    }
}

/// How tall `rows` rows of tiles `each` points tall are, with the gap between the rows.
fn rows_tall(rows: usize, each: f32) -> f32 {
    rows as f32 * each + rows.saturating_sub(1) as f32 * TILE_GAP
}

/// The form of the screen for `tiles` tiles in a pane `pane` points wide and `tall` points tall (the Thread's, as the last frame measured them), whose room over the
/// field is `room` points high. A measure that no frame has made yet is not a reason to leave the screen out: a Thread that is not measured is whole, as it is `Wide`
/// (`narrow::narrow_class`), and it takes its form from the second frame. The grid is cut by what it needs, never by what it would like: where its tiles do not stand
/// in two rows of five at most, or the room over the field is not as high as they are with the air round them, it is the quiet row that stands.
pub(super) fn form_of(pane: Option<f32>, tall: Option<f32>, room: Option<f32>, tiles: usize) -> Form {
    let (width, height, room) = (pane.unwrap_or(f32::MAX), tall.unwrap_or(f32::MAX), room.unwrap_or(f32::MAX));
    if tiles == 0 || width < ROW_FROM {
        return Form::Gone;
    }
    if width < TWO_FROM || height < TALL_FROM {
        return Form::Marks;
    }
    let fits = |rows: usize, each: f32| rows_tall(rows, each) + 2.0 * AIR_OVER <= room;
    if width >= GRID_FROM {
        // The Thread is `AROUND` narrower than its pane, and the grid keeps its air at both sides of it.
        let line = width - AROUND - 2.0 * AIR_SIDE;
        let most = (((line + TILE_GAP) / (TILE_W + TILE_GAP)).floor() as usize).clamp(1, MOST_PER_ROW);
        let rows = tiles.div_ceil(most);
        if rows <= MOST_ROWS && fits(rows, TILE_H) {
            // As even as they can be: seven are four and three, not five and two.
            return Form::Grid { per_row: tiles.div_ceil(rows) };
        }
    } else if fits(tiles.div_ceil(2), SMALL_H) {
        return Form::Two;
    }
    Form::Marks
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

/// One tile of the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Tile {
    /// What a press is told (`ChatEvent::PickAgent`): the id of the agent in the catalogue, `agent_list::TERMINAL` for the shell. The probe name ends in it.
    pub id: String,
    pub name: String,
    /// The Thread has this agent now: the first message goes to it.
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

/// The tiles of the screen for `list`: the agents that are here, in the order the list has them, then `Terminal` where the Thread can become a shell. None where no
/// agent is here: with nothing to choose from the screen is not drawn, and the row over the field and the list say what there is to do.
pub(super) fn tiles(list: &AgentList) -> Vec<Tile> {
    // An agent in use that no card of the catalogue is stands first in the list with no id (a program of the person's own): there is nothing to switch back to.
    let agents: Vec<Tile> = list.rows.iter().filter(|row| !row.id.is_empty()).map(Tile::of_agent).collect();
    if agents.is_empty() {
        return Vec::new();
    }
    agents.into_iter().chain(list.terminal.then(Tile::of_shell)).collect()
}

/// What the last frame drew of the screen, for the keys: the tiles in the order they stand in (their ids), which of them is lit and how many stand in a row. None
/// where nothing is drawn, so that no key of the field is taken for a screen that is not there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Shown {
    pub ids: Vec<String>,
    pub lit: Option<usize>,
    pub per_row: usize,
}

/// What the screen is in this frame and where it goes: over the field, in the room (the grid and two columns), or hung under it with the starters (the quiet row).
pub(super) enum Start {
    Over(AnyElement),
    Under(AnyElement),
}

impl ChatView {
    /// The form of the screen for `tiles` tiles, from what the last frame measured.
    fn start_form(&self, tiles: usize) -> Form {
        let (tall, room) = self.middle_room();
        form_of(self.thread_width().map(|width| width + AROUND), tall, room, tiles)
    }

    /// The tile that has the ring: the one that the arrows put it on, or else the lit one. None where no tile is lit and the arrows have not moved it.
    fn start_ring_at(&self, shown: &Shown) -> Option<usize> {
        self.placing.start_ring.as_ref().and_then(|id| shown.ids.iter().position(|each| each == id)).or(shown.lit)
    }

    /// What the screen is in this frame, and what it is for the keys (`Shown`). None where it is not drawn: `up` is false (the Thread has said something, a list of
    /// offers or a sheet is open, or the field is not in the middle), no source, no agent, or a pane with no room for it (`Form::Gone`).
    pub(super) fn start_screen(&self, up: bool, window: &Window, cx: &mut Context<Self>) -> Option<Start> {
        *self.placing.start_shown.borrow_mut() = None;
        if !up {
            return None;
        }
        let tiles = tiles(&self.start_tiles(cx)?);
        let form = self.start_form(tiles.len());
        if tiles.is_empty() || form == Form::Gone {
            return None;
        }
        let shown = Shown { ids: tiles.iter().map(|tile| tile.id.clone()).collect(), lit: tiles.iter().position(|tile| tile.lit), per_row: form.per_row(tiles.len()) };
        let ringed = self.start_ring_at(&shown).filter(|_| self.focus.is_focused(window));
        *self.placing.start_shown.borrow_mut() = Some(shown);
        let menu_open = self.pane_menu_open(cx);
        let element = |ix: usize, tile: &Tile, cx: &mut Context<Self>| self.tile_element(ix, tile, form, ringed == Some(ix), menu_open, cx);
        let screen = match form {
            Form::Marks => {
                let tiles: Vec<AnyElement> = tiles.iter().enumerate().map(|(ix, tile)| element(ix, tile, cx)).collect();
                return Some(Start::Under(named(div().w_full().flex().flex_wrap().items_center().gap(px(S1)).children(tiles), || START_GRID.to_string()).into_any_element()));
            }
            _ => {
                let per_row = form.per_row(tiles.len());
                let rows: Vec<AnyElement> = tiles
                    .chunks(per_row)
                    .enumerate()
                    .map(|(row, chunk)| {
                        let line: Vec<AnyElement> = chunk.iter().enumerate().map(|(column, tile)| element(row * per_row + column, tile, cx)).collect();
                        div().flex().justify_center().gap(px(TILE_GAP)).children(line).into_any_element()
                    })
                    .collect();
                named(div().flex().flex_col().items_center().gap(px(TILE_GAP)).children(rows), || START_GRID.to_string())
            }
        };
        // Laid over the room and centred in it: the grid takes none of its height, so the field and what is round it stand where they stood without it, and a pane
        // that is too low for it never moves the field to make room.
        Some(Start::Over(div().absolute().inset_0().flex().items_center().justify_center().child(screen).into_any_element()))
    }

    /// What a script reads of the screen (the line `start grid:` of the Thread's report): how it is cut for the pane (`grid`, `two`, `marks` or `gone`) and then the
    /// tiles in order, each by the end of its probe name, the lit one, the one that has the ring and a dim one said. None where none is offered: no source, no agent,
    /// a Thread that has said something.
    pub fn start_describe(&self, cx: &App) -> Option<String> {
        let tiles = tiles(&self.start_tiles(cx)?);
        if tiles.is_empty() {
            return None;
        }
        let form = self.start_form(tiles.len());
        let shown = Shown { ids: tiles.iter().map(|tile| tile.id.clone()).collect(), lit: tiles.iter().position(|tile| tile.lit), per_row: form.per_row(tiles.len()) };
        let ring = self.start_ring_at(&shown);
        let words: Vec<String> = tiles
            .iter()
            .enumerate()
            .map(|(ix, tile)| format!("{}{}{}{}", tile.id, if tile.lit { " lit" } else { "" }, if ring == Some(ix) { " ring" } else { "" }, if tile.dim { " dim" } else { "" }))
            .collect();
        Some(format!("{} | {}", form.word(), words.join(" | ")))
    }

    /// The keyboard is the screen's while it is drawn and the field has the keyboard and nothing is in it: what the last frame drew, or none.
    fn start_keys(&self, window: &Window, cx: &App) -> Option<Shown> {
        let free = self.focus.is_focused(window) && self.composer.read(cx).value().is_empty() && self.files.is_empty() && self.offering.is_none();
        free.then(|| self.placing.start_shown.borrow().clone()).flatten().filter(|shown| !shown.ids.is_empty())
    }

    /// An arrow, with the field empty: the ring moves over the tiles. Whether the key was the screen's; when it was not, it is the field's as ever.
    pub(super) fn start_step(&mut self, dir: Dir, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(shown) = self.start_keys(window, cx) else { return false };
        let last = shown.ids.len() - 1;
        let to = match self.start_ring_at(&shown) {
            Some(at) => step(at, shown.ids.len(), shown.per_row, dir),
            None if matches!(dir, Dir::Left | Dir::Up) => last,
            None => 0,
        };
        self.placing.start_ring = Some(shown.ids[to].clone());
        cx.notify();
        true
    }

    /// Return, with the field empty: the tile that has the ring is picked, as a press on it is. Whether the key was the screen's; on the lit tile, which is the choice
    /// that is made already, it is the field's (it sends nothing from an empty field), and so is it where no tile has the ring.
    pub(super) fn start_return(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(shown) = self.start_keys(window, cx) else { return false };
        let Some(at) = self.start_ring_at(&shown).filter(|at| Some(*at) != shown.lit) else { return false };
        self.placing.start_ring = None;
        cx.emit(ChatEvent::PickAgent { id: shown.ids[at].clone(), alt: false });
        true
    }

    /// The first letter of the field (or a paste into it): the conversation starts with the agent that has the ring, as a press on its tile and then the letter
    /// would. The shell is no agent that a letter goes to, so a ring on `Terminal` is let go and the letter stays where it was typed.
    pub(super) fn start_typed(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.placing.start_ring.take() else { return };
        let Some(shown) = self.placing.start_shown.borrow().clone() else { return };
        let lit = shown.lit.and_then(|at| shown.ids.get(at));
        if id != agent_list::TERMINAL && lit != Some(&id) && shown.ids.contains(&id) {
            cx.emit(ChatEvent::PickAgent { id, alt: false });
        }
        cx.notify();
    }

    /// A press on a tile: another agent is asked for as the row `Agent` of the list is (⌥ for a new tab); the one the Thread has is the choice that is made already, so
    /// the press puts the cursor in the field, which is where a person who chose goes on.
    fn start_pressed(&mut self, id: &str, lit: bool, alt: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.placing.start_ring = None;
        if lit && !alt {
            window.focus(&self.focus, cx);
            cx.notify();
            return;
        }
        cx.emit(ChatEvent::PickAgent { id: id.to_string(), alt });
    }

    /// One tile in the form of the screen: its mark and its words as the form says, the fill of a chosen choice for the lit one, the ring of the keyboard for the one that
    /// has it, the pointer's wash for the others. Each is a stop of the Tab key, as the door in the row over the field is, and says in its tip what it is not told
    /// by its words.
    fn tile_element(&self, ix: usize, tile: &Tile, form: Form, ringed: bool, menu_open: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let probe = format!("{TILE_PREFIX}{}", tile.id);
        let quiet = form == Form::Marks;
        let shows_name = !quiet || tile.lit;
        let ink = if tile.lit { theme.text } else { dim(theme) };
        let mark = |size: f32| {
            if tile.shell {
                let shell = crate::mark::head_tile(None, None);
                widgets::disc(size, shell.tint, shell.face, None, theme)
            } else {
                widgets::disc(size, crate::mark::auto_rgb(&tile.name), agent_list::face_of(&tile.name), None, theme)
            }
        };
        let (me, id, lit, handle) = (cx.entity().downgrade(), tile.id.clone(), tile.lit, self.stop_handle(&probe, cx));
        // A tile of the grid is a card on the tone of the field's own, with the one hairline edge that every surface of the ladder has (a tile at rest is still a tile on a
        // pane that is nearly its own colour); the lit one has the quiet fill of a chosen choice. The tile of the quiet row is bare and has the wash of what is pointed at.
        let lit_fill = design::selected(&theme, Tone::Panel);
        let (over, down) = if quiet { (design::wash(&theme), design::press(&theme)) } else { (design::hover(&theme, Tone::Panel), design::pressed(&theme, Tone::Panel)) };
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
            Form::Two => body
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
            // The quiet row, as `design28_new_tab_choice` drew it: marks only, and the name of the lit one beside its mark. A name that is longer than the line is cut
            // with an ellipsis, as the door's is: a tile is never wider than the pane.
            Form::Marks | Form::Gone => body
                .h(px(crate::controls::HIT))
                .max_w_full()
                .px(px(ROW_SIDE))
                .items_center()
                .gap(px(ROW_GAP))
                .rounded(px(design::R_CONTROL))
                .text_size(px(ROW))
                .child(mark(ROW_MARK))
                .when(shows_name, |this| this.child(name(ROW, ink))),
        };
        let element = body
            .when(tile.dim, |this| this.opacity(DIM))
            .when(!quiet, |this| this.tone(&theme, Tone::Panel).edge(&theme, Tone::Panel))
            .when(tile.lit, |this| this.bg(lit_fill).cursor_default())
            .when(!tile.lit, |this| this.cursor_pointer().hover(move |style| style.bg(over)).active(move |style| style.bg(down)))
            .when(ringed, |this| this.shadow(design::focus_ring(&theme)))
            .on_click(move |event, window, cx| {
                let alt = event.modifiers().alt;
                me.update(cx, |view, cx| view.start_pressed(&id, lit, alt, window, cx)).ok();
            });
        // A tip that was on its way when a menu of the pane opened is not taken back by GPUI, so the tip is not on the tile in the frames while one is open.
        let element = crate::controls::key_stop(element, &handle, probe.clone(), &theme)
            .when(!menu_open && !rows.is_empty(), |this| this.tooltip(widgets::tip_rows_of(rows, note, theme)));
        named(element, move || probe.clone()).into_any_element()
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

    /// The form for a pane as the window measures it: `thread` points wide Thread (the pane is `AROUND` wider), `tall` high, with the room over the field that a pane of
    /// that height leaves (the block of the field is about 80 points, and the room is as high over it as under it).
    fn form(pane: f32, tall: f32, tiles: usize) -> Form {
        form_of(Some(pane), Some(tall), Some((tall - 80.0) / 2.0), tiles)
    }

    #[test]
    fn the_screen_has_a_form_for_each_width_of_the_pane() {
        // 1024, 560 and 410 are the widths of the pictures; 559.9, 409.9 and 299.9 are the last points of the narrower form.
        for (pane, want) in [
            (1024.0, Form::Grid { per_row: 4 }),
            (560.0, Form::Grid { per_row: 4 }),
            (559.9, Form::Two),
            (410.0, Form::Two),
            (409.9, Form::Marks),
            (300.0, Form::Marks),
            (299.9, Form::Gone),
            (140.0, Form::Gone),
        ] {
            assert_eq!(form(pane, 760.0, 7), want, "seven tiles in a pane of {pane} points, 760 tall");
        }
    }

    #[test]
    fn a_pane_that_no_frame_has_measured_is_whole() {
        assert_eq!(form_of(None, None, None, 7), Form::Grid { per_row: 4 }, "the first frame is drawn as it always was, and takes its form from the second");
        assert_eq!(form_of(None, None, None, 0), Form::Gone, "and with no tile there is nothing to draw");
    }

    #[test]
    fn the_tiles_stand_in_rows_that_are_as_even_as_they_can_be_five_in_a_row_and_two_rows_at_most() {
        for (tiles, per_row) in [(1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 3), (7, 4), (8, 4), (9, 5), (10, 5)] {
            assert_eq!(form(1024.0, 760.0, tiles), Form::Grid { per_row }, "{tiles} tiles at 1024 points");
        }
        assert_eq!(form(1024.0, 760.0, 11), Form::Marks, "eleven would be three rows: that many is the quiet row's, and the list's");
        // At 560 points four fit in a row (a Thread of 534, the air at both sides, and a tile and its gap are 120).
        assert_eq!(form(560.0, 760.0, 8), Form::Grid { per_row: 4 });
        assert_eq!(form(560.0, 760.0, 9), Form::Marks, "nine are three rows of four there");
    }

    #[test]
    fn a_pane_that_is_too_low_for_the_tiles_has_the_quiet_row_and_the_grid_waits_for_the_room_over_the_field() {
        assert_eq!(form(1024.0, 460.0, 4), Form::Grid { per_row: 4 }, "460 points is the lowest pane that has a grid");
        assert_eq!(form(1024.0, 459.9, 4), Form::Marks, "and under it the quiet row stands, however wide the pane is");
        // Two rows are 200 points and their air 24; the room over the field must be that high, and a pane with a room of 223 is not.
        assert_eq!(form_of(Some(1024.0), Some(700.0), Some(224.0), 7), Form::Grid { per_row: 4 });
        assert_eq!(form_of(Some(1024.0), Some(700.0), Some(223.9), 7), Form::Marks);
        assert_eq!(form_of(Some(1024.0), Some(520.0), Some(120.0), 4), Form::Grid { per_row: 4 }, "one row needs 96 and the air, 120 for the room over the field");
        assert_eq!(form_of(Some(1024.0), Some(520.0), Some(119.9), 4), Form::Marks);
        // Two columns of 52 points: seven tiles are four rows, 232 with the gaps between them and 256 with the air.
        assert_eq!(form_of(Some(500.0), Some(700.0), Some(256.0), 7), Form::Two);
        assert_eq!(form_of(Some(500.0), Some(700.0), Some(255.9), 7), Form::Marks);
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
            "the lit one is the Thread's agent, the one that waits for a sign-in is dim and never left out, and the shell is the last"
        );
    }

    #[test]
    fn the_quiet_line_is_ready_or_the_word_the_list_says_and_the_shells_is_its_key() {
        let list = list(vec![row("claude-code", "Claude Code", "", true), row("opencode", "OpenCode", "Sign in", false), row("gemini", "Gemini CLI", "Failed", false)], true);
        let says: Vec<String> = tiles(&list).into_iter().map(|tile| tile.status).collect();
        assert_eq!(says[..3].iter().map(String::as_str).collect::<Vec<_>>(), ["Ready", "Sign in", "Failed"], "what the list of agents knows, never a word of the screen's own");
        assert_eq!(says[3], agent_list::terminal_keys().unwrap_or("Plain shell"), "the shell says the key that does the same");
    }

    #[test]
    fn a_list_with_no_agent_in_it_has_no_screen_and_one_that_cannot_be_a_shell_has_no_terminal() {
        assert!(tiles(&list(Vec::new(), true)).is_empty(), "the Terminal alone is no choice: the row over the field and the list say what there is to do");
        let tiles = tiles(&list(vec![row("codex", "Codex", "", true)], false));
        assert_eq!(tiles.len(), 1, "a Thread that has said something is no screen to choose in, and its list has no Terminal");
        assert!(tiles.iter().all(|tile| !tile.shell));
    }

    #[test]
    fn an_agent_that_is_in_use_and_in_no_card_of_the_catalogue_is_not_a_tile() {
        // The list puts such an agent first with no id, because it is a program of the person's own: there is nothing to switch back to by an id.
        let mut own = row("", "my-agent", "", true);
        own.command.clear();
        let tiles = tiles(&list(vec![own, row("codex", "Codex", "", false)], true));
        assert_eq!(tiles.iter().map(|tile| tile.id.as_str()).collect::<Vec<_>>(), ["codex", "terminal"]);
        assert!(tiles.iter().all(|tile| !tile.lit), "no tile is lit then: the Thread's agent is not one of them");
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
}
