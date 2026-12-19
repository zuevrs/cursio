//! Paints a terminal's screen.
//!
//! Each frame the visible cells are read under the terminal's lock, turned
//! into rows of styled text, background rectangles and a cursor, and then
//! drawn. Rows are shaped with `force_width` set to the cell width, which is
//! what keeps a proportional text engine on a strict grid.

use crate::blocks;
use crate::cmdblocks::long_fold::{Screen, Shown};
use crate::compose;
use crate::cursor_kit;
use crate::echo_ahead;
use crate::theme::to_hsla;
use crate::view::{Geometry, TerminalView};
use crate::resize_look::{ResizeLook, ResizeRewrap};
use crate::view::dissolve::{Cells, Lists, Picture};
use crate::view::resize_glide::Seen;
use std::rc::Rc;
use std::time::Instant;
use alacritty_terminal::grid::{Dimensions, Grid, Indexed};
use alacritty_terminal::index::{Column, Line, Point as GridPoint};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor};
use crate::termfont::{self, Look};
use gpui_kit::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, CursorStyle, DispatchPhase, Element, ElementId,
    ElementInputHandler, Entity, FocusHandle, Font, FontFallbacks, FontFeatures, GlobalElementId, Hitbox, HitboxBehavior,
    Hsla, InspectorElementId, IntoElement, LayoutId, MouseMoveEvent, MouseUpEvent, Pixels, Point,
    ShapedLine, SharedString, StrikethroughStyle, Style, TextAlign, TextRun, UnderlineStyle,
    Window, fill, font, point, px, quad, relative, size, BorderStyle,
};

/// The row of the pane that shows this line of the grid: by how far the pane is scrolled back, or, when blocks are folded, where the
/// folds put it (`long_fold`). None for a line that a fold leaves out.
fn row_on_pane(fold: Option<&Screen>, offset: i32, line: i32) -> Option<i32> {
    match fold {
        Some(screen) => screen.row_of(line).map(|row| row as i32),
        None => Some(line + offset),
    }
}

/// The cells of the rows that a fold leaves in the pane, each with the row it is drawn on. The emulator's own iterator reads the lines
/// of the screen one for one, and cannot read the history that a fold pulls into the pane.
fn folded_cells<'a>(grid: &'a Grid<Cell>, screen: &'a Screen) -> impl Iterator<Item = (i32, Indexed<&'a Cell>)> + 'a {
    let columns = grid.columns();
    screen
        .rows
        .iter()
        .enumerate()
        .filter_map(|(row, shown)| match shown {
            Shown::Line(line) => Some((row as i32, *line)),
            Shown::More(_) => None,
        })
        .flat_map(move |(row, line)| {
            (0..columns).map(move |column| {
                let point = GridPoint::new(Line(line), Column(column));
                (row, Indexed { point, cell: &grid[point] })
            })
        })
}

/// What a cell is drawn as. A tab that was moved over is kept in the first cell
/// of its gap, to be copied as a tab; it has no glyph, and a line shaped with
/// it in has every character after it one cell too far to the left (`ls`
/// columns, one step less for each tab before them). Like the empty cell, a
/// control character is a blank.
fn drawn(ch: char) -> char {
    if ch.is_control() { ' ' } else { ch }
}

pub struct TerminalElement {
    view: Entity<TerminalView>,
    focus: FocusHandle,
}

impl TerminalElement {
    pub fn new(view: Entity<TerminalView>, focus: FocusHandle) -> Self {
        Self { view, focus }
    }
}

impl IntoElement for TerminalElement {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

struct CursorPaint {
    /// What is drawn and where (`cursor_kit`: the shape, the outline of a pane without the keyboard, the colour).
    drawn: cursor_kit::Drawn,
    glyph: Option<(Point<Pixels>, ShapedLine)>,
    /// Whether the cursor is on a flight between two cells (`cursor_glide`): the letter that it is drawn over is then the cell's it is going to, and is drawn in the cursor's colour only
    /// where the block is.
    flying: bool,
}

pub struct Layout {
    cell_h: Pixels,
    hitbox: Hitbox,
    reporting_mouse: bool,
    /// The fills, shaped lines, underlines, held glyphs and block characters of the cells, kept by `Rc` so that the picture a re-wrap dissolves from is these very lists (`dissolve`).
    lists: Rc<Lists>,
    /// What `padding_colour = "extend"` paints into the band round the cells: outside the box of the cells, so before the mask that keeps the rest in it.
    band: Vec<(Bounds<Pixels>, Hsla)>,
    /// The runs of selected cells on a row, each with which of its corners are round (all square unless `selection_round`) and the colour of its fill: the
    /// same in every run unless the selection is reversed, where a run is the cells of one colour (`selection_look::cell`).
    selection: Vec<(Bounds<Pixels>, [bool; 4], Hsla)>,
    selection_color: Hsla,
    /// How round a round corner is.
    selection_radius: Pixels,
    /// What is left of the flash of a copy (1 to 0), and the colour laid over the selection at its start (`copy_flash`).
    flash: (f32, Hsla),
    /// Where text found by the find bar is, and whether it is the current one.
    found: Vec<(Bounds<Pixels>, bool)>,
    found_colors: (Hsla, Hsla),
    /// The underline of the link under the pointer.
    link: Vec<Bounds<Pixels>>,
    link_color: Hsla,
    cursor: Option<CursorPaint>,
    /// The cells that a cursor that jumped crossed, each in the cursor's ink at the strength the trail has now (`cursor_trail`): none at rest.
    trail: Vec<(Bounds<Pixels>, Hsla)>,
    /// The shapes of that trail when it has one of the named looks (`cursor_trail_style`): none at rest and none for the cells.
    effect: Vec<cursor_kit::effect::Piece>,
    /// The rest of a command that could follow what is typed, in pieces that
    /// are put where they go.
    hint: Vec<(Point<Pixels>, ShapedLine)>,
    /// The key cap that names the key, behind the arrow that is one of the pieces of `hint`.
    hint_cap: Option<(Bounds<Pixels>, Hsla)>,
    /// The text an input method is composing, a piece for each row it runs over (see `compose`).
    marked: Vec<(Bounds<Pixels>, ShapedLine)>,
    /// The letters that were typed and that the host has not printed yet, dim and underlined (`echo_ahead`), and whether the pane has to
    /// be drawn again to take them back when their time is over even if the host says nothing.
    ahead: Vec<(Bounds<Pixels>, ShapedLine)>,
    ahead_frame: bool,
    /// How far the text of a row is moved to stand in the middle of a cell that `font.cell_width` made wider or narrower (nothing at the usual width).
    text_dx: Pixels,
    /// Where a second stroke of the text is laid, to the right of the first (`font.thicken`): none when the text is as the font draws it.
    strokes: Vec<Pixels>,
    /// The runs that the family has no face for and that are drawn by hand (`font.force_styles`): none unless the pane asks for it and a row has such a run.
    by_hand: Vec<ByHand>,
    /// How far the second stroke of a bold made by hand lies to the right of the first.
    bold_offset: Pixels,
    /// The picture of the frame before, painted over the cells while a re-wrap dissolves (`dissolve`): none at rest.
    old: Option<AnyElement>,
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
enum UnderlineKind {
    None,
    Single,
    Double,
    Curly,
    Dotted,
    Dashed,
}

impl UnderlineKind {
    fn from_flags(flags: Flags) -> Self {
        if flags.contains(Flags::UNDERCURL) {
            Self::Curly
        } else if flags.contains(Flags::DOUBLE_UNDERLINE) {
            Self::Double
        } else if flags.contains(Flags::DOTTED_UNDERLINE) {
            Self::Dotted
        } else if flags.contains(Flags::DASHED_UNDERLINE) {
            Self::Dashed
        } else if flags.contains(Flags::UNDERLINE) {
            Self::Single
        } else {
            Self::None
        }
    }
}

#[derive(PartialEq, Clone, Copy, Debug)]
struct StyleKey {
    fg: Hsla,
    underline_color: Hsla,
    bold: bool,
    italic: bool,
    underline: UnderlineKind,
    strike: bool,
}

/// Resolves the run style key for a cell, using its explicit SGR 58 underline colour when present and
/// falling back to `fg` otherwise.
fn style_key_for_cell(
    fg: Hsla,
    flags: Flags,
    underline_color: Option<Color>,
    palette: &crate::theme::TermPalette,
    colors: &alacritty_terminal::term::color::Colors,
) -> StyleKey {
    let underline = UnderlineKind::from_flags(flags);
    let underline_color = if underline == UnderlineKind::None {
        fg
    } else if let Some(color) = underline_color {
        let mut hsla = to_hsla(palette.resolve(color, colors));
        if flags.contains(Flags::DIM) {
            hsla = hsla.opacity(0.62);
        }
        hsla
    } else {
        fg
    };
    StyleKey {
        fg,
        underline_color,
        bold: flags.contains(Flags::BOLD),
        italic: flags.contains(Flags::ITALIC),
        underline,
        strike: flags.contains(Flags::STRIKEOUT),
    }
}

/// Returns the GPUI `UnderlineStyle` for single and curly underlines; double, dotted, and dashed
/// underlines are painted as cell geometry so each style stays visually distinct.
fn underline_style_for_key(key: &StyleKey) -> Option<UnderlineStyle> {
    match key.underline {
        UnderlineKind::Single => Some(UnderlineStyle {
            thickness: px(1.0),
            color: Some(key.underline_color),
            wavy: false,
        }),
        UnderlineKind::Curly => Some(UnderlineStyle {
            thickness: px(1.0),
            color: Some(key.underline_color),
            wavy: true,
        }),
        UnderlineKind::None
        | UnderlineKind::Double
        | UnderlineKind::Dotted
        | UnderlineKind::Dashed => None,
    }
}

/// Appends the rectangle segments for a double, dotted, or dashed underline span covering `span_bounds`.
fn push_custom_underline(
    out: &mut Vec<(Bounds<Pixels>, Hsla)>,
    kind: UnderlineKind,
    span_bounds: Bounds<Pixels>,
    color: Hsla,
) {
    let x = f32::from(span_bounds.origin.x);
    let y = f32::from(span_bounds.origin.y);
    let w = f32::from(span_bounds.size.width);
    let h = f32::from(span_bounds.size.height);
    match kind {
        UnderlineKind::Double => {
            out.push((Bounds::new(point(px(x), px(y + h - 3.0)), size(px(w), px(1.0))), color));
            out.push((Bounds::new(point(px(x), px(y + h - 1.0)), size(px(w), px(1.0))), color));
        }
        UnderlineKind::Dotted => {
            let y_line = y + h - 2.0;
            let mut dx = 0.0;
            while dx < w {
                let seg_w = (w - dx).min(1.0);
                out.push((
                    Bounds::new(point(px(x + dx), px(y_line)), size(px(seg_w), px(1.0))),
                    color,
                ));
                dx += 2.0;
            }
        }
        UnderlineKind::Dashed => {
            let y_line = y + h - 2.0;
            let mut dx = 0.0;
            while dx < w {
                let seg_w = (w - dx).min(3.0);
                out.push((
                    Bounds::new(point(px(x + dx), px(y_line)), size(px(seg_w), px(1.0))),
                    color,
                ));
                dx += 5.0;
            }
        }
        UnderlineKind::None | UnderlineKind::Single | UnderlineKind::Curly => {}
    }
}

/// A glyph that is drawn on its own, to fit the cell it is in: a symbol of a symbol font, or an emoji that the grid gives
/// one cell. It is a blank in the text of its row.
struct Fit {
    col: usize,
    text: String,
    color: Hsla,
    bold: bool,
    /// The cells it has to itself: two for a flag (the two letters of one are two cells of the grid, and the font makes
    /// one glyph of them), one for the rest.
    span: usize,
}

/// The text of the runs of one row that are drawn by hand (`font.force_styles`): the row's line with only those runs showing, where it stands, and what is done with it.
struct ByHand {
    origin: Point<Pixels>,
    line: ShapedLine,
    /// Whether it is drawn leaning, in bands (an italic), and whether it is drawn twice a little apart (a bold).
    lean: bool,
    bold: bool,
}

/// The four faces of one setting of the font's features.
pub(crate) struct Faces {
    regular: Font,
    bold: Font,
    italic: Font,
    bold_italic: Font,
}

impl Faces {
    pub(crate) fn new(family: &SharedString, look: &Look, features: &[(&str, u32)], system: &gpui_kit::TextSystem) -> Faces {
        let mut regular = font(family.clone());
        // The words are 300, 400 and 500 (GPUI's LIGHT, NORMAL and MEDIUM), so that a file that says none of the numbers draws as it always did; the 500 is asked as the family's Medium face
        // wants it (`theme::terminal_weight`), which a Mac does not draw at the plain 500.
        regular.weight = crate::theme::terminal_weight(look.weight.number(), family, system);
        // A face that leans (`font.style`) is the base of the four: the plain text and the italic stand leaning, the bold and the bold italic lean in bold.
        if look.italic {
            regular = regular.italic();
        }
        regular.features = FontFeatures(std::sync::Arc::new(features.iter().map(|(tag, value)| (tag.to_string(), *value)).collect()));
        regular.fallbacks = (!look.fallbacks.is_empty()).then(|| FontFallbacks::from_fonts(look.fallbacks.clone()));
        let bold = regular.clone().bold();
        Faces { italic: regular.clone().italic(), bold_italic: bold.clone().italic(), bold, regular }
    }

