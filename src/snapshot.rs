//! A terminal's screen, written out as the escape sequences that draw it
//! again.
//!
//! This is what lets a window that was closed come back to find its panes as
//! they were: the server keeps a terminal of its own for every pane, and when a
//! window attaches, the server sends this. Fed to a fresh terminal it
//! reproduces the scrollback, the screen, the cursor and the modes that
//! matter (alternate screen, mouse, bracketed paste, application keys).

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::{Dimensions, Grid};
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::{Cell, Flags, Hyperlink};
use alacritty_terminal::term::{Term, TermMode};
use alacritty_terminal::vte::ansi::{
    Color, CursorShape, CursorStyle, NamedColor, Processor, Rgb, StdSyncHandler,
};

use crate::menu::PICKED;

/// The default look of a cell: nothing to say.
const PLAIN_FG: Color = Color::Named(NamedColor::Foreground);
const PLAIN_BG: Color = Color::Named(NamedColor::Background);

#[derive(Clone, PartialEq)]
struct Style {
    fg: Color,
    bg: Color,
    flags: Flags,
    underline: Option<Color>,
}

impl Style {
    const PLAIN: Style = Style {
        fg: PLAIN_FG,
        bg: PLAIN_BG,
        flags: Flags::empty(),
        underline: None,
    };

    fn of(cell: &Cell) -> Style {
        Style {
            fg: cell.fg,
            bg: cell.bg,
            flags: cell.flags
                & (Flags::INVERSE
                    | Flags::BOLD
                    | Flags::ITALIC
                    | Flags::DIM
                    | Flags::HIDDEN
                    | Flags::STRIKEOUT
                    | Flags::ALL_UNDERLINES),
            underline: cell.underline_color(),
        }
    }
}

struct Painter {
    out: Vec<u8>,
    style: Style,
    link: Option<Hyperlink>,
}

impl Painter {
    fn new() -> Painter {
        Painter {
            out: Vec::new(),
            style: Style::PLAIN,
            link: None,
        }
    }

    fn raw(&mut self, bytes: &[u8]) {
        self.out.extend_from_slice(bytes);
    }

    fn text(&mut self, text: &str) {
        self.out.extend_from_slice(text.as_bytes());
    }

    /// Makes the pen look like `cell` does.
    fn dress(&mut self, cell: &Cell) {
        let wanted = Style::of(cell);
        if wanted != self.style {
            self.sgr(&wanted);
        }
        let link = cell.hyperlink();
        if link != self.link {
            self.close_link();
            if let Some(link) = &link {
                self.text(&format!("\x1b]8;id={};{}\x1b\\", link.id(), link.uri()));
            }
            self.link = link;
        }
    }

    fn sgr(&mut self, style: &Style) {
        let mut params = String::from("0");
        let flags = style.flags;
        for (flag, code) in [
            (Flags::BOLD, "1"),
            (Flags::DIM, "2"),
            (Flags::ITALIC, "3"),
            (Flags::UNDERLINE, "4"),
            (Flags::DOUBLE_UNDERLINE, "4:2"),
            (Flags::UNDERCURL, "4:3"),
            (Flags::DOTTED_UNDERLINE, "4:4"),
            (Flags::DASHED_UNDERLINE, "4:5"),
            (Flags::INVERSE, "7"),
            (Flags::HIDDEN, "8"),
            (Flags::STRIKEOUT, "9"),
        ] {
            if flags.contains(flag) {
                params.push(';');
                params.push_str(code);
            }
        }
        color_params(&mut params, style.fg, true);
        color_params(&mut params, style.bg, false);
        match style.underline {
            Some(Color::Spec(Rgb { r, g, b })) => params.push_str(&format!(";58:2::{r}:{g}:{b}")),
            Some(Color::Indexed(index)) => params.push_str(&format!(";58:5:{index}")),
            Some(Color::Named(name)) => {
                let index = name as usize;
                if index < 16 {
                    params.push_str(&format!(";58:5:{index}"));
                }
            }
            None => {}
        }
        self.text(&format!("\x1b[{params}m"));
        self.style = style.clone();
    }

    fn close_link(&mut self) {
        if self.link.take().is_some() {
            self.raw(b"\x1b]8;;\x1b\\");
        }
    }

    /// Back to plain, so that nothing leaks into what is written next.
    fn plain(&mut self) {
        self.close_link();
        if self.style != Style::PLAIN {
            self.raw(b"\x1b[0m");
            self.style = Style::PLAIN;
        }
    }

    fn character(&mut self, cell: &Cell) {
        let c = match cell.c {
            '\t' | '\0' => ' ',
            c => c,
        };
        let mut utf8 = [0_u8; 4];
        self.raw(c.encode_utf8(&mut utf8).as_bytes());
        if let Some(extra) = cell.zerowidth() {
            for c in extra {
                self.raw(c.encode_utf8(&mut utf8).as_bytes());
            }
        }
    }
}

