//! Paints a terminal's screen.
//!
//! Each frame the visible cells are read under the terminal's lock, turned
//! into rows of styled text, background rectangles and a cursor, and then
//! drawn. Rows are shaped with `force_width` set to the cell width, which is
//! what keeps a proportional text engine on a strict grid.

use crate::blocks;
use crate::theme::to_hsla;
use crate::view::{Geometry, TerminalView};
use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::Line;
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor};
use gpui_kit::{
    App, Bounds, ContentMask, CursorStyle, DispatchPhase, Element, ElementId,
    ElementInputHandler, Entity, FocusHandle, Font, GlobalElementId, Hitbox, HitboxBehavior,
    Hsla, InspectorElementId, IntoElement, LayoutId, MouseMoveEvent, MouseUpEvent, Pixels, Point,
    ShapedLine, SharedString, StrikethroughStyle, Style, TextAlign, TextRun, UnderlineStyle,
    Window, fill, font, outline, point, px, quad, relative, size, BorderStyle,
};

/// Line height as a multiple of the font size.
const LINE_HEIGHT: f32 = 1.32;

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
    bounds: Bounds<Pixels>,
    shape: CursorShape,
    color: Hsla,
    glyph: Option<(Point<Pixels>, ShapedLine)>,
}

pub struct Layout {
    cell_h: Pixels,
    hitbox: Hitbox,
    reporting_mouse: bool,
    rects: Vec<(Bounds<Pixels>, Hsla)>,
    selection: Vec<Bounds<Pixels>>,
    selection_color: Hsla,
    /// Where text found by the find bar is, and whether it is the current one.
    found: Vec<(Bounds<Pixels>, bool)>,
    found_colors: (Hsla, Hsla),
    /// The underline of the link under the pointer.
    link: Vec<Bounds<Pixels>>,
    link_color: Hsla,
    lines: Vec<(Point<Pixels>, ShapedLine)>,
    blocks: Vec<(Bounds<Pixels>, char, Hsla)>,
    cursor: Option<CursorPaint>,
    /// The rest of a command that could follow what is typed, in pieces that
    /// are put where they go.
    hint: Vec<(Point<Pixels>, ShapedLine)>,
    marked: Option<(Bounds<Pixels>, ShapedLine)>,
    scrollbar: Option<(Bounds<Pixels>, Hsla)>,
}

#[derive(PartialEq, Clone, Copy)]
struct StyleKey {
    fg: Hsla,
    bold: bool,
    italic: bool,
    underline: bool,
    wavy: bool,
    strike: bool,
}

struct RowBuild {
    text: String,
    runs: Vec<TextRun>,
    key: Option<StyleKey>,
    bg: Vec<Option<Hsla>>,
    selected: Vec<bool>,
}

