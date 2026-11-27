//! The ground of a pane: what its padding and its head are painted with while a program has painted the whole screen in one colour
//! (`match_program_background`), and what the band round the cells is painted with (`padding_colour`: `extend` carries the colour of the cell
//! at the edge of each row and column out into it, `carried` and `band` below).
//!
//! An editor on the alternate screen often gives every cell of the screen, to the last column and the last row, one background of its own.
//! The pane's own colour then shows round it as a band 12 points wide, and the head over the band is another colour than the screen under
//! it. With the key on, the pane wears the program's colour for as long as the program is on its alternate screen and every cell of the
//! edge of the screen has that one background, and has its own colour back the moment the program leaves.
//!
//! What is looked at is the cells as the pane draws them (`element.rs` hands the edge over: nothing here reads the program's output and
//! the cells are never changed), once for a frame that is drawn and no oftener than `RESCAN` when nothing is waiting. A colour is taken at
//! once where the pane wore none; any other change (a colour for another, or for none, while the program is still on its screen) has to
//! stand for `SETTLE` first, so that a program that repaints through a half-drawn screen, or fades one, does not flicker the pane. A
//! pane that wore a colour of another look of the window does not wear it any more: it takes what the screen says in the new palette.
//!
//! A RESIZE is its own case (b4265, Rex Beta's `resizeSettleDuration`): the program is told the new size and draws its screen again, and for a
//! while the cells at the edge say nothing. For `RESIZE_SETTLE` after the grid changed size the pane keeps what it wears when the edge goes
//! blank, and the band keeps the strips it had (laid again on the grid as it is now), so the redraw does not flash the padding and the head
//! through the pane's own colour. Where the pane has both a colour and a band, the band is what is drawn over the colour in every frame, so the
//! extended colour is the one that shows. A change of colour for another, and a program that leaves its screen, are not held.

use crate::config::{PaddingColour, TerminalConfig};
use crate::theme::{TermPalette, Theme, contrast};
use gpui_kit::{Bounds, Hsla, Pixels, point, px, size};
use std::time::{Duration, Instant};

/// A room for the tests of `band` to hand it: 12 at the two sides and 10 under the last row. It is not what a pane has where the file says nothing
/// (`config::PADDING_USUAL` and `config::PADDING_Y_USUAL`): `pane_view.rs` lays the body out with the room that the setting gives and `band` is handed
/// that same room, so these two only fix the numbers that its tests count with. Only the tests read them, so a build that is not a test does not
/// carry them.
#[cfg(test)]
const PAD_X: f32 = 12.0;
#[cfg(test)]
const PAD_BOTTOM: f32 = 10.0;

/// How long a change of what the edge says has to stand before the pane follows it (a colour for another, or for none), and the most that a
/// look at the edge asks for: the change is looked at again after this long, drawn or not.
pub const SETTLE: Duration = Duration::from_millis(120);

/// How long a pane holds what it wears after its grid was made another size (b4265): a program that is told of the new size draws its screen again, and the cells at the edge that the redraw has not
/// reached say nothing for a moment. Longer than `SETTLE`, which still decides every change that is not that.
pub const RESIZE_SETTLE: Duration = Duration::from_millis(500);

/// How soon the edge is read again when nothing is waiting: a screen that is drawn sixty times a second is read about sixteen times.
pub const RESCAN: Duration = Duration::from_millis(60);

/// The least that the words of the head are read at on a colour that is not the pane's own, where the pane's own colour reads less than that
/// (a look whose quiet words are softer than this keeps what it has, and no less).
const HEAD_LEAST: f32 = 3.0;

/// What `padding_colour` asks of the band round a pane's cells (b3174: three words, as the Ghostty family says them).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Extend {
    /// `background`: the band is the pane's own colour.
    #[default]
    Off,
    /// `extend`: the colours of the edge cells run out into the band, except what is only a mark (`without_marks`).
    Checked,
    /// `extend-always`: every edge cell's colour does, with none of those checks.
    Always,
}

impl Extend {
    /// Whether anything is carried out into the band at all.
    pub fn is_on(self) -> bool {
        self != Extend::Off
    }
}

/// The keys of `[terminal]` that are about the ground, as the window hands them to each pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keys {
    /// `match_program_background`.
    pub follow: bool,
    /// `match_program_head`: the head wears what the band wears (where its words can be read on it: `head_wears`).
    pub head: bool,
    /// `padding_colour`.
    pub extend: Extend,
}

impl Keys {
    /// What the config says.
    pub fn of(config: &TerminalConfig) -> Keys {
        Keys {
            follow: config.match_program_background,
            head: config.match_program_head,
            extend: match config.padding_colour {
                PaddingColour::Background => Extend::Off,
                PaddingColour::Extend => Extend::Checked,
                PaddingColour::ExtendAlways => Extend::Always,
            },
        }
    }
}

impl Default for Keys {
    /// What a config that says nothing says: the pane's own colour.
    fn default() -> Keys {
        Keys::of(&TerminalConfig::default())
    }
}

/// The one colour that every cell of the edge of a screen of `cols` by `rows` has for a background, or none: `bg(row, col)` is what the cell
/// is painted with, and none for a cell that has the pane's own colour (a program that paints only some of its edge has no one colour). The
/// middle of the screen is not looked at: what the padding touches is the edge.
pub fn edge_colour(cols: usize, rows: usize, bg: impl Fn(usize, usize) -> Option<Hsla>) -> Option<Hsla> {
    if cols == 0 || rows == 0 {
        return None;
    }
    let first = bg(0, 0)?;
    let same = |row: usize, col: usize| bg(row, col) == Some(first);
    // The corners first: most screens are out at the first of them.
    if !(same(0, cols - 1) && same(rows - 1, 0) && same(rows - 1, cols - 1)) {
        return None;
    }
    let whole = (0..cols).all(|col| same(0, col) && same(rows - 1, col)) && (0..rows).all(|row| same(row, 0) && same(row, cols - 1));
    whole.then_some(first)
}

/// What a look at the edge came to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// What the pane wears is not what it wore: the window draws the head and the padding again.
    pub changed: bool,
    /// The edge is to be looked at again after this long, drawn or not: a change is waiting to stand, or a look was too soon after the last.
    pub again_in: Option<Duration>,
}

