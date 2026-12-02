//! The picker of a colour in the sheet (b3356). It stands under the row of the colour that is picked, a well or one of the sixteen of the terminal: a plane of the
//! colours that have the lightness of that colour, with a mark where it is, and under the plane's side two bars, Lightness and Chroma. A press on the plane or on a
//! bar, and a pull that goes on from it, makes the colour of the point under the pointer: across the plane goes the hue (green to red, blue to yellow) and out from
//! its middle the chroma, along a bar its own measure. The field of the row says the colour as a typed one does and the window wears it at once. What a point makes
//! is `theme::custom::pick`; this is where it is drawn and where the hand reaches it.
//!
//! The swatches of the terminal are carried here too: one pulled onto another changes places with it.

use super::*;
use crate::theme::custom::pick::{CHROMA_TOP, Pick};
use gpui_kit::{Bounds, DragMoveEvent, Hsla, Pixels, Point, point, size};
use std::cell::Cell;
use std::rc::Rc;
use crate::design::{Form, Shaped};

/// The side of the plane, in points.
const PLANE: f32 = 140.0;

/// The height of a bar, and how wide the thumb on it is.
const BAR: f32 = 16.0;
const THUMB: f32 = 6.0;

/// The space between the plane and the bars.
const BESIDE: f32 = 12.0;

/// The plane is painted in this many squares across and down, and a bar in this many strips, each in the colour of its middle.
const GRAIN: usize = 36;
const STRIPS: usize = 48;

/// Where a part of the picker was drawn last, as the paint of it saw it: what a press is measured against.
pub(super) type Seen = Rc<Cell<Option<Bounds<Pixels>>>>;

/// The three places of the picker that a press goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Plane,
    Lightness,
    Chroma,
}

/// What is carried while the pointer is pulled across a part of the picker: which one, so that the other two do not answer its moves.
#[derive(Clone, Copy)]
pub(super) struct Pulled(Part);

/// What follows the pointer while a part is pulled: nothing, the colour that changes under it is what is watched.
struct Nothing;

impl Render for Nothing {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// The colour of the terminal that is carried, by its number.
#[derive(Clone, Copy)]
pub(super) struct Carried(pub(super) usize);

/// What follows the pointer while a colour of the terminal is carried: a swatch of its colour, to the lower right of the pointer so that the swatch it is over is
/// seen.
pub(super) struct Ghost {
    colour: Hsla,
    theme: Theme,
    /// Where in its swatch the colour was taken.
    grab: (f32, f32),
}

impl Ghost {
    pub(super) fn of(colour: Hsla, theme: Theme, grab: Point<Pixels>) -> Ghost {
        Ghost { colour, theme, grab: (f32::from(grab.x), f32::from(grab.y)) }
    }
}

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (theme, colour) = (self.theme, self.colour);
        probe::named(
            div()
                .relative()
                .left(px(self.grab.0 + 14.0))
                .top(px(self.grab.1 + 12.0))
                .size(px(SWATCH * 0.75))
                .shaped(Form::Chip)
                .bg(colour)
                .edged(design::edge_on(&theme, colour)),
            || "theme-editor-ansi-ghost".to_string(),
        )
    }
}

/// Where a point is in a box, from 0 to 1 across it and down it: held to the box, as a pull that goes out of it is.
fn across(bounds: Bounds<Pixels>, position: Point<Pixels>) -> (f64, f64) {
    let along = |from: Pixels, length: Pixels| {
        let length = f64::from(f32::from(length));
        if length <= 0.0 { 0.0 } else { (f64::from(f32::from(from)) / length).clamp(0.0, 1.0) }
    };
    (along(position.x - bounds.origin.x, bounds.size.width), along(position.y - bounds.origin.y, bounds.size.height))
}

fn dark() -> Hsla {
    Hsla { h: 0.0, s: 0.0, l: 0.0, a: 0.6 }
}

fn light() -> Hsla {
    Hsla { h: 0.0, s: 0.0, l: 1.0, a: 1.0 }
}