fn color_params(params: &mut String, color: Color, foreground: bool) {
    let (base, bright, extended) = if foreground { (30, 90, 38) } else { (40, 100, 48) };
    match color {
        Color::Named(name) => {
            let index = name as usize;
            match index {
                0..=7 => params.push_str(&format!(";{}", base + index)),
                8..=15 => params.push_str(&format!(";{}", bright + index - 8)),
                // The dimmed variants stand for the plain ones.
                259..=266 => {
                    let plain = index - 259;
                    params.push_str(&format!(";{}", base + plain));
                }
                _ => {}
            }
        }
        Color::Indexed(index) => params.push_str(&format!(";{extended};5;{index}")),
        Color::Spec(Rgb { r, g, b }) => params.push_str(&format!(";{extended};2;{r};{g};{b}")),
    }
}

/// Nothing to draw: a plain blank.
fn is_blank(cell: &Cell) -> bool {
    matches!(cell.c, ' ' | '\t' | '\0')
        && cell.bg == PLAIN_BG
        && !cell
            .flags
            .intersects(Flags::INVERSE | Flags::ALL_UNDERLINES | Flags::STRIKEOUT)
        && cell.zerowidth().is_none()
        && cell.hyperlink().is_none()
}

/// Draws one row, without what is blank at its end unless the line goes on in the row below. Whether it does.
fn paint_row(painter: &mut Painter, row: &alacritty_terminal::grid::Row<Cell>, columns: usize) -> bool {
    let wrapped = row[Column(columns - 1)].flags.contains(Flags::WRAPLINE);
    let mut end = columns;
    if !wrapped {
        while end > 0 && is_blank(&row[Column(end - 1)]) {
            end -= 1;
        }
    }
    for column in 0..end {
        let cell = &row[Column(column)];
        if cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
            continue;
        }
        painter.dress(cell);
        painter.character(cell);
    }
    wrapped
}

/// Whether the drawing of the row at `line`, which `wrapped`, goes on in the row below with no line end between: the line wrapped there, and the row below has
/// something to draw. A row below that has nothing (the line went on with a space, or what it held was erased) is drawn as nothing, and a drawing that left no line end
/// for it would put every row under it one row too high.
fn goes_on(grid: &Grid<Cell>, line: i32, wrapped: bool) -> bool {
    let below = &grid[Line(line + 1)];
    let columns = grid.columns();
    wrapped && (below[Column(columns - 1)].flags.contains(Flags::WRAPLINE) || (0..columns).any(|column| !is_blank(&below[Column(column)])))
}

/// The last `lines` rows of the history and the screen, drawn as text that draws them again with their colours and
/// styles (a line ends in `\r\n`, and what wrapped is one line), and how many rows that is: what a pane's scrollback is
/// kept as on disk (see `scrollsave`). The rows under the last thing printed are left out. Nothing for a program that is
/// on the alternate screen (its screen is not a history, and what came before it is not on this grid), or when there is
/// nothing to keep.
pub fn scrollback<T: EventListener>(term: &Term<T>, lines: usize) -> Option<(Vec<u8>, usize)> {
    if lines == 0 || term.mode().contains(TermMode::ALT_SCREEN) {
        return None;
    }
    let grid = term.grid();
    let columns = grid.columns();
    let top = -(grid.history_size() as i32);
    let mut last = grid.screen_lines() as i32 - 1;
    while last > top && (0..columns).all(|column| is_blank(&grid[Line(last)][Column(column)])) {
        last -= 1;
    }
    let first = top.max(last - lines as i32 + 1);
    let mut painter = Painter::new();
    for line in first..=last {
        let wrapped = paint_row(&mut painter, &grid[Line(line)], columns);
        if line < last && !goes_on(grid, line, wrapped) {
            painter.plain();
            painter.raw(b"\r\n");
        }
    }
    painter.plain();
    Some((painter.out, (last - first + 1) as usize))
}

/// Puts the cursor where it is. A program that has just filled a row leaves it on the row's last cell, and the next letter goes to the row
/// below: the letter of that cell is written once more, which is what leaves a cursor so, and leaves the cell as it was.
fn put_cursor(painter: &mut Painter, grid: &Grid<Cell>) {
    let point = grid.cursor.point;
    let mut column = point.column.0;
    // A cursor that waits is on the last column, and a wide letter that fills the row has its second half there: the letter is what is written.
    let waits = grid.cursor.input_needs_wrap && column + 1 == grid.columns();
    if waits && column > 0 && grid[point.line][point.column].flags.contains(Flags::WIDE_CHAR_SPACER) {
        column -= 1;
    }
    painter.text(&format!("\x1b[{};{}H", point.line.0 + 1, column + 1));
    if waits {
        let cell = &grid[point.line][Column(column)];
        painter.dress(cell);
        painter.character(cell);
    }
}

/// Draws the active grid: with its scrollback if asked, then the screen, then
/// puts the cursor where it is.
fn paint<T: EventListener>(term: &Term<T>, with_history: bool) -> Vec<u8> {
    let grid = term.grid();
    let columns = grid.columns();
    let rows = grid.screen_lines() as i32;
    let first = if with_history {
        -(grid.history_size() as i32)
    } else {
        0
    };

    let mut painter = Painter::new();
    // Plain and with no link open: what a pen that came before was left with (the primary screen's, on the way to the alternate one) is not what these rows are drawn with.
    painter.raw(b"\x1b[0m\x1b]8;;\x1b\\\x1b[H");
    for line in first..rows {
        let wrapped = paint_row(&mut painter, &grid[Line(line)], columns);
        if line < rows - 1 && !goes_on(grid, line, wrapped) {
            painter.plain();
            painter.raw(b"\r\n");
        }
    }
    painter.plain();

    // A program that saved the cursor expects to find it again, where it was and drawn as it was: also when the cursor stands there still.
    if !term.mode().contains(TermMode::ALT_SCREEN) {
        let saved = &grid.saved_cursor;
        painter.dress(&saved.template);
        painter.text(&format!("\x1b[{};{}H\x1b7", saved.point.line.0 + 1, saved.point.column.0 + 1));
    }
    put_cursor(&mut painter, grid);
    // What is printed next is drawn the way the program last chose, and is a link if the program opened one and has not closed it.
    let template = grid.cursor.template.clone();
    painter.dress(&template);
    painter.out
}

