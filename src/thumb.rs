//! A screen as a miniature: bars and blocks of colour where the text is, and no text shaped. The card that a tab shows when it is
//! pointed at draws one for each of its panes and redraws it while it is open, so what is made here is cheap on purpose: a copy of the
//! cells under the terminal's lock, then runs of alike cells, a few hundred for a whole screen and not ten thousand.
//!
//! Nothing here knows of a window: the cells go in and rectangles come out, which a test can read.

use crate::chat::Item;
use crate::theme::TermPalette;
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Term, TermMode};
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor, Rgb};

/// How many runs a row is let have: past it the nearest ones are made one, so that a screen of fine colour work (a
/// picture made of blocks, a log with a colour for each word) costs what a page of plain text does.
pub const RUNS_PER_ROW: usize = 48;

/// How different two colours may be (the three channels added up) and still be one run: syntax colouring and the
/// greys of a prompt vary by a little between letters, and a miniature has no use for that.
const ALIKE: u32 = 36;

/// How far towards the plain text colour a bold run goes: bold is a little brighter.
const BOLD_BRIGHTER: f32 = 0.28;

/// How much of the background a dim cell lets through, as the terminal view has it (it draws dim text at 62 percent).
const DIM_LETS_THROUGH: f32 = 0.38;

/// What is in a cell, as far as a miniature can tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    /// Nothing: a blank.
    None,
    /// A letter, a digit, a sign: a bar's share.
    Text,
    /// A block that fills its cell (the half and whole blocks that programs draw bars and pictures with).
    Block,
}

/// A cell of the screen with its colours worked out, as the terminal view works them out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub ink: Ink,
    pub fg: Rgb,
    /// Its own background, when it is not the pane's.
    pub back: Option<Rgb>,
    pub bold: bool,
}

/// The visible screen of a terminal, copied out of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screen {
    pub cols: usize,
    pub rows: Vec<Vec<Cell>>,
    /// Where the cursor is (row, column), when it is shown.
    pub cursor: Option<(usize, usize)>,
    /// The plain text colour, which bold goes towards.
    pub fg: Rgb,
    /// The colour of the pane under the text.
    pub bg: Rgb,
    pub cursor_colour: Rgb,
}

/// A colour with some of another in it.
fn towards(from: Rgb, to: Rgb, amount: f32) -> Rgb {
    let part = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * amount).round().clamp(0.0, 255.0) as u8;
    Rgb { r: part(from.r, to.r), g: part(from.g, to.g), b: part(from.b, to.b) }
}

/// Whether two colours are alike enough to be one run.
fn alike(a: Rgb, b: Rgb) -> bool {
    u32::from(a.r.abs_diff(b.r)) + u32::from(a.g.abs_diff(b.g)) + u32::from(a.b.abs_diff(b.b)) <= ALIKE
}

/// What a character is in a miniature.
fn ink_of(c: char) -> Ink {
    match c {
        ' ' | '\0' | '\u{a0}' | '\u{2800}' => Ink::None,
        c if c.is_control() => Ink::None,
        // The block elements: whole and half blocks, shades.
        '\u{2580}'..='\u{259f}' => Ink::Block,
        _ => Ink::Text,
    }
}

