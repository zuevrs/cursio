//! A pane that nobody has looked at for a while lets its old history go, and has it back before anyone looks again.
//!
//! The standalone server keeps a terminal of its own for every pane, and every row of its scrollback is a `Vec<Cell>` with one 24-byte
//! cell for each column: ten thousand lines at 110 columns are about 27 MB for ONE pane, thirty panes 900 MB, held for as long as the
//! server lives (`.par/ref/research8_speed/report.md`, cost 4). A window lets most of its own history go after five seconds in the
//! background (`Terminal::lighten`) and asks the server for it when the tab is shown, so the server is where it is kept.
//!
//! For a pane that is due (`PaneInner::left_alone` and `PaneInner::lightable`) every history row but the newest `KEEP` is packed into a
//! `Cold` and taken out of the grid. The pack is lossless: text, runs of one style, and the extra data of the cells that have any (a link,
//! a prompt mark, a combining mark, an underline colour), so the cells that come back are equal to the ones that went, and what a window is
//! sent when it attaches is the same bytes as for a pane that was never lightened. It lives in the server's memory and is not written
//! anywhere: a file would be one more thing of the owner's to keep right, and what it saves is already small.
//!
//! The pane is brought back (`PaneInner::wake`) before anything reads more of its history than is held or changes its shape: the attach,
//! a resize, a `Read` of more rows than are held, a scrollback save, and the first byte its program prints. That last one is why the
//! lines that scroll out of a pane that is written to are kept as they are today: nothing is ever parsed into a lightened terminal, so
//! the grid that takes the new lines is the whole one. A pane that was brought back is lightened again only after another whole grace
//! of being left alone (`Light::used` and `PaneInner::printed`), so one that is read now and then does not pay for it each time.
//!
//! What is not lightened: a pane that a window is attached to (the window may show it, and the wire cannot say that a window does not),
//! a pane on the alternate screen (its history is on the grid that is switched out and can only be reached by switching, which clears
//! the screen of the program), a pane that speaks the Tern Surface Protocol, and a pane with too few rows to be worth the work.

use super::*;
use alacritty_terminal::grid::Grid;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::{Cell, CellExtra, Flags};
use alacritty_terminal::vte::ansi::Color;
use std::sync::OnceLock;

/// How long a pane must be left alone before its old history is let go: no window attached to it or leaving it, nothing brought it
/// back, and nothing printed. A test does not wait that long (`light_after`).
pub(super) const LIGHT_AFTER: Duration = Duration::from_secs(10 * 60);

/// How often the server looks at its panes for one that is due.
pub(super) const LOOK_EVERY: Duration = Duration::from_secs(5);

/// How many of the newest history rows a lightened pane keeps. The window keeps as many (`terminal::LIGHT_LINES`), and a `Read` of a few
/// dozen lines, which is what a person or an agent asks of a pane that is not shown, is answered without bringing the pane back.
pub(super) const KEEP: usize = 400;

/// How many rows must be there to let go of, at least. Fewer are not worth packing and bringing back.
pub(super) const WORTH: usize = 500;

/// The grace period: `LIGHT_AFTER`, or what the environment says for a test that cannot wait for it (read once, as the window's
/// `light_after` is).
pub(super) fn light_after() -> Duration {
    static AFTER: OnceLock<Duration> = OnceLock::new();
    *AFTER.get_or_init(|| {
        std::env::var("CURSIO_SERVER_LIGHT_AFTER_MS")
            .ok()
            .and_then(|ms| ms.trim().parse().ok())
            .map_or(LIGHT_AFTER, Duration::from_millis)
    })
}

/// What the server lets go of in a pane, and when the pane was last wanted.
pub(super) struct Light {
    /// The oldest rows of the history while they are let go.
    pub(super) cold: Option<Cold>,
    /// When a window last attached to the pane or left it, or the pane was last brought back.
    pub(super) used: Instant,
}

impl Light {
    pub(super) fn new() -> Light {
        Light { cold: None, used: Instant::now() }
    }
}

impl PaneInner {
    /// Whether the pane is lightened now.
    #[cfg(test)]
    pub(super) fn is_light(&self) -> bool {
        self.light.cold.is_some()
    }

    /// Whether nothing has asked for the pane for `after`: no window is attached, none attached or left, it was not brought back,
    /// and its program printed nothing.
    pub(super) fn left_alone(&self, now: Instant, after: Duration) -> bool {
        self.subscribers.is_empty()
            && now.saturating_duration_since(self.light.used) >= after
            && now.saturating_duration_since(self.printed) >= after
    }

    /// Whether there is something to let go of that can be given back exactly.
    pub(super) fn lightable(&self) -> bool {
        self.light.cold.is_none()
            && self.tsp.is_none()
            && self.term.history_size() >= KEEP + WORTH
            && self.term.grid().display_offset() == 0
            && !self.term.mode().contains(TermMode::ALT_SCREEN)
    }