fn modes(term_mode: TermMode, style: CursorStyle) -> Vec<u8> {
    let mut out = String::new();
    let mut private = |on: bool, number: u16| {
        out.push_str(&format!("\x1b[?{number}{}", if on { 'h' } else { 'l' }));
    };
    // Defaults are on: only a program that turned them off is worth a word.
    if !term_mode.contains(TermMode::SHOW_CURSOR) {
        private(false, 25);
    }
    if !term_mode.contains(TermMode::LINE_WRAP) {
        private(false, 7);
    }
    if !term_mode.contains(TermMode::ALTERNATE_SCROLL) {
        private(false, 1007);
    }
    for (flag, number) in [
        (TermMode::APP_CURSOR, 1),
        (TermMode::MOUSE_REPORT_CLICK, 1000),
        (TermMode::MOUSE_DRAG, 1002),
        (TermMode::MOUSE_MOTION, 1003),
        (TermMode::FOCUS_IN_OUT, 1004),
        (TermMode::UTF8_MOUSE, 1005),
        (TermMode::SGR_MOUSE, 1006),
        (TermMode::BRACKETED_PASTE, 2004),
    ] {
        if term_mode.contains(flag) {
            private(true, number);
        }
    }
    if term_mode.contains(TermMode::APP_KEYPAD) {
        out.push_str("\x1b=");
    }
    if term_mode.contains(TermMode::INSERT) {
        out.push_str("\x1b[4h");
    }
    if term_mode.contains(TermMode::LINE_FEED_NEW_LINE) {
        out.push_str("\x1b[20h");
    }
    // The kitty keyboard flags the program turned on, pushed once: the reset the snapshot begins with emptied the stack.
    let kitty = [
        (TermMode::DISAMBIGUATE_ESC_CODES, 1),
        (TermMode::REPORT_EVENT_TYPES, 2),
        (TermMode::REPORT_ALTERNATE_KEYS, 4),
        (TermMode::REPORT_ALL_KEYS_AS_ESC, 8),
        (TermMode::REPORT_ASSOCIATED_TEXT, 16),
    ]
    .into_iter()
    .filter(|(flag, _)| term_mode.contains(*flag))
    .fold(0, |bits, (_, bit)| bits | bit);
    if kitty != 0 {
        out.push_str(&format!("\x1b[>{kitty}u"));
    }
    if style != CursorStyle::default() {
        let code = match (style.shape, style.blinking) {
            (CursorShape::Underline, true) => 3,
            (CursorShape::Underline, false) => 4,
            (CursorShape::Beam, true) => 5,
            (CursorShape::Beam, false) => 6,
            (_, true) => 1,
            (_, false) => 2,
        };
        out.push_str(&format!("\x1b[{code} q"));
    }
    out.into_bytes()
}

/// One row of the screen as plain text, without the blanks that end it.
fn row_text<T: EventListener>(term: &Term<T>, line: i32) -> String {
    joined(&spots(term, line))
}

/// A column of a row: what is written in it, and the color behind.
struct Spot {
    text: String,
    background: Color,
}

/// The columns of a row, but for the second half of a wide character.
fn spots<T: EventListener>(term: &Term<T>, line: i32) -> Vec<Spot> {
    let grid = term.grid();
    let row = &grid[Line(line)];
    let mut spots = Vec::with_capacity(grid.columns());
    for column in 0..grid.columns() {
        let cell = &row[Column(column)];
        if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
            continue;
        }
        let mut text = String::from(cell.c);
        if let Some(extra) = cell.zerowidth() {
            text.extend(extra.iter());
        }
        // What is behind a cell drawn in reverse is the color of its letters.
        let background = if cell.flags.contains(Flags::INVERSE) { cell.fg } else { cell.bg };
        spots.push(Spot { text, background });
    }
    spots
}

fn joined(spots: &[Spot]) -> String {
    let mut text: String = spots.iter().map(|spot| spot.text.as_str()).collect();
    text.truncate(text.trim_end().len());
    text
}

/// How far from a gray a color is: the button on a row that is picked is drawn
/// in an accent color, and what is around it in grays.
fn vividness(color: Color) -> u8 {
    let Rgb { r, g, b } = match color {
        Color::Spec(rgb) => rgb,
        Color::Indexed(ix) => indexed(ix),
        // The sixteen of the terminal itself.
        Color::Named(name) if (name as usize) < 16 => indexed(name as u8),
        // What the default colors are is for the theme of the window to say.
        Color::Named(_) => return 0,
    };
    r.max(g).max(b) - r.min(g).min(b)
}

