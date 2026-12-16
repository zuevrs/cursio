//! The sample at the head of the Terminal page: a few lines of a terminal, drawn as a pane draws its rows with the font, the colours, the selection and the cursor that the page sets, so
//! that a change is seen where it is made, on whichever tab it is made. It runs nothing: the lines are fixed words (`cursor_kit::demo::LINES`), there is no shell behind them, no
//! program and no history, and a press on the text only moves the cursor in it. A move that is a jump leaves the trail of the style that is chosen, and choosing a style hops the cursor
//! once, so that the choice is seen at once. The sample plays whether the switch `Cursor trail` is on or not (it is how a style is looked at before the switch is turned on). A cursor
//! that blinks blinks here only while the sample is on the screen and where motion is wanted: where the system asks for less, the cursor stands lit. The model of the cursor is
//! `cursor_kit::demo`, its shapes are `cursor_kit::effect`, and the box is as high as its six lines are at the usual font, whatever font is chosen: the rows under it do not move
//! when the size is stepped.

use super::*;
use crate::config::TrailStyle;
use crate::cursor_kit::{self, Form, Keys, demo::{self, Demo}, effect, trail};
use crate::design::{Shaped, Tone};
use crate::scale::raw;
use crate::selection_look;
use crate::termfont;
use crate::theme::{TermPalette, to_hsla};
use alacritty_terminal::vte::ansi::CursorShape;
use gpui_kit::{BorderStyle, Bounds, Corners, Hsla, Pixels, Point, TextAlign, TextRun, fill, quad, size};
use std::cell::Cell;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use unicode_width::UnicodeWidthChar;

/// How high the box of the sample is, in real points: its six lines at the usual size of the font and the room round them. It does not follow the font, so that the stepper of the
/// size and the rows under the box stay where the pointer is; a font that is larger shows the last lines of the sample, as a pane that has scrolled does.
const HEIGHT: f32 = 128.0;

/// Where the last frame laid the sample: where its first cell is and how big a cell is, in points, and which line of the sample stands first in the box (a font that is too large for the
/// box shows only the last lines), which is what turns a press into a cell.
#[derive(Clone, Copy)]
struct Laid {
    origin: Point<Pixels>,
    cell: (f32, f32),
    first: usize,
}

/// How many of `lines` stand in a box `room` high with `pad` of room over them and under them, where a line is `cell_h` high: whole lines only, never fewer than one and never more than
/// there are. A font that is too large for the box shows the last lines of the sample, as a pane that has scrolled does, and never a line that is cut through.
fn lines_that_fit(room: f32, pad: f32, cell_h: f32, lines: usize) -> usize {
    // A little over, so that a box that holds four lines to the point does not hold three for a rounding of the sums.
    let whole = ((room - 2.0 * pad) / cell_h.max(1.0) + 0.001).floor();
    (whole.max(1.0) as usize).min(lines)
}

/// What the page keeps of the sample from one frame to the next: the cursor in it, where the last frame laid it out, when the cursor was last made solid, and the wake that
/// asks for the frames of a blink.
#[derive(Default)]
pub(super) struct Preview {
    demo: Demo,
    laid: Rc<Cell<Option<Laid>>>,
    /// The moment the cursor was last made solid: a move of it, or the first frame. A blink counts from there, as a pane's does from a key.
    solid: Rc<Cell<Option<Instant>>>,
    /// The timer that wakes the page for the next change of a blink, while the sample is on the screen and its cursor blinks.
    wake: Option<Task<()>>,
}

impl Preview {
    /// The cursor goes to its other spot, in `style`: what a choice of a style does.
    pub(super) fn hop(&mut self, now: Instant, style: TrailStyle) {
        self.demo.hop(now, style);
        self.solid.set(Some(now));
    }

    /// Where the cursor of the sample is, as (row, column).
    pub(super) fn at(&self) -> (usize, usize) {
        self.demo.at()
    }

    /// Whether a trail runs in the sample at `now`: what a person looking at it sees, where motion is wanted.
    pub(super) fn running(&self, now: Instant) -> bool {
        crate::widgets::moves() && self.demo.running(now).is_some()
    }

    /// Whether a timer is set for the blink of the cursor.
    #[cfg(test)]
    pub(super) fn waking(&self) -> bool {
        self.wake.is_some()
    }
}

/// How a stretch of the sample is coloured: the text of the pane, or one of its sixteen colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ink {
    Text,
    Ansi(usize),
}