/// The plane painted: a square of the colour at each place that has one at the lightness of `held`, and a mark where the colour that is picked is.
fn paint_plane(bounds: Bounds<Pixels>, held: Pick, window: &mut Window) {
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let (wide, high) = (width / GRAIN as f32, height / GRAIN as f32);
    for row in 0..GRAIN {
        for column in 0..GRAIN {
            let (x, y) = ((column as f64 + 0.5) / GRAIN as f64, (row as f64 + 0.5) / GRAIN as f64);
            let Some(colour) = held.plane_colour(x, y) else { continue };
            let origin = point(bounds.origin.x + px(column as f32 * wide), bounds.origin.y + px(row as f32 * high));
            // A hair more than the square, so that no seam shows where two of them meet between pixels.
            window.paint_quad(gpui_kit::fill(Bounds::new(origin, size(px(wide + 0.6), px(high + 0.6))), to_hsla(colour)));
        }
    }
    let picked = held.rgb();
    let (x, y) = Pick::of(picked, held.h).on_plane();
    let (centre_x, centre_y) = (bounds.origin.x + px(x as f32 * width), bounds.origin.y + px(y as f32 * height));
    for (radius, colour) in [(7.5_f32, dark()), (6.0, light()), (4.5, to_hsla(picked))] {
        let origin = point(centre_x - px(radius), centre_y - px(radius));
        window.paint_quad(gpui_kit::fill(Bounds::new(origin, size(px(2.0 * radius), px(2.0 * radius))), colour).corner_radii(px(radius)));
    }
}

/// A bar painted: a strip of the colour at each place that has one, this colour with that much lightness or chroma, and the thumb where the colour is.
fn paint_bar(bounds: Bounds<Pixels>, part: Part, held: Pick, window: &mut Window) {
    let (width, height) = (f32::from(bounds.size.width), bounds.size.height);
    let step = width / STRIPS as f32;
    for strip in 0..STRIPS {
        let t = (strip as f64 + 0.5) / STRIPS as f64;
        let colour = match part {
            Part::Lightness => Some(held.lightness_colour(t)),
            Part::Chroma | Part::Plane => held.chroma_colour(t),
        };
        let Some(colour) = colour else { continue };
        let origin = point(bounds.origin.x + px(strip as f32 * step), bounds.origin.y);
        window.paint_quad(gpui_kit::fill(Bounds::new(origin, size(px(step + 0.6), height)), to_hsla(colour)));
    }
    let shown = Pick::of(held.rgb(), held.h);
    let t = if part == Part::Lightness { shown.lightness_at() } else { shown.chroma_at() };
    let x = (t as f32 * width).clamp(THUMB, width - THUMB);
    for (grow, colour) in [(1.5_f32, dark()), (0.0, light())] {
        let origin = point(bounds.origin.x + px(x - THUMB / 2.0 - grow), bounds.origin.y - px(grow));
        window.paint_quad(gpui_kit::fill(Bounds::new(origin, size(px(THUMB + 2.0 * grow), height + px(2.0 * grow))), colour).corner_radii(px(3.0 + grow)));
    }
}

impl ThemeEditorView {
    /// What the picker holds of the colour of this slot: its lightness, chroma and hue. What it held is kept while the colour is the one it made, so that a grey
    /// has the hue that the picker had and a pull to black and back finds what was left; a colour that was typed, or swapped in, is read as it is.
    pub(super) fn held(&self, slot: Slot) -> Pick {
        let colour = self.draft.slot_colour(slot);
        if self.hold.rgb() == colour { self.hold } else { Pick::of(colour, self.hold.h) }
    }