/// One of the 256 colors of xterm.
fn indexed(ix: u8) -> Rgb {
    const ANSI: [(u8, u8, u8); 16] = [
        (0, 0, 0),
        (205, 0, 0),
        (0, 205, 0),
        (205, 205, 0),
        (0, 0, 238),
        (205, 0, 205),
        (0, 205, 205),
        (229, 229, 229),
        (127, 127, 127),
        (255, 0, 0),
        (0, 255, 0),
        (255, 255, 0),
        (92, 92, 255),
        (255, 0, 255),
        (0, 255, 255),
        (255, 255, 255),
    ];
    match ix {
        0..=15 => {
            let (r, g, b) = ANSI[ix as usize];
            Rgb { r, g, b }
        }
        16..=231 => {
            let step = |n: u8| if n == 0 { 0 } else { 55 + 40 * n };
            let n = ix - 16;
            Rgb { r: step(n / 36), g: step(n / 6 % 6), b: step(n % 6) }
        }
        _ => {
            let gray = 8 + 10 * (ix - 232);
            Rgb { r: gray, g: gray, b: gray }
        }
    }
}

/// How much more of an accent color the picked button has than anything else
/// on its row, for it to be told by that.
const ACCENT: u8 = 40;

/// Which of the runs of a color on a row is the picked button, by how they are
/// painted: the one in a color that stands out from the row and from the others
/// (the grays of the buttons that are not picked, and of what is around them);
/// or else the one that is painted alone, when there are three or more and all
/// the others are painted alike. There are no words on a screen that say it.
/// A run is where it starts, where it ends, and its color; `base` is the row's.
fn picked_of(runs: &[(usize, usize, Color)], base: Color) -> Option<usize> {
    let vivid: Vec<u8> = runs.iter().map(|(_, _, color)| vividness(*color)).collect();
    let standing: Vec<usize> = (0..runs.len())
        .filter(|&at| {
            let others = vivid.iter().enumerate().filter(|(other, _)| *other != at).map(|(_, v)| *v).max();
            vivid[at] >= others.unwrap_or(0).max(vividness(base)).saturating_add(ACCENT)
        })
        .collect();
    if let [only] = standing[..] {
        return Some(only);
    }
    let mut groups: Vec<(Color, Vec<usize>)> = Vec::new();
    for (at, (_, _, color)) in runs.iter().enumerate() {
        match groups.iter_mut().find(|group| group.0 == *color) {
            Some(group) => group.1.push(at),
            None => groups.push((*color, vec![at])),
        }
    }
    match groups.as_slice() {
        [(_, one), (_, rest)] | [(_, rest), (_, one)] if runs.len() >= 3 && one.len() == 1 && rest.len() >= 2 => {
            Some(one[0])
        }
        _ => None,
    }
}

/// One row of the screen as text, with `menu::PICKED` around the button on it
/// that is picked (see `picked_of`), if there is one. A button is a run of a
/// color behind it that is not the color most of the row has.
fn row_marked<T: EventListener>(term: &Term<T>, line: i32) -> String {
    let spots = spots(term, line);
    // The colors of the row, and how many columns each has.
    let mut counts: Vec<(Color, usize)> = Vec::new();
    for spot in &spots {
        match counts.iter_mut().find(|count| count.0 == spot.background) {
            Some(count) => count.1 += 1,
            None => counts.push((spot.background, 1)),
        }
    }
    // A row of one color has nothing painted on it.
    if counts.len() < 2 {
        return joined(&spots);
    }
    let base = counts.iter().max_by_key(|count| count.1).map_or(PLAIN_BG, |count| count.0);
    // The runs of one other color, without the blanks at their ends.
    let mut runs: Vec<(usize, usize, Color)> = Vec::new();
    let mut at = 0;
    while at < spots.len() {
        let background = spots[at].background;
        let mut end = at;
        while end < spots.len() && spots[end].background == background {
            end += 1;
        }
        if background != base {
            let blank = |ix: usize| spots[ix].text.trim().is_empty();
            let (mut from, mut to) = (at, end);
            while from < to && blank(from) {
                from += 1;
            }
            while to > from && blank(to - 1) {
                to -= 1;
            }
            if from < to {
                runs.push((from, to, background));
            }
        }
        at = end;
    }
    let Some((from, to, _)) = picked_of(&runs, base).map(|at| runs[at]) else {
        return joined(&spots);
    };
    let mut out = String::new();
    for ix in 0..=spots.len() {
        if ix == to {
            out.push(PICKED.1);
        }
        if ix == from {
            out.push(PICKED.0);
        }
        if let Some(spot) = spots.get(ix) {
            out.push_str(&spot.text);
        }
    }
    out.truncate(out.trim_end().len());
    out
}

/// One row of the grid as the pane shows it: a wide character once, a control character (the mark of a tab) as a blank, the marks that go with a
/// letter after it, and no blanks at the end. `line` is a line of the grid (0 is the first row of the live screen).
pub(crate) fn row_text_of(grid: &Grid<Cell>, line: i32) -> String {
    let row = &grid[Line(line)];
    let mut text = String::new();
    for column in 0..grid.columns() {
        let cell = &row[Column(column)];
        if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
            continue;
        }
        // The mark of a tab is a blank on the screen, as it is shown.
        text.push(if cell.c.is_control() { ' ' } else { cell.c });
        if let Some(extra) = cell.zerowidth() {
            text.extend(extra.iter());
        }
    }
    text.trim_end().to_string()
}