/// A stretch of one line that wears something besides the plain text of the pane: the cells from `from` up to `to`.
struct Mark {
    row: usize,
    from: usize,
    to: usize,
    ink: Ink,
    bold: bool,
    italic: bool,
}

/// A stretch that is only coloured.
const fn coloured(row: usize, from: usize, to: usize, ansi: usize) -> Mark {
    Mark { row, from, to, ink: Ink::Ansi(ansi), bold: false, italic: false }
}

/// What the lines of `demo::LINES` wear: a bold word and a leaning one in the sentence (the faces of `font.bold_italic` and `font.style`), the colours of the palette in the line of
/// symbols and in the prompt, so that a colour that is changed shows in a place that it is used in.
const MARKS: &[Mark] = &[
    Mark { row: 0, from: 4, to: 9, ink: Ink::Text, bold: true, italic: false },
    Mark { row: 0, from: 16, to: 19, ink: Ink::Text, bold: false, italic: true },
    coloured(2, 19, 20, 2),
    coloured(2, 21, 22, 1),
    coloured(2, 23, 24, 3),
    coloured(2, 25, 26, 5),
    coloured(2, 27, 30, 8),
    coloured(5, 0, 7, 4),
    coloured(5, 8, 12, 2),
    coloured(5, 13, 14, 5),
];

/// The words that the sample shows selected: the row, and the cells from the first up to the last.
const SELECTED: (usize, usize, usize) = (4, 9, 18);

/// What one cell of a line wears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Wear {
    ink: Ink,
    bold: bool,
    italic: bool,
    selected: bool,
}

fn wear_at(row: usize, column: usize) -> Wear {
    let mut wear = Wear { ink: Ink::Text, bold: false, italic: false, selected: false };
    for mark in MARKS.iter().filter(|mark| mark.row == row && (mark.from..mark.to).contains(&column)) {
        wear.ink = mark.ink;
        wear.bold |= mark.bold;
        wear.italic |= mark.italic;
    }
    wear.selected = row == SELECTED.0 && (SELECTED.1..SELECTED.2).contains(&column);
    wear
}

/// A word, or a run of glyphs between two blanks, that wears one thing and is drawn whole at its own cell: so that a ligature of one word cannot move the words after it, and a glyph
/// of a fallback family has the cell that it is given.
struct Piece {
    row: usize,
    column: usize,
    text: String,
    /// How many cells each glyph of the text is given: one, or two for a wide glyph, which is a piece of its own.
    cells: usize,
    wear: Wear,
}

/// The pieces of every line, in the order of the lines.
fn pieces() -> &'static [Piece] {
    static PIECES: OnceLock<Vec<Piece>> = OnceLock::new();
    PIECES.get_or_init(|| {
        let mut out: Vec<Piece> = Vec::new();
        for (row, line) in demo::LINES.iter().enumerate() {
            let mut open: Option<Piece> = None;
            let mut column = 0;
            for ch in line.chars() {
                let cells = UnicodeWidthChar::width(ch).unwrap_or(0);
                let wear = wear_at(row, column);
                if ch == ' ' {
                    out.extend(open.take());
                } else if cells > 1 {
                    out.extend(open.take());
                    out.push(Piece { row, column, text: ch.to_string(), cells, wear });
                } else {
                    match open.as_mut() {
                        Some(piece) if piece.wear == wear => piece.text.push(ch),
                        _ => {
                            out.extend(open.take());
                            open = Some(Piece { row, column, text: ch.to_string(), cells: 1, wear });
                        }
                    }
                }
                column += cells;
            }
            out.extend(open.take());
        }
        out
    })
}

/// The glyph that stands at `column` of `row`: the character, the cell where it begins and how many cells it takes. A point on the second cell of a wide glyph is on that glyph.
fn glyph_at(row: usize, column: usize) -> Option<(char, usize, usize)> {
    let mut at = 0;
    for ch in demo::LINES.get(row)?.chars() {
        let cells = UnicodeWidthChar::width(ch).unwrap_or(0);
        if column < at + cells {
            return Some((ch, at, cells));
        }
        at += cells;
    }
    None
}

/// Everything that one frame of the sample is drawn from, kept by the canvas that draws it.
struct Sample {
    family: SharedString,
    size: f32,
    look: termfont::Look,
    palette: TermPalette,
    keys: Keys,
    selection: selection_look::Keys,
    demo: Demo,
    laid: Rc<Cell<Option<Laid>>>,
    solid: Rc<Cell<Option<Instant>>>,
    /// The room round the text, in real points.
    pad: f32,
}