/// What a pane keeps of its ground: the keys, the colour it wears, and what is waiting to be worn.
#[derive(Default)]
pub struct Ground {
    pub keys: Keys,
    /// What `extend` painted into the band in the last frame, as the element hands it over: none while the band is the pane's own colour. The
    /// window tests read it.
    pub painted: Vec<(Bounds<Pixels>, Hsla)>,
    /// The colour of the program's screen that the pane wears, in the palette `palette` says.
    worn: Option<Hsla>,
    /// The palette of the window that `worn` was taken in: a colour of the cells is of the palette that made it.
    palette: Option<TermPalette>,
    /// What the edge said, and since when, for a change that is waiting to stand.
    pending: Option<(Option<Hsla>, Instant)>,
    /// When the edge was last read.
    read: Option<Instant>,
    /// The grid of the pane in the frame before (columns, rows), and when it last became another one: a resize, which begins the hold of `RESIZE_SETTLE`.
    grid: Option<(usize, usize)>,
    resized: Option<Instant>,
    /// What the band carried the last time it carried anything, for the hold: strips of rows and columns, laid again on the grid by `band`.
    kept: Option<Carried>,
}

impl Ground {
    /// The keys that a change of the settings gives: a pane that is no longer to follow its program has what it wore taken back at once (the
    /// answer says whether that was something), and one that is to follow reads its program's screen at the next frame.
    pub fn set_keys(&mut self, keys: Keys) -> bool {
        self.keys = keys;
        self.pending = None;
        self.read = None;
        self.kept = None;
        if !keys.extend.is_on() {
            self.painted.clear();
        }
        if keys.follow { false } else { self.worn.take().is_some() }
    }

    /// The colour the pane wears in this palette: none for a pane that wears nothing, and for one whose colour is of another palette.
    pub fn worn(&self, palette: &TermPalette) -> Option<Hsla> {
        self.worn.filter(|_| self.palette.as_ref() == Some(palette))
    }

    /// The pane's grid in this frame, `grid` as (columns, rows): a grid that is not the one of the frame before is a resize, which holds what the pane wears for `RESIZE_SETTLE` (`look`,
    /// `hold_band`). The first frame is no resize.
    pub fn resized(&mut self, now: Instant, grid: (usize, usize)) {
        if self.grid.is_some_and(|before| before != grid) {
            self.resized = Some(now);
        }
        self.grid = Some(grid);
    }

    /// How much of the hold of a resize is left at `now`: none when the pane was not made another size within `RESIZE_SETTLE`.
    fn hold_left(&self, now: Instant) -> Option<Duration> {
        let since = now.saturating_duration_since(self.resized?);
        RESIZE_SETTLE.checked_sub(since).filter(|left| !left.is_zero())
    }

    /// What the band carries in this frame: `carried`, or, while the hold of a resize is on, the pane is on its alternate screen and the cells at the edge say nothing, what the band carried
    /// before. The strips are rows and columns of cells, so `band` lays them on the grid the pane has now and never on the pixels of the old one. With the answer comes how long to wait before the
    /// edge is looked at again, where something was held.
    pub fn hold_band(&mut self, now: Instant, alternate: bool, carried: Carried) -> (Carried, Option<Duration>) {
        if !carried.is_empty() {
            self.kept = Some(carried.clone());
            return (carried, None);
        }
        match (self.hold_left(now).filter(|_| alternate), self.kept.as_ref()) {
            (Some(left), Some(kept)) => (kept.clone(), Some(left)),
            _ => {
                self.kept = None;
                (carried, None)
            }
        }
    }

    /// A look at the pane's screen at `now`: whether it is on its alternate screen (`alternate`), and, asked only when the edge is to be read,
    /// the colour that the whole edge has (`edge`). A pane that is not to follow the program, or whose program has left, wears nothing at once.
    pub fn look(&mut self, now: Instant, palette: &TermPalette, alternate: bool, edge: impl FnOnce() -> Option<Hsla>) -> Look {
        let same_palette = self.palette.as_ref() == Some(palette);
        self.palette = Some(*palette);
        if !self.keys.follow || !alternate {
            self.pending = None;
            self.read = None;
            return Look { changed: self.worn.take().is_some(), again_in: None };
        }
        // A colour of the old palette is let go, and what the screen says now, in the new, is taken at once (the window is drawn again
        // for its new look, so the let-go itself asks for nothing).
        let mut changed = false;
        if !same_palette {
            changed = self.worn.take().is_some();
            self.pending = None;
            self.read = None;
        }
        if self.pending.is_none()
            && let Some(at) = self.read
        {
            let since = now.saturating_duration_since(at);
            if since < RESCAN {
                return Look { changed, again_in: Some(RESCAN - since) };
            }
        }
        self.read = Some(now);
        let seen = edge();
        if seen == self.worn {
            self.pending = None;
            return Look { changed, again_in: None };
        }
        if self.worn.is_none() {
            // A pane that wears nothing has nothing to flicker from: the colour is taken as soon as the whole edge has it.
            self.worn = seen;
            self.pending = None;
            return Look { changed: true, again_in: None };
        }
        // A pane that was made another size a moment ago and whose edge says nothing is a program that draws its screen again: what it wears is kept until the hold is over, and the edge is looked
        // at again then. A colour for another colour is a change of the program's own and goes by the settle.
        if seen.is_none()
            && let Some(left) = self.hold_left(now)
        {
            self.pending = None;
            return Look { changed, again_in: Some(left) };
        }
        match self.pending {
            Some((then, since)) if then == seen => {
                let stood = now.saturating_duration_since(since);
                if stood >= SETTLE {
                    self.worn = seen;
                    self.pending = None;
                    Look { changed: true, again_in: None }
                } else {
                    Look { changed, again_in: Some(SETTLE - stood) }
                }
            }
            _ => {
                self.pending = Some((seen, now));
                Look { changed, again_in: Some(SETTLE) }
            }
        }
    }
}

/// One stretch of the band that `extend` paints: from the row or the column `from` up to `to` (not itself), all of one colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    pub from: usize,
    pub to: usize,
    pub colour: Hsla,
}