impl Screen {
    /// Copies the visible rows of a terminal, as they are shown (a pane scrolled back shows what is scrolled to). It is
    /// quick and holds nothing of the terminal afterwards, so that the lock can be let go of at once.
    pub fn of<T: EventListener>(term: &Term<T>, palette: &TermPalette) -> Screen {
        let grid = term.grid();
        let (cols, lines) = (grid.columns(), grid.screen_lines());
        let colors = term.colors();
        let offset = grid.display_offset() as i32;
        // A program may have set its own plain colours (OSC 10, 11).
        let bg = colors[NamedColor::Background].unwrap_or(palette.bg);
        let fg = colors[NamedColor::Foreground].unwrap_or(palette.fg);
        let mut rows = Vec::with_capacity(lines);
        for line in 0..lines as i32 {
            let row = &grid[Line(line - offset)];
            let mut cells = Vec::with_capacity(cols);
            for column in 0..cols {
                let cell = &row[Column(column)];
                let flags = cell.flags;
                let (mut front, mut back) = (cell.fg, cell.bg);
                if flags.contains(Flags::INVERSE) {
                    std::mem::swap(&mut front, &mut back);
                }
                let mut ink = ink_of(cell.c);
                if flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER | Flags::HIDDEN) {
                    ink = Ink::None;
                }
                let mut colour = palette.resolve(front, colors);
                if flags.contains(Flags::DIM) {
                    colour = towards(colour, bg, DIM_LETS_THROUGH);
                }
                let back = (!matches!(back, Color::Named(NamedColor::Background))).then(|| palette.resolve(back, colors));
                cells.push(Cell { ink, fg: colour, back, bold: flags.contains(Flags::BOLD) });
            }
            rows.push(cells);
        }
        let content = term.renderable_content();
        let cursor = (content.mode.contains(TermMode::SHOW_CURSOR) && content.cursor.shape != CursorShape::Hidden)
            .then(|| (content.cursor.point.line.0 + offset, content.cursor.point.column.0))
            .filter(|(row, column)| *row >= 0 && (*row as usize) < lines && *column < cols)
            .map(|(row, column)| (row as usize, column));
        Screen { cols, rows, cursor, fg, bg, cursor_colour: colors[NamedColor::Cursor].unwrap_or(palette.cursor) }
    }

    /// The miniature: for each row, the runs that paint it. Each is a stretch of alike cells: a stretch of background
    /// is one run that fills the row, text is one that is a bar in it. A row has at most `cap` of them.
    pub fn picture(&self, cap: usize) -> Picture {
        let rows = self
            .rows
            .iter()
            .map(|cells| {
                let backs: Vec<Option<(Rgb, bool)>> = cells
                    .iter()
                    .map(|cell| match cell.ink {
                        // A block is a stretch of background in the colour it is drawn in.
                        Ink::Block => Some((cell.fg, false)),
                        _ => cell.back.map(|back| (back, false)),
                    })
                    .collect();
                let texts: Vec<Option<(Rgb, bool)>> = cells
                    .iter()
                    .map(|cell| (cell.ink == Ink::Text).then_some((cell.fg, cell.bold)))
                    .collect();
                let mut backs = runs_of(&backs, true, self.fg);
                let mut texts = runs_of(&texts, false, self.fg);
                cap_runs(&mut backs, cap / 3);
                cap_runs(&mut texts, cap.saturating_sub(backs.len()));
                backs.extend(texts);
                backs
            })
            .collect();
        Picture {
            cols: self.cols,
            lines: self.rows.len(),
            bg: self.bg,
            rows,
            cursor: self.cursor,
            cursor_colour: self.cursor_colour,
        }
    }
}

/// A stretch of a row that is painted as one thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    /// The first column, and how many it takes.
    pub col: u16,
    pub len: u16,
    pub colour: Rgb,
    /// It is background, which fills the row; the rest is text, which is a bar in it.
    pub back: bool,
}

impl Run {
    fn end(&self) -> u16 {
        self.col + self.len
    }
}

/// A screen as the runs that paint it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub cols: usize,
    pub lines: usize,
    /// The colour of the pane under it all.
    pub bg: Rgb,
    /// For each row, the runs of background first and then those of text, each from left to right.
    pub rows: Vec<Vec<Run>>,
    /// Where the cursor is, which a miniature draws as a block.
    pub cursor: Option<(usize, usize)>,
    pub cursor_colour: Rgb,
}

impl Picture {
    /// How many runs it takes to paint, all told: what the tests of the miniature hold to a few hundred.
    #[cfg(test)]
    pub fn runs(&self) -> usize {
        self.rows.iter().map(Vec::len).sum()
    }
}

/// The runs of one layer of a row (the backgrounds, or the text): cells that are alike and next to one another are
/// one run, and a blank (`None`) ends it. A bold run is a little brighter.
fn runs_of(layer: &[Option<(Rgb, bool)>], back: bool, fg: Rgb) -> Vec<Run> {
    // The first column, how many so far, the colour it began with, whether it is bold.
    type Open = (usize, usize, Rgb, bool);
    let close = |runs: &mut Vec<Run>, open: Option<Open>| {
        if let Some((col, len, colour, bold)) = open {
            let colour = if bold { towards(colour, fg, BOLD_BRIGHTER) } else { colour };
            runs.push(Run { col: col as u16, len: len as u16, colour, back });
        }
    };
    let mut runs = Vec::new();
    let mut open: Option<Open> = None;
    for (col, cell) in layer.iter().enumerate() {
        let Some((colour, bold)) = *cell else {
            close(&mut runs, open.take());
            continue;
        };
        // It is held to the colour the run began with, so that a slow change is not followed all the way along.
        if let Some(run) = open.as_mut()
            && run.3 == bold
            && alike(run.2, colour)
        {
            run.1 += 1;
            continue;
        }
        close(&mut runs, open.take());
        open = Some((col, 1, colour, bold));
    }
    close(&mut runs, open.take());
    runs
}