impl Sample {
    fn ink_of(&self, ink: Ink) -> Hsla {
        match ink {
            Ink::Text => to_hsla(self.palette.fg),
            Ink::Ansi(at) => to_hsla(self.palette.ansi[at.min(15)]),
        }
    }

    /// Draws the sample in `bounds` the way a pane draws its rows: the font, the cell, the selection and the cursor are a pane's own, and what is laid under the text is the trail that is
    /// running. The lines stand at the top of the box; a font that is too large for the box shows the last lines, as a pane that has scrolled does.
    fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut gpui_kit::App) {
        let text_system = window.text_system().clone();
        let mut regular = gpui_kit::font(self.family.clone());
        regular.weight = crate::theme::terminal_weight(self.look.weight.number(), &self.family, &text_system);
        let ligatures: &[(&str, u32)] = if self.look.ligatures { &termfont::LIGATURES_ON } else { &termfont::LIGATURES_OFF };
        regular.features = gpui_kit::FontFeatures(std::sync::Arc::new(ligatures.iter().map(|(tag, value)| (tag.to_string(), *value)).collect()));
        regular.fallbacks = (!self.look.fallbacks.is_empty()).then(|| gpui_kit::FontFallbacks::from_fonts(self.look.fallbacks.clone()));
        if self.look.italic {
            regular = regular.italic();
        }
        let bold = regular.clone().bold();
        let leaning = regular.clone().italic();
        let bold_leaning = bold.clone().italic();
        let font_size = raw(self.size);
        let font_id = text_system.resolve_font(&regular);
        let scale = window.scale_factor();
        let advance = text_system.advance(font_id, font_size, 'm').map(|size| f32::from(size.width)).unwrap_or(self.size * 0.6);
        let cell = termfont::cells::cell_box(advance, self.look.cell_width, scale);
        let (cell_w, cell_h) = (cell.width, termfont::cell_height(self.size, self.look.line_height, scale));
        let top_line = demo::LINES.len() - lines_that_fit(f32::from(bounds.size.height), self.pad, cell_h, demo::LINES.len());
        let origin = gpui_kit::point(bounds.origin.x + raw(self.pad), bounds.origin.y + raw(self.pad));
        let now = cursor_kit::clock(cx);
        let jump = self.demo.running(now).filter(|_| crate::widgets::moves());
        self.laid.set(Some(Laid { origin, cell: (cell_w, cell_h), first: top_line }));
        let solid = self.solid.get().unwrap_or_else(|| {
            self.solid.set(Some(now));
            now
        });
        let blinking = crate::widgets::moves() && cursor_kit::blinks(self.keys.blink, false);
        let beat = cursor_kit::beat_by(self.keys.half, blinking, self.keys.fade, now.saturating_duration_since(solid));
        // A line that is above the box is put on its first line, which is where a cursor or a trail that would be out of sight is drawn.
        let cell_at = |row: usize, column: usize| gpui_kit::point(origin.x + raw(column as f32 * cell_w), origin.y + raw(row.saturating_sub(top_line) as f32 * cell_h));
        // The text of a row stands in the middle of the cell that it is in, which is what `font.cell_width` changed.
        let text_at = |row: usize, column: usize| {
            let at = cell_at(row, column);
            gpui_kit::point(at.x + raw(cell.shift), at.y)
        };
        let rect_of = |(row, column): (usize, usize)| {
            let at = cell_at(row, column);
            effect::Rect { x: f32::from(at.x), y: f32::from(at.y), w: cell_w, h: cell_h }
        };
        let (row, column) = self.demo.at();
        let row = row.max(top_line);
        let one_cell = size(raw(cell_w), raw(cell_h));

        // The selection: what a pane fills behind its selected cells, in the colours that the person gave it, or the cells' own where they asked for the reverse of them.
        let verdict = selection_look::verdict(&self.selection, &self.palette);
        let ground = to_hsla(self.palette.bg);
        let selected = |column: usize| selection_look::cell(&verdict, &self.palette, self.ink_of(wear_at(SELECTED.0, column).ink), ground);
        let mut runs: Vec<(usize, usize, Hsla)> = Vec::new();
        for column in SELECTED.1..SELECTED.2 {
            let colour = selected(column).0;
            match runs.last_mut() {
                Some(run) if run.2 == colour => run.1 = column + 1,
                _ => runs.push((column, column + 1, colour)),
            }
        }
        let radius = raw((cell_h * 0.25).round().max(2.0).min(cell_w / 2.0).min(cell_h / 2.0));
        let last = runs.len().saturating_sub(1);
        for (at, (from, to, colour)) in runs.iter().enumerate().filter(|_| SELECTED.0 >= top_line) {
            let corners = if self.selection.round { [at == 0, at == last, at == last, at == 0] } else { [false; 4] };
            let run = Bounds::new(cell_at(SELECTED.0, *from), size(raw((to - from) as f32 * cell_w), raw(cell_h)));
            paint_run(window, run, corners, radius, *colour);
        }

        // Under the text: the trail that is running, then the cursor's block.
        if let Some(jump) = jump {
            if jump.style == TrailStyle::Cells {
                let ink = to_hsla(self.palette.cursor);
                for lit in trail::cells(jump.from, jump.to) {
                    let alpha = trail::alpha(lit.weight, jump.age);
                    if alpha > 0.0 {
                        window.paint_quad(fill(Bounds::new(cell_at(lit.row, lit.column), one_cell), ink.opacity(alpha)));
                    }
                }
            } else {
                for piece in effect::pieces(jump.style, rect_of(jump.from), rect_of(jump.to), jump.age, &effect::Inks::of(&self.palette)) {
                    piece.paint(window);
                }
            }
            window.request_animation_frame();
        }
        // The cursor stands on the glyph that it is on, whole: a wide glyph is covered by two cells.
        let glyph = glyph_at(row, column);
        let (first, cells) = glyph.map_or((column, 1), |(_, first, cells)| (first, cells.max(1)));
        let drawn = cursor_kit::shape_to_paint(CursorShape::Block, self.keys.shape, true).filter(|_| beat.alpha > 0.0).map(|paint| {
            let radius = if paint.form == Form::Rounded { cursor_kit::soft_radius(cell_w, cell_h) } else { 0.0 };
            let cell = Bounds::new(cell_at(row, first), size(raw(cell_w * cells as f32), raw(cell_h)));
            cursor_kit::Drawn { paint, cell, radius: raw(radius), color: to_hsla(self.palette.cursor).opacity(beat.alpha), glow: None }
        });
        if let Some(drawn) = &drawn {
            drawn.paint_under(window);
        }

        // The text.
        for piece in pieces().iter().filter(|piece| piece.row >= top_line) {
            let face = match (piece.wear.bold && self.look.draws_bold, piece.wear.italic && self.look.draws_italic) {
                (true, true) => &bold_leaning,
                (true, false) => &bold,
                (false, true) => &leaning,
                (false, false) => &regular,
            };
            let own = self.ink_of(piece.wear.ink);
            let colour = if piece.wear.selected { selected(piece.column).1.unwrap_or(own) } else { own };
            let run = TextRun { len: piece.text.len(), font: face.clone(), color: colour, background_color: None, underline: None, strikethrough: None };
            let line = text_system.shape_line(SharedString::from(piece.text.clone()), font_size, &[run], Some(raw(cell_w * piece.cells as f32)));
            let _ = line.paint(text_at(piece.row, piece.column), raw(cell_h), TextAlign::Left, None, window, cx);
        }

        // Over the text: what is not a filled block, and the glyph that a filled block covers, in the colour of the text of the cursor.
        if let Some(drawn) = &drawn {
            drawn.paint_over(window);
            if let Some((ch, first, cells)) = glyph.filter(|(ch, ..)| !ch.is_whitespace()).filter(|_| drawn.paint.fills_cell()) {
                let text = ch.to_string();
                let run = TextRun { len: text.len(), font: regular.clone(), color: to_hsla(self.palette.cursor_text).opacity(beat.alpha), background_color: None, underline: None, strikethrough: None };
                let covered = text_system.shape_line(SharedString::from(text), font_size, &[run], Some(raw(cell_w * cells as f32)));
                let _ = covered.paint(text_at(row, first), raw(cell_h), TextAlign::Left, None, window, cx);
            }
        }
    }
}