    /// Which of the four a cell is drawn in: 0 regular, 1 bold, 2 italic, 3 both.
    pub(crate) fn kind(bold: bool, italic: bool) -> u8 {
        u8::from(bold) + 2 * u8::from(italic)
    }

    pub(crate) fn get(&self, kind: u8) -> &Font {
        match kind {
            0 => &self.regular,
            1 => &self.bold,
            2 => &self.italic,
            _ => &self.bold_italic,
        }
    }
}

/// Builds the character cluster to draw on a focused block cursor, including any zero-width combining marks on the cell.
fn cursor_cluster_text(c: char, zerowidth: Option<&[char]>) -> Option<String> {
    let ch = drawn(c);
    if ch.is_whitespace() || ch == '\0' {
        return None;
    }
    let mut text = String::from(ch);
    if let Some(extra) = zerowidth {
        text.extend(extra.iter().copied());
    }
    Some(text)
}

struct RowBuild {
    text: String,
    runs: Vec<TextRun>,
    key: Option<StyleKey>,
    bg: Vec<Option<Hsla>>,
    selected: Vec<bool>,
    /// The fill of each selected cell where the selection is reversed (`selection_look::cell`); empty otherwise, so that a pane that is not asked for it
    /// makes nothing. A cell that has none is filled with the verdict's own.
    fills: Vec<Option<Hsla>>,
    /// Which of the four faces each run is in.
    kinds: Vec<u8>,
    /// Which of the two spellings of the font's features the last run has: neighbouring runs alternate, which is what
    /// stops a ligature at the edge of a run.
    parity: bool,
    /// The cells that were put in the text, and the character of each (a blank for a glyph drawn on its own).
    chars: Vec<char>,
    fits: Vec<Fit>,
    /// Whether the previous non-spacer cell on this row ended with `U+200D` (ZWJ), joining the next character onto it.
    zwj_joining: bool,
    /// Spaces deferred from wide spacers and joined base cells inside an active ZWJ sequence, emitted once the cluster ends.
    zwj_deferred_spaces: usize,
}

impl RowBuild {
    fn new(cols: usize) -> Self {
        RowBuild {
            text: String::with_capacity(cols),
            runs: Vec::new(),
            key: None,
            bg: vec![None; cols],
            selected: vec![false; cols],
            fills: Vec::new(),
            kinds: Vec::new(),
            parity: false,
            chars: Vec::with_capacity(cols),
            fits: Vec::new(),
            zwj_joining: false,
            zwj_deferred_spaces: 0,
        }
    }

    /// Appends one cell's character and zero-width sequence to the row's text, keeping `U+200D` (ZWJ) clusters
    /// contiguous without an intervening wide-spacer blank and emitting the deferred column-padding spaces at the end
    /// of the joined cluster. Returns `(bytes_added, was_joining)`.
    fn push_cell_text(
        &mut self,
        ch: char,
        flags: Flags,
        zerowidth: Option<&[char]>,
        fit_alone: bool,
    ) -> (usize, bool) {
        if flags.contains(Flags::WIDE_CHAR_SPACER) {
            self.chars.push(' ');
            if self.zwj_joining {
                self.zwj_deferred_spaces += 1;
                return (0, true);
            }
            self.text.push(' ');
            return (1, false);
        }
        self.chars.push(ch);
        let start = self.text.len();
        let was_joining = self.zwj_joining;
        let has_zwj = !fit_alone && zerowidth.is_some_and(|extra| extra.contains(&'\u{200d}'));
        if was_joining {
            if ch != ' ' && !fit_alone {
                self.zwj_deferred_spaces += 1;
            } else {
                for _ in 0..std::mem::take(&mut self.zwj_deferred_spaces) {
                    self.text.push(' ');
                }
            }
        }
        self.text.push(ch);
        if !fit_alone && let Some(extra) = zerowidth {
            self.text.extend(extra.iter());
        }
        self.zwj_joining = has_zwj;
        if !self.zwj_joining && self.zwj_deferred_spaces > 0 {
            for _ in 0..std::mem::take(&mut self.zwj_deferred_spaces) {
                self.text.push(' ');
            }
        }
        (self.text.len() - start, was_joining)
    }

    fn finish_row_text(&mut self) {
        if self.zwj_deferred_spaces > 0 {
            let extra = std::mem::take(&mut self.zwj_deferred_spaces);
            for _ in 0..extra {
                self.text.push(' ');
            }
            if let Some(run) = self.runs.last_mut() {
                run.len += extra;
            }
        }
        self.zwj_joining = false;
    }
}

/// Merges neighbouring cells that share a value into rectangles.
fn merge_runs<T: PartialEq + Copy>(
    cells: &[Option<T>],
    mut emit: impl FnMut(usize, usize, T),
) {
    let mut col = 0;
    while col < cells.len() {
        if let Some(value) = cells[col] {
            let start = col;
            while col + 1 < cells.len() && cells[col + 1] == Some(value) {
                col += 1;
            }
            emit(start, col + 1, value);
        }
        col += 1;
    }
}

impl Element for TerminalElement {
    type RequestLayoutState = ();
    type PrepaintState = Layout;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _state: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let (terminal, theme, font_size, family, marked_text, look, min_contrast, cursor_keys, shift, force_palette, raised) = {
            let view = self.view.read(cx);
            (
                view.terminal.clone(),
                view.theme,
                view.font_size,
                view.font_family.clone(),
                view.marked_text.clone(),
                view.look.clone(),
                view.min_contrast,
                view.cursor.keys,
                view.scroll_shift(),
                view.force_palette,
                view.raised_contrast,
            )
        };
        let palette = theme.term;
        // The theme's sixteen with their distances worked out, for a pane that holds its text to them (`force_palette`); none otherwise, and the
        // minimum contrast is then included whatever its own switch says: it is applied to the colour that the mapping left.
        let forced = force_palette.then(|| crate::forced_palette::Forced::of(&palette));
        let min_contrast = min_contrast || force_palette || raised;
        // The gentle floor, or the higher one where the programs chose their colours for the other ground than this window's (`raised_contrast`, b4939).
        let contrast_floor = if raised { crate::theme::RAISED_MIN_CONTRAST } else { crate::theme::TERMINAL_MIN_CONTRAST };
        let focused = self.focus.is_focused(window);
        // What a selection looks like (`selection_look`): the person's corners and colours where they were said and where they read, the look's own
        // where not. With nothing said, this is the look's selection, square, and the cells' own text.
        let (round, verdict) = {
            let keys = self.view.read(cx).selection_look;
            (keys.round, crate::selection_look::verdict(&keys, &palette))
        };
        let selection_text = verdict.text;
        // `selection_reverse`: each selected cell is looked at for its own colours (`selection_look::cell`).
        let reversing = verdict.reverses();
        #[cfg(test)]
        let mut text_changed = 0usize;

        let text_system = window.text_system().clone();
        // With ligatures off the font is told to form none. With them on, it is left to do what it does, and a second
        // spelling of the same words (which the font reads the same) is what two neighbouring runs alternate in: the
        // toolkit ends a ligature where the font of the next run is another, and a change of colour alone is not that.
        let ligatures = look.ligatures;
        let main = Faces::new(&family, &look, if ligatures { &[] } else { &termfont::LIGATURES_OFF }, &text_system);
        let alt = ligatures.then(|| Faces::new(&family, &look, &termfont::LIGATURES_ON, &text_system));
        // What a row is drawn in when the font turned out to merge characters into one glyph.
        let plain = ligatures.then(|| Faces::new(&family, &look, &termfont::LIGATURES_OFF, &text_system));
        let regular = main.regular.clone();
        let bold = main.bold.clone();
        let font_id = text_system.resolve_font(&regular);
        // A number that the family has no weights to show is said once, quietly (`font.weight`); the words never ask.
        if let crate::config::FontWeight::Custom(number) = look.weight {
            termfont::note_weight_without_axis(&text_system, &family, number);
        }