    /// The picker of the colour of this slot: the plane, and beside it the bars.
    pub(super) fn picker(&self, slot: Slot, cx: &mut Context<Self>) -> Div {
        let held = self.held(slot);
        let shown = Pick::of(held.rgb(), held.h);
        div()
            .flex_none()
            .flex()
            .gap(px(BESIDE))
            .pl(px(LABEL + controls::MD))
            .pb(px(controls::MD))
            .child(self.plane(held, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(px(controls::MD))
                    .child(self.bar(Part::Lightness, tr!("Lightness"), held, shown.l, "theme-editor-picker-lightness", cx))
                    .child(self.bar(Part::Chroma, tr!("Chroma"), held, shown.c / CHROMA_TOP, "theme-editor-picker-chroma", cx)),
            )
    }

    /// A part of the picker that a press and a pull reach: where the pointer is in it is the point that is picked, as long as the button is down.
    fn reached(&self, part: Part, element: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        element
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, event: &MouseDownEvent, window, cx| this.pick_at(part, event.position, window, cx)))
            .on_drag(Pulled(part), |_, _, _, cx| cx.new(|_| Nothing))
            // Every part hears every move of a pull: the one that was pressed answers.
            .on_drag_move::<Pulled>(cx.listener(move |this, event: &DragMoveEvent<Pulled>, window, cx| {
                if event.drag(cx).0 == part {
                    this.pick_at(part, event.event.position, window, cx);
                }
            }))
    }

    /// The plane of the colours at the lightness of the colour that is picked.
    fn plane(&self, held: Pick, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        let seen = self.seen[Part::Plane as usize].clone();
        let painted = gpui_kit::canvas(move |bounds, _, _| seen.set(Some(bounds)), move |bounds, _, window, _| paint_plane(bounds, held, window))
            .absolute()
            .size_full();
        let plane = div()
            .id("theme-editor-picker-plane")
            .relative()
            .size(px(PLANE))
            .flex_none()
            .shaped(Form::Chip)
            .overflow_hidden()
            // The rim of a box that is filled with colours: the edge of the colour that is picked, as the swatch of that colour has it.
            .edged(design::edge_on(&theme, to_hsla(held.rgb())))
            .cursor_crosshair()
            .tooltip(widgets::tip(tr!("Hue and chroma"), Some(tr!("Across it goes green to red, and up it blue to yellow; the lightness is the bar's")), None, theme))
            .child(painted);
        named(self.reached(Part::Plane, plane, cx), || "theme-editor-picker-plane".to_string())
    }

    /// A bar, with its words and the number it is at (0 to 100) over it.
    fn bar(&self, part: Part, label: &'static str, held: Pick, at: f64, name: &'static str, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let seen = self.seen[part as usize].clone();
        let painted = gpui_kit::canvas(move |bounds, _, _| seen.set(Some(bounds)), move |bounds, _, window, _| paint_bar(bounds, part, held, window))
            .absolute()
            .size_full();
        let bar = div().id(name).relative().h(px(BAR)).w_full().flex_none().shaped(Form::Chip).cursor_pointer().child(painted);
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_size(px(11.5))
                    .text_color(theme.text_dim)
                    .child(label)
                    .child((at * 100.0).round().to_string()),
            )
            .child(named(self.reached(part, bar, cx), move || name.to_string()))
    }

    /// The pointer is at `position` on this part of the picker, pressed or pulled: the colour that is picked becomes what the point makes, the field of the colour
    /// says it, and the window is asked to wear it.
    fn pick_at(&mut self, part: Part, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(slot) = self.picked else { return };
        let Some(bounds) = self.seen[part as usize].get() else { return };
        let (x, y) = across(bounds, position);
        let held = self.held(slot);
        let made = match part {
            Part::Plane => held.at_plane(x, y),
            Part::Lightness => held.with_lightness(x),
            Part::Chroma => held.at_chroma_slider(x),
        };
        self.hold = made;
        self.refusal = None;
        // A point of the picker is editing, as typing is: it answers the question that was over the buttons (`typed`).
        self.asking = false;
        self.draft.put_colour(slot, made.rgb());
        self.show_text(slot, window, cx);
        self.ask_for_preview(cx);
        cx.notify();
    }

    /// The swatch of the terminal that was carried is let go on another: the two colours change places, and the window wears them so.
    pub(super) fn swap_swatches(&mut self, from: usize, onto: usize, window: &mut Window, cx: &mut Context<Self>) {
        if from == onto {
            return;
        }
        self.refusal = None;
        self.asking = false;
        self.draft.swap_ansi(from, onto);
        if let Some(slot @ Slot::Ansi(_)) = self.picked {
            self.show_text(slot, window, cx);
        }
        self.ask_for_preview(cx);
        cx.notify();
    }
}