/// Paints one run of a selection: a plain fill, or one with the round corners that `selection_round` asked for.
fn paint_run(window: &mut Window, bounds: Bounds<Pixels>, corners: [bool; 4], radius: Pixels, colour: Hsla) {
    if corners.iter().any(|round| *round) {
        let at = |round: bool| if round { radius } else { px(0.0) };
        let radii = Corners { top_left: at(corners[0]), top_right: at(corners[1]), bottom_right: at(corners[2]), bottom_left: at(corners[3]) };
        window.paint_quad(quad(bounds, radii, colour, 0.0, gpui_kit::transparent_black(), BorderStyle::Solid));
    } else {
        window.paint_quad(fill(bounds, colour));
    }
}

impl SettingsView {
    /// The sample: the lines of `demo::LINES` in the font and colours of the panes, with the cursor on one of them. A press moves the cursor (`press_sample`). It is the block under the
    /// tabs of the Terminal page, so it is the same on each of them: what a tab changes is seen at once.
    pub(super) fn terminal_sample(&self, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let look = termfont::Look::of(&self.config.font, &self.installed_names());
        let sample = Sample {
            family: SharedString::from(self.config.font.family.clone()),
            size: self.config.font.size,
            look,
            palette: theme.term,
            keys: Keys::of(&self.config.terminal),
            selection: selection_look::Keys::of(&self.config.terminal),
            demo: self.trail_demo.demo,
            laid: self.trail_demo.laid.clone(),
            solid: self.trail_demo.solid.clone(),
            pad: crate::scale::lens(controls::MD),
        };
        let body = div()
            .id("cursor-preview")
            .relative()
            .flex_none()
            .w_full()
            .h(raw(HEIGHT))
            .shaped(crate::design::Form::Card)
            .bg(to_hsla(theme.term.bg))
            .edge(&theme, Tone::Card)
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, event: &MouseDownEvent, _, cx| this.press_sample(event.position, cx)))
            .child(gpui_kit::canvas(|_, _, _| {}, move |bounds, _, window, cx| sample.paint(bounds, window, cx)).absolute().top_0().left_0().size_full())
            .role(gpui_kit::Role::Image)
            .aria_label(SharedString::from(tr!("Terminal sample")));
        let body = div().w_full().flex_none().child(named(body, || "cursor-preview".to_string()));
        Item::Card {
            label: tr!("Terminal sample"),
            #[cfg(test)]
            words: "terminal sample preview font text numbers cursor shape blink trail selection colors theme press click try pane",
            body: named(body, || "terminal-sample".to_string()).into_any_element(),
        }
    }

    /// A press on the sample: the cursor goes to the cell under the point, and leaves the trail of the style that is chosen if the move is a jump. A press before the sample was drawn
    /// once, which is where it is, is none.
    fn press_sample(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(laid) = self.trail_demo.laid.get() else { return };
        let column = (f32::from(at.x - laid.origin.x) / laid.cell.0).floor().max(0.0) as usize;
        let row = (f32::from(at.y - laid.origin.y) / laid.cell.1).floor().max(0.0) as usize + laid.first;
        let now = cursor_kit::clock(cx);
        self.trail_demo.demo.go((row, column), now, self.config.terminal.cursor_trail_style);
        self.trail_demo.solid.set(Some(now));
        cx.notify();
    }

    /// Whether the sample is on the screen: the Terminal page, not under the results of a search and not behind a sheet.
    fn sample_shown(&self, cx: &gpui_kit::App) -> bool {
        self.page == Page::Terminal && !self.sheet && self.search.read(cx).text().trim().is_empty()
    }

    /// Whether the cursor of the sample blinks now: the sample is on the screen, the cursor is set to blink, and motion is wanted. A run that steps the motion by hand draws a frame at each
    /// step and needs no timer.
    fn sample_blinks(&self, cx: &gpui_kit::App) -> bool {
        crate::widgets::moves() && !crate::widgets::step_mode() && self.sample_shown(cx) && cursor_kit::blinks(self.config.terminal.cursor_blink, false)
    }

    /// How long until the blink changes what it draws, or none when it does not blink now.
    fn sample_wake_in(&self, cx: &gpui_kit::App) -> Option<Duration> {
        if !self.sample_blinks(cx) {
            return None;
        }
        let keys = Keys::of(&self.config.terminal);
        let since = self.trail_demo.solid.get().map_or(Duration::ZERO, |solid| cursor_kit::clock(cx).saturating_duration_since(solid));
        match cursor_kit::beat_by(keys.half, true, keys.fade, since).next {
            cursor_kit::Next::After(wait) => Some(wait.max(Duration::from_millis(1))),
            cursor_kit::Next::Nothing => None,
        }
    }

    /// The timer of the blink is set only while it is wanted: the sample is on the screen and its cursor blinks. It asks for a frame at each change of the beat and no more (the half of a
    /// blink, or the steps of a fade), and it ends by itself at the first wake after the sample has left the screen. Called at each frame of the page.
    pub(super) fn sample_watch(&mut self, cx: &mut Context<Self>) {
        if !self.sample_blinks(cx) {
            self.trail_demo.wake = None;
            return;
        }
        if self.trail_demo.wake.is_some() {
            return;
        }
        self.trail_demo.wake = Some(cx.spawn(async move |this, cx| {
            loop {
                let Ok(wait) = this.update(cx, |this, cx| {
                    let wait = this.sample_wake_in(cx);
                    if wait.is_none() {
                        this.trail_demo.wake = None;
                    }
                    wait
                }) else {
                    return;
                };
                let Some(wait) = wait else { return };
                cx.background_executor().timer(wait).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
            }
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use unicode_width::UnicodeWidthStr;

    #[test]
    fn the_pieces_are_every_glyph_of_every_line_once_and_never_overlap() {
        for (row, line) in demo::LINES.iter().enumerate() {
            let own: Vec<&Piece> = pieces().iter().filter(|piece| piece.row == row).collect();
            let joined: String = own.iter().map(|piece| piece.text.as_str()).collect();
            let wanted: String = line.chars().filter(|ch| *ch != ' ').collect();
            assert_eq!(joined, wanted, "row {row}: the pieces are the glyphs of the line, in order");
            let mut end = 0;
            for piece in own {
                let cells = UnicodeWidthStr::width(piece.text.as_str());
                assert!(piece.column >= end, "row {row}: {:?} begins inside the piece before it", piece.text);
                assert_eq!(glyph_at(row, piece.column).map(|(ch, ..)| ch), piece.text.chars().next(), "row {row}: a piece begins on its first glyph");
                assert!(piece.cells == 1 || piece.text.chars().count() == 1, "a wide glyph is a piece of its own");
                end = piece.column + cells;
            }
            assert!(end <= UnicodeWidthStr::width(*line), "row {row}: the last piece ends with the line");
        }
    }

    #[test]
    fn marks_and_the_selection_lie_on_their_lines_and_a_cell_has_one_say() {
        for (at, mark) in MARKS.iter().enumerate() {
            assert!(mark.row < demo::LINES.len() && mark.from < mark.to && mark.to <= UnicodeWidthStr::width(demo::LINES[mark.row]), "mark {at} lies on its line");
            for other in &MARKS[at + 1..] {
                assert!(other.row != mark.row || other.to <= mark.from || mark.to <= other.from, "marks {at} and {:?} meet", other.from);
            }
        }
        let (row, from, to) = SELECTED;
        assert!(row < demo::LINES.len() && from < to && to <= UnicodeWidthStr::width(demo::LINES[row]));
        let words: String = pieces().iter().filter(|piece| piece.row == row && piece.wear.selected).map(|piece| piece.text.as_str()).collect::<Vec<_>>().join(" ");
        assert_eq!(words, "few words", "the selection is on whole words, so that the selected words are the words that were meant");
    }

    #[test]
    fn the_box_holds_whole_lines_only_and_a_large_font_keeps_the_last_ones() {
        let lines = demo::LINES.len();
        assert_eq!(lines_that_fit(HEIGHT, 12.0, 17.0, lines), lines, "at the usual size every line stands in the box");
        assert_eq!(lines_that_fit(HEIGHT, 16.0, 24.0, lines), 4, "a box that holds four lines to the point holds four");
        assert_eq!(lines_that_fit(HEIGHT, 16.0, 25.0, lines), 3, "and a part of a fourth is no line");
        assert_eq!(lines_that_fit(HEIGHT, 16.0, 400.0, lines), 1, "one line is always shown, cut or not");
        assert_eq!(lines_that_fit(HEIGHT, 0.0, 1.0, lines), lines, "never more than there are");
        assert_eq!(lines_that_fit(10.0, 12.0, 17.0, lines), 1, "a box with no room at all still shows one");
    }

    #[test]
    fn a_glyph_is_found_by_either_of_its_cells_and_a_blank_past_the_text_has_none() {
        assert_eq!(glyph_at(3, 5), Some(('\u{65e5}', 5, 2)));
        assert_eq!(glyph_at(3, 6), Some(('\u{65e5}', 5, 2)), "the second cell of a wide glyph is on that glyph");
        assert_eq!(glyph_at(3, 7), Some(('\u{672c}', 7, 2)));
        assert_eq!(glyph_at(0, 0), Some(('T', 0, 1)));
        assert_eq!(glyph_at(5, 15), None, "the cursor of the prompt stands past the text");
        assert_eq!(glyph_at(99, 0), None);
    }
}