/// The live screen of `term` as `Terminal::screen_text` shows it when nothing is scrolled or folded, and where the cursor stands on it (the cell it
/// is at: a program that has just filled a row has it one cell past the row's last, where `input_needs_wrap` says so). Read under one hold of the
/// grid by whoever calls it. A test that replays what a program printed through a bare emulator reads the screen with this, as the window does.
pub(crate) fn live_screen<T: EventListener>(term: &Term<T>) -> (String, crate::vendors::draft_frame::Cursor) {
    let grid = term.grid();
    let mut text = String::new();
    for line in 0..grid.screen_lines() as i32 {
        text.push_str(&row_text_of(grid, line));
        text.push('\n');
    }
    let point = grid.cursor.point;
    let cursor = crate::vendors::draft_frame::Cursor {
        column: point.column.0 + usize::from(grid.cursor.input_needs_wrap),
        row: usize::try_from(point.line.0).unwrap_or(0),
    };
    (text, cursor)
}

/// What a terminal shows, as plain text: the screen when `lines` is 0, else
/// the last `lines` lines, with what has scrolled off above the screen. The
/// empty rows at the bottom of the screen are not part of it.
pub fn text<T: EventListener>(term: &Term<T>, lines: usize) -> String {
    rows(term, lines, row_text)
}

/// The same, with a mark around each button on a row of them (see
/// `menu::PICKED`): what a program shows of which one is picked is its color,
/// and nothing of what is written.
pub fn text_marked<T: EventListener>(term: &Term<T>, lines: usize) -> String {
    rows(term, lines, row_marked)
}