/// Makes the runs of a row no more than `cap`: the two that are nearest become one, again and again, in the colour of
/// the longer of them.
fn cap_runs(runs: &mut Vec<Run>, cap: usize) {
    while runs.len() > cap.max(1) {
        let Some((at, _)) = runs
            .windows(2)
            .enumerate()
            .map(|(at, pair)| (at, pair[1].col - pair[0].end()))
            .min_by_key(|(_, gap)| *gap)
        else {
            return;
        };
        let (a, b) = (runs[at], runs[at + 1]);
        let longer = if b.len > a.len { b } else { a };
        runs[at] = Run { col: a.col, len: b.end() - a.col, colour: longer.colour, back: a.back };
        runs.remove(at + 1);
    }
}

// ---- a conversation ---------------------------------------------------------------------------------------------

/// How many of the last messages of a conversation a miniature draws.
pub const MESSAGES: usize = 12;

/// What a message of a conversation is, to a miniature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    User,
    Agent,
    /// A tool the agent ran, or its plan.
    Tool,
    /// A question that waits for the user.
    Ask,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Message {
    pub said: Said,
    /// How many characters it has, which is how long its bar is.
    pub len: usize,
}

/// The last messages of a conversation that a miniature draws: what was said by either, the tools that ran, a question
/// that waits. How a turn ended, a note, the agent's thoughts and a message that waits for its turn are left out.
pub fn messages(items: &[Item]) -> Vec<Message> {
    let mut out: Vec<Message> = items
        .iter()
        .filter_map(|item| match item {
            // A message that waits for its turn is one line over the field, not a row of the conversation, so it is not a bar here either.
            Item::User { queued: true, .. } => None,
            Item::User { text, .. } => Some(Message { said: Said::User, len: text.chars().count() }),
            Item::Said(text) => Some(Message { said: Said::Agent, len: text.chars().count() }),
            Item::Ask(ask) if ask.answer.is_none() => Some(Message { said: Said::Ask, len: 0 }),
            Item::Tool(_) | Item::Plan(_) | Item::Ask(_) => Some(Message { said: Said::Tool, len: 0 }),
            Item::Thought(_) | Item::Footer { .. } | Item::Note { .. } | Item::Report { .. } | Item::Failure(_) | Item::Checkpoint { .. } | Item::Undone { .. } | Item::RunEnded { .. } | Item::Git(_) => None,
        })
        .collect();
    let old = out.len().saturating_sub(MESSAGES);
    out.drain(..old);
    out
}

/// What a block of a message is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// The user's: a short bar at the right.
    User,
    /// The agent's: bars at the left, one to three.
    Agent,
    /// A tool's: a thin bar.
    Tool,
    /// The small square before a tool's bar.
    Square,
    /// A question that waits.
    Ask,
}

/// A rectangle of a conversation's miniature, in points from the corner of the pane it is in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub shape: Shape,
}