        // Cell size is snapped to whole device pixels so that rectangles of
        // neighbouring cells meet exactly.
        let scale = window.scale_factor();
        // Bold and italic that the family has no face for, drawn by hand where the pane asks for it (`font.force_styles`): what each of the four kinds of run needs.
        let made = look.force_styles.then(|| termfont::faux::made_by([0u8, 1, 2, 3].map(|kind| text_system.resolve_font(main.get(kind))), look.weight.number() >= 700, look.italic));
        let bold_offset = px(termfont::faux::bold_offset(f32::from(font_size), scale));
        let advance = text_system
            .advance(font_id, font_size, 'm')
            .map(|size| f32::from(size.width))
            .unwrap_or(f32::from(font_size) * 0.6);
        // `font.cell_width` makes the cell wider or narrower than the font's own; at the usual setting it is that width, snapped as it always was.
        let cell = termfont::cells::cell_box(advance, look.cell_width, scale);
        let cell_w = cell.width;
        let cell_h = termfont::cell_height(f32::from(font_size), look.line_height, scale);
        // The text of a row stands in the middle of the cell it is in, which is what `cell_width` changed: this is how far it is moved. A second
        // stroke of the text (`font.thicken`) lies this far to the right of the first, in points.
        let text_dx = px(cell.shift);
        let strokes: Vec<Pixels> = look.thicken.strokes().iter().map(|device| px(device / scale)).collect();

        let fits = termfont::cells::columns(f32::from(bounds.size.width), cell_w);
        let rows = ((f32::from(bounds.size.height) / cell_h).floor() as i64).max(1) as usize;
        // A pane whose size is being dragged takes its width in steps, and keeps its last line where it is (`resize_glide`), where the window wants
        // motion; for any other the grid is the size that fits, on the frame it fits.
        let now = crate::widgets::now();
        let (resize, cols) = self.view.update(cx, |view, _| {
            let resize = if crate::widgets::moves() { view.resize_look } else { ResizeLook::OFF };
            view.glide.set_look(resize);
            (resize, view.glide.columns(fits, f32::from(bounds.size.width), now).cols)
        });
        // Where the rows stand when the pane is not a whole number of them tall (`grid_anchor`, b3505): the spare height is under the last row, or above the first. The program is told the
        // rows, which this does not change; the grid is only drawn, and read for the pointer, from where it stands.
        let anchor = self.view.read(cx).anchor;
        let down = termfont::cells::anchor_drop(anchor, f32::from(bounds.size.height), rows, cell_h, scale);
        let grid = Bounds::new(point(bounds.origin.x, bounds.origin.y + px(down)), size(bounds.size.width, bounds.size.height - px(down)));
        let resized = terminal.update(cx, |terminal, cx| {
            let resized = terminal.set_size(cols as u16, rows as u16, cell_w, cell_h);
            // The lines of a quote that was pressed while the pane was out of sight are shown now that it has the size of its space: a width that changes takes a selection away.
            terminal.laid_out(cx);
            resized
        });
        if resized {
            // Whoever looks at the text (the find bar) has to look again.
            terminal.update(cx, |_, cx| cx.notify());
        }
        // The rows are drawn lower or higher than their lines by what the grid did with them when it took the size, so that the picture is the one of
        // the frame before (`resize_glide`): none for a program's own screen, a scrolled pane or a pane with a fold, and none when nothing is on.
        let seen = {
            let terminal = terminal.read(cx);
            let folded = !terminal.shown_folds().is_empty();
            let term = terminal.term.lock();
            let live = !folded && term.grid().display_offset() == 0 && !term.mode().contains(TermMode::ALT_SCREEN);
            Seen {
                rows: term.screen_lines(),
                height: f32::from(bounds.size.height),
                cell_h,
                cursor: live.then(|| term.grid().cursor.point.line.0.max(0) as usize),
                // A taller grid pulls lines down out of its history everywhere but on Windows, where a pane's grid is a console's and has none to pull (`os_pty::resize_grid`).
                pulls: cfg!(not(windows)),
            }
        };
        // The cut to under a row goes with the glide and with nothing else: where a drag of the pane's size leaves an offset, the offset and the wheel's shift together stay under a row
        // (the glide keeps its own part under one the same way). A pane that is not being dragged has no offset, and its shift is the wheel's own, whole: a pull past the top of the
        // history is up to `smooth::MOST_PULL` points, which is more than a row.
        let slid = self.view.update(cx, |view, _| view.glide.offset(seen, now));
        let shift = if slid == 0.0 { shift } else { (shift + slid).min(cell_h - 0.01) };
        // A size that the program was not told yet, while `smooth_resize` holds it back, is told by a frame that comes when the size has stood still: this asks for that frame (b3500).
        if let Some(wait) = terminal.read(cx).size_wait() {
            self.view.update(cx, |view, cx| view.wake_ground(wait, cx));
        }
        // Whether another window holds the pane at a size that is not this window's: the view says so in a note (`size_note`), and is drawn again when
        // that changes.
        let ceded = terminal.read(cx).ceded();
        self.view.update(cx, |view, cx| {
            if view.ceded != ceded {
                view.ceded = ceded;
                cx.notify();
            }
        });
        self.view.update(cx, |view, _| {
            view.geometry = Geometry {
                bounds: grid,
                cell: size(px(cell_w), px(cell_h)),
                shift,
            };
            // The scrollbar is made of rows, and these are what it measures them in.
            view.bar.measured(cell_h, f32::from(bounds.size.height));
        });

        let origin = grid.origin;
        // A pane that scrolls by the pixel draws every row `shift` points lower than its line (`view::smooth`), and, when it has
        // one above to show in the strip that opens at the top, the row after the last (`row == rows`) as the one above the first.
        let cell_at = |row: usize, col: usize| -> Point<Pixels> {
            let line = if row >= rows { -cell_h } else { row as f32 * cell_h };
            point(
                origin.x + px(col as f32 * cell_w),
                origin.y + px(line + shift),
            )
        };