    /// Lets go of the old history if the pane is due, and says how many rows it let go of.
    pub(super) fn lighten_if_due(&mut self, now: Instant, after: Duration) -> usize {
        if self.left_alone(now, after) && self.lightable() { self.lighten() } else { 0 }
    }

    /// Packs every history row but the newest `KEEP` and takes them out of the grid. Only for a pane that is `lightable`.
    pub(super) fn lighten(&mut self) -> usize {
        let rows = self.term.history_size().saturating_sub(KEEP);
        let cold = Cold::pack(self.term.grid(), rows);
        let grid = self.term.grid_mut();
        // Dropping the oldest rows is what `update_history` does when the limit is lower than what is held; the limit is then put back
        // to what the pane has, and no row is made. The rows are freed at once and not kept for the next lines (`truncate`).
        grid.update_history(KEEP);
        grid.update_history(self.scrollback);
        grid.truncate();
        self.light.cold = Some(cold);
        rows
    }

    /// Brings the rows back that were let go of, as they were. Nothing to do for a pane that was not lightened, which is nearly
    /// every call.
    pub(super) fn wake(&mut self) {
        let Some(cold) = self.light.cold.take() else {
            return;
        };
        let grid = self.term.grid_mut();
        // The limit is raised by the rows to come back, and `initialize_all` adds that many blank rows at the old end; the packed rows are
        // written into them, and the limit is put back to what the pane has.
        grid.update_history(grid.history_size() + cold.rows);
        grid.initialize_all();
        cold.unpack(grid);
        grid.update_history(self.scrollback);
        grid.truncate();
        self.light.used = Instant::now();
    }

    /// Brings the rows back if a `Read` of `lines` rows needs more than are held: what it reads is the last `lines` rows, and these
    /// are the same rows for a lightened pane as for a whole one while the newest `KEEP` have them.
    pub(super) fn wake_for_read(&mut self, lines: usize) {
        if lines > self.term.history_size() {
            self.wake();
        }
    }

    /// Takes a window off the pane's list, and notes that a window had the pane until now.
    pub(super) fn unsubscribe(&mut self, client: u64) {
        let held = self.subscribers.len();
        self.subscribers.retain(|other| other.id != client);
        if self.subscribers.len() != held {
            self.light.used = Instant::now();
        }
    }

    /// Notes that a window has the pane now.
    pub(super) fn used_now(&mut self) {
        self.light.used = Instant::now();
    }

    /// Parses what the program printed into the pane's terminal, after bringing back what was let go of: the rows that scroll out of the
    /// screen join the history that has all the rest.
    pub(super) fn parse_output(&mut self, bytes: &[u8]) {
        self.wake();
        osc::advance(&mut self.parser, &mut self.term, &mut self.taps, Some(&self.events), bytes);
    }
}

impl Server {
    /// One look at every pane, to lighten the ones that are due; the memory that was let go of is handed back to the system once, after
    /// the last of them. Says how many panes it lightened.
    pub(super) fn lighten_idle_panes(&self, now: Instant, after: Duration) -> usize {
        let panes: Vec<Arc<Pane>> = lock(&self.panes).values().cloned().collect();
        let mut lightened = 0;
        for pane in panes {
            if lock(&pane.inner).lighten_if_due(now, after) > 0 {
                lightened += 1;
            }
        }
        if lightened > 0 {
            crate::memory::give_back();
        }
        lightened
    }
}

/// How a cell looks, apart from what it says.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Style {
    fg: Color,
    bg: Color,
    flags: Flags,
}

impl Style {
    fn of(cell: &Cell) -> Style {
        Style { fg: cell.fg, bg: cell.bg, flags: cell.flags }
    }

    fn is(&self, cell: &Cell) -> bool {
        self.fg == cell.fg && self.bg == cell.bg && self.flags == cell.flags
    }

    /// What tells this style from every other, for the table of the styles a pack has met (`Color` has no hash of its own).
    fn key(&self) -> (u64, u64, u16) {
        (color_key(self.fg), color_key(self.bg), self.flags.bits())
    }
}

fn color_key(color: Color) -> u64 {
    match color {
        Color::Named(named) => named as u64,
        Color::Spec(rgb) => (1_u64 << 32) | u64::from(rgb.r) << 16 | u64::from(rgb.g) << 8 | u64::from(rgb.b),
        Color::Indexed(index) => (2_u64 << 32) | u64::from(index),
    }
}

/// The oldest rows of a pane's history, packed. Rows are in order, the oldest first; each is written as how many cells it has up to the
/// last one that is not a default blank, then its runs of one style (which style, how many cells), then which of its cells have extra
/// data. The characters of all the cells are one string, and the extra data of the cells that have any is one list, both in the order
/// the rows and cells come. A cell after the last that is not a default blank is a default blank when the row is unpacked.
pub(super) struct Cold {
    columns: usize,
    rows: usize,
    /// Numbers, seven bits to a byte (`put`).
    meta: Vec<u8>,
    text: String,
    styles: Vec<Style>,
    extras: Vec<Arc<CellExtra>>,
}