/// Where the blocks of the messages go in a pane `w` by `h`: down from the top in the order they were said, the user's
/// at the right, the agent's at the left. When they do not all fit, the oldest are left out: the end of a conversation
/// is what shows.
pub fn blocks(messages: &[Message], w: f32, h: f32) -> Vec<Block> {
    let margin = (w * 0.07).max(3.0);
    let inner = (w - 2.0 * margin).max(1.0);
    let bar = (h * 0.04).clamp(2.0, 5.0);
    let step = bar * 1.9;
    let gap = bar * 1.7;
    // A message as its height, and its blocks from its own top.
    let build = |message: &Message| -> (f32, Vec<Block>) {
        let block = |x: f32, y: f32, w: f32, h: f32, shape: Shape| Block { x, y, w, h, shape };
        match message.said {
            Said::User => {
                let width = inner * (message.len as f32 / 90.0).clamp(0.2, 0.6);
                let height = bar * 1.5;
                (height, vec![block(margin + inner - width, 0.0, width, height, Shape::User)])
            }
            Said::Agent => {
                let lines = 1 + usize::from(message.len > 100) + usize::from(message.len > 300);
                let last = if lines == 1 { (message.len as f32 / 100.0).clamp(0.25, 0.94) } else { 0.55 };
                let parts = (0..lines)
                    .map(|line| {
                        let share = if line + 1 == lines { last } else { 0.94 };
                        block(margin, line as f32 * step, inner * share, bar, Shape::Agent)
                    })
                    .collect();
                (bar + (lines - 1) as f32 * step, parts)
            }
            Said::Tool => {
                let square = bar * 1.2;
                (
                    square,
                    vec![
                        block(margin, 0.0, square, square, Shape::Square),
                        block(margin + square + bar * 0.8, (square - bar * 0.7) / 2.0, inner * 0.4, bar * 0.7, Shape::Tool),
                    ],
                )
            }
            Said::Ask => {
                let parts = (0..2).map(|line| block(margin, line as f32 * step, inner * 0.8, bar, Shape::Ask)).collect();
                (bar + step, parts)
            }
        }
    };
    let built: Vec<(f32, Vec<Block>)> = messages.iter().map(build).collect();
    // The newest that fit, counting back from the end.
    let room = h - 2.0 * margin;
    let (mut first, mut used) = (built.len(), 0.0);
    while first > 0 {
        let need = built[first - 1].0 + if used > 0.0 { gap } else { 0.0 };
        if used + need > room {
            break;
        }
        used += need;
        first -= 1;
    }
    let mut out = Vec::new();
    let mut y = margin;
    for (height, parts) in &built[first..] {
        out.extend(parts.iter().map(|part| Block { y: part.y + y, ..*part }));
        y += height + gap;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::Item;
    use crate::session::GridSize;
    use crate::theme::{Appearance, Theme};
    use alacritty_terminal::term::Config;
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

    struct Quiet;
    impl EventListener for Quiet {}

    fn terminal(cols: usize, rows: usize, bytes: &str) -> Term<Quiet> {
        let mut term = Term::new(Config::default(), &GridSize { cols, rows }, Quiet);
        Processor::<StdSyncHandler>::new().advance(&mut term, bytes.as_bytes());
        term
    }

    fn palette() -> TermPalette {
        Theme::new(Appearance::Dark).term
    }

    const RED: Rgb = Rgb { r: 200, g: 40, b: 40 };
    const GREEN: Rgb = Rgb { r: 40, g: 200, b: 40 };
    const WHITE: Rgb = Rgb { r: 240, g: 240, b: 240 };

    fn text(colour: Rgb) -> Cell {
        Cell { ink: Ink::Text, fg: colour, back: None, bold: false }
    }

    /// A blank on the pane's own background.
    const BLANK: Cell = Cell { ink: Ink::None, fg: Rgb { r: 0, g: 0, b: 0 }, back: None, bold: false };

    fn screen(rows: Vec<Vec<Cell>>) -> Screen {
        Screen {
            cols: rows.first().map_or(0, Vec::len),
            rows,
            cursor: None,
            fg: WHITE,
            bg: Rgb { r: 10, g: 10, b: 10 },
            cursor_colour: WHITE,
        }
    }

    #[test]
    fn an_empty_screen_has_no_runs_and_no_cursor_when_it_is_hidden() {
        let term = terminal(40, 10, "\x1b[?25l");
        let picture = Screen::of(&term, &palette()).picture(RUNS_PER_ROW);
        assert_eq!((picture.cols, picture.lines), (40, 10));
        assert_eq!(picture.runs(), 0);
        assert_eq!(picture.cursor, None);
        assert_eq!(picture.bg, palette().bg);
    }

    #[test]
    fn a_coloured_word_is_one_run_in_its_colour() {
        // Three columns in, in the red of the palette.
        let term = terminal(40, 5, "\r\n   \x1b[31mhello\x1b[0m");
        let picture = Screen::of(&term, &palette()).picture(RUNS_PER_ROW);
        assert_eq!(picture.runs(), 1);
        assert_eq!(picture.rows[1], [Run { col: 3, len: 5, colour: palette().ansi[1], back: false }]);
    }

    #[test]
    fn two_colours_in_a_row_are_two_runs() {
        let term = terminal(40, 3, "\x1b[31mab\x1b[32mcd");
        let picture = Screen::of(&term, &palette()).picture(RUNS_PER_ROW);
        let row = &picture.rows[0];
        assert_eq!(row.len(), 2);
        assert_eq!((row[0].col, row[0].len, row[0].colour), (0, 2, palette().ansi[1]));
        assert_eq!((row[1].col, row[1].len, row[1].colour), (2, 2, palette().ansi[2]));
    }

    #[test]
    fn the_cursor_is_a_block_where_it_is() {
        let term = terminal(40, 5, "\r\n\r\nab");
        assert_eq!(Screen::of(&term, &palette()).picture(RUNS_PER_ROW).cursor, Some((2, 2)));
    }

    #[test]
    fn cells_that_are_alike_are_one_run_and_blanks_and_other_colours_end_it() {
        let near = Rgb { r: RED.r + 10, g: RED.g, b: RED.b };
        let cells = vec![text(RED), text(near), text(RED), BLANK, text(RED), text(GREEN), text(GREEN)];
        let picture = screen(vec![cells]).picture(RUNS_PER_ROW);
        let spans: Vec<(u16, u16)> = picture.rows[0].iter().map(|run| (run.col, run.len)).collect();
        // The first three are alike (joined), the blank ends it, and green is not red.
        assert_eq!(spans, [(0, 3), (4, 1), (5, 2)]);
        assert_eq!(picture.rows[0][2].colour, GREEN);
    }

    #[test]
    fn a_run_is_held_to_its_first_colour_and_not_to_the_one_next_to_it() {
        // Each step is alike to the one before; the end is not alike to the start.
        let step = |n: u8| Rgb { r: 100 + n * 14, g: 100, b: 100 };
        let cells: Vec<Cell> = (0..6).map(|n| text(step(n))).collect();
        let picture = screen(vec![cells]).picture(RUNS_PER_ROW);
        assert!(picture.rows[0].len() > 1, "{:?}", picture.rows[0]);
        assert_eq!(picture.rows[0][0].col, 0);
    }

    #[test]
    fn bold_is_its_own_run_and_a_little_brighter() {
        let dim = Rgb { r: 100, g: 100, b: 100 };
        let bold = Cell { bold: true, ..text(dim) };
        let picture = screen(vec![vec![text(dim), bold, bold]]).picture(RUNS_PER_ROW);
        let row = &picture.rows[0];
        assert_eq!(row.len(), 2);
        assert_eq!(row[0].colour, dim);
        assert!(row[1].colour.r > dim.r && row[1].colour.r < WHITE.r, "{:?}", row[1].colour);
        assert_eq!(row[1].len, 2);
    }

    #[test]
    fn a_background_is_a_run_that_fills_the_row_and_text_is_a_bar_on_it() {
        // Reverse video: a stretch of the text colour, with the letters on it.
        let term = terminal(40, 3, "\x1b[7m ab \x1b[0m");
        let picture = Screen::of(&term, &palette()).picture(RUNS_PER_ROW);
        let row = &picture.rows[0];
        let back: Vec<&Run> = row.iter().filter(|run| run.back).collect();
        assert_eq!(back.len(), 1);
        assert_eq!((back[0].col, back[0].len), (0, 4));
        assert_eq!(back[0].colour, palette().fg);
        // The backgrounds come before the text, so that the text is painted over them.
        assert!(row[0].back && !row.last().unwrap().back);
        // A block is background too, in its own colour.
        let block = screen(vec![vec![Cell { ink: Ink::Block, ..text(GREEN) }; 3]]).picture(RUNS_PER_ROW);
        assert_eq!(block.rows[0], [Run { col: 0, len: 3, colour: GREEN, back: true }]);
    }

    #[test]
    fn a_row_is_given_no_more_runs_than_the_cap_and_still_covers_what_it_did() {
        // Two colours, one after the other, a hundred and twenty times: far past any cap.
        let cells: Vec<Cell> = (0..240).map(|n| text(if n / 2 % 2 == 0 { RED } else { GREEN })).collect();
        let picture = screen(vec![cells]).picture(RUNS_PER_ROW);
        let row = &picture.rows[0];
        assert!(row.len() <= RUNS_PER_ROW, "{}", row.len());
        assert_eq!(row.first().map(|run| run.col), Some(0));
        assert_eq!(row.last().map(Run::end), Some(240));
        // Whatever is left lies in order and does not overlap.
        assert!(row.windows(2).all(|pair| pair[0].end() <= pair[1].col));
    }

    #[test]
    fn a_whole_screen_of_text_is_some_hundreds_of_runs() {
        // 200 by 50 of words in a few colours.
        let line = "\x1b[32mlet\x1b[0m value = \x1b[33mcompute\x1b[0m(items, \x1b[36m42\x1b[0m); // and then some more words\r\n";
        let term = terminal(200, 50, &line.repeat(50));
        let picture = Screen::of(&term, &palette()).picture(RUNS_PER_ROW);
        assert!(picture.runs() > 100, "{}", picture.runs());
        assert!(picture.runs() < 50 * RUNS_PER_ROW, "{}", picture.runs());
    }

    fn user(len: usize) -> Message {
        Message { said: Said::User, len }
    }

    fn agent(len: usize) -> Message {
        Message { said: Said::Agent, len }
    }

    #[test]
    fn a_conversation_draws_its_last_twelve_messages() {
        let items: Vec<Item> = (0..30)
            .map(|n| if n % 2 == 0 { Item::User { text: format!("question {n}"), queued: false, files: Vec::new() } } else { Item::Said(format!("answer {n}")) })
            .chain([Item::Thought("hm".into()), Item::Note { text: "note".into(), bad: false }])
            .collect();
        let said = messages(&items);
        assert_eq!(said.len(), MESSAGES);
        // The newest, in the order they came: the last of the thirty was an answer.
        assert_eq!(said.last().map(|message| message.said), Some(Said::Agent));
        assert_eq!(said.first().map(|message| message.said), Some(Said::User));
        assert!(messages(&[]).is_empty());
    }

    #[test]
    fn a_message_that_waits_for_its_turn_is_not_a_bar_of_the_miniature() {
        let items = vec![
            Item::User { text: "first".into(), queued: false, files: Vec::new() },
            Item::Said("answer".into()),
            Item::User { text: "and then this".into(), queued: true, files: Vec::new() },
        ];
        let said: Vec<Said> = messages(&items).iter().map(|message| message.said).collect();
        assert_eq!(said, [Said::User, Said::Agent], "the line over the field is where it is shown; the conversation has no row for it");
    }

    #[test]
    fn the_user_is_at_the_right_and_the_agent_at_the_left() {
        let drawn = blocks(&[user(40), agent(500)], 200.0, 150.0);
        let margin = 200.0 * 0.07;
        let user_bar = drawn.iter().find(|block| block.shape == Shape::User).unwrap();
        assert!((user_bar.x + user_bar.w - (200.0 - margin)).abs() < 0.01, "{user_bar:?}");
        let agent_bars: Vec<&Block> = drawn.iter().filter(|block| block.shape == Shape::Agent).collect();
        // A long answer is three lines, the last of them shorter, and all start at the left.
        assert_eq!(agent_bars.len(), 3);
        assert!(agent_bars.iter().all(|bar| (bar.x - margin).abs() < 0.01));
        assert!(agent_bars[2].w < agent_bars[0].w);
        // They come down the pane in the order they were said.
        assert!(agent_bars[0].y > user_bar.y);
        assert!(agent_bars.windows(2).all(|pair| pair[1].y > pair[0].y));
    }

    #[test]
    fn a_tool_is_a_square_and_a_thin_bar_after_it() {
        let drawn = blocks(&[Message { said: Said::Tool, len: 0 }], 200.0, 150.0);
        assert_eq!(drawn.iter().map(|block| block.shape).collect::<Vec<_>>(), [Shape::Square, Shape::Tool]);
        assert!(drawn[1].x > drawn[0].x + drawn[0].w);
        assert!(drawn[1].h < drawn[0].h);
    }

    #[test]
    fn what_does_not_fit_leaves_out_the_oldest_and_never_goes_past_the_pane() {
        let many: Vec<Message> = (0..12).flat_map(|_| [user(30), agent(500)]).take(12).collect();
        let (w, h) = (100.0, 60.0);
        let drawn = blocks(&many, w, h);
        assert!(!drawn.is_empty());
        assert!(drawn.iter().all(|block| block.y >= 0.0 && block.y + block.h <= h && block.x >= 0.0 && block.x + block.w <= w), "{drawn:?}");
        // Fewer blocks than all of them would make in a pane with room, and the newest message is among those drawn:
        // the last thing in the list is an agent's answer, which is Agent blocks at the bottom.
        let all = blocks(&many, w, 10_000.0);
        assert!(drawn.len() < all.len(), "{} of {}", drawn.len(), all.len());
        assert_eq!(drawn.last().map(|block| block.shape), Some(Shape::Agent));
        assert!(blocks(&[], w, h).is_empty());
    }
}