impl RowBuild {
    fn new(cols: usize) -> Self {
        RowBuild {
            text: String::with_capacity(cols),
            runs: Vec::new(),
            key: None,
            bg: vec![None; cols],
            selected: vec![false; cols],
        }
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
        let (terminal, theme, font_size, family, marked_text) = {
            let view = self.view.read(cx);
            (
                view.terminal.clone(),
                view.theme,
                view.font_size,
                view.font_family.clone(),
                view.marked_text.clone(),
            )
        };
        let palette = theme.term;
        let focused = self.focus.is_focused(window);

        let text_system = window.text_system().clone();
        let regular = font(family);
        let bold = regular.clone().bold();
        let italic = regular.clone().italic();
        let bold_italic = bold.clone().italic();
        let font_id = text_system.resolve_font(&regular);

        // Cell size is snapped to whole device pixels so that rectangles of
        // neighbouring cells meet exactly.
        let scale = window.scale_factor();
        let advance = text_system
            .advance(font_id, font_size, 'm')
            .map(|size| f32::from(size.width))
            .unwrap_or(f32::from(font_size) * 0.6);
        let cell_w = (advance * scale).round().max(1.0) / scale;
        let cell_h = (f32::from(font_size) * LINE_HEIGHT * scale).round().max(1.0) / scale;

        let cols = ((f32::from(bounds.size.width) / cell_w).floor() as i64).max(2) as usize;
        let rows = ((f32::from(bounds.size.height) / cell_h).floor() as i64).max(1) as usize;
        let resized = terminal.update(cx, |terminal, _| {
            terminal.set_size(cols as u16, rows as u16, cell_w, cell_h)
        });
        if resized {
            // Whoever looks at the text (the find bar) has to look again.
            terminal.update(cx, |_, cx| cx.notify());
        }
        self.view.update(cx, |view, _| {
            view.geometry = Geometry {
                bounds,
                cell: size(px(cell_w), px(cell_h)),
            };
        });

        let origin = bounds.origin;
        let cell_at = |row: usize, col: usize| -> Point<Pixels> {
            point(
                origin.x + px(col as f32 * cell_w),
                origin.y + px(row as f32 * cell_h),
            )
        };

        // Everything that needs the terminal's lock happens here, quickly.
        let term_arc = terminal.read(cx).term.clone();
        let mut builds: Vec<RowBuild> = (0..rows).map(|_| RowBuild::new(cols)).collect();
        let mut blocks_out = Vec::new();
        let mut cursor_info = None;
        let suggestion;
        let mut scrollbar_info = None;
        let mode;
        let shown_offset;
        {
            let term = term_arc.lock();
            let content = term.renderable_content();
            let display_offset = content.display_offset as i32;
            shown_offset = display_offset;
            let colors = content.colors;
            mode = content.mode;
            let selection = content.selection;
            let cursor = content.cursor;

            let mut last_fg: Option<(Color, Hsla)> = None;
            for indexed in content.display_iter {
                let row_signed = indexed.point.line.0 + display_offset;
                let col = indexed.point.column.0;
                if row_signed < 0 || row_signed as usize >= rows || col >= cols {
                    continue;
                }
                let row = row_signed as usize;
                let cell = indexed.cell;
                let flags = cell.flags;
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
                if flags.contains(Flags::DIM) {
                    fg = fg.opacity(0.62);
                }
                if !matches!(bg_color, Color::Named(NamedColor::Background)) {
                    build.bg[col] = Some(to_hsla(palette.resolve(bg_color, colors)));
                }
                if selection.is_some_and(|range| range.contains(indexed.point)) {
                    build.selected[col] = true;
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

                let start = build.text.len();
                build.text.push(ch);
                if let Some(extra) = cell.zerowidth() {
                    build.text.extend(extra.iter());
                }
                let added = build.text.len() - start;

                let key = StyleKey {
                    fg,
                    bold: flags.contains(Flags::BOLD),
                    italic: flags.contains(Flags::ITALIC),
                    underline: flags.intersects(Flags::ALL_UNDERLINES),
                    wavy: flags.contains(Flags::UNDERCURL),
                    strike: flags.contains(Flags::STRIKEOUT),
                };
                if build.key == Some(key)
                    && let Some(run) = build.runs.last_mut() {
                        run.len += added;
                        continue;
                    }
                build.key = Some(key);
                let run_font: &Font = match (key.bold, key.italic) {
                    (false, false) => &regular,
                    (true, false) => &bold,
                    (false, true) => &italic,
                    (true, true) => &bold_italic,
                };
                build.runs.push(TextRun {
                    len: added,
                    font: run_font.clone(),
                    color: fg,
                    background_color: None,
                    underline: key.underline.then(|| UnderlineStyle {
                        thickness: px(1.0),
                        color: Some(fg),
                        wavy: key.wavy,
                    }),
                    strikethrough: key.strike.then(|| StrikethroughStyle {
                        thickness: px(1.0),
                        color: Some(fg),
                    }),
                });
            }

            if mode.contains(TermMode::SHOW_CURSOR) && cursor.shape != CursorShape::Hidden {
                let row = cursor.point.line.0 + display_offset;
                if row >= 0 && (row as usize) < rows && cursor.point.column.0 < cols {
                    let cell = &term.grid()[cursor.point];
                    let wide = cell.flags.contains(Flags::WIDE_CHAR);
                    cursor_info = Some((
                        row as usize,
                        cursor.point.column.0,
                        cursor.shape,
                        drawn(cell.c),
                        wide,
                        cell.flags.contains(Flags::BOLD),
                    ));
                }
            }

            let history = term.grid().history_size();
            if display_offset > 0 && history > 0 {
                scrollbar_info = Some((history, display_offset as usize));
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
            merge_runs(&selected, |start, end, _| {
                selection_rects.push(Bounds::new(
                    cell_at(row, start),
                    size(px((end - start) as f32 * cell_w), px(cell_h)),
                ));
            });
        }

        // Text found by the find bar.
        let top_line = -shown_offset;
        let bottom_line = rows as i32 - 1 - shown_offset;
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
                        let row = (line + shown_offset) as usize;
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
                    let row = (line + shown_offset) as usize;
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
        for (row, build) in builds.into_iter().enumerate() {
            let decorated = build
                .runs
                .iter()
                .any(|run| run.underline.is_some() || run.strikethrough.is_some());
            if build.text.trim().is_empty() && !decorated {
                continue;
            }
            let shaped = text_system.shape_line(
                SharedString::from(build.text),
                font_size,
                &build.runs,
                Some(px(cell_w)),
            );
            lines.push((cell_at(row, 0), shaped));
        }

        // Cursor.
        let cursor = cursor_info.map(|(row, col, shape, ch, wide, is_bold)| {
            let width = if wide { 2.0 * cell_w } else { cell_w };
            let cursor_bounds = Bounds::new(cell_at(row, col), size(px(width), px(cell_h)));
            let color = to_hsla(palette.cursor);
            let shape = if !focused && shape == CursorShape::Block {
                CursorShape::HollowBlock
            } else {
                shape
            };
            let glyph = (shape == CursorShape::Block && !ch.is_whitespace() && ch != '\0').then(|| {
                let run = TextRun {
                    len: ch.len_utf8(),
                    font: if is_bold { bold.clone() } else { regular.clone() },
                    color: to_hsla(palette.cursor_text),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let line = text_system.shape_line(
                    SharedString::from(ch.to_string()),
                    font_size,
                    &[run],
                    Some(px(cell_w)),
                );
                (cell_at(row, col), line)
            });
            CursorPaint {
                bounds: cursor_bounds,
                shape,
                color,
                glyph,
            }
        });

        // The rest of a command, in grey, from the cursor on. Under a block
        // cursor its first letter is in the colour of the text of the cursor,
        // which is what can be read there.
        let mut hint = Vec::new();
        if let Some(found) = suggestion {
            let row = (found.at.line.0 + shown_offset).max(0) as usize;
            let col = found.at.column.0;
            let under_block = cursor.as_ref().is_some_and(|cursor| cursor.shape == CursorShape::Block);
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
                    piece(head, to_hsla(palette.cursor_text), col);
                    piece(rest, grey, col + crate::suggest::width(first));
                }
                _ => piece(&found.text, grey, col),
            }
            // Until one was taken with a key, a faint arrow says which key does it.
            if !crate::suggest::learned() {
                let end = col + found.text.chars().map(crate::suggest::width).sum::<usize>();
                if end + 3 <= cols {
                    piece("\u{2192}", to_hsla(palette.fg).opacity(0.24), end + 2);
                }
            }
        }

        // Text being composed by an input method, drawn at the cursor.
        let marked = marked_text.filter(|text| !text.is_empty()).and_then(|text| {
            let (row, col) = cursor_info.map(|(row, col, ..)| (row, col))?;
            let run = TextRun {
                len: text.len(),
                font: regular.clone(),
                color: to_hsla(palette.fg),
                background_color: Some(theme.pill_active),
                underline: Some(UnderlineStyle {
                    thickness: px(1.0),
                    color: Some(to_hsla(palette.fg)),
                    wavy: false,
                }),
                strikethrough: None,
            };
            let line = text_system.shape_line(SharedString::from(text), font_size, &[run], None);
            let width = line.width();
            Some((
                Bounds::new(cell_at(row, col), size(width, px(cell_h))),
                line,
            ))
        });

        // A thin indicator while the view is scrolled back into history.
        let scrollbar = scrollbar_info.map(|(history, offset)| {
            let track = f32::from(bounds.size.height);
            let total = (history + rows) as f32;
            let thumb = (track * rows as f32 / total).max(28.0).min(track);
            let progress = 1.0 - offset as f32 / history as f32;
            let top = (track - thumb) * progress;
            (
                Bounds::new(
                    point(
                        bounds.origin.x + bounds.size.width - px(5.0),
                        bounds.origin.y + px(top),
                    ),
                    size(px(3.0), px(thumb)),
                ),
                theme.text_faint,
            )
        });

        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);

        Layout {
            cell_h: px(cell_h),
            hitbox,
            reporting_mouse: mode.intersects(TermMode::MOUSE_MODE),
            rects,
            selection: selection_rects,
            selection_color: palette.selection,
            found,
            found_colors: (theme.find_match, theme.find_current),
            link,
            link_color: theme.accent,
            lines,
            blocks: blocks_out,
            cursor,
            hint,
            marked,
            scrollbar,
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

        // Drags and releases matter even when the pointer has left the pane.
        let view = self.view.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble {
                view.update(cx, |view, cx| view.mouse_moved(event, window, cx));
            }
        });
        let view = self.view.clone();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble {
                view.update(cx, |view, cx| view.mouse_released(event, window, cx));
            }
        });

        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            window.handle_input(
                &self.focus,
                ElementInputHandler::new(bounds, self.view.clone()),
                cx,
            );

            for (rect, color) in &layout.rects {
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
            for rect in &layout.selection {
                window.paint_quad(fill(*rect, layout.selection_color));
            }

            // A block cursor goes under the text, which is redrawn in the
            // cursor's contrasting colour below.
            if let Some(cursor) = &layout.cursor
                && cursor.shape == CursorShape::Block {
                    window.paint_quad(fill(cursor.bounds, cursor.color));
                }

            for (origin, line) in &layout.lines {
                let _ = line.paint(*origin, layout.cell_h, TextAlign::Left, None, window, cx);
            }
            for (cell, ch, color) in &layout.blocks {
                blocks::paint(window, *cell, *ch, *color);
            }
            for (origin, line) in &layout.hint {
                let _ = line.paint(*origin, layout.cell_h, TextAlign::Left, None, window, cx);
            }

            if let Some(cursor) = &layout.cursor {
                let b = cursor.bounds;
                match cursor.shape {
                    CursorShape::Block => {
                        if let Some((origin, glyph)) = &cursor.glyph {
                            let _ = glyph.paint(*origin, layout.cell_h, TextAlign::Left, None, window, cx);
                        }
                    }
                    CursorShape::HollowBlock => {
                        window.paint_quad(outline(b, cursor.color, BorderStyle::Solid));
                    }
                    CursorShape::Underline => {
                        window.paint_quad(fill(
                            Bounds::new(
                                point(b.origin.x, b.origin.y + b.size.height - px(2.0)),
                                size(b.size.width, px(2.0)),
                            ),
                            cursor.color,
                        ));
                    }
                    CursorShape::Beam => {
                        window.paint_quad(fill(
                            Bounds::new(b.origin, size(px(2.0), b.size.height)),
                            cursor.color,
                        ));
                    }
                    CursorShape::Hidden => {}
                }
            }

            for rect in &layout.link {
                window.paint_quad(fill(*rect, layout.link_color));
            }

            if let Some((area, line)) = &layout.marked {
                window.paint_quad(fill(*area, layout.selection_color));
                let _ = line.paint(area.origin, layout.cell_h, TextAlign::Left, None, window, cx);
            }

            if let Some((thumb, color)) = &layout.scrollbar {
                window.paint_quad(quad(
                    *thumb,
                    px(1.5),
                    *color,
                    0.0,
                    gpui_kit::transparent_black(),
                    BorderStyle::Solid,
                ));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::drawn;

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
}
