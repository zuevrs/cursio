//! What leans in a carried card (b3345, Rex Beta's way): its words, painted turned about the point it is held at, and the plate under them with its shadow. The card is laid out as it always
//! was, in the same box with the same room and the same ellipsis, and only what is painted is turned, so that whatever reads the card's box reads one box, with a lean or without.
//!
//! The framework turns nothing that is not drawn from a path: a box, a glyph and a shadow are upright. So the plate is a path (the outline of a surface of the window, `design::continuous`,
//! turned point by point), the words are laid by the text system as any text is and painted glyph by glyph, each upright at the place that the turn gives it, and the shadow, which is the
//! blur of an upright box, is moved to where the plate's middle went. A lean is 4 degrees at the most: at that a letter that stays upright is not seen to, and the line it stands on is.
//! The picture the plate is of is the one that its frame has when it is not carried (its fill, its ring and its shadow), but its corners are the continuous ones of the window's other surfaces.
//!
//! The angle comes from `sway` and what it is held by from `Tilt`: where the pointer is on the card as the frame before drew it.

use crate::design::continuous::{Area, Radii, plan};
use crate::design::{self, Tone};
use crate::tabs::sway::{Hold, Swing, turned};
use crate::theme::Theme;
use gpui_kit::{
    App, BoxShadow, Bounds, Corners, Element, ElementId, FillOptions, GlobalElementId, Hsla, InspectorElementId, IntoElement, LayoutId, PathBuilder, PathStyle, Pixels, Point, SharedString,
    Styled as _, StyledText, Window, canvas, point, px,
};
use std::cell::Cell;
use std::rc::Rc;