        // Everything that needs the terminal's lock happens here, quickly.
        let term_arc = terminal.read(cx).term.clone();
        // The blocks that are folded: the rows of the pane are then not the lines of the grid one for one (`long_fold`).
        let fold_keys: Vec<u64> = terminal.read(cx).shown_folds().to_vec();
        let fold: Option<Screen>;
        let mut builds: Vec<RowBuild> = (0..rows).map(|_| RowBuild::new(cols)).collect();
        let mut blocks_out = Vec::new();
        let mut underlines_out = Vec::new();
        let mut cursor_info = None;
        // Whether the program asked for a blinking cursor (DECSCUSR 1, 3 or 5, or the mode that a program sets for it).
        let mut cursor_asked_blinking = false;
        // The colour that the program gave the cursor (`OSC 12`), where it did (`cursor_kit::ink`).
        let mut cursor_set_colour = None;
        let mut marked_from = None;
        let ahead_letters: Option<(echo_ahead::Spot, String)>;
        let suggestion;
        let mode;
        let shown_offset;
        {
            let mut term = term_arc.lock();
            // The cursor of copy mode is put back inside the screen first when the screen changed under it: the library reads the cell at it below.
            crate::copy_mode::keep_in_grid(&mut term);
            // The blocks are kept for the state the rows are in: the strip's ticks and the fold's row ask for them too, in this frame.
            fold = terminal.read(cx).screen_in(&term, &fold_keys);
            let content = term.renderable_content();
            let display_offset = content.display_offset as i32;
            shown_offset = display_offset;
            let colors = content.colors;
            mode = content.mode;
            let selection = content.selection;
            let cursor = content.cursor;
            // The cursor of copy mode (`copy_mode`) is drawn whatever the program said of its own: it hides it while it draws a screen, and the person's keys move this
            // one, which is where the library puts `cursor` while the mode is on.
            let cursor_shown = mode.contains(TermMode::SHOW_CURSOR) || mode.contains(TermMode::VI);
            // Text being composed begins where the program's next character would go (see `compose`).
            if marked_text.as_ref().is_some_and(|text| !text.is_empty()) {
                let grid = term.grid();
                let line = row_on_pane(fold.as_ref(), display_offset, grid.cursor.point.line.0).unwrap_or(0);
                marked_from = Some(compose::begins_at((line.max(0) as usize, grid.cursor.point.column.0), grid.cursor.input_needs_wrap));
            }

            // Where a ligature is broken, so that what is edited there is seen as the letters it is.
            let cursor_cell = (ligatures && cursor_shown && cursor.shape != CursorShape::Hidden)
                .then(|| (row_on_pane(fold.as_ref(), display_offset, cursor.point.line.0).unwrap_or(-1), cursor.point.column.0));

            let mut last_fg: Option<(Color, Hsla)> = None;
            let default_bg = to_hsla(palette.bg);
            let mut last_contrast: Option<(Hsla, Hsla, Hsla)> = None;
            let mut last_forced: Option<(Color, alacritty_terminal::vte::ansi::Rgb, Hsla)> = None;
            let mut last_custom_ul: Option<(usize, usize, usize, UnderlineKind, Hsla)> = None;
            // A pane that is shifted down shows the part of the row above its first that the shift opens, when the history has one:
            // its cells come first, on a row of their own after the last (`cell_at`).
            let above = shift > 0.0 && fold.is_none() && term.grid().history_size() > content.display_offset;
            if above {
                builds.push(RowBuild::new(cols));
            }
            let top_row: Vec<(i32, Indexed<&Cell>)> = if above {
                (0..cols.min(term.columns()))
                    .map(|column| {
                        let point = GridPoint::new(Line(-display_offset - 1), Column(column));
                        (-1, Indexed { point, cell: &term.grid()[point] })
                    })
                    .collect()
            } else {
                Vec::new()
            };
            // Each cell with the row it is drawn on: the lines of the screen one for one, or the rows that the folds leave.
            let cells: Box<dyn Iterator<Item = (i32, Indexed<&Cell>)> + '_> = match &fold {
                Some(screen) => Box::new(folded_cells(term.grid(), screen)),
                None => Box::new(top_row.into_iter().chain(content.display_iter.map(move |indexed| (indexed.point.line.0 + display_offset, indexed)))),
            };
            for (row_signed, indexed) in cells {
                let col = indexed.point.column.0;
                let on_top = above && row_signed == -1;
                if (row_signed < 0 && !on_top) || (row_signed >= 0 && row_signed as usize >= rows) || col >= cols {
                    continue;
                }
                let row = if on_top { rows } else { row_signed as usize };
                // The cursor is never on the row above the pane.
                let row_signed = if on_top { i32::MIN } else { row_signed };
                let cell = indexed.cell;
                // The faces that the setting leaves out (`font.bold_italic`) are taken off here, so that text that asks for one is drawn as plain text.
                let flags = look.drawn(cell.flags);
                let build = &mut builds[row];

                let (mut fg_color, mut bg_color) = (cell.fg, cell.bg);
                if flags.contains(Flags::INVERSE) {
                    std::mem::swap(&mut fg_color, &mut bg_color);
                }
                let mut fg = match last_fg {
                    Some((color, hsla)) if color == fg_color => hsla,
                    _ => {
                        let hsla = to_hsla(palette.resolve(fg_color, colors));
                        last_fg = Some((fg_color, hsla));
                        hsla
                    }
                };
                // A colour that the program chose with 24 bits or from the 256 is the theme's nearest of sixteen when the pane says so. Only the text:
                // `bg_color` is never asked, and a colour of the sixteen or a named one is the theme's already. The ground is what the cell is drawn on.
                if let Some(forced) = &forced
                    && crate::forced_palette::is_extended(fg_color)
                {
                    let ground = match bg_color {
                        Color::Named(NamedColor::Background) => palette.bg,
                        other => palette.resolve(other, colors),
                    };
                    fg = match last_forced {
                        Some((color, under, drawn)) if color == fg_color && under == ground => drawn,
                        _ => {
                            let drawn = to_hsla(forced.text(palette.resolve(fg_color, colors), ground));
                            last_forced = Some((fg_color, ground, drawn));
                            drawn
                        }
                    };
                }
                if flags.contains(Flags::DIM) {
                    fg = fg.opacity(0.62);
                }
                if !matches!(bg_color, Color::Named(NamedColor::Background)) {
                    build.bg[col] = Some(to_hsla(palette.resolve(bg_color, colors)));
                }
                if selection.is_some_and(|range| range.contains(indexed.point)) {
                    select_cell(&mut build.selected, col, flags);
                }

                let mut ch = drawn(cell.c);
                if flags.intersects(
                    Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER | Flags::HIDDEN,
                ) {
                    ch = ' ';
                }
                if blocks::handles(ch) {
                    let cell_bounds = Bounds::new(cell_at(row, col), size(px(cell_w), px(cell_h)));
                    blocks_out.push((cell_bounds, ch, fg));
                    ch = ' ';
                }
                if min_contrast && ch != ' ' && !('\u{2500}'..='\u{259f}').contains(&ch) {
                    let cell_bg = build.bg[col].unwrap_or(default_bg);
                    fg = match last_contrast {
                        Some((in_fg, in_bg, out_fg)) if in_fg == fg && in_bg == cell_bg => out_fg,
                        _ => {
                            let out_fg = crate::theme::readable(fg, cell_bg, contrast_floor);
                            last_contrast = Some((fg, cell_bg, out_fg));
                            out_fg
                        }
                    };
                }

                // The colour that the person gave selected text, held to the fill (`selection_look::verdict`). A wide character is selected whole,
                // so it has the colour when its second cell is the one that the selection reaches.
                if selection_text.is_some() || reversing {
                    let spacer = flags.contains(Flags::WIDE_CHAR)
                        && selection.is_some_and(|range| range.contains(GridPoint::new(indexed.point.line, Column(col + 1))));
                    if build.selected[col] || spacer {
                        // A reversed selection (`selection_reverse`) looks at the cell itself: its fill is the colour of the cell's text and its text is the colour
                        // it stands on, where the pair reads. The second cell of a wide character has the fill of the first, which is the cell that has the colours.
                        let text = if reversing && !flags.contains(Flags::WIDE_CHAR_SPACER) {
                            let (fill, text) = crate::selection_look::cell(&verdict, &palette, fg, build.bg[col].unwrap_or(default_bg));
                            if build.fills.is_empty() {
                                build.fills = vec![None; cols];
                            }
                            build.fills[col] = Some(fill);
                            if flags.contains(Flags::WIDE_CHAR) && col + 1 < cols {
                                build.fills[col + 1] = Some(fill);
                            }
                            text
                        } else {
                            selection_text
                        };
                        if let Some(text) = text {
                            fg = text;
                            #[cfg(test)]
                            {
                                text_changed += 1;
                            }
                        }
                    }
                }

                // A symbol of a symbol font, or an emoji that took one cell, is drawn on its own to fit what it has.
                // Cells that start or continue a `U+200D` (ZWJ) sequence stay in the row's text so the shaper joins them.
                let regional = termfont::is_regional(ch);
                let has_zwj = cell.zerowidth().is_some_and(|extra| extra.contains(&'\u{200d}'));
                let fit_alone = !flags.contains(Flags::WIDE_CHAR)
                    && !has_zwj
                    && !build.zwj_joining
                    && ch != ' '
                    && (termfont::is_private_use(ch) || regional || cell.zerowidth().is_some_and(|extra| extra.contains(&'\u{fe0f}')));
                if fit_alone {
                    let mut text = String::from(ch);
                    text.extend(cell.zerowidth().into_iter().flatten());
                    match build.fits.last_mut() {
                        // The second letter of a flag joins the first one's glyph.
                        Some(last) if regional && last.span == 1 && last.col + 1 == col && last.text.chars().all(termfont::is_regional) => {
                            last.text.push_str(&text);
                            last.span = 2;
                        }
                        _ => build.fits.push(Fit { col, text, color: fg, bold: flags.contains(Flags::BOLD), span: 1 }),
                    }
                    ch = ' ';
                }

                let (added, was_joining) = build.push_cell_text(ch, flags, cell.zerowidth(), fit_alone);

                let ul_color = flags.intersects(Flags::ALL_UNDERLINES).then(|| cell.underline_color()).flatten();
                let key = style_key_for_cell(fg, flags, ul_color, &palette, colors);
                if matches!(key.underline, UnderlineKind::Double | UnderlineKind::Dotted | UnderlineKind::Dashed) {
                    match &mut last_custom_ul {
                        Some((r, _, end, kind, color))
                            if *r == row && *end == col && *kind == key.underline && *color == key.underline_color =>
                        {
                            *end = col + 1;
                        }
                        _ => {
                            if let Some((r, start_col, end_col, kind, color)) = last_custom_ul.take() {
                                let span_bounds = Bounds::new(
                                    cell_at(r, start_col),
                                    size(px((end_col - start_col) as f32 * cell_w), px(cell_h)),
                                );
                                push_custom_underline(&mut underlines_out, kind, span_bounds, color);
                            }
                            last_custom_ul = Some((row, col, col + 1, key.underline, key.underline_color));
                        }
                    }
                } else if let Some((r, start_col, end_col, kind, color)) = last_custom_ul.take() {
                    let span_bounds = Bounds::new(
                        cell_at(r, start_col),
                        size(px((end_col - start_col) as f32 * cell_w), px(cell_h)),
                    );
                    push_custom_underline(&mut underlines_out, kind, span_bounds, color);
                }

                let split_here = cursor_cell.is_some_and(|(at_row, at_col)| at_row == row_signed && (col == at_col || col == at_col + 1));
                if (added == 0 || was_joining || (build.key == Some(key) && !split_here))
                    && let Some(run) = build.runs.last_mut() {
                        run.len += added;
                        continue;
                    }
                if added == 0 {
                    continue;
                }
                build.key = Some(key);
                let kind = Faces::kind(key.bold, key.italic);
                build.parity = !build.parity;
                let faces = match &alt {
                    Some(alt) if build.parity => alt,
                    _ => &main,
                };
                build.kinds.push(kind);
                build.runs.push(TextRun {
                    len: added,
                    font: faces.get(kind).clone(),
                    color: fg,
                    background_color: None,
                    underline: underline_style_for_key(&key),
                    strikethrough: key.strike.then(|| StrikethroughStyle {
                        thickness: px(1.0),
                        color: Some(fg),
                    }),
                });
            }
            for build in &mut builds {
                build.finish_row_text();
            }
            if let Some((r, start_col, end_col, kind, color)) = last_custom_ul.take() {
                let span_bounds = Bounds::new(
                    cell_at(r, start_col),
                    size(px((end_col - start_col) as f32 * cell_w), px(cell_h)),
                );
                push_custom_underline(&mut underlines_out, kind, span_bounds, color);
            }

            // What was typed on a pane of another computer and its host has not printed yet (`echo_ahead`): the host's row is read once
            // more, so that what it printed since the last frame is taken off the guess before this frame is drawn. A pane that is
            // scrolled back, or whose program hides the cursor, compares nothing and draws nothing of it.
            ahead_letters = {
                let terminal = terminal.read(cx);
                let mut ahead = terminal.ahead();
                if ahead.is_tracking() {
                    echo_ahead::Snapshot::of(&term).and_then(|snapshot| {
                        ahead.settle(&snapshot.screen(), Instant::now());
                        ahead.letters()
                    })
                } else {
                    None
                }
            };

            if cursor_shown && cursor.shape != CursorShape::Hidden {
                let row = row_on_pane(fold.as_ref(), display_offset, cursor.point.line.0).unwrap_or(-1);
                if row >= 0 && (row as usize) < rows && cursor.point.column.0 < cols {
                    let cell = &term.grid()[cursor.point];
                    let wide = cell.flags.contains(Flags::WIDE_CHAR);
                    cursor_asked_blinking = term.cursor_style().blinking;
                    cursor_set_colour = colors[NamedColor::Cursor];
                    // The cursor stands after the letters that are shown ahead of the host, on the blank cell where the next one goes.
                    let ahead_by = ahead_letters
                        .as_ref()
                        .filter(|(spot, _)| spot.line == cursor.point.line.0 && spot.column == cursor.point.column.0)
                        .map_or(0, |(_, text)| text.chars().count().min(cols - 1 - cursor.point.column.0));
                    cursor_info = Some(if ahead_by > 0 {
                        (row as usize, cursor.point.column.0 + ahead_by, cursor.shape, None, false, false)
                    } else {
                        (
                            row as usize,
                            cursor.point.column.0,
                            cursor.shape,
                            cursor_cluster_text(cell.c, cell.zerowidth()),
                            wide,
                            look.drawn(cell.flags).contains(Flags::BOLD),
                        )
                    });
                }
            }

            // What could follow what is typed at a prompt.
            suggestion = self.view.read(cx).suggestion_for(&term, cx);
        }

        // Rectangles.
        let mut rects = Vec::new();
        let mut selection_rects = Vec::new();
        for (row, build) in builds.iter().enumerate() {
            merge_runs(&build.bg, |start, end, color| {
                rects.push((
                    Bounds::new(
                        cell_at(row, start),
                        size(px((end - start) as f32 * cell_w), px(cell_h)),
                    ),
                    color,
                ));
            });
            let selected: Vec<Option<bool>> = build
                .selected
                .iter()
                .map(|&on| on.then_some(true))
                .collect();
            // The rows that lie against this one: the row above the first is the strip that pixel scrolling opens (`row == rows`), and the last
            // row has nothing below it.
            let (above, below): (Option<&[bool]>, Option<&[bool]>) = if !round {
                (None, None)
            } else if row == rows {
                (None, Some(&builds[0].selected))
            } else {
                let above = if row == 0 { builds.get(rows).map(|top| &top.selected[..]) } else { Some(&builds[row - 1].selected[..]) };
                (above, (row + 1 < rows).then(|| &builds[row + 1].selected[..]))
            };
            merge_runs(&selected, |start, end, _| {
                let corners = if round { crate::selection_look::round_corners(above, below, start, end) } else { [false; 4] };
                // A reversed selection is filled in the colour of each cell, so a run of selected cells is cut where the colour changes: the cut edges are square and
                // the ends of the run keep the corners that the outline gave them. A run of one colour, which is every run unless the selection is reversed, is whole.
                let fill_of = |col: usize| build.fills.get(col).copied().flatten().unwrap_or(verdict.fill);
                let mut from = start;
                while from < end {
                    let colour = fill_of(from);
                    let to = (from + 1..end).find(|&col| fill_of(col) != colour).unwrap_or(end);
                    let (first, last) = (from == start, to == end);
                    selection_rects.push((
                        Bounds::new(cell_at(row, from), size(px((to - from) as f32 * cell_w), px(cell_h))),
                        [corners[0] && first, corners[1] && last, corners[2] && last, corners[3] && first],
                        colour,
                    ));
                    from = to;
                }
            });
        }