/// The colours of the edge cells that `extend` carries out into the band: the first cell of each row for the left, the last cell of each row for
/// the right, and the last row's cell of each column for the bottom. A cell that has the pane's own colour carries nothing out (the band stays
/// the pane's there), and neighbours of one colour are one strip.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Carried {
    pub left: Vec<Strip>,
    pub right: Vec<Strip>,
    pub bottom: Vec<Strip>,
}

impl Carried {
    /// Whether nothing at all is carried out (a screen with no edge colour to carry, which the hold of a resize does not take for a change).
    pub fn is_empty(&self) -> bool {
        self.left.is_empty() && self.right.is_empty() && self.bottom.is_empty()
    }
}

/// What `extend` carries out of a screen of `cols` by `rows` cells: `bg(row, col)` is what the cell is painted with, and none for a cell that has
/// the pane's own colour. Only the edge is looked at: `rows` and `cols` cells twice and `cols` once.
pub fn carried(cols: usize, rows: usize, bg: impl Fn(usize, usize) -> Option<Hsla>) -> Carried {
    let mut out = Carried::default();
    if cols == 0 || rows == 0 {
        return out;
    }
    out.left = strips(rows, |row| bg(row, 0));
    out.right = strips(rows, |row| bg(row, cols - 1));
    out.bottom = strips(cols, |col| bg(rows - 1, col));
    out
}

/// What `extend` carries out of the same screen (`extend-always` carries what `carried` finds, with none of these checks): an edge cell that no
/// neighbour shares its colour with (the cell to its left or right, the one above or under it) is a mark, a lone highlighted letter or a
/// cursor's cell, and not part of a status line, a gutter or a panel, and a band that takes the colour of one cell looks like a fault, so there
/// the band stays the pane's own colour. A cell that has a neighbour of its colour is carried as it is, so a status line of one row still runs on
/// to the edge at both of its ends, and a gutter down the side still runs on to the edge of the pane.
pub fn carried_checked(cols: usize, rows: usize, bg: impl Fn(usize, usize) -> Option<Hsla>) -> Carried {
    let panel = |row: usize, col: usize| {
        let own = bg(row, col)?;
        let shares = |row: Option<usize>, col: Option<usize>| match (row, col) {
            (Some(row), Some(col)) if row < rows && col < cols => bg(row, col) == Some(own),
            _ => false,
        };
        (shares(Some(row), col.checked_sub(1)) || shares(Some(row), Some(col + 1)) || shares(row.checked_sub(1), Some(col)) || shares(Some(row + 1), Some(col)))
            .then_some(own)
    };
    carried(cols, rows, panel)
}

/// Whether the head of a pane wears `ground`, the colour its program gave the card: when `match_program_head` is on and the words of the head can
/// be read on it (`head_reads_on`). A head that does not wear it keeps the pane's own colour while the band under it wears the program's.
pub fn head_wears(keys: &Keys, theme: &Theme, ground: Hsla) -> bool {
    keys.head && head_reads_on(theme, ground)
}

/// The runs of one colour along a line of `len` cells, a cell with no colour ending a run.
fn strips(len: usize, colour: impl Fn(usize) -> Option<Hsla>) -> Vec<Strip> {
    let mut out: Vec<Strip> = Vec::new();
    for at in 0..len {
        let Some(colour) = colour(at) else { continue };
        match out.last_mut() {
            Some(last) if last.to == at && last.colour == colour => last.to = at + 1,
            _ => out.push(Strip { from: at, to: at + 1, colour }),
        }
    }
    out
}

/// The rectangles that paint what `carried` says into the band round a screen of `cols` by `rows` cells of `cell` (width, height) points that
/// stand in `bounds`, the rows drawn `shift` points lower than their line (pixel scrolling). The left and the right strips stand beside their
/// rows, in the band at the sides and in what the cells do not fill of the width; the bottom strips stand under their columns, in what the
/// cells do not fill of the height and in the band under it. The band's corners are not painted: they stay the pane's own colour, where the
/// pane's corner is round. What would stand above or under the body (a row that the pixel scrolling has moved out of it) is cut off.
/// `room` is the padding the pane has: at its sides and under its last row (`terminal.padding_x` and `padding_y`, held to their range),
/// so a band that is 20 points wide is painted 20 points wide.
pub fn band(carried: &Carried, bounds: Bounds<Pixels>, cell: (f32, f32), grid: (usize, usize), shift: f32, room: (f32, f32)) -> Vec<(Bounds<Pixels>, Hsla)> {
    let (cell_w, cell_h) = cell;
    let (side, foot) = room;
    let (cols, rows) = grid;
    let (left, top) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let (right, bottom) = (left + width, top + height);
    let (grid_right, grid_bottom) = (left + cols as f32 * cell_w, top + rows as f32 * cell_h + shift);
    let rect = |x: f32, y: f32, w: f32, h: f32| Bounds::new(point(px(x), px(y)), size(px(w), px(h)));
    let mut out = Vec::with_capacity(carried.left.len() + carried.right.len() + carried.bottom.len());
    let along_rows = |strip: &Strip| ((top + strip.from as f32 * cell_h + shift).max(top), (top + strip.to as f32 * cell_h + shift).min(bottom));
    for strip in &carried.left {
        let (from, to) = along_rows(strip);
        if to > from {
            out.push((rect(left - side, from, side, to - from), strip.colour));
        }
    }
    for strip in &carried.right {
        let (from, to) = along_rows(strip);
        if to > from {
            out.push((rect(grid_right, from, (right + side - grid_right).max(0.0), to - from), strip.colour));
        }
    }
    let under = grid_bottom.min(bottom);
    for strip in &carried.bottom {
        let from = left + strip.from as f32 * cell_w;
        // The last column's colour runs on to the edge of the body, where the cells stop short of it.
        let to = if strip.to >= cols { right } else { left + strip.to as f32 * cell_w };
        if to > from && bottom + foot > under {
            out.push((rect(from, under, to - from, bottom + foot - under), strip.colour));
        }
    }
    out
}