#[cfg(test)]
thread_local! {
    /// What a window test reads of the leaning pieces painted on its thread: the angle each was painted at.
    static PAINTED: std::cell::RefCell<Vec<Painted>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// One piece painted turned, for a test: the words, with how many glyphs the text system laid out for them, or the plate, with the box it filled (left, top, width, height).
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Painted {
    Words { degrees: f32, glyphs: usize },
    Plate { degrees: f32, bounds: [f32; 4] },
}

/// The pieces painted turned on this thread since the last call, oldest first.
#[cfg(test)]
pub fn painted() -> Vec<Painted> {
    PAINTED.with(|painted| std::mem::take(&mut *painted.borrow_mut()))
}

/// Where a carried card stood in the frame before, as its left, top, width and height in the window's own points: a card learns its own box one frame late, as a held ghost does.
pub type Seen = Rc<Cell<Option<[f32; 4]>>>;

/// How a card is held by a pointer at `pointer` (the window's own points) when it stood at `seen` in the frame before: the place on it, from -1 to 1 across and down, and the point of the window that
/// it turns about, which is the pointer where the pointer is on the card and the nearest point of the card where it is not (a card carried by the band, or at the lower right of the pointer, is held at
/// its near corner). A card that has not been drawn yet is held at its corner.
pub fn held(seen: Option<[f32; 4]>, pointer: (f32, f32)) -> (Hold, (f32, f32)) {
    match seen {
        Some([x, y, width, height]) if width > 0.0 && height > 0.0 => {
            let across = ((pointer.0 - x) * 2.0 / width - 1.0).clamp(-1.0, 1.0);
            let down = ((pointer.1 - y) * 2.0 / height - 1.0).clamp(-1.0, 1.0);
            (Hold { across, down }, (pointer.0.clamp(x, x + width), pointer.1.clamp(y, y + height)))
        }
        _ => (Hold::AT_ITS_CORNER, pointer),
    }
}

/// The lean of one carried card: its swing, begun at the first frame that shows motion, and where the card stood in the frame before.
#[derive(Default)]
pub struct Tilt {
    swing: Option<Swing>,
    seen: Seen,
}

impl Tilt {
    /// The cell that the card's plate writes its box into in each frame (`plate`).
    pub fn seen(&self) -> Seen {
        self.seen.clone()
    }

    /// How far the card leans in the frame that is being drawn, in degrees, and the point of the window that it turns about: it is held where the pointer is on it, so it trails the pointer, and it
    /// swings back to level when the pointer stops. None where motion is not shown (a run that shows none, less motion asked for, a picture that is kept still): there the card is upright, as it always
    /// was. While it is still going it asks for the next frame.
    pub fn lean(&mut self, window: &mut Window) -> Option<(f32, (f32, f32))> {
        if !crate::widgets::moves() {
            self.swing = None;
            return None;
        }
        let (now, pointer) = (crate::widgets::now(), window.mouse_position());
        let at = (f32::from(pointer.x), f32::from(pointer.y));
        let (hold, pivot) = held(self.seen.get(), at);
        let swing = self.swing.get_or_insert_with(|| Swing::new(hold, now));
        swing.hold_at(hold);
        let degrees = swing.angle(at, now);
        if swing.wants_frame(now) && !crate::widgets::step_mode() {
            window.request_animation_frame();
        }
        Some((degrees, pivot))
    }
}

/// One line of words turned `degrees` about `pivot` (a point of the window): laid out by the text system as any text is, taking its type from the box it is in and cut with an
/// ellipsis where that box says, and painted turned.
pub struct Leaning {
    text: StyledText,
    degrees: f32,
    pivot: (f32, f32),
}

impl Leaning {
    pub fn new(words: SharedString, degrees: f32, pivot: (f32, f32)) -> Leaning {
        Leaning { text: StyledText::new(words), degrees, pivot }
    }

    /// Paints each glyph of the line upright at the place that the turn gives its origin, and a picture in the text (an emoji) as it is.
    fn paint_turned(&self, bounds: Bounds<Pixels>, window: &mut Window) -> usize {
        let layout = self.text.layout();
        let lines = layout.line_layouts();
        let line_height = layout.line_height();
        let colour = window.text_style().color;
        let mut painted = 0;
        for wrapped in &lines {
            let line = &wrapped.unwrapped_layout;
            let baseline = point(px(0.0), (line_height - line.ascent - line.descent) / 2.0 + line.ascent);
            for run in &line.runs {
                for glyph in &run.glyphs {
                    let at = bounds.origin + baseline + point(glyph.position.x, glyph.position.y);
                    let (x, y) = turned((f32::from(at.x), f32::from(at.y)), self.pivot, self.degrees);
                    let origin = point(px(x), px(y));
                    let _ = if glyph.is_emoji {
                        window.paint_emoji(origin, run.font_id, glyph.id, line.font_size)
                    } else {
                        window.paint_glyph(origin, run.font_id, glyph.id, line.font_size, colour)
                    };
                    painted += 1;
                }
            }
        }
        painted
    }
}

impl IntoElement for Leaning {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Leaning {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.text.request_layout(global_id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.text.prepaint(global_id, inspector_id, bounds, layout, window, cx);
    }

    fn paint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        // Words that wrap, or that come in more than one line, are not what a card holds: they are painted upright, as the text system paints them, rather than guessed at.
        let one_line = {
            let lines = self.text.layout().line_layouts();
            lines.len() == 1 && lines[0].wrap_boundaries.is_empty()
        };
        if !one_line || self.degrees == 0.0 {
            self.text.paint(global_id, inspector_id, bounds, layout, prepaint, window, cx);
            return;
        }
        let glyphs = self.paint_turned(bounds, window);
        #[cfg(test)]
        PAINTED.with(|painted| painted.borrow_mut().push(Painted::Words { degrees: self.degrees, glyphs }));
        #[cfg(not(test))]
        let _ = glyphs;
    }
}

/// What a plate is made of: the fill, the ring (none for a chip), what it casts, and its corner in points as it is drawn now.
#[derive(Clone)]
pub struct Plate {
    fill: Hsla,
    ring: Option<Hsla>,
    shadows: Vec<BoxShadow>,
    radius: f32,
}

impl Plate {
    /// The plate of a frame of a step of the elevation ladder, `design::POP` for the pill of a tab: what `elevated` gives a box, its fill, its ring and its shadow, and the step's corner.
    pub fn of_step(theme: &Theme, step: design::Elevation) -> Plate {
        Plate {
            fill: design::fill(theme, Tone::Floating),
            ring: Some(step.edge(theme, crate::access::increase_contrast())),
            shadows: step.shadow.of(theme),
            radius: f32::from(crate::scale::px(step.corner().points())),
        }
    }

    /// The plate of a chip filled with `tone` and `height` tall, a capsule, with what the tone casts and no ring: the tab that is lifted off the bar.
    pub fn capsule(theme: &Theme, tone: Tone, height: f32) -> Plate {
        Plate { fill: design::fill(theme, tone), ring: None, shadows: design::shadow(theme, tone), radius: f32::from(crate::scale::px(design::capsule_corner(height))) }
    }
}

/// Every point of an outline, turned `degrees` about `pivot`.
fn turned_outline(outline: &[(f32, f32)], pivot: (f32, f32), degrees: f32) -> Vec<Point<Pixels>> {
    outline
        .iter()
        .map(|&at| {
            let (x, y) = turned(at, pivot, degrees);
            point(px(x), px(y))
        })
        .collect()
}

/// Fills the closed outline `outer`, less `inner` where there is one (the two are filled by the rule of odd and even, so the second is a hole in the first), with `colour`.
fn paint_filled(outer: Vec<Point<Pixels>>, inner: Option<Vec<Point<Pixels>>>, colour: Hsla, window: &mut Window) {
    let mut path = PathBuilder::fill().with_style(PathStyle::Fill(FillOptions::even_odd()));
    path.add_polygon(&outer, true);
    if let Some(inner) = inner {
        path.add_polygon(&inner, true);
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

/// The plate of a card, laid over the card's box and filling it, behind what the card holds: its shadow, then its fill, then its ring, with the plate turned `degrees` about `pivot` (a point of
/// the window). The box it stood in is written into `seen` for the next frame. It is put at the card's own corner: a box that is left to the room its card has for its words stands in that room,
/// a padding's width in from the corner, and the plate would be drawn that far from the card it belongs to.
pub fn plate(look: Plate, degrees: f32, pivot: (f32, f32), seen: Seen) -> impl IntoElement {
    canvas(
        move |bounds, _, _| seen.set(Some([f32::from(bounds.origin.x), f32::from(bounds.origin.y), f32::from(bounds.size.width), f32::from(bounds.size.height)])),
        move |bounds, (), window, _| {
            let area = Area::new(f32::from(bounds.origin.x), f32::from(bounds.origin.y), f32::from(bounds.size.width), f32::from(bounds.size.height));
            let ring = look.ring.map_or(0.0, |_| design::EDGE_WIDTH);
            let drawn = plan(area, Radii::all(look.radius), ring, window.scale_factor());
            if drawn.outer.is_empty() {
                return;
            }
            // The shadow is the blur of an upright box: it goes where the plate's middle went.
            let middle = turned((f32::from(bounds.center().x), f32::from(bounds.center().y)), pivot, degrees);
            let shift = point(px(middle.0 - f32::from(bounds.center().x)), px(middle.1 - f32::from(bounds.center().y)));
            window.paint_drop_shadows(Bounds::new(bounds.origin + shift, bounds.size), Corners::all(px(look.radius)), &look.shadows);
            paint_filled(turned_outline(&drawn.outer, pivot, degrees), None, look.fill, window);
            if let (Some(colour), Some(inner)) = (look.ring, &drawn.inner) {
                paint_filled(turned_outline(&drawn.outer, pivot, degrees), Some(turned_outline(inner, pivot, degrees)), colour, window);
            }
            #[cfg(test)]
            PAINTED.with(|painted| {
                painted.borrow_mut().push(Painted::Plate {
                    degrees,
                    bounds: [f32::from(bounds.origin.x), f32::from(bounds.origin.y), f32::from(bounds.size.width), f32::from(bounds.size.height)],
                })
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_outline_turned_by_nothing_is_the_outline_and_a_turned_one_is_neither_bigger_nor_smaller() {
        let outline = [(10.0, 10.0), (110.0, 10.0), (110.0, 40.0), (10.0, 40.0)];
        let level = turned_outline(&outline, (0.0, 0.0), 0.0);
        for (at, was) in level.iter().zip(outline) {
            assert!((f32::from(at.x) - was.0).abs() < 1e-3 && (f32::from(at.y) - was.1).abs() < 1e-3);
        }
        // Turned, no point is as far from the pivot as it was not: a turn is of the whole outline and makes it neither bigger nor smaller.
        let leaning = turned_outline(&outline, (0.0, 0.0), -3.0);
        for (at, was) in leaning.iter().zip(outline) {
            let (now, before) = ((f32::from(at.x).powi(2) + f32::from(at.y).powi(2)).sqrt(), (was.0 * was.0 + was.1 * was.1).sqrt());
            assert!((now - before).abs() < 1e-2, "{now} against {before}");
        }
        // And the far side of the plate has gone up, where the near one has hardly moved: the plate leans.
        assert!(f32::from(leaning[1].y) < f32::from(leaning[0].y) - 4.0);
    }

    #[test]
    fn a_card_is_held_where_the_pointer_is_on_it_and_at_its_nearest_point_where_the_pointer_is_not() {
        let card = Some([100.0, 50.0, 200.0, 40.0]);
        // On the middle of it: held at its middle, and a card held there does not lean (`sway::lean` of a hold of nothing).
        let (hold, pivot) = held(card, (200.0, 70.0));
        assert_eq!((hold.across, hold.down, pivot), (0.0, 0.0, (200.0, 70.0)));
        // A quarter of the way along and at its top edge.
        let (hold, pivot) = held(card, (150.0, 50.0));
        assert_eq!((hold.across, hold.down, pivot), (-0.5, -1.0, (150.0, 50.0)));
        // Up and to the left of it, as the pointer is of the pill that is carried at its lower right: held at its near corner, and turned about it.
        let (hold, pivot) = held(card, (84.0, 36.0));
        assert_eq!((hold, pivot), (Hold::AT_ITS_CORNER, (100.0, 50.0)));
        // Far to the right and below: the other corner.
        let (hold, pivot) = held(card, (9000.0, 9000.0));
        assert_eq!((hold, pivot), (Hold { across: 1.0, down: 1.0 }, (300.0, 90.0)));
        // A card that has not been drawn is held at its corner, and a box with no size is no box.
        assert_eq!(held(None, (5.0, 6.0)), (Hold::AT_ITS_CORNER, (5.0, 6.0)));
        assert_eq!(held(Some([0.0, 0.0, 0.0, 10.0]), (5.0, 6.0)), (Hold::AT_ITS_CORNER, (5.0, 6.0)));
    }
}