        // What the pane wears while a program on the alternate screen paints the whole edge of its screen in one colour (`ground`): looked at
        // in the cells just read, so that nothing is read twice, and only where the key is on. The window is told when it changes, and the pane
        // is drawn again later where a change is waiting to stand. A grid that is another size than in the frame before is a resize, and begins
        // the hold that keeps what the pane wears through the redraw the program makes of its screen (`ground::RESIZE_SETTLE`).
        let ground_keys = self.view.read(cx).ground.keys;
        let alternate = mode.contains(TermMode::ALT_SCREEN);
        if ground_keys.follow || ground_keys.extend.is_on() {
            self.view.update(cx, |view, _| view.ground.resized(now, (cols, rows)));
        }
        if ground_keys.follow {
            let look = self.view.update(cx, |view, _| {
                view.ground.look(now, &palette, alternate, || crate::ground::edge_colour(cols, rows, |row, col| builds[row].bg[col]))
            });
            if look.changed || look.again_in.is_some() {
                self.view.update(cx, |view, cx| {
                    if look.changed {
                        cx.emit(crate::view::TerminalViewEvent::Ground);
                    }
                    if let Some(after) = look.again_in {
                        view.wake_ground(after, cx);
                    }
                });
            }
        }

        // What `padding_colour = "extend"` or `"extend-always"` carries out of the edge cells into the band round them (`ground::carried`): read in the
        // cells just read too, and only where the key is on. The pane's own colour stays where a cell at the edge has none; `extend` also leaves out
        // what is only a mark (`ground::carried_checked`) and `extend-always` carries all of it.
        let extend = self.view.read(cx).ground.keys.extend;
        let band = if extend.is_on() {
            // The band is as wide as the room the pane has (`terminal.padding_x` and `padding_y`), the room that `pane_view.rs` laid
            // the body out with.
            let (side, foot) = (crate::config::padding_of(self.view.read(cx).padding), crate::config::padding_y_of(self.view.read(cx).padding_y));
            let cell_bg = |row: usize, col: usize| builds[row].bg[col];
            let carried = if extend == crate::ground::Extend::Always { crate::ground::carried(cols, rows, cell_bg) } else { crate::ground::carried_checked(cols, rows, cell_bg) };
            // While the hold of a resize is on the strips of the frames before stand in for an edge that says nothing; the pane is drawn again when it ends.
            let (carried, held) = self.view.update(cx, |view, _| view.ground.hold_band(now, alternate, carried));
            if let Some(after) = held {
                self.view.update(cx, |view, cx| view.wake_ground(after, cx));
            }
            crate::ground::band(&carried, grid, (cell_w, cell_h), (cols, rows), shift, (side, foot))
        } else {
            Vec::new()
        };
        self.view.update(cx, |view, _| {
            if view.ground.painted != band {
                view.ground.painted = band.clone();
            }
        });

        // What the tests read of the selection: the runs as drawn, with the colour of the fill, and how many cells took the person's text colour.
        #[cfg(test)]
        self.view.update(cx, |view, _| {
            view.selection_drawn = selection_rects.iter().map(|(rect, corners, fill)| (*rect, *corners, *fill)).collect();
            view.selection_text_cells = text_changed;
        });

        // What a click, the wheel and a drag are told in is what this frame draws.
        let drawn_fold = fold.clone();
        self.view.update(cx, |view, _| view.fold = drawn_fold);

        // Text found by the find bar.
        let (top_line, bottom_line) = fold.as_ref().and_then(Screen::lines).unwrap_or((-shown_offset, rows as i32 - 1 - shown_offset));
        let mut found = Vec::new();
        let find = self.view.read(cx).find.clone();
        if let Some(find) = find {
            let bar = find.read(cx);
            let (matches, current) = (bar.matches(), bar.current());
            let first = matches.partition_point(|hit| hit.end.line.0 < top_line);
            for (index, hit) in matches.iter().enumerate().skip(first) {
                if hit.start.line.0 > bottom_line {
                    break;
                }
                let from = hit.start.line.0.max(top_line);
                let to = hit.end.line.0.min(bottom_line);
                for line in from..=to {
                    if let Some(span) = hit.columns_on(Line(line), cols) {
                        let Some(row) = row_on_pane(fold.as_ref(), shown_offset, line).filter(|row| *row >= 0 && (*row as usize) < rows) else {
                            continue;
                        };
                        let row = row as usize;
                        found.push((
                            Bounds::new(
                                cell_at(row, span.start),
                                size(px((span.end - span.start) as f32 * cell_w), px(cell_h)),
                            ),
                            current == Some(index),
                        ));
                    }
                }
            }
        }

        // The underline of the link under the pointer.
        let mut link = Vec::new();
        if let Some(hovered) = self.view.read(cx).hover_link.clone() {
            let from = hovered.span.start.line.0.max(top_line);
            let to = hovered.span.end.line.0.min(bottom_line);
            for line in from..=to {
                if let Some(span) = hovered.span.columns_on(Line(line), cols) {
                    let Some(row) = row_on_pane(fold.as_ref(), shown_offset, line).filter(|row| *row >= 0 && (*row as usize) < rows) else {
                        continue;
                    };
                    let row = row as usize;
                    let at = cell_at(row, span.start);
                    link.push(Bounds::new(
                        point(at.x, at.y + px(cell_h - 2.0)),
                        size(px((span.end - span.start) as f32 * cell_w), px(1.0)),
                    ));
                }
            }
        }