/// Whether the words of the head can be read on `ground`: each of the three tones of text of the window reads on it as well as it does on the
/// pane's own colour, or at 3 to 1, whichever is less. A head that cannot keeps the pane's own colour while the band under it wears the program's
/// (a white editor in a dark window has a dark head, and no word of it is lost).
pub fn head_reads_on(theme: &Theme, ground: Hsla) -> bool {
    let card = Hsla { a: 1.0, ..theme.card };
    let ground = Hsla { a: 1.0, ..ground };
    [theme.text, theme.text_dim, theme.text_faint].iter().all(|ink| contrast(*ink, ground) >= contrast(*ink, card).min(HEAD_LEAST))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Appearance;
    use gpui_kit::{hsla, rgb};

    fn colour(hex: u32) -> Hsla {
        rgb(hex).into()
    }

    /// A screen of `cols` by `rows` in which every cell has the colour of `paint(row, col)`.
    fn screen(cols: usize, rows: usize, paint: impl Fn(usize, usize) -> Option<Hsla>) -> Option<Hsla> {
        edge_colour(cols, rows, paint)
    }

    fn follow() -> Ground {
        Ground { keys: Keys { follow: true, ..Keys::default() }, ..Ground::default() }
    }

    fn palette() -> TermPalette {
        Theme::new(Appearance::Dark).term
    }

    #[test]
    fn a_screen_painted_in_one_colour_has_it_for_its_edge() {
        let ink = colour(0x1e1e2e);
        assert_eq!(screen(80, 24, |_, _| Some(ink)), Some(ink));
        // The middle of the screen is not looked at: a program that paints its edge only has the colour of the edge.
        assert_eq!(screen(80, 24, |row, col| (row == 0 || col == 0 || row == 23 || col == 79).then_some(ink)), Some(ink));
    }

    #[test]
    fn one_cell_of_another_colour_or_of_none_anywhere_on_the_edge_is_no_edge_colour() {
        let (ink, other) = (colour(0x1e1e2e), colour(0x1e1e2f));
        for (row, col) in [(0, 0), (0, 40), (0, 79), (12, 0), (12, 79), (23, 0), (23, 40), (23, 79)] {
            assert_eq!(screen(80, 24, |r, c| Some(if (r, c) == (row, col) { other } else { ink })), None, "another colour at {row},{col}");
            assert_eq!(screen(80, 24, |r, c| ((r, c) != (row, col)).then_some(ink)), None, "none at {row},{col}");
        }
    }

    #[test]
    fn a_gradient_has_no_edge_colour_whichever_way_it_runs() {
        let step = |n: usize| hsla(0.6, 0.3, 0.1 + n as f32 * 0.01, 1.0);
        assert_eq!(screen(80, 24, |row, _| Some(step(row))), None, "down the rows");
        assert_eq!(screen(80, 24, |_, col| Some(step(col % 60))), None, "along the columns");
        assert_eq!(screen(80, 24, |row, col| Some(step(row + col))), None, "corner to corner");
    }

    #[test]
    fn a_screen_with_nothing_painted_or_with_no_size_has_none() {
        assert_eq!(screen(80, 24, |_, _| None), None);
        assert_eq!(screen(0, 24, |_, _| Some(colour(0x112233))), None);
        assert_eq!(screen(80, 0, |_, _| Some(colour(0x112233))), None);
    }

    #[test]
    fn the_smallest_screens_are_looked_at_as_well() {
        let ink = colour(0x112233);
        assert_eq!(screen(1, 1, |_, _| Some(ink)), Some(ink));
        assert_eq!(screen(2, 1, |_, _| Some(ink)), Some(ink));
        assert_eq!(screen(1, 5, |_, _| Some(ink)), Some(ink));
        // The cell that is not read is not asked for.
        let read = std::cell::Cell::new(0);
        let _ = edge_colour(200, 60, |_, _| {
            read.set(read.get() + 1);
            None
        });
        assert_eq!(read.get(), 1, "a screen with no colour in its first cell is out at once");
    }

    #[test]
    fn a_pane_takes_the_colour_the_moment_the_whole_edge_has_it_and_gives_it_back_the_moment_the_program_leaves() {
        let (mut ground, palette, start) = (follow(), palette(), Instant::now());
        let ink = colour(0x1e1e2e);
        let look = ground.look(start, &palette, true, || Some(ink));
        assert_eq!((look.changed, ground.worn(&palette)), (true, Some(ink)), "a program that paints begins to be worn at once");
        // The same screen at the next frame says nothing new.
        let again = ground.look(start + SETTLE, &palette, true, || Some(ink));
        assert_eq!((again.changed, again.again_in), (false, None));
        // The program leaves, in the middle of what would have been a wait: its colour goes now.
        let left = ground.look(start + SETTLE + Duration::from_millis(1), &palette, false, || panic!("not read off the alternate screen"));
        assert_eq!((left.changed, ground.worn(&palette)), (true, None));
        let nothing = ground.look(start + SETTLE * 3, &palette, false, || panic!("not read off the alternate screen"));
        assert_eq!((nothing.changed, nothing.again_in), (false, None));
    }

    #[test]
    fn a_pane_that_is_not_asked_to_follow_never_wears_anything_and_reads_nothing() {
        let (mut ground, palette) = (Ground::default(), palette());
        assert!(!ground.keys.follow, "off is today");
        let look = ground.look(Instant::now(), &palette, true, || panic!("the edge is not read while the key is off"));
        assert_eq!((look, ground.worn(&palette)), (Look::default(), None));
    }

    #[test]
    fn a_change_that_does_not_stand_for_the_settle_is_not_followed_and_one_that_does_is() {
        let (mut ground, palette, start) = (follow(), palette(), Instant::now());
        let (one, two) = (colour(0x1e1e2e), colour(0x282c34));
        ground.look(start, &palette, true, || Some(one));
        // Another colour, and the screen goes back before it has stood: nothing changed for the person.
        let at = start + RESCAN * 2;
        let waits = ground.look(at, &palette, true, || Some(two));
        assert_eq!((waits.changed, waits.again_in), (false, Some(SETTLE)));
        assert_eq!(ground.worn(&palette), Some(one));
        let back = ground.look(at + RESCAN, &palette, true, || Some(one));
        assert_eq!((back.changed, ground.worn(&palette)), (false, Some(one)), "a repaint through another colour and back left no mark");
        // A colour that stands is worn, after the settle and not before.
        let from = at + RESCAN * 3;
        ground.look(from, &palette, true, || Some(two));
        let early = ground.look(from + SETTLE / 2, &palette, true, || Some(two));
        assert_eq!((early.changed, early.again_in), (false, Some(SETTLE / 2)));
        let stood = ground.look(from + SETTLE, &palette, true, || Some(two));
        assert_eq!((stood.changed, ground.worn(&palette)), (true, Some(two)));
    }

    #[test]
    fn an_edge_that_stops_being_one_colour_while_the_program_stays_is_followed_only_after_the_settle() {
        let (mut ground, palette, start) = (follow(), palette(), Instant::now());
        let ink = colour(0x1e1e2e);
        ground.look(start, &palette, true, || Some(ink));
        // A half-drawn screen: the edge is none, for a frame or two.
        let torn = ground.look(start + RESCAN * 2, &palette, true, || None);
        assert_eq!((torn.changed, torn.again_in, ground.worn(&palette)), (false, Some(SETTLE), Some(ink)));
        let whole = ground.look(start + RESCAN * 3, &palette, true, || Some(ink));
        assert_eq!((whole.changed, ground.worn(&palette)), (false, Some(ink)));
        // One that stays torn is the program's screen now: the pane goes back to its own colour, once.
        let from = start + RESCAN * 6;
        ground.look(from, &palette, true, || None);
        let gone = ground.look(from + SETTLE, &palette, true, || None);
        assert_eq!((gone.changed, ground.worn(&palette)), (true, None));
    }

    #[test]
    fn the_edge_is_read_no_oftener_than_the_rescan_when_nothing_is_waiting_and_a_wake_is_asked_for() {
        let (mut ground, palette, start) = (follow(), palette(), Instant::now());
        let ink = colour(0x1e1e2e);
        ground.look(start, &palette, true, || Some(ink));
        let read = std::cell::Cell::new(0);
        let mut at = start;
        for _ in 0..29 {
            at += Duration::from_millis(2);
            let look = ground.look(at, &palette, true, || {
                read.set(read.get() + 1);
                Some(ink)
            });
            assert!(!look.changed && look.again_in.is_some_and(|wait| wait <= RESCAN), "{look:?}");
        }
        assert_eq!(read.get(), 0, "twenty-nine frames in 58 ms read the edge none of the times");
        let late = ground.look(start + RESCAN, &palette, true, || {
            read.set(read.get() + 1);
            Some(ink)
        });
        assert_eq!((read.get(), late), (1, Look::default()), "and the first one after the rescan reads it");
    }

    #[test]
    fn a_new_palette_lets_go_of_the_old_colour_at_once_and_takes_what_the_screen_says_in_the_new_one() {
        let (mut ground, dark, start) = (follow(), palette(), Instant::now());
        let light = Theme::new(Appearance::Light).term;
        let ink = colour(0x1e1e2e);
        ground.look(start, &dark, true, || Some(ink));
        assert_eq!(ground.worn(&light), None, "a colour of one look is not worn in another, before any frame has been drawn");
        let new = colour(0xfdf6e3);
        let look = ground.look(start + Duration::from_millis(5), &light, true, || Some(new));
        assert_eq!((look.changed, ground.worn(&light), ground.worn(&dark)), (true, Some(new), None));
    }

    #[test]
    fn two_panes_have_a_ground_each() {
        let (mut first, mut second, palette, start) = (follow(), follow(), palette(), Instant::now());
        let (one, two) = (colour(0x1e1e2e), colour(0xfdf6e3));
        first.look(start, &palette, true, || Some(one));
        second.look(start, &palette, true, || Some(two));
        assert_eq!((first.worn(&palette), second.worn(&palette)), (Some(one), Some(two)));
        // One program leaves; the other is not told.
        first.look(start + SETTLE, &palette, false, || None);
        assert_eq!((first.worn(&palette), second.worn(&palette)), (None, Some(two)));
    }

    #[test]
    fn the_head_keeps_the_pane_colour_where_its_words_could_not_be_read_on_the_programs() {
        for appearance in [Appearance::Dark, Appearance::Light] {
            let theme = Theme::new(appearance);
            // The pane's own colour reads as well as it always did: it is the one that is never worse than itself.
            assert!(head_reads_on(&theme, theme.card), "{appearance:?}: the pane's own colour");
            // A ground of the colour of the words themselves is the worst that there is.
            assert!(!head_reads_on(&theme, theme.text), "{appearance:?}: a ground as light as the words on a dark window, or as dark as the words on a light one");
        }
        let dark = Theme::new(Appearance::Dark);
        assert!(head_reads_on(&dark, colour(0x1e1e2e)), "an editor's dark ground under a dark head");
        assert!(!head_reads_on(&dark, colour(0xffffff)), "a white editor under the words of a dark window");
        let light = Theme::new(Appearance::Light);
        assert!(head_reads_on(&light, colour(0xfdf6e3)), "an editor's light ground under a light head");
        assert!(!head_reads_on(&light, colour(0x000000)), "a black editor under the words of a light window");
    }

    #[test]
    fn the_keys_are_read_from_the_config_and_off_is_what_a_file_that_says_nothing_has() {
        assert!(!Keys::default().follow);
        let config = crate::config::Config::parse("[terminal]\nmatch_program_background = true\n").unwrap();
        assert!(Keys::of(&config.terminal).follow);
        assert!(!Keys::of(&crate::config::Config::parse("").unwrap().terminal).follow);
    }

    #[test]
    fn a_pane_told_to_stop_following_gives_its_colour_back_at_once_and_one_told_to_follow_reads_at_its_next_frame() {
        let (mut ground, palette, start) = (follow(), palette(), Instant::now());
        let ink = colour(0x1e1e2e);
        ground.look(start, &palette, true, || Some(ink));
        assert!(!ground.set_keys(Keys { follow: true, ..Keys::default() }), "the same word again lets go of nothing");
        assert_eq!(ground.worn(&palette), Some(ink));
        assert!(ground.set_keys(Keys { follow: false, ..Keys::default() }), "a colour that was worn is let go");
        assert_eq!(ground.worn(&palette), None);
        assert!(!ground.set_keys(Keys { follow: false, ..Keys::default() }), "and there is nothing to let go of the second time");
        // On again: the next frame reads the edge, however soon it is after the one before.
        ground.set_keys(Keys { follow: true, ..Keys::default() });
        let look = ground.look(start + Duration::from_millis(1), &palette, true, || Some(ink));
        assert_eq!((look.changed, ground.worn(&palette)), (true, Some(ink)));
    }

    // ---- the hold after a resize (b4265) ---------------------------------------------------------------------------------------------------

    #[test]
    fn a_pane_keeps_what_it_wears_when_its_edge_goes_blank_after_a_resize_and_lets_go_when_the_hold_is_over() {
        let (mut ground, palette, start) = (follow(), palette(), Instant::now());
        let ink = colour(0x1e1e2e);
        ground.resized(start, (80, 24));
        ground.look(start, &palette, true, || Some(ink));
        // The pane is made another size and the program has not drawn its screen again: the edge says nothing.
        let drag = start + Duration::from_secs(2);
        ground.resized(drag, (90, 24));
        let held = ground.look(drag + RESCAN, &palette, true, || None);
        assert_eq!((held.changed, ground.worn(&palette)), (false, Some(ink)));
        assert_eq!(held.again_in, Some(RESIZE_SETTLE - RESCAN), "the edge is looked at again when the hold is over");
        // Past what the settle alone would allow, the hold still keeps it: that is what changed.
        let late = ground.look(drag + SETTLE * 3, &palette, true, || None);
        assert_eq!((late.changed, ground.worn(&palette)), (false, Some(ink)));
        // The program draws its screen again and the edge has its colour: nothing changed for the person, and nothing is waiting.
        let drawn = ground.look(drag + SETTLE * 3 + RESCAN, &palette, true, || Some(ink));
        assert_eq!((drawn.changed, drawn.again_in, ground.worn(&palette)), (false, None, Some(ink)));
        // A screen that stays blank after the hold is the program's own: the settle decides then, as it always did.
        let over = drag + RESIZE_SETTLE;
        let waits = ground.look(over, &palette, true, || None);
        assert_eq!((waits.changed, waits.again_in), (false, Some(SETTLE)));
        let gone = ground.look(over + SETTLE, &palette, true, || None);
        assert_eq!((gone.changed, ground.worn(&palette)), (true, None));
    }

    #[test]
    fn a_colour_for_another_colour_after_a_resize_goes_by_the_settle_and_a_program_that_leaves_is_not_held() {
        let (mut ground, palette, start) = (follow(), palette(), Instant::now());
        let (one, two) = (colour(0x1e1e2e), colour(0x282c34));
        ground.resized(start, (80, 24));
        ground.look(start, &palette, true, || Some(one));
        ground.resized(start + SETTLE, (80, 30));
        let at = start + SETTLE + RESCAN;
        let waits = ground.look(at, &palette, true, || Some(two));
        assert_eq!((waits.changed, waits.again_in), (false, Some(SETTLE)), "the settle, not the hold");
        let stood = ground.look(at + SETTLE, &palette, true, || Some(two));
        assert_eq!((stood.changed, ground.worn(&palette)), (true, Some(two)));
        // The program leaves its screen in the middle of a hold: the pane's own colour is back at once.
        ground.resized(at + SETTLE * 2, (80, 24));
        let left = ground.look(at + SETTLE * 2 + RESCAN, &palette, false, || panic!("not read off the alternate screen"));
        assert_eq!((left.changed, ground.worn(&palette)), (true, None));
    }

    #[test]
    fn the_first_frame_and_a_grid_that_stays_are_no_resize_and_hold_nothing() {
        let (mut ground, palette, start) = (follow(), palette(), Instant::now());
        let ink = colour(0x1e1e2e);
        ground.resized(start, (80, 24));
        ground.look(start, &palette, true, || Some(ink));
        ground.resized(start + RESCAN, (80, 24));
        ground.look(start + RESCAN * 2, &palette, true, || None);
        let gone = ground.look(start + RESCAN * 2 + SETTLE, &palette, true, || None);
        assert_eq!((gone.changed, ground.worn(&palette)), (true, None), "nothing was held: the settle alone decided");
    }

    #[test]
    fn a_drag_that_goes_on_keeps_the_hold_to_half_a_second_after_its_last_step() {
        let (mut ground, palette, start) = (follow(), palette(), Instant::now());
        let ink = colour(0x1e1e2e);
        ground.resized(start, (80, 24));
        ground.look(start, &palette, true, || Some(ink));
        for step in 1..=4 {
            ground.resized(start + Duration::from_millis(300 * step), (80 + step as usize, 24));
        }
        // The first step is 1.3 s back and the last 0.4 s: the hold counts from the last.
        let now = start + Duration::from_millis(1600);
        let held = ground.look(now, &palette, true, || None);
        assert_eq!((held.changed, held.again_in, ground.worn(&palette)), (false, Some(RESIZE_SETTLE - Duration::from_millis(400)), Some(ink)));
    }

    #[test]
    fn the_band_keeps_its_strips_through_the_hold_of_a_resize_on_the_alternate_screen_and_nowhere_else() {
        let start = Instant::now();
        let edge = carried(80, 24, |_, _| Some(colour(0x1e1e2e)));
        let with_strips = || {
            let mut ground = Ground::default();
            ground.resized(start, (80, 24));
            let (same, wait) = ground.hold_band(start, true, edge.clone());
            assert_eq!((same == edge, wait), (true, None), "a band that has strips is what it is");
            ground.resized(start + SETTLE, (90, 30));
            ground
        };
        let blank = Carried::default;
        let mut ground = with_strips();
        let (held, wait) = ground.hold_band(start + SETTLE * 2, true, blank());
        assert_eq!((held == edge, wait), (true, Some(RESIZE_SETTLE - SETTLE)), "the strips of the frame before stand in for an edge that says nothing");
        let (over, wait) = ground.hold_band(start + SETTLE + RESIZE_SETTLE, true, blank());
        assert_eq!((over.is_empty(), wait), (true, None), "and the hold is over");
        let (plain, wait) = with_strips().hold_band(start + SETTLE * 2, false, blank());
        assert_eq!((plain.is_empty(), wait), (true, None), "a program that left its screen has no band to hold");
        let (new, wait) = with_strips().hold_band(start + SETTLE * 2, true, carried(90, 30, |_, _| Some(colour(0x282c34))));
        assert_eq!((new.is_empty(), new == edge, wait), (false, false, None), "strips of the frame are what they are, held or not");
        let mut never = Ground::default();
        let (none, wait) = never.hold_band(start, true, blank());
        assert_eq!((none.is_empty(), wait), (true, None), "no resize, nothing kept, nothing held");
    }

    // ---- extend: what the edge cells carry out into the band (`padding_colour`) --------------------------------------------------------------

    fn strip(from: usize, to: usize, hex: u32) -> Strip {
        Strip { from, to, colour: colour(hex) }
    }

    #[test]
    fn extend_is_read_from_the_config_as_one_of_three_words_and_background_is_what_a_file_that_says_nothing_has() {
        // Mended to the NEW fact (b3174): the key was a yes or a no (`extend` or not) and has a third word, `extend-always`.
        assert_eq!(Keys::default().extend, Extend::Off);
        for (word, want) in [("background", Extend::Off), ("extend", Extend::Checked), ("extend-always", Extend::Always)] {
            let config = crate::config::Config::parse(&format!("[terminal]\npadding_colour = \"{word}\"\n")).unwrap();
            assert_eq!(Keys::of(&config.terminal).extend, want, "{word}");
        }
        assert_eq!(Keys::of(&crate::config::Config::parse("").unwrap().terminal).extend, Extend::Off);
        assert!(!Extend::Off.is_on() && Extend::Checked.is_on() && Extend::Always.is_on(), "both of the other two carry something out");
    }

    #[test]
    fn the_head_has_its_own_switch_that_is_on_where_a_file_says_nothing_and_leaves_the_band_to_the_other_key() {
        let theme = Theme::new(Appearance::Dark);
        assert!(Keys::default().head, "the head wore what the band wore before it had a switch: on is what it always was");
        let off = crate::config::Config::parse("[terminal]\nmatch_program_background = true\nmatch_program_head = false\n").unwrap();
        let keys = Keys::of(&off.terminal);
        assert_eq!((keys.follow, keys.head), (true, false), "the band follows and the head does not: two keys");
        // A ground that the head's words read on is worn by a head that is to wear it, and by none that is not; a ground they do not read on is worn by neither.
        let readable = colour(0x1e1e2e);
        assert!(head_wears(&Keys::default(), &theme, readable));
        assert!(!head_wears(&keys, &theme, readable), "the switch is off: the head keeps the pane's own colour on a ground that it could wear");
        assert!(!head_wears(&Keys::default(), &theme, colour(0xffffff)), "and a switch that is on wears nothing its words are lost on");
        // The head's switch changes nothing that the band's key reads, and the band's key nothing of the head's.
        assert_ne!(Keys::of(&off.terminal), Keys::default());
        let only_band = crate::config::Config::parse("[terminal]\nmatch_program_background = true\n").unwrap();
        assert_eq!((Keys::of(&only_band.terminal).follow, Keys::of(&only_band.terminal).head), (true, true), "turning the band's key on leaves the head on");
    }

    #[test]
    fn extend_leaves_out_a_cell_that_no_neighbour_shares_and_extend_always_carries_it() {
        // One cell of the first column is painted, in a screen of the pane's own colour (a mark, not a panel).
        let lone = |row: usize, col: usize| (row == 3 && col == 0).then(|| colour(0x112233));
        let always = carried(40, 10, lone);
        assert_eq!(always.left, vec![strip(3, 4, 0x112233)], "extend-always carries the one cell as the band has always carried a cell");
        assert!(carried_checked(40, 10, lone).is_empty(), "extend leaves it out: nothing is carried");
        // A neighbour of the colour makes it a panel, whichever side the neighbour is on: the next cell of its row, or the cell over or under it.
        let beside = |row: usize, col: usize| (row == 3 && col <= 1).then(|| colour(0x112233));
        assert_eq!(carried_checked(40, 10, beside).left, vec![strip(3, 4, 0x112233)], "a cell beside it of the same colour: a status line's end");
        let below = |row: usize, col: usize| ((row == 3 || row == 4) && col == 0).then(|| colour(0x112233));
        assert_eq!(carried_checked(40, 10, below).left, vec![strip(3, 5, 0x112233)], "a cell under it: a gutter");
        let other = |row: usize, col: usize| match (row, col) {
            (3, 0) => Some(colour(0x112233)),
            (3, 1) | (2, 0) => Some(colour(0x445566)),
            _ => None,
        };
        assert!(carried_checked(40, 10, other).left.iter().all(|strip| strip.from != 3 || strip.colour != colour(0x112233)), "neighbours of ANOTHER colour do not make it a panel");
    }

    #[test]
    fn extend_still_runs_a_status_line_of_one_row_on_to_both_edges_and_leaves_the_corners_where_they_were() {
        // The headline use of the word: the last row is one colour from end to end, the rest is the pane's own.
        let status = |row: usize, _col: usize| (row == 9).then(|| colour(0x3c1414));
        let checked = carried_checked(40, 10, status);
        assert_eq!(checked, carried(40, 10, status), "every cell of a line has its neighbours, so nothing of a status line is a mark");
        assert_eq!((checked.left.len(), checked.right.len(), checked.bottom.len()), (1, 1, 1));
        // A screen of one cell has no neighbour at all, and only extend-always carries what is in it.
        assert!(carried_checked(1, 1, |_, _| Some(colour(0x112233))).is_empty());
        assert_eq!(carried(1, 1, |_, _| Some(colour(0x112233))).left.len(), 1);
        assert!(carried_checked(0, 10, status).is_empty() && carried_checked(40, 0, status).is_empty());
    }

    #[test]
    fn neighbours_of_one_colour_are_one_strip_and_a_cell_with_no_colour_ends_it() {
        // Rows 0 to 2 and 5 are one colour on the left, row 3 has none, row 4 is another.
        let rows = [Some(0x112233), Some(0x112233), Some(0x112233), None, Some(0x445566), Some(0x112233)];
        let out = carried(4, rows.len(), |row, col| (col == 0).then(|| rows[row].map(colour)).flatten());
        assert_eq!(out.left, vec![strip(0, 3, 0x112233), strip(4, 5, 0x445566), strip(5, 6, 0x112233)]);
        assert!(out.right.is_empty(), "the last column has none");
        assert_eq!(out.bottom, vec![strip(0, 1, 0x112233)], "the last row has one, where it meets the first column");
    }

    #[test]
    fn the_bottom_strips_are_the_last_row_and_a_gradient_edge_is_a_strip_for_each_cell() {
        let out = carried(5, 3, |row, col| (row == 2).then(|| colour(0x100000 + col as u32 * 0x010101)));
        assert_eq!(out.bottom.len(), 5, "five colours in the last row, five strips: nothing is merged that is not one colour");
        assert_eq!((out.bottom[0].from, out.bottom[0].to, out.bottom[4].to), (0, 1, 5));
        assert_eq!(out.left, vec![Strip { from: 2, to: 3, colour: colour(0x100000) }], "and the first cell of the last row is on the left too");
        assert_eq!(out.right, vec![Strip { from: 2, to: 3, colour: colour(0x100000 + 4 * 0x010101) }]);
    }

    #[test]
    fn a_screen_of_nothing_and_a_screen_of_one_cell_carry_what_they_have() {
        assert!(carried(0, 24, |_, _| Some(colour(0x112233))).is_empty());
        assert!(carried(80, 0, |_, _| Some(colour(0x112233))).is_empty());
        assert!(carried(80, 24, |_, _| None).is_empty(), "a screen of the pane's own colour carries nothing out");
        let one = carried(1, 1, |_, _| Some(colour(0x112233)));
        assert_eq!((one.left.len(), one.right.len(), one.bottom.len()), (1, 1, 1));
    }

    #[test]
    fn the_band_stands_beside_the_rows_and_under_the_columns_and_leaves_its_corners_to_the_pane() {
        let screen = carried(80, 24, |_, _| Some(colour(0x1e1e2e)));
        let bounds = Bounds::new(point(px(100.0), px(50.0)), size(px(650.0), px(400.0)));
        let out = band(&screen, bounds, (8.0, 16.0), (80, 24), 0.0, (PAD_X, PAD_BOTTOM));
        let boxes: Vec<[f32; 4]> =
            out.iter().map(|(rect, _)| [f32::from(rect.origin.x), f32::from(rect.origin.y), f32::from(rect.size.width), f32::from(rect.size.height)]).collect();
        // The cells are 640 wide of 650 and 384 high of 400.
        assert_eq!(boxes[0], [88.0, 50.0, 12.0, 384.0], "left: the band at the side, beside all the rows");
        assert_eq!(boxes[1], [740.0, 50.0, 22.0, 384.0], "right: what the cells do not fill of the width, and the band");
        assert_eq!(boxes[2], [100.0, 434.0, 650.0, 26.0], "bottom: under all the columns, from the cells' end to the end of the band, not into the corners");
        assert_eq!(boxes.len(), 3, "one colour all round is three strips");
        assert!(out.iter().all(|(_, ink)| *ink == colour(0x1e1e2e)));
    }

    #[test]
    fn the_band_is_as_wide_as_the_room_that_the_pane_has() {
        // `terminal.padding` is 20: the band at the sides is 20 wide and the one under the last row is 2 less (`config::bottom_room`), where the
        // cells stop at the same places as in the test above.
        let screen = carried(80, 24, |_, _| Some(colour(0x1e1e2e)));
        let bounds = Bounds::new(point(px(100.0), px(50.0)), size(px(650.0), px(400.0)));
        let boxes = |room: (f32, f32)| -> Vec<[f32; 4]> {
            band(&screen, bounds, (8.0, 16.0), (80, 24), 0.0, room)
                .iter()
                .map(|(rect, _)| [f32::from(rect.origin.x), f32::from(rect.origin.y), f32::from(rect.size.width), f32::from(rect.size.height)])
                .collect()
        };
        let wide = boxes((20.0, crate::config::bottom_room(20.0)));
        assert_eq!(wide[0], [80.0, 50.0, 20.0, 384.0], "left: 20 points of band");
        assert_eq!(wide[1], [740.0, 50.0, 30.0, 384.0], "right: what the cells do not fill of the width (10) and 20 of band");
        assert_eq!(wide[2], [100.0, 434.0, 650.0, 34.0], "bottom: what the cells do not fill of the height (16) and 18 of band");
        // No room at all: nothing is painted outside the body that is not what the cells leave, and no box has a negative size.
        let none = boxes((0.0, 0.0));
        assert_eq!(none[0], [100.0, 50.0, 0.0, 384.0], "left: no band");
        assert!(none.iter().all(|b| b[2] >= 0.0 && b[3] >= 0.0), "{none:?}");
    }

    #[test]
    fn the_band_follows_the_rows_that_pixel_scrolling_moves_and_is_cut_at_the_body() {
        let screen = Carried { left: vec![strip(0, 1, 0x112233), strip(22, 24, 0x445566)], right: Vec::new(), bottom: Vec::new() };
        let bounds = Bounds::new(point(px(0.0), px(40.0)), size(px(640.0), px(400.0)));
        let out = band(&screen, bounds, (8.0, 16.0), (80, 24), 20.0, (PAD_X, PAD_BOTTOM));
        let edges: Vec<(f32, f32)> = out.iter().map(|(rect, _)| (f32::from(rect.origin.y), f32::from(rect.size.height))).collect();
        assert_eq!(edges[0], (60.0, 16.0), "row 0 is drawn 20 points lower");
        // Rows 22 and 23 run from 40 + 352 + 20 to 40 + 384 + 20 = 444, and the body ends at 440.
        assert_eq!(edges[1], (412.0, 28.0), "and what runs past the end of the body is cut off");
        let past = Carried { left: vec![strip(0, 1, 0x112233)], right: Vec::new(), bottom: Vec::new() };
        assert!(band(&past, bounds, (8.0, 16.0), (80, 24), -20.0, (PAD_X, PAD_BOTTOM)).is_empty(), "a row that has gone above the body is not drawn");
    }

    #[test]
    fn a_band_of_a_screen_that_is_wider_than_its_room_does_not_reach_back() {
        // The pane is 3 columns of room and the screen has 4: nothing is painted at a width that is less than none.
        let screen = carried(4, 2, |_, _| Some(colour(0x112233)));
        let bounds = Bounds::new(point(px(0.0), px(0.0)), size(px(24.0), px(32.0)));
        for (rect, _) in band(&screen, bounds, (8.0, 16.0), (4, 2), 0.0, (PAD_X, PAD_BOTTOM)) {
            assert!(f32::from(rect.size.width) >= 0.0 && f32::from(rect.size.height) >= 0.0, "{rect:?}");
        }
    }
}