fn rows<T: EventListener>(term: &Term<T>, lines: usize, row: fn(&Term<T>, i32) -> String) -> String {
    let grid = term.grid();
    let bottom = grid.screen_lines() as i32 - 1;
    let top = if lines == 0 { 0 } else { -(grid.history_size() as i32) };
    let mut found: Vec<String> = Vec::new();
    let mut line = bottom;
    while line >= top {
        let text = row(term, line);
        // Nothing yet to show: the rows below the last thing printed.
        if !(found.is_empty() && text.is_empty()) {
            found.push(text);
            if lines > 0 && found.len() == lines {
                break;
            }
        }
        line -= 1;
    }
    found.reverse();
    let mut out = found.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

/// Everything a window needs to show `term` as it is now.
///
/// Takes `&mut` because the primary screen can only be reached by looking at
/// it while the alternate one is switched out; the terminal is put back as it
/// was.
pub fn snapshot<T: EventListener>(term: &mut Term<T>, title: Option<&str>) -> Vec<u8> {
    snapshot_of(term, title, true)
}

/// The same without the history above the screen: what a picture of the screen alone needs (the tape of an agent's pane begins each of its
/// segments with one).
pub fn screen_snapshot<T: EventListener>(term: &mut Term<T>) -> Vec<u8> {
    snapshot_of(term, None, false)
}

fn snapshot_of<T: EventListener>(term: &mut Term<T>, title: Option<&str>, history: bool) -> Vec<u8> {
    let mut out = b"\x1bc".to_vec();

    if term.mode().contains(TermMode::ALT_SCREEN) {
        let alternate = paint(term, false);
        // Back to the primary screen; going the other way clears the
        // alternate one, so that is redrawn from what was just written.
        term.swap_alt();
        let primary = paint(term, history);
        term.swap_alt();
        // A row that wrapped is drawn by letting it wrap, which a program that turned wrapping off has left this terminal not doing: it is on for the
        // drawing and off again after it.
        let wraps = term.mode().contains(TermMode::LINE_WRAP);
        let mut processor = Processor::<StdSyncHandler>::new();
        if !wraps {
            processor.advance(term, b"\x1b[?7h");
        }
        processor.advance(term, &alternate);
        if !wraps {
            processor.advance(term, b"\x1b[?7l");
        }

        out.extend(primary);
        out.extend_from_slice(b"\x1b[?1049h");
        out.extend(alternate);
    } else {
        out.extend(paint(term, history));
    }

    out.extend(modes(*term.mode(), term.cursor_style()));

    if let Some(title) = title {
        let title: String = title.chars().filter(|c| !c.is_control()).collect();
        out.extend_from_slice(format!("\x1b]2;{title}\x1b\\").as_bytes());
    }

    // Colours the program has set for itself.
    let colors = term.colors();
    for index in 0..259_usize {
        if let Some(Rgb { r, g, b }) = colors[index] {
            let spec = format!("rgb:{r:02x}/{g:02x}/{b:02x}");
            let command = match index {
                256 => "10".to_string(),
                257 => "11".to_string(),
                258 => "12".to_string(),
                index => format!("4;{index}"),
            };
            out.extend_from_slice(format!("\x1b]{command};{spec}\x1b\\").as_bytes());
        }
    }
    out
}

#[cfg(test)]
mod roundtrip_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::grid::Grid;
    use alacritty_terminal::term::Config;

    struct Quiet;
    impl EventListener for Quiet {}

    struct Size(usize, usize);
    impl Dimensions for Size {
        fn total_lines(&self) -> usize {
            self.1
        }
        fn screen_lines(&self) -> usize {
            self.1
        }
        fn columns(&self) -> usize {
            self.0
        }
    }

    fn terminal(columns: usize, rows: usize) -> Term<Quiet> {
        let config = Config {
            scrolling_history: 1000,
            kitty_keyboard: true,
            ..Config::default()
        };
        Term::new(config, &Size(columns, rows), Quiet)
    }

    fn feed(term: &mut Term<Quiet>, bytes: &[u8]) {
        Processor::<StdSyncHandler>::new().advance(term, bytes);
    }

    fn same_grid(a: &Grid<Cell>, b: &Grid<Cell>) {
        assert_eq!(a.history_size(), b.history_size(), "history length");
        assert_eq!(a.screen_lines(), b.screen_lines());
        let mask = !Flags::empty();
        for line in -(a.history_size() as i32)..a.screen_lines() as i32 {
            for column in 0..a.columns() {
                let (x, y) = (&a[Line(line)][Column(column)], &b[Line(line)][Column(column)]);
                let blank = |cell: &Cell| cell.c == ' ' || cell.c == '\t';
                if blank(x) && blank(y) && x.bg == y.bg {
                    continue;
                }
                assert_eq!(x.c, y.c, "char at {line},{column}");
                assert_eq!(x.fg, y.fg, "fg at {line},{column}");
                assert_eq!(x.bg, y.bg, "bg at {line},{column}");
                assert_eq!(x.flags & mask, y.flags & mask, "flags at {line},{column}");
                assert_eq!(x.zerowidth(), y.zerowidth(), "marks at {line},{column}");
                assert_eq!(x.hyperlink(), y.hyperlink(), "link at {line},{column}");
            }
        }
        assert_eq!(a.cursor.point, b.cursor.point, "cursor");
    }

    fn colourful() -> Vec<u8> {
        let mut text = Vec::new();
        for n in 0..40 {
            text.extend_from_slice(
                format!("\x1b[3{}mline {n}\x1b[0m \x1b[1;4mbold underlined\x1b[0m\r\n", n % 8)
                    .as_bytes(),
            );
        }
        // A line that wraps, with colour in the middle of it.
        text.extend_from_slice("w".repeat(70).as_bytes());
        text.extend_from_slice(b"\x1b[48;2;10;20;30m\x1b[38;5;200m and over the edge \x1b[0m end\r\n");
        // Wide characters, a combining mark, an emoji, and a link.
        text.extend_from_slice("日本語 e\u{301} 🙂 \x1b]8;id=a;https://example.com\x1b\\link\x1b]8;;\x1b\\ tail\r\n".as_bytes());
        text.extend_from_slice(b"\x1b[7mreverse\x1b[0m \x1b[9mstrike\x1b[0m \x1b[2mdim\x1b[0m \x1b[4:3mcurl\x1b[0m");
        text
    }

    #[test]
    fn a_screen_with_history_is_reproduced() {
        let mut a = terminal(40, 8);
        feed(&mut a, &colourful());
        let bytes = snapshot(&mut a, None);
        let mut b = terminal(40, 8);
        feed(&mut b, &bytes);
        same_grid(a.grid(), b.grid());
        assert_eq!(a.mode(), b.mode());
    }

    #[test]
    fn modes_and_title_come_along() {
        let mut a = terminal(30, 6);
        feed(
            &mut a,
            b"hello\x1b[?1h\x1b[?1000h\x1b[?1006h\x1b[?2004h\x1b[?25l\x1b[?1007l\x1b[6 q",
        );
        let bytes = snapshot(&mut a, Some("my title"));
        assert!(String::from_utf8_lossy(&bytes).contains("my title"));
        let mut b = terminal(30, 6);
        feed(&mut b, &bytes);
        assert_eq!(a.mode(), b.mode());
        assert_eq!(a.cursor_style(), b.cursor_style());
    }

    #[test]
    fn the_kitty_keyboard_flags_a_program_turned_on_come_along() {
        let mut a = terminal(30, 6);
        feed(&mut a, b"hello\x1b[>11u");
        assert!(a.mode().contains(TermMode::DISAMBIGUATE_ESC_CODES | TermMode::REPORT_EVENT_TYPES | TermMode::REPORT_ALL_KEYS_AS_ESC));
        let mut b = terminal(30, 6);
        feed(&mut b, &snapshot(&mut a, None));
        assert_eq!(a.mode(), b.mode());

        // On the alternate screen, where a program that owns the whole screen turns them on.
        let mut a = terminal(30, 6);
        feed(&mut a, b"$ \x1b[?1049h\x1b[>5u");
        let mut b = terminal(30, 6);
        feed(&mut b, &snapshot(&mut a, None));
        assert!(b.mode().contains(TermMode::ALT_SCREEN | TermMode::DISAMBIGUATE_ESC_CODES | TermMode::REPORT_ALTERNATE_KEYS));
        assert_eq!(a.mode(), b.mode());

        // A program that turned nothing on is not told to.
        let mut a = terminal(30, 6);
        feed(&mut a, b"hello");
        assert!(!String::from_utf8_lossy(&snapshot(&mut a, None)).contains("\x1b[>"));
    }

    #[test]
    fn the_alternate_screen_and_the_primary_one_behind_it_both_survive() {
        let setup: &[u8] = b"$ ls\r\nfile-a  file-b\r\n$ vim notes\r\n\x1b[?1049h\x1b[2J\x1b[H\x1b[44m top bar \x1b[0m\x1b[5;3Hbody text\x1b[10;1H\x1b[7m-- INSERT --\x1b[0m\x1b[5;9H";
        let mut a = terminal(40, 12);
        feed(&mut a, setup);
        // What the source looks like if nobody had taken a snapshot.
        let mut untouched = terminal(40, 12);
        feed(&mut untouched, setup);

        let bytes = snapshot(&mut a, None);
        same_grid(a.grid(), untouched.grid());
        assert!(a.mode().contains(TermMode::ALT_SCREEN));

        let mut b = terminal(40, 12);
        feed(&mut b, &bytes);
        assert!(b.mode().contains(TermMode::ALT_SCREEN));
        same_grid(b.grid(), untouched.grid());

        // Leave the editor on all three: the shell is still there.
        feed(&mut a, b"\x1b[?1049l");
        feed(&mut b, b"\x1b[?1049l");
        feed(&mut untouched, b"\x1b[?1049l");
        same_grid(a.grid(), untouched.grid());
        same_grid(b.grid(), untouched.grid());
    }

    #[test]
    fn colours_set_by_the_program_come_along() {
        let mut a = terminal(20, 4);
        feed(&mut a, b"\x1b]11;rgb:10/20/30\x1b\\\x1b]4;5;rgb:aa/bb/cc\x1b\\");
        let bytes = snapshot(&mut a, None);
        let mut b = terminal(20, 4);
        feed(&mut b, &bytes);
        assert_eq!(a.colors()[257], b.colors()[257]);
        assert_eq!(a.colors()[5], b.colors()[5]);
        assert!(b.colors()[257].is_some());
    }

    #[test]
    fn an_empty_terminal_is_small() {
        let mut a = terminal(200, 50);
        let bytes = snapshot(&mut a, None);
        assert!(bytes.len() < 600, "{} bytes", bytes.len());
    }

    /// A button as OpenCode draws one: a space of padding each side, on a
    /// background of its own. `bg` is `r;g;b`.
    fn button(label: &str, bg: &str) -> String {
        format!("\x1b[48;2;{bg}m\x1b[38;2;230;230;230m {label} \x1b[0m")
    }

    const BAR: &str = "30;30;30";
    const PANEL: &str = "20;20;20";
    const MENU: &str = "60;60;66";
    const AMBER: &str = "245;167;66";

    /// A row of buttons on a bar of its own, with the keys said at its end.
    fn bar(buttons: &[(&str, &str)]) -> String {
        let mut row = format!("\x1b[48;2;{BAR}m  \x1b[0m");
        for (label, bg) in buttons {
            row.push_str(&button(label, bg));
            row.push_str(&format!("\x1b[48;2;{BAR}m \x1b[0m"));
        }
        row.push_str(&format!("\x1b[48;2;{BAR}m      \u{21c6} select  enter confirm      \x1b[0m"));
        row
    }

    fn plain_of(term: &Term<Quiet>) -> String {
        text(term, 0)
    }

    fn marked_of(term: &Term<Quiet>) -> String {
        text_marked(term, 0)
    }

    #[test]
    fn the_picked_one_of_buttons_is_the_one_painted_alone() {
        for (picked, expected) in [
            (0, "   \u{1}Allow once\u{2}   Allow always   Reject"),
            (1, "   Allow once   \u{1}Allow always\u{2}   Reject"),
            (2, "   Allow once   Allow always   \u{1}Reject\u{2}"),
        ] {
            let mut term = terminal(80, 3);
            let color = |at: usize| if at == picked { AMBER } else { MENU };
            let row = bar(&[("Allow once", color(0)), ("Allow always", color(1)), ("Reject", color(2))]);
            feed(&mut term, row.as_bytes());
            let text = marked_of(&term);
            assert!(text.starts_with(expected), "{text:?}");
            // What the bar says is not a button: it is of the bar's color.
            assert!(text.ends_with("\u{21c6} select  enter confirm\n"), "{text:?}");
            assert_eq!(text.matches('\u{1}').count(), 1);
            // The plain text is the same, but for the marks.
            assert_eq!(crate::menu::plain(&text), plain_of(&term));
        }
    }

    #[test]
    fn buttons_that_are_not_picked_may_be_of_the_color_of_the_bar() {
        // As OpenCode paints them: only the picked one has a color of its own,
        // and the wall of the dialog, on the left, has another still.
        let mut term = terminal(100, 3);
        let row = format!(
            "\x1b[48;2;{PANEL}m\x1b[38;2;{AMBER}m\u{2503}\x1b[48;2;{BAR}m  \x1b[48;2;{AMBER}m Allow once \x1b[48;2;{BAR}m  Allow always   Reject{}\u{21c6} select  enter confirm   \x1b[0m",
            " ".repeat(30)
        );
        feed(&mut term, row.as_bytes());
        let text = marked_of(&term);
        assert!(
            text.starts_with("\u{2503}   \u{1}Allow once\u{2}   Allow always   Reject"),
            "{text:?}"
        );
        assert_eq!(text.matches('\u{1}').count(), 1);
    }

    #[test]
    fn of_two_buttons_the_picked_one_is_the_more_vivid() {
        for (first, second, expected) in [
            (AMBER, MENU, "   \u{1}Confirm\u{2}   Cancel"),
            (MENU, AMBER, "   Confirm   \u{1}Cancel\u{2}"),
        ] {
            let mut term = terminal(80, 3);
            feed(&mut term, bar(&[("Confirm", first), ("Cancel", second)]).as_bytes());
            let text = marked_of(&term);
            assert!(text.starts_with(expected), "{text:?}");
        }
        // Two that are alike say nothing of which is picked, nor do two grays,
        // nor do two in the same accent color.
        for (first, second) in [(MENU, MENU), (MENU, "70;70;76"), (AMBER, AMBER), (AMBER, "240;160;60")] {
            let mut term = terminal(80, 3);
            feed(&mut term, bar(&[("Confirm", first), ("Cancel", second)]).as_bytes());
            assert_eq!(marked_of(&term), plain_of(&term));
        }
    }

    #[test]
    fn what_is_painted_but_stands_out_from_nothing_is_not_marked() {
        let mut term = terminal(60, 6);
        // Words with no color behind them, a gray thing, and things in grays.
        feed(&mut term, b"plain words\r\n");
        feed(&mut term, format!("{}\r\n", button("only gray", MENU)).as_bytes());
        feed(&mut term, format!("{}\x1b[0m  {}\r\n", button("A", MENU), button("B", BAR)).as_bytes());
        assert_eq!(marked_of(&term), plain_of(&term));
    }

    #[test]
    fn a_button_may_end_at_the_last_column() {
        let mut term = terminal(24, 2);
        // 15 of the bar, " Yes ", a gap, and " No" to the edge.
        let row = format!(
            "\x1b[48;2;{BAR}m{}\x1b[48;2;{MENU}m Yes \x1b[48;2;{BAR}m \x1b[48;2;{AMBER}m No\x1b[0m",
            " ".repeat(15)
        );
        feed(&mut term, row.as_bytes());
        assert_eq!(marked_of(&term), format!("{}Yes   \u{1}No\u{2}\n", " ".repeat(16)));
    }

    #[test]
    fn a_reversed_button_is_painted_in_the_color_of_its_letters() {
        let mut term = terminal(60, 2);
        // The letters of two are gray, of one a vivid color; all three reversed.
        let row = format!(
            "\x1b[7m\x1b[38;2;{MENU}m A \x1b[0m \x1b[7m\x1b[38;2;{AMBER}m B \x1b[0m \x1b[7m\x1b[38;2;{MENU}m C \x1b[0m"
        );
        feed(&mut term, row.as_bytes());
        assert_eq!(marked_of(&term), " A   \u{1}B\u{2}   C\n");
    }

    #[test]
    fn three_that_are_painted_alike_but_one_have_the_odd_one_picked_even_in_grays() {
        let mut term = terminal(60, 2);
        let row = format!(
            "{} {} {}",
            button("One", MENU),
            button("Two", "90;90;96"),
            button("Three", MENU)
        );
        feed(&mut term, row.as_bytes());
        assert_eq!(marked_of(&term), " One   \u{1}Two\u{2}   Three\n");
    }
    #[test]
    fn the_scrollback_that_is_kept_is_the_last_rows_with_their_styles_and_draws_the_same_again() {
        let mut term = terminal(30, 8);
        let mut text = Vec::new();
        for n in 0..100 {
            text.extend_from_slice(format!("\x1b[3{}mline {n}\x1b[0m\r\n", 1 + n % 6).as_bytes());
        }
        feed(&mut term, &text);
        let (kept, rows) = scrollback(&term, 40).unwrap();
        // The last forty rows: the lines 60 to 99 (the empty row the cursor is on under them is not one).
        assert_eq!(rows, 40);
        let shown = String::from_utf8_lossy(&kept).into_owned();
        assert!(shown.contains("line 99") && shown.contains("line 61") && !shown.contains("line 59"), "{shown:?}");
        assert!(shown.contains("\x1b[0;31m") || shown.contains("\x1b[0;32m"), "styles are kept: {shown:?}");
        assert!(!shown.ends_with("\r\n"), "{shown:?}");
        // Drawn into another terminal, the rows are what they were, with the colours.
        let mut again = terminal(30, 60);
        feed(&mut again, &kept);
        let (back, back_rows) = scrollback(&again, 1000).unwrap();
        assert_eq!(back_rows, rows);
        assert_eq!(back, kept);
        // Asking for more than there is gives all of it, and the rows under the cursor are not part of it.
        let mut few = terminal(30, 8);
        feed(&mut few, b"one\r\ntwo");
        let (all, rows) = scrollback(&few, 5_000).unwrap();
        assert_eq!((String::from_utf8(all).unwrap(), rows), ("one\r\ntwo".to_string(), 2));
        // What wrapped is one line, and a program on the alternate screen has no scrollback to keep.
        let mut wrapped = terminal(10, 5);
        feed(&mut wrapped, b"abcdefghijklmnop");
        assert_eq!(String::from_utf8(scrollback(&wrapped, 10).unwrap().0).unwrap(), "abcdefghijklmnop");
        feed(&mut wrapped, b"\x1b[?1049h");
        assert!(scrollback(&wrapped, 10).is_none());
        assert!(scrollback(&few, 0).is_none());
    }
}