        // Text.
        let mut lines = Vec::new();
        let mut fitted = Vec::new();
        let mut hand_lines: Vec<ByHand> = Vec::new();
        for (row, build) in builds.into_iter().enumerate() {
            // The glyphs that are drawn on their own: as wide as the font makes them, and no wider than the cell they are
            // in, or the two when the cell after is blank; a narrower one is centred; none spills into the next cell.
            for fit in &build.fits {
                let own = if fit.bold { &bold } else { &regular };
                let shaped_in = |face: &Font, font_size: Pixels| {
                    let run = TextRun {
                        len: fit.text.len(),
                        font: face.clone(),
                        color: fit.color,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    text_system.shape_line(SharedString::from(fit.text.clone()), font_size, &[run], None)
                };
                // A symbol that the pane's face draws as a box is drawn in the carried symbols where the text system cannot reach them by the list (`symbols::face_for`).
                let carried = termfont::symbols::face_for(own, &look.fallbacks, |face| {
                    shaped_in(face, font_size).runs.iter().flat_map(|run| run.glyphs.iter().map(|glyph| glyph.id.0)).collect()
                });
                let face = carried.as_ref().unwrap_or(own);
                let run_at = |font_size: Pixels| shaped_in(face, font_size);
                let natural = run_at(font_size);
                let next_blank = build.chars.get(fit.col + 1).is_none_or(|next| *next == ' ');
                let cells = if fit.span > 1 { fit.span } else { termfont::symbol_cells(f32::from(natural.width()), cell_w, next_blank) };
                let room = cells as f32 * cell_w;
                let fit_size = termfont::fit_size(f32::from(font_size), f32::from(natural.width()), room);
                let line = if fit_size == f32::from(font_size) { natural } else { run_at(px(fit_size)) };
                let left = ((room - f32::from(line.width())) / 2.0).max(0.0);
                let cell = cell_at(row, fit.col);
                fitted.push((Bounds::new(cell, size(px(room), px(cell_h))), point(cell.x + px(left), cell.y), line));
            }
            let decorated = build
                .runs
                .iter()
                .any(|run| run.underline.is_some() || run.strikethrough.is_some());
            if build.text.trim().is_empty() && !decorated {
                continue;
            }
            let cells = build.chars.len();
            // The runs of this row that the family has no face for and that the pane draws by hand (`font.force_styles`): none unless the switch is on and a run needs it.
            let by_hand: Vec<termfont::faux::Made> = match &made {
                Some(made) => build.kinds.iter().map(|kind| made[usize::from(*kind)]).collect(),
                None => Vec::new(),
            };
            let leaning = by_hand.iter().any(|made| made.italic);
            let text = SharedString::from(build.text);
            let mut runs = build.runs;
            // The row's own line leaves the runs that lean to the lines that draw them leaning, so that they are not there twice.
            let shape = |runs: &[TextRun]| {
                if leaning {
                    text_system.shape_line(text.clone(), font_size, &termfont::faux::without(runs, |at| by_hand[at].italic), Some(px(cell_w)))
                } else {
                    text_system.shape_line(text.clone(), font_size, runs, Some(px(cell_w)))
                }
            };
            let mut shaped = shape(&runs);
            // A font that makes one glyph of several characters leaves the cells after it one place too far to the left
            // (the toolkit hands cells out by glyph): such a row is drawn again with no ligatures, in its own cells.
            if let Some(plain) = &plain {
                let glyphs: usize = shaped.runs.iter().map(|run| run.glyphs.len()).sum();
                if termfont::lost_cells(glyphs, cells) {
                    runs = runs.iter().zip(&build.kinds).map(|(run, kind)| TextRun { font: plain.get(*kind).clone(), ..run.clone() }).collect();
                    shaped = shape(&runs);
                }
            }
            let origin = cell_at(row, 0);
            // A line for each way a run is made: a bold alone, a lean alone, and both. The runs are the row's own, so that the glyphs stand where they stand in it.
            for (lean, bold) in [(false, true), (true, false), (true, true)] {
                let wanted = |at: usize| by_hand[at].italic == lean && by_hand[at].bold == bold;
                if (0..by_hand.len()).any(wanted) {
                    let line = text_system.shape_line(text.clone(), font_size, &termfont::faux::only(&runs, wanted), Some(px(cell_w)));
                    hand_lines.push(ByHand { origin, line, lean, bold });
                }
            }
            lines.push((origin, shaped));
        }

        // Cursor. How much of it is drawn is the blink's (`cursor_kit`): all of it unless it blinks and is at its dark.
        let cursor_paint = cursor_info.as_ref().and_then(|info| cursor_kit::shape_to_paint(info.2, cursor_keys.shape, focused));
        let cursor_alpha = match (&cursor_info, cursor_paint) {
            (Some(info), Some(paint)) => {
                let facts = cursor_kit::Facts {
                    cell: (info.0, info.1),
                    asked_blinking: cursor_asked_blinking,
                    hollow: paint.hollow,
                    keyboard_here: focused,
                    in_front: crate::notify::window_active(window),
                    own_screen: alternate,
                    scrolled: shown_offset.max(0) as usize,
                };
                self.view.update(cx, |view, cx| {
                    // The rows that a dragged pane gained or lost move the cursor with the text: that is no jump, and lights no trail (b4011).
                    if resized {
                        view.cursor.text_moved();
                    }
                    view.cursor.frame(facts, cx)
                })
            }
            _ => {
                self.view.update(cx, |view, _| view.cursor.idle());
                1.0
            }
        };
        // The glow behind a cursor that is drawn solid (`cursor_glow`, off unless it is asked for), and the flash of it that the keyboard's coming gives: what `cursor_kit` says it is at this moment.
        let glow = cursor_paint.filter(|paint| !paint.hollow).and_then(|_| {
            let now = cursor_kit::clock(cx);
            self.view.read(cx).cursor.glow_at(now)
        });
        // The look's accent for the block, and the letter under it, unless the program gave the cursor a colour of its own.
        let (cursor_block, cursor_letter) = cursor_kit::ink::block_and_letter(cursor_set_colour, &palette);
        // Where a cursor that glides is between its two cells (`cursor_glide`, off unless it is asked for): none at rest, so that a cursor on its cell is drawn as it always was.
        let flying = cursor_paint.filter(|paint| !paint.hollow).and_then(|_| {
            let now = cursor_kit::clock(cx);
            self.view.read(cx).cursor.glide_at(now)
        });
        let cursor = cursor_info.zip(cursor_paint).map(|((row, col, _, cluster, wide, is_bold), paint)| {
            let width = if wide { 2.0 * cell_w } else { cell_w };
            let place = match flying {
                Some(spot) => point(origin.x + px(spot.column * cell_w), origin.y + px(spot.row * cell_h + shift)),
                None => cell_at(row, col),
            };
            let cursor_bounds = Bounds::new(place, size(px(width), px(cell_h)));
            // The block of the pane that has the keyboard is the accent; the outline of one that has lost it is the text's own colour, quiet.
            let color = if paint.hollow { palette.hollow_cursor() } else { cursor_block }.opacity(cursor_alpha);
            let radius = if paint.form == cursor_kit::Form::Rounded { cursor_kit::soft_radius(cell_w, cell_h) } else { 0.0 };
            let glyph = (paint.fills_cell() && cursor_alpha > 0.0).then_some(cluster).flatten().map(|text| {
                let run = TextRun {
                    len: text.len(),
                    font: if is_bold { bold.clone() } else { regular.clone() },
                    color: cursor_letter.opacity(cursor_alpha),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let line = text_system.shape_line(
                    SharedString::from(text),
                    font_size,
                    &[run],
                    Some(px(cell_w)),
                );
                (cell_at(row, col), line)
            });
            CursorPaint { drawn: cursor_kit::Drawn { paint, cell: cursor_bounds, radius: px(radius), color, glow }, glyph, flying: flying.is_some() }
        });

        // The trail of a cursor that jumped (`cursor_trail`): the cells it crossed, in the cursor's own ink at the strength the trail has now. None for a
        // cursor that is an outline (its pane has not the keyboard) or is not drawn, and none for a cell that the screen no longer has (a pane that was
        // made smaller since the jump). The frames that carry it down to nothing are the cursor's one task's (`cursor_kit::Cursor::frame`).
        let trail: Vec<(Bounds<Pixels>, Hsla)> = match &cursor {
            Some(shown) if !shown.drawn.paint.hollow => {
                let now = cursor_kit::clock(cx);
                let ink = cursor_block;
                self.view
                    .read(cx)
                    .cursor
                    .trail_at(now)
                    .into_iter()
                    .filter(|(cell, _)| cell.row < rows && cell.column < cols)
                    .map(|(cell, alpha)| (Bounds::new(cell_at(cell.row, cell.column), size(px(cell_w), px(cell_h))), ink.opacity(alpha)))
                    .collect()
            }
            _ => Vec::new(),
        };
        // The named looks of that trail (`cursor_trail_style`): shapes between the cell the cursor left and the one it came to, in the same cases as the cells and under the text as they are.
        // A jump between cells that the screen no longer has (a pane made smaller since) leaves none. The cursor's one task asks for the frames, as it does for the cells.
        let effect: Vec<cursor_kit::effect::Piece> = match &cursor {
            Some(shown) if !shown.drawn.paint.hollow => match self.view.read(cx).cursor.jump_at(cursor_kit::clock(cx)) {
                Some(jump) if jump.from.0.max(jump.to.0) < rows && jump.from.1.max(jump.to.1) < cols => {
                    let rect = |(row, column): (usize, usize)| {
                        let at = cell_at(row, column);
                        cursor_kit::effect::Rect { x: f32::from(at.x), y: f32::from(at.y), w: cell_w, h: cell_h }
                    };
                    cursor_kit::effect::pieces(jump.style, rect(jump.from), rect(jump.to), jump.age, &cursor_kit::effect::Inks::of(&palette))
                }
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };

        // The rest of a command, in grey, from the cursor on. Under a block
        // cursor its first letter is in the colour of the text of the cursor,
        // which is what can be read there.
        let mut hint = Vec::new();
        let mut hint_cap = None;
        let mut hint_area = None;
        if let Some(found) = suggestion {
            let row = row_on_pane(fold.as_ref(), shown_offset, found.at.line.0).unwrap_or(0).max(0) as usize;
            let col = found.at.column.0;
            let under_block = cursor.as_ref().is_some_and(|cursor| cursor.drawn.paint.fills_cell());
            let mut piece = |text: &str, color: Hsla, at: usize| {
                if text.is_empty() {
                    return;
                }
                let run = TextRun {
                    len: text.len(),
                    font: regular.clone(),
                    color,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let line =
                    text_system.shape_line(SharedString::from(text.to_string()), font_size, &[run], Some(px(cell_w)));
                hint.push((cell_at(row, at), line));
            };
            let grey = to_hsla(palette.fg).opacity(0.42);
            match found.text.chars().next() {
                Some(first) if under_block => {
                    let (head, rest) = found.text.split_at(first.len_utf8());
                    // The first letter is the cursor's text while the block is there, and the hint's grey while the block is dark.
                    let ink = cursor_letter;
                    piece(head, if cursor_alpha >= 1.0 { ink } else { crate::theme::mix(grey, ink, cursor_alpha) }, col);
                    piece(rest, grey, col + crate::suggest::width(first));
                }
                _ => piece(&found.text, grey, col),
            }
            // Until one was taken with a key, a key cap with its word says which key does it, drawn as the window draws
            // keys elsewhere: a cap of its own tone, the faintest ink. It is drawn only where there is room for it.
            let end = col + found.text.chars().map(crate::suggest::width).sum::<usize>();
            let mut last = end;
            if !crate::suggest::learned()
                && let Some(cap) = crate::typeahead::cap::place(end, found.limit.min(cols))
            {
                let height = (cell_h - 2.0).clamp(10.0, crate::controls::CAP);
                let x = cell_at(row, cap.col);
                let top = x.y + px((cell_h - height) / 2.0);
                let cap_cells = crate::typeahead::cap::CAP_CELLS as f32;
                hint_cap = Some((
                    Bounds::new(point(x.x, top), size(px(cell_w * cap_cells), px(height))),
                    crate::design::hover_over(&theme, to_hsla(palette.bg)),
                ));
                if let Some(word) = cap.word {
                    piece(crate::typeahead::words::ACCEPT, theme.text_faint, word);
                }
                // The arrow stands in the middle of the cap, in the ink that a key cap has.
                let arrow = crate::typeahead::words::ALL_KEY;
                let run = TextRun {
                    len: arrow.len(),
                    font: regular.clone(),
                    color: theme.text_faint,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let line = text_system.shape_line(SharedString::from(arrow), font_size, &[run], Some(px(cell_w)));
                hint.push((point(x.x + px(cell_w * (cap_cells - 1.0) / 2.0), x.y), line));
                last = cap.end();
            }
            // What the pointer rests on to be told where the text came from: the text and what is drawn beside it.
            hint_area = Some(crate::view::HintArea {
                bounds: Bounds::new(cell_at(row, col), size(px((last - col) as f32 * cell_w), px(cell_h))),
                why: found.why.clone(),
                text: found.text.clone(),
            });
        }
        // The view lays the tooltip's place out from where this frame drew the text: it is told when that is not where it was
        // (and only then, so that a frame that draws the same does not ask for another).
        self.view.update(cx, |view, cx| {
            if view.hint_area != hint_area {
                view.hint_area = hint_area;
                cx.notify();
            }
        });

        // Text being composed by an input method, drawn over the grid from the cursor on, a piece for each row it runs
        // over, with the underline that says it is not the program's yet.
        let marked: Vec<(Bounds<Pixels>, ShapedLine)> = match (marked_from, marked_text) {
            (Some(from), Some(text)) => compose::lay_out(&text, from, rows, cols)
                .pieces
                .into_iter()
                .map(|piece| {
                    let run = TextRun {
                        len: piece.text.len(),
                        font: regular.clone(),
                        color: to_hsla(palette.fg),
                        background_color: None,
                        underline: Some(UnderlineStyle {
                            thickness: px(1.0),
                            color: Some(to_hsla(palette.fg)),
                            wavy: false,
                        }),
                        strikethrough: None,
                    };
                    let line = text_system.shape_line(SharedString::from(piece.text), font_size, &[run], Some(px(cell_w)));
                    let area = Bounds::new(cell_at(piece.row, piece.col), size(px(cell_w * piece.cells as f32), px(cell_h)));
                    (area, line)
                })
                .collect(),
            _ => Vec::new(),
        };

        // Letters shown ahead of the host (`echo_ahead`): dim and underlined, each held to its cell, on the blank cells where the host is
        // about to print them. The host's own text takes their place on the frame after it comes.
        let ahead_frame = ahead_letters.is_some();
        let ahead: Vec<(Bounds<Pixels>, ShapedLine)> = ahead_letters
            .iter()
            .filter_map(|(spot, text)| {
                let row = row_on_pane(fold.as_ref(), shown_offset, spot.line).filter(|row| *row >= 0 && (*row as usize) < rows)? as usize;
                // Not past the row: the pane may have been made narrower than it was when the letters were typed.
                let text: String = text.chars().take(cols.saturating_sub(spot.column)).collect();
                let cells = text.chars().count();
                if cells == 0 {
                    return None;
                }
                let dim = to_hsla(palette.fg).opacity(0.55);
                let run = TextRun {
                    len: text.len(),
                    font: regular.clone(),
                    color: dim,
                    background_color: None,
                    underline: Some(UnderlineStyle { thickness: px(1.0), color: Some(dim), wavy: false }),
                    strikethrough: None,
                };
                let line = text_system.shape_line(SharedString::from(text), font_size, &[run], Some(px(cell_w)));
                Some((Bounds::new(cell_at(row, spot.column), size(px(cell_w * cells as f32), px(cell_h))), line))
            })
            .collect();

        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        // The rows and the strip beside them are one box that the frame asks about the pointer: is something in front of it that takes it
        // (`TerminalView::pointer_covered`)? A box that is only asked about blocks nothing, so the rest of the frame hits as it did.
        let room = self.view.read(cx).strip_room();
        let shield = window.insert_hitbox(crate::view::strip_bounds(bounds, room), HitboxBehavior::Normal);
        self.view.update(cx, |view, _| view.shield = Some(shield));

        // The cells of a copy flash while they are selected: `copy_flash` says how much is left, and has nothing for a pane that was
        // not copied from.
        // accent: press — the colour of a link in the terminal's text, and of the flash of the cells that were copied (a cue of a moment)
        let accent = theme.accent;
        let flash = match selection_rects.is_empty() {
            true => 0.0,
            false => self.view.read(cx).copy_flash.strength(crate::widgets::now()),
        };

        // What a re-wrap dissolves from: this frame's cells are kept for the next, and a dissolve that is going has the frame before painted over them,
        // fainter by the frame (`dissolve`).
        let lists = Rc::new(Lists { rects, lines, underlines: underlines_out, fitted, blocks: blocks_out });
        let old = if resize.rewrap != ResizeRewrap::Off {
            let picture = Rc::new(Picture::of(
                bounds.origin,
                Cells { lists: &lists, cell_h: px(cell_h), text_dx, strokes: &strokes },
            ));
            self.view.update(cx, |view, _| {
                let old = view.glide.dissolving(now);
                view.glide.keep(picture);
                old
            })
        } else {
            None
        };
        let old = old.map(|(picture, left)| {
            let mut layer = picture.layer(bounds.size, left);
            layer.prepaint_as_root(bounds.origin, bounds.size.map(AvailableSpace::Definite), window, cx);
            layer
        });
        // The window draws a frame for a drag that may go on, an offset that is being paid back, a width that is held and a dissolve; and for no other reason.
        if !crate::widgets::step_mode() && self.view.read(cx).glide.active(now) {
            window.request_animation_frame();
        }

        Layout {
            cell_h: px(cell_h),
            hitbox,
            reporting_mouse: mode.intersects(TermMode::MOUSE_MODE),
            lists,
            band,
            flash: (flash, if flash > 0.0 { crate::copy_flash::peak(&palette, accent) } else { palette.selection }),
            selection: selection_rects,
            selection_color: verdict.fill,
            selection_radius: px(((cell_h * 0.25).round().max(2.0)).min(cell_w / 2.0).min(cell_h / 2.0)),
            found,
            found_colors: (theme.find_match, theme.find_current),
            link,
            link_color: accent,
            cursor,
            trail,
            effect,
            hint,
            hint_cap,
            marked,
            ahead,
            ahead_frame,
            text_dx,
            strokes,
            by_hand: hand_lines,
            bold_offset,
            old,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _state: &mut Self::RequestLayoutState,
        layout: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.set_cursor_style(
            if !layout.link.is_empty() {
                CursorStyle::PointingHand
            } else if layout.reporting_mouse {
                CursorStyle::Arrow
            } else {
                CursorStyle::IBeam
            },
            &layout.hitbox,
        );

        // A float that lands over a pointer at rest makes no move: the block that was lit under it is let go by the frame that finds it there.
        self.view.update(cx, |view, cx| view.let_go_covered_block(window, cx));

        // Drags and releases matter even when the pointer has left the pane.
        let view = self.view.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| match phase {
            DispatchPhase::Bubble => view.update(cx, |view, cx| view.mouse_moved(event, window, cx)),
            // What lies over the pane may stop a move before it comes round to the pane in the bubble phase: the capture phase goes first.
            DispatchPhase::Capture => view.update(cx, |view, cx| view.let_go_covered_block(window, cx)),
        });
        let view = self.view.clone();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble {
                view.update(cx, |view, cx| view.mouse_released(event, window, cx));
            }
        });

        // The band that `extend` fills lies outside the box of the cells, so it is painted before the mask that keeps the rest inside it.
        for (rect, color) in &layout.band {
            window.paint_quad(fill(*rect, *color));
        }

        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            window.handle_input(
                &self.focus,
                ElementInputHandler::new(bounds, self.view.clone()),
                cx,
            );

            for (rect, color) in &layout.lists.rects {
                window.paint_quad(fill(*rect, *color));
            }
            for (rect, current) in &layout.found {
                let color = if *current { layout.found_colors.1 } else { layout.found_colors.0 };
                window.paint_quad(quad(
                    *rect,
                    px(3.0),
                    color,
                    0.0,
                    gpui_kit::transparent_black(),
                    BorderStyle::Solid,
                ));
            }
            for run in &layout.selection {
                paint_selection(window, run, layout.selection_radius, run.2);
            }
            // The cells that were just copied light up over the selection and fade, in the same layer, under the text. Where the clock is
            // stepped by hand (`CURSIO_MOTION=step`) the next frame is the script's, and nothing asks for one.
            let (left, flash) = layout.flash;
            if left > 0.0 {
                for run in &layout.selection {
                    paint_selection(window, run, layout.selection_radius, flash.opacity(left));
                }
                if !crate::widgets::step_mode() {
                    window.request_animation_frame();
                }
            }

            // The cells that a cursor that jumped crossed, in its ink and fading, are under the text with the cursor's own block. No frame is asked
            // for here: the cursor's one task is asleep until the next step of the fade, and none is after the last.
            for (rect, color) in &layout.trail {
                window.paint_quad(fill(*rect, *color));
            }
            // The shapes of a named look of that trail go under the text with them, and ask for no frame either.
            for piece in &layout.effect {
                piece.paint(window);
            }

            // A block cursor goes under the text, which is redrawn in the
            // cursor's contrasting colour below. While the old lines dissolve it goes over them instead, so that it is a part of the new picture
            // and is not dimmed under the old one.
            let dissolving = layout.old.is_some();
            if !dissolving && let Some(cursor) = &layout.cursor {
                cursor.drawn.paint_under(window);
            }

            // The text stands in the middle of its cell (`cell_width`), and with `thicken` it is drawn once more a part of a device pixel to the right.
            let moved = |origin: &Point<Pixels>| point(origin.x + layout.text_dx, origin.y);
            for (origin, line) in &layout.lists.lines {
                let at = moved(origin);
                let _ = line.paint(at, layout.cell_h, TextAlign::Left, None, window, cx);
                for stroke in &layout.strokes {
                    let _ = line.paint(point(at.x + *stroke, at.y), layout.cell_h, TextAlign::Left, None, window, cx);
                }
            }
            // Bold and italic that are drawn by hand (`font.force_styles`): a bold is the text laid once more a little to the right, an italic is the row drawn in bands, each
            // moved further to the right the higher it stands over the baseline.
            for hand in &layout.by_hand {
                let at = moved(&hand.origin);
                if hand.lean {
                    let (ascent, descent) = (hand.line.ascent, hand.line.descent);
                    let baseline = f32::from((layout.cell_h - (ascent + descent)) / 2.0 + ascent);
                    let room = px(termfont::faux::lean_room(baseline));
                    let width = hand.line.width() + room + room;
                    for band in termfont::faux::lean_bands(f32::from(layout.cell_h), baseline, termfont::faux::BAND) {
                        let mask = Bounds::new(point(at.x - room, at.y + px(band.top)), size(width, px(band.height)));
                        window.with_content_mask(Some(ContentMask { bounds: mask }), |window| {
                            let leaned = point(at.x + px(band.shift), at.y);
                            let _ = hand.line.paint(leaned, layout.cell_h, TextAlign::Left, None, window, cx);
                            if hand.bold {
                                let _ = hand.line.paint(point(leaned.x + layout.bold_offset, leaned.y), layout.cell_h, TextAlign::Left, None, window, cx);
                            }
                        });
                    }
                } else if hand.bold {
                    let _ = hand.line.paint(point(at.x + layout.bold_offset, at.y), layout.cell_h, TextAlign::Left, None, window, cx);
                }
            }
            for (rect, color) in &layout.lists.underlines {
                window.paint_quad(fill(*rect, *color));
            }
            for (room, origin, line) in &layout.lists.fitted {
                window.with_content_mask(Some(ContentMask { bounds: *room }), |window| {
                    let _ = line.paint(*origin, layout.cell_h, TextAlign::Left, None, window, cx);
                    for stroke in &layout.strokes {
                        let _ = line.paint(point(origin.x + *stroke, origin.y), layout.cell_h, TextAlign::Left, None, window, cx);
                    }
                });
            }
            for (cell, ch, color) in &layout.lists.blocks {
                blocks::paint(window, *cell, *ch, *color);
            }
            if let Some((cap, color)) = &layout.hint_cap {
                window.paint_quad(quad(
                    *cap,
                    px(crate::design::Form::Chip.corner().points()),
                    *color,
                    0.0,
                    gpui_kit::transparent_black(),
                    BorderStyle::Solid,
                ));
            }
            for (origin, line) in &layout.hint {
                let _ = line.paint(moved(origin), layout.cell_h, TextAlign::Left, None, window, cx);
            }

            // The old lines, fading, over everything that is the new picture's (`dissolve`); the cursor and what stands over the text come after them.
            if let Some(old) = layout.old.as_mut() {
                old.paint(window, cx);
                if let Some(cursor) = &layout.cursor {
                    cursor.drawn.paint_under(window);
                }
            }

            if let Some(cursor) = &layout.cursor {
                cursor.drawn.paint_over(window);
                if let Some((origin, glyph)) = &cursor.glyph {
                    if cursor.flying {
                        // The letter is in the colour that reads on the block, and the block is not on it yet: it takes that colour only where the block is.
                        let mask = ContentMask { bounds: cursor.drawn.cell };
                        window.with_content_mask(Some(mask), |window| {
                            let _ = glyph.paint(moved(origin), layout.cell_h, TextAlign::Left, None, window, cx);
                        });
                    } else {
                        let _ = glyph.paint(moved(origin), layout.cell_h, TextAlign::Left, None, window, cx);
                    }
                }
            }

            for rect in &layout.link {
                window.paint_quad(fill(*rect, layout.link_color));
            }

            for (area, line) in &layout.marked {
                window.paint_quad(fill(*area, layout.selection_color));
                let _ = line.paint(moved(&area.origin), layout.cell_h, TextAlign::Left, None, window, cx);
            }

            // What stands ahead of the host. Where the clock is stepped by hand the next frame is the script's, and nothing asks for one.
            for (area, line) in &layout.ahead {
                let _ = line.paint(moved(&area.origin), layout.cell_h, TextAlign::Left, None, window, cx);
            }
            if layout.ahead_frame && !crate::widgets::step_mode() {
                window.request_animation_frame();
            }
        });
    }
}

/// Paints one run of a selection: a plain fill, or one with the round corners that `selection_round` asked for.
fn paint_selection(window: &mut Window, run: &(Bounds<Pixels>, [bool; 4], Hsla), radius: Pixels, colour: Hsla) {
    let (bounds, corners, _) = run;
    if corners.iter().any(|round| *round) {
        let at = |round: bool| if round { radius } else { px(0.0) };
        let radii = gpui_kit::Corners { top_left: at(corners[0]), top_right: at(corners[1]), bottom_right: at(corners[2]), bottom_left: at(corners[3]) };
        window.paint_quad(quad(*bounds, radii, colour, 0.0, gpui_kit::transparent_black(), BorderStyle::Solid));
    } else {
        window.paint_quad(fill(*bounds, colour));
    }
}

/// Marks the cell at `col` as selected. A wide character is selected whole, whichever of its two cells the selection
/// reaches: the highlight never covers half of one.
fn select_cell(selected: &mut [bool], col: usize, flags: Flags) {
    selected[col] = true;
    if flags.contains(Flags::WIDE_CHAR) && col + 1 < selected.len() {
        selected[col + 1] = true;
    }
    if flags.contains(Flags::WIDE_CHAR_SPACER) && col > 0 {
        selected[col - 1] = true;
    }
}

#[cfg(test)]
mod tests {
    use super::{drawn, select_cell};
    use alacritty_terminal::term::cell::Flags;