impl Cold {
    /// Packs the oldest `count` rows of the history of `grid`.
    pub(super) fn pack(grid: &Grid<Cell>, count: usize) -> Cold {
        let columns = grid.columns();
        let history = grid.history_size();
        let blank = Cell::default();
        let mut cold = Cold { columns, rows: count, meta: Vec::new(), text: String::new(), styles: Vec::new(), extras: Vec::new() };
        let mut known: HashMap<(u64, u64, u16), usize> = HashMap::new();
        for at in 0..count {
            let row = &grid[Line(at as i32 - history as i32)];
            let cells = &row[Column(0)..Column(columns)];
            let used = cells.iter().rposition(|cell| *cell != blank).map_or(0, |last| last + 1);
            put(&mut cold.meta, used);
            let mut from = 0;
            while from < used {
                let style = Style::of(&cells[from]);
                let to = from + cells[from..used].iter().take_while(|cell| style.is(cell)).count();
                let next = cold.styles.len();
                let id = *known.entry(style.key()).or_insert(next);
                if id == next {
                    cold.styles.push(style);
                }
                put(&mut cold.meta, id);
                put(&mut cold.meta, to - from);
                from = to;
            }
            cold.text.extend(cells[..used].iter().map(|cell| cell.c));
            put(&mut cold.meta, cells[..used].iter().filter(|cell| cell.extra.is_some()).count());
            for (column, cell) in cells[..used].iter().enumerate() {
                if let Some(extra) = &cell.extra {
                    put(&mut cold.meta, column);
                    cold.extras.push(extra.clone());
                }
            }
        }
        cold.meta.shrink_to_fit();
        cold.text.shrink_to_fit();
        cold.styles.shrink_to_fit();
        cold.extras.shrink_to_fit();
        cold
    }

    /// Writes the rows into the oldest `rows` rows of the history of `grid`, which are blank. The oldest of them is the first.
    pub(super) fn unpack(self, grid: &mut Grid<Cell>) {
        let history = grid.history_size();
        // The width of the grid is the width the rows were packed at: a resize brings the pane back first. A cell past the width is
        // dropped and not written, so that numbers that do not fit never panic.
        let columns = self.columns.min(grid.columns());
        let mut numbers = Numbers { bytes: &self.meta, at: 0 };
        let mut characters = self.text.chars();
        let mut extras = self.extras.into_iter();
        for at in 0..self.rows {
            let row = &mut grid[Line(at as i32 - history as i32)];
            let used = numbers.get();
            let mut column = 0;
            while column < used {
                let style = self.styles.get(numbers.get()).copied().unwrap_or(Style::of(&Cell::default()));
                let run = numbers.get();
                if run == 0 {
                    // Only a damaged pack has a run with no cell in it, and then the rest of the row cannot be read.
                    break;
                }
                for _ in 0..run {
                    let character = characters.next().unwrap_or(' ');
                    if column < columns {
                        let cell = &mut row[Column(column)];
                        cell.c = character;
                        cell.fg = style.fg;
                        cell.bg = style.bg;
                        cell.flags = style.flags;
                    }
                    column += 1;
                }
            }
            for _ in 0..numbers.get().min(columns) {
                let column = numbers.get();
                if let (Some(extra), true) = (extras.next(), column < columns) {
                    row[Column(column)].extra = Some(extra);
                }
            }
        }
    }

    /// What the pack takes of memory, about: its numbers, characters, styles and the pointers to the extra data.
    #[cfg(test)]
    pub(super) fn bytes(&self) -> usize {
        self.meta.len() + self.text.len() + self.styles.len() * size_of::<Style>() + self.extras.len() * size_of::<usize>()
    }

    /// How many rows are packed.
    #[cfg(test)]
    pub(super) fn rows(&self) -> usize {
        self.rows
    }
}

/// Writes `number` in seven bits to a byte, the last byte of it without the high bit.
fn put(out: &mut Vec<u8>, mut number: usize) {
    while number >= 0x80 {
        out.push((number & 0x7f) as u8 | 0x80);
        number >>= 7;
    }
    out.push(number as u8);
}

/// Reads what `put` wrote. At the end of the bytes it reads zeros, so a pack that is damaged unpacks as blank cells and never panics.
struct Numbers<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Numbers<'_> {
    fn get(&mut self) -> usize {
        let mut number = 0;
        let mut shift = 0;
        while let Some(&byte) = self.bytes.get(self.at) {
            self.at += 1;
            number |= usize::from(byte & 0x7f) << shift;
            shift += 7;
            if byte & 0x80 == 0 || shift >= 56 {
                break;
            }
        }
        number
    }
}
