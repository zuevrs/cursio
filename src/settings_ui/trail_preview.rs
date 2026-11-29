//! The sample under the cursor's trail style (`cursor_trail_style`) on the Terminal page: a few commands at their prompts with a cursor on them, drawn as a pane draws its cursor
//! and its trail, so that a style is seen at work without a pane. A press on the text moves the cursor there, and a move that is a jump leaves the trail of the style that is chosen.
//! Choosing a style hops the cursor once, so that the choice is seen at once. The sample plays whether the switch `Cursor trail` is on or not (it is how a style is looked at before the
//! switch is turned on), and not where the system asks for less motion. The model is `cursor_kit::demo`; the shapes are `cursor_kit::effect`.

use super::*;
use crate::config::TrailStyle;
use crate::cursor_kit::{self, Form, Keys, demo::{self, Demo}, effect, trail};
use crate::termfont;
use crate::theme::{TermPalette, to_hsla};
use alacritty_terminal::vte::ansi::CursorShape;
use crate::scale::raw;
use gpui_kit::{Bounds, Pixels, Point, TextAlign, TextRun, fill, size};
use std::cell::Cell;
use crate::design::Shaped;

/// Where the last frame laid the sample: where its first cell is and how big a cell is, in points, which is what turns a press into a cell.
#[derive(Clone, Copy)]
struct Laid {
    origin: Point<Pixels>,
    cell: (f32, f32),
}

/// What the page keeps of the sample from one frame to the next: the cursor in it, and where the last frame laid it out.
#[derive(Default)]
pub(super) struct Preview {
    demo: Demo,
    laid: Rc<Cell<Option<Laid>>>,
}

impl Preview {
    /// The cursor goes to its other spot, in `style`: what a choice of a style does.
    pub(super) fn hop(&mut self, now: std::time::Instant, style: TrailStyle) {
        self.demo.hop(now, style);
    }

    /// Where the cursor of the sample is, as (row, column).
    pub(super) fn at(&self) -> (usize, usize) {
        self.demo.at()
    }

    /// Whether a trail runs in the sample at `now`: what a person looking at it sees, where motion is wanted.
    pub(super) fn running(&self, now: std::time::Instant) -> bool {
        crate::widgets::moves() && self.demo.running(now).is_some()
    }
}

/// Everything that one frame of the sample is drawn from, kept by the canvas that draws it.
struct Sample {
    family: SharedString,
    size: f32,
    look: termfont::Look,
    palette: TermPalette,
    keys: Keys,
    demo: Demo,
    laid: Rc<Cell<Option<Laid>>>,
    /// The room round the text, in real points.
    pad: f32,
}