    /// The contrast of two colours as the web content guidelines have it: 1 for the same colour, 21 for black on white.
    fn contrast(a: [f32; 3], b: [f32; 3]) -> f32 {
        let light = |c: [f32; 3]| {
            let linear = |v: f32| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
            0.2126 * linear(c[0]) + 0.7152 * linear(c[1]) + 0.0722 * linear(c[2])
        };
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn selected_text_can_be_read_in_every_look() {
        use crate::theme::{Theme, schemes};
        let mut worst = (f32::MAX, "");
        for scheme in schemes::all() {
            let palette = Theme::from_scheme(scheme).term;
            let under = gpui_kit::Rgba::from(palette.selection);
            let bg = |c: alacritty_terminal::vte::ansi::Rgb| [c.r as f32 / 255.0, c.g as f32 / 255.0, c.b as f32 / 255.0];
            // The highlight is put on the cell's own background, as much of it as its opacity says.
            let behind: Vec<f32> = bg(palette.bg).iter().zip([under.r, under.g, under.b]).map(|(back, over)| back * (1.0 - under.a) + over * under.a).collect();
            let seen = contrast(bg(palette.fg), [behind[0], behind[1], behind[2]]);
            if seen < worst.0 {
                worst = (seen, scheme.id);
            }
            // The text of every colour that is plain (not the dark greys of black) stays readable on it, as far as the
            // look itself lets it.
            assert!(seen >= 3.0, "{}: text over the selection has a contrast of {seen:.2}", scheme.id);
        }
        eprintln!("worst contrast of text over the selection: {:.2} ({})", worst.0, worst.1);
    }

    #[test]
    fn a_wide_character_is_highlighted_whole_from_either_of_its_cells() {
        // Cells 2 and 3 are one character: the first, then its spacer.
        let mut from_the_left = [false; 6];
        select_cell(&mut from_the_left, 2, Flags::WIDE_CHAR);
        assert_eq!(from_the_left, [false, false, true, true, false, false]);
        let mut from_the_right = [false; 6];
        select_cell(&mut from_the_right, 3, Flags::WIDE_CHAR_SPACER);
        assert_eq!(from_the_right, [false, false, true, true, false, false]);
        // A plain cell is itself, and a wide one at the very edge has no cell to the right to take.
        let mut plain = [false; 3];
        select_cell(&mut plain, 1, Flags::empty());
        assert_eq!(plain, [false, true, false]);
        let mut edge = [false; 3];
        select_cell(&mut edge, 2, Flags::WIDE_CHAR);
        assert_eq!(edge, [false, false, true]);
    }

    #[test]
    fn a_tab_that_was_moved_over_is_drawn_as_a_blank_and_the_rest_as_it_is() {
        assert_eq!(drawn('\t'), ' ');
        assert_eq!(drawn('\0'), ' ');
        assert_eq!(drawn('\u{7f}'), ' ');
        assert_eq!(drawn('a'), 'a');
        assert_eq!(drawn(' '), ' ');
        assert_eq!(drawn('世'), '世');
        assert_eq!(drawn('\u{2500}'), '\u{2500}');
    }

    #[test]
    fn a_red_curly_underline_keeps_its_colour_and_styles_draw_distinctly() {
        use super::{
            UnderlineKind, push_custom_underline, style_key_for_cell, to_hsla,
            underline_style_for_key,
        };
        use crate::theme::{Theme, schemes};
        use alacritty_terminal::term::color::Colors;
        use alacritty_terminal::vte::ansi::{Color, Rgb};
        use gpui_kit::{Bounds, point, px, size};

        let palette = Theme::from_scheme(&schemes::all()[0]).term;
        let colors = Colors::default();
        let fg = to_hsla(palette.fg);
        let red = Color::Spec(Rgb { r: 255, g: 59, b: 48 });
        let red_hsla = to_hsla(palette.resolve(red, &colors));

        // SGR 4:3 curly underline with SGR 58:2::255:59:48 red underline colour keeps its red colour.
        let curly_red = style_key_for_cell(fg, Flags::UNDERCURL, Some(red), &palette, &colors);
        assert_eq!(curly_red.underline, UnderlineKind::Curly);
        assert_eq!(curly_red.underline_color, red_hsla);
        assert_ne!(curly_red.underline_color, fg);
        let ul_style = underline_style_for_key(&curly_red).expect("curly uses GPUI UnderlineStyle");
        assert!(ul_style.wavy);
        assert_eq!(ul_style.color, Some(red_hsla));

        // Without SGR 58, the underline falls back to the cell's foreground colour.
        let curly_default = style_key_for_cell(fg, Flags::UNDERCURL, None, &palette, &colors);
        assert_eq!(curly_default.underline_color, fg);
        assert_ne!(curly_red, curly_default, "cells with different underline colours do not merge runs");

        // Double, dotted, and dashed underlines bypass single-line UnderlineStyle and produce distinct segments.
        let span = Bounds::new(point(px(0.0), px(0.0)), size(px(16.0), px(18.0)));
        for flags in [Flags::DOUBLE_UNDERLINE, Flags::DOTTED_UNDERLINE, Flags::DASHED_UNDERLINE] {
            let key = style_key_for_cell(fg, flags, Some(red), &palette, &colors);
            assert!(underline_style_for_key(&key).is_none());
        }
        let (mut double_segs, mut dotted_segs, mut dashed_segs) = (Vec::new(), Vec::new(), Vec::new());
        push_custom_underline(&mut double_segs, UnderlineKind::Double, span, red_hsla);
        push_custom_underline(&mut dotted_segs, UnderlineKind::Dotted, span, red_hsla);
        push_custom_underline(&mut dashed_segs, UnderlineKind::Dashed, span, red_hsla);
        assert_eq!(double_segs.len(), 2, "double underline draws two parallel horizontal lines");
        assert_ne!(double_segs[0].0.origin.y, double_segs[1].0.origin.y);
        assert!(dotted_segs.len() > dashed_segs.len(), "dotted has more segments than dashed over the same span");
        assert!(dashed_segs.len() > 2, "dashed breaks the span into multiple dashes");
    }

    #[test]
    fn zwj_emoji_sequences_stay_joined_in_row_text_and_combining_marks_stay_on_cursor() {
        use super::{RowBuild, cursor_cluster_text};

        // Woman technologist (U+1F469 U+200D U+1F4BB) across 4 grid cells + '!' in col 4:
        // no space is inserted between U+200D and U+1F4BB, and 3 trailing spaces pad the 4-cell span.
        let mut row = RowBuild::new(5);
        row.push_cell_text('\u{1f469}', Flags::WIDE_CHAR, Some(&['\u{200d}']), false);
        row.push_cell_text(' ', Flags::WIDE_CHAR_SPACER, None, false);
        row.push_cell_text('\u{1f4bb}', Flags::WIDE_CHAR, None, false);
        row.push_cell_text(' ', Flags::WIDE_CHAR_SPACER, None, false);
        row.push_cell_text('!', Flags::empty(), None, false);
        row.finish_row_text();
        assert_eq!(row.text, "\u{1f469}\u{200d}\u{1f4bb}   !");
        assert_eq!(row.chars.len(), 5);

        // Family of four (U+1F468 U+200D U+1F469 U+200D U+1F467 U+200D U+1F466) across 8 grid cells:
        let mut family = RowBuild::new(8);
        for (ch, zwj) in [
            ('\u{1f468}', Some(&['\u{200d}'][..])),
            ('\u{1f469}', Some(&['\u{200d}'][..])),
            ('\u{1f467}', Some(&['\u{200d}'][..])),
            ('\u{1f466}', None),
        ] {
            family.push_cell_text(ch, Flags::WIDE_CHAR, zwj, false);
            family.push_cell_text(' ', Flags::WIDE_CHAR_SPACER, None, false);
        }
        family.finish_row_text();
        assert_eq!(
            family.text,
            "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}       "
        );
        assert_eq!(family.chars.len(), 8);

        // Rainbow flag (U+1F3F3 U+FE0F U+200D U+1F308) across 3 grid cells (1 narrow + 1 wide):
        let mut flag = RowBuild::new(3);
        flag.push_cell_text('\u{1f3f3}', Flags::empty(), Some(&['\u{fe0f}', '\u{200d}']), false);
        flag.push_cell_text('\u{1f308}', Flags::WIDE_CHAR, None, false);
        flag.push_cell_text(' ', Flags::WIDE_CHAR_SPACER, None, false);
        flag.finish_row_text();
        assert_eq!(flag.text, "\u{1f3f3}\u{fe0f}\u{200d}\u{1f308}  ");
        assert_eq!(flag.chars.len(), 3);

        // Combining acute accent (U+0301) on 'e' is preserved in the block cursor's glyph string.
        assert_eq!(
            cursor_cluster_text('e', Some(&['\u{0301}'])),
            Some("e\u{0301}".to_string())
        );
        assert_eq!(cursor_cluster_text('a', None), Some("a".to_string()));
        assert_eq!(cursor_cluster_text(' ', Some(&['\u{0301}'])), None);
        assert_eq!(cursor_cluster_text('\0', None), None);
    }
}