impl Sample {
    /// Draws the sample in `bounds` the way a pane draws its rows: the font, the cell and the cursor are a pane's own, and what is laid under the text is the trail that is running.
    fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut gpui_kit::App) {
        let text_system = window.text_system().clone();
        let mut regular = gpui_kit::font(self.family.clone());
        regular.weight = gpui_kit::FontWeight(f32::from(self.look.weight.number()));
        regular.features = gpui_kit::FontFeatures(std::sync::Arc::new(termfont::LIGATURES_OFF.iter().map(|(tag, value)| (tag.to_string(), *value)).collect()));
        regular.fallbacks = (!self.look.fallbacks.is_empty()).then(|| gpui_kit::FontFallbacks::from_fonts(self.look.fallbacks.clone()));
        let font_size = raw(self.size);
        let font_id = text_system.resolve_font(&regular);
        let scale = window.scale_factor();
        let advance = text_system.advance(font_id, font_size, 'm').map(|size| f32::from(size.width)).unwrap_or(self.size * 0.6);
        let cell = termfont::cells::cell_box(advance, self.look.cell_width, scale);
        let (cell_w, cell_h) = (cell.width, termfont::cell_height(self.size, self.look.line_height, scale));
        let origin = gpui_kit::point(bounds.origin.x + raw(self.pad), bounds.origin.y + raw(self.pad));
        let jump = self.demo.running(cursor_kit::clock(cx)).filter(|_| crate::widgets::moves());
        self.laid.set(Some(Laid { origin, cell: (cell_w, cell_h) }));
        let cell_at = |row: usize, column: usize| gpui_kit::point(origin.x + raw(column as f32 * cell_w), origin.y + raw(row as f32 * cell_h));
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
        let one_cell = size(raw(cell_w), raw(cell_h));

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
        let drawn = cursor_kit::shape_to_paint(CursorShape::Block, self.keys.shape, true).map(|paint| {
            let radius = if paint.form == Form::Rounded { cursor_kit::soft_radius(cell_w, cell_h) } else { 0.0 };
            cursor_kit::Drawn { paint, cell: Bounds::new(cell_at(row, column), one_cell), radius: raw(radius), color: to_hsla(self.palette.cursor), glow: None }
        });
        if let Some(drawn) = &drawn {
            drawn.paint_under(window);
        }

        // The text.
        let ink = to_hsla(self.palette.fg);
        for (at, text) in demo::LINES.iter().enumerate() {
            let run = TextRun { len: text.len(), font: regular.clone(), color: ink, background_color: None, underline: None, strikethrough: None };
            let line = text_system.shape_line(SharedString::from(*text), font_size, &[run], Some(raw(cell_w)));
            let _ = line.paint(text_at(at, 0), raw(cell_h), TextAlign::Left, None, window, cx);
        }

        // Over the text: what is not a filled block, and the glyph that a filled block covers, in the colour of the text of the cursor.
        if let Some(drawn) = &drawn {
            drawn.paint_over(window);
            let covered = demo::LINES[row].chars().nth(column).filter(|ch| !ch.is_whitespace());
            if let Some(ch) = covered.filter(|_| drawn.paint.fills_cell()) {
                let text = ch.to_string();
                let run = TextRun { len: text.len(), font: regular.clone(), color: to_hsla(self.palette.cursor_text), background_color: None, underline: None, strikethrough: None };
                let glyph = text_system.shape_line(SharedString::from(text), font_size, &[run], Some(raw(cell_w)));
                let _ = glyph.paint(text_at(row, column), raw(cell_h), TextAlign::Left, None, window, cx);
            }
        }
    }
}

impl SettingsView {
    /// The sample: the commands of `demo::LINES` in the font and colours of the panes, with the cursor on one of them. A press moves the cursor (`press_trail_preview`).
    pub(super) fn trail_preview(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let font = &self.config.font;
        let look = termfont::Look::of(font, &self.installed_names());
        let pad = crate::scale::lens(controls::MD);
        // A row is as high as the window's own scale makes it (a whole number of device pixels), which the layout does not know yet: the higher of the two usual scales leaves room on either.
        let line = [1.0, 2.0].into_iter().map(|scale| termfont::cell_height(font.size, look.line_height, scale)).fold(0.0, f32::max);
        let height = line * demo::LINES.len() as f32 + 2.0 * pad;
        let sample = Sample {
            family: SharedString::from(font.family.clone()),
            size: font.size,
            look,
            palette: theme.term,
            keys: Keys::of(&self.config.terminal),
            demo: self.trail_demo.demo,
            laid: self.trail_demo.laid.clone(),
            pad,
        };
        let body = div()
            .id("cursor-preview")
            .relative()
            .flex_none()
            .w_full()
            .h(crate::scale::raw(height))
            .shaped(crate::design::Form::Card)
            .bg(to_hsla(theme.term.bg))
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, event: &MouseDownEvent, _, cx| this.press_trail_preview(event.position, cx)))
            .child(gpui_kit::canvas(|_, _, _| {}, move |bounds, _, window, cx| sample.paint(bounds, window, cx)).absolute().top_0().left_0().size_full());
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(self.block_title(tr!("Cursor preview"), ""))
            .child(named(body, || "cursor-preview".to_string()))
            .into_any_element()
    }

    /// A press on the sample: the cursor goes to the cell under the point, and leaves the trail of the style that is chosen if the move is a jump. A press before the sample was drawn
    /// once, which is where it is, is none.
    fn press_trail_preview(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(laid) = self.trail_demo.laid.get() else { return };
        let column = (f32::from(at.x - laid.origin.x) / laid.cell.0).floor().max(0.0) as usize;
        let row = (f32::from(at.y - laid.origin.y) / laid.cell.1).floor().max(0.0) as usize;
        let now = cursor_kit::clock(cx);
        self.trail_demo.demo.go((row, column), now, self.config.terminal.cursor_trail_style);
        cx.notify();
    }
}
