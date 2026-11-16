//! The creature on the screen: the layer that paints it, and the rule of where it may stand.
//!
//! The layer is ONE `canvas`, the first child of the pane's root, so it is under everything and takes no room in the layout: it cannot push a
//! row or hold one back. It paints the cells of the state's pose as quads merged along each row (115 to 180 of them, never one for each cell)
//! in the theme's `text_dim`, and the two eyes over them as filled paths in the colour of the pane's ground, so that they are cut out of the
//! body. The look follows the scheme: the black creature on a light ground, the white one on a dark ground (`engine::figure`), always drawn in
//! the quiet text colour of the theme, so it is never louder than the words beside it.
//!
//! WHERE it may stand is decided in the frame that draws it, from the boxes that the room itself drew: the field's and the starters' own
//! (`room` puts a mark in each, which only says where it is laid out). The creature is drawn when its box keeps `CLEAR` points from them in
//! one direction at least (it is 96 high and 79 wide, 32 from the right edge and 44 over the foot of the pane: the corner's box), and not at
//! all where it would meet them, so a window that is wider than about 1,050 points has it and one of a phone's width has not.

use super::engine::{self, OUTLINE_POINTS, State};
use super::rhythm::{self, Heard, Seen};
use super::tables::Figure;
use crate::chat_ui::{COLUMN, ChatView, S4, pane};
use crate::layout::Rect;
use crate::probe;
use crate::scale;
use crate::theme::{Appearance, Theme};
use crate::widgets;
use gpui_kit::{AnyElement, Bounds, Context, Div, Hsla, IntoElement, ParentElement, PathBuilder, Pixels, Point, Styled, WeakEntity, Window, canvas, div, fill, point, px, size};
use std::cell::Cell;
use std::rc::Rc;

/// The name that a scripted run knows the creature's box by (`probe`): it is there while the creature stands in the corner and gone in the very
/// frame that it does not, so that a script can `track` it and see it go with the first message, a sheet or a window that is too small.
pub const MARK: &str = "chat-mascot";

/// How far the creature keeps from what the room holds, and from the top of the pane, in points: with the column of 780 and the box 111 from
/// the right edge, 24 is what makes the corner free in a window wider than 1,050 points (`W - 111 - 24 >= (W + 780) / 2`).
pub const CLEAR: f32 = 24.0;

/// What the room holds, as the creature must keep clear of it: the column of the field from the top of its box to the foot of what hangs
/// under it (the starters), or to the foot of the field where nothing hangs. `composer` is the field's box over the whole width of the pane
/// (the column is centred in it, with `S4` at each side), and `starters` the box of what hangs, both in points of the pane from its corner.
pub fn content(composer: Rect, starters: Option<Rect>) -> Rect {
    let wide = (composer.w - 2.0 * S4).clamp(0.0, COLUMN);
    let left = composer.x + (composer.w - wide) / 2.0;
    let foot = starters.map_or(composer.bottom(), |hung| hung.bottom().max(composer.bottom()));
    Rect::new(left, composer.y, wide, foot - composer.y)
}

/// Where the creature stands in `pane` (its box, in points from the pane's corner), or none where it may not be drawn: its box does not fit
/// inside the pane with `CLEAR` under its top, or it is within `CLEAR` of what the room holds (`content`) in both directions at once.
pub fn place(pane: Rect, content: Rect) -> Option<Rect> {
    let at = engine::corner_box(pane);
    let inside = at.x >= pane.x && at.y >= pane.y + CLEAR;
    let apart = |from: f32, to: f32, other_from: f32, other_to: f32| to + CLEAR <= other_from || other_to + CLEAR <= from;
    let clear = apart(at.x, at.right(), content.x, content.right()) || apart(at.y, at.bottom(), content.y, content.bottom());
    (inside && clear).then_some(at)
}

/// What is handed to the window for one frame of the creature: the boxes of the runs of painted cells and the outlines of the eyes, all in
/// points of the pane from its corner.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    pub quads: Vec<Rect>,
    pub eyes: [[(f32, f32); OUTLINE_POINTS]; 2],
}

/// The drawing of `state` in the box `at`: a box for each run of a row of the pose (so that the 1,300 cells that are ink in a pose are some 150
/// quads), and the eyes, each moved by the gaze and squashed along its length by how open it is.
pub fn drawing(look: &Figure, state: State, at: Rect) -> Drawing {
    let pose = look.pose(state.pose);
    let s = engine::scale(look);
    // The box is 96 high and 79 wide and the grid is 42 cells by 51: what keeps the cells from running over the 24 points that the room is kept at.
    debug_assert!(look.width() * s <= at.w + 0.1, "a figure {} points across does not fit a box {} wide", look.width() * s, at.w);
    let (cell_w, cell_h) = (look.cw * s, look.ch * s);
    let mut quads = Vec::with_capacity(200);
    for row in 0..look.rows {
        let (top, bottom) = (at.y + row as f32 * cell_h, at.y + (row + 1) as f32 * cell_h);
        for run in pose.runs(row) {
            let (left, right) = (at.x + run.start as f32 * cell_w, at.x + run.end as f32 * cell_w);
            quads.push(Rect::new(left, top, right - left, bottom - top));
        }
    }
    let eyes = engine::eye_shape(look, pose, state).map(|eye| eye.outline().map(|(x, y)| (at.x + x * s, at.y + y * s)));
    Drawing { quads, eyes }
}

/// What the room measured in one frame for the layer: where the field's box and the starters' box were laid out. The marks write them while
/// the frame is prepared, and the layer reads them when it paints, which comes after all the preparing of the same frame.
#[derive(Default)]
struct Room {
    composer: Cell<Option<Bounds<Pixels>>>,
    starters: Cell<Option<Bounds<Pixels>>>,
}

/// A mark with nothing to see, filling the element that it is a child of, that says where that element is laid out.
fn mark(room: &Rc<Room>, part: Part) -> AnyElement {
    let room = room.clone();
    canvas(
        move |bounds, _, _| match part {
            Part::Composer => room.composer.set(Some(bounds)),
            Part::Starters => room.starters.set(Some(bounds)),
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// Which box of the room a mark measures.
#[derive(Clone, Copy)]
enum Part {
    Composer,
    Starters,
}

impl Room {
    /// The room's boxes in points of the pane from its corner `origin`, at the scale `k` of the chrome. None until the field has been measured.
    fn seen(&self, origin: Point<Pixels>, k: f32) -> Option<(Rect, Option<Rect>)> {
        let in_pane = |bounds: Bounds<Pixels>| {
            Rect::new(
                f32::from(bounds.origin.x - origin.x) / k,
                f32::from(bounds.origin.y - origin.y) / k,
                f32::from(bounds.size.width) / k,
                f32::from(bounds.size.height) / k,
            )
        };
        Some((in_pane(self.composer.get()?), self.starters.get().map(in_pane)))
    }
}

/// What the layer painted in its last frame, for the window tests: where, in which state, what it handed to the window and in which colours.
#[cfg(test)]
#[derive(Clone, Debug)]
pub struct Painted {
    pub at: Rect,
    pub state: State,
    pub drawing: Drawing,
    pub ink: Hsla,
    pub ground: Hsla,
    /// How many quads and paths the window was given: what `drawing` made, less what could not be built.
    pub quads: usize,
    pub paths: usize,
}

#[cfg(test)]
thread_local! {
    /// The last frame of the layer on this thread (a window is one thread), or none where it painted nothing. The creature that STANDS in the room is this one: in the frames
    /// of its going out (F06) it is none, and the window's scene holds the picture of its leaving (`window_tests/mascot_leaves.rs` reads it there).
    pub static LAST: std::cell::RefCell<Option<Painted>> = const { std::cell::RefCell::new(None) };
}

/// The look for a theme's ground: the white creature on a dark one, the black one on a light one.
fn figure_of(theme: Theme) -> &'static Figure {
    engine::figure(theme.appearance == Appearance::Dark)
}

/// Gives the window the body of the creature in `ink` and then its eyes in `ground`. Returns how many quads and paths it was given.
fn paint(drawing: &Drawing, origin: Point<Pixels>, k: f32, ink: Hsla, ground: Hsla, window: &mut Window) -> (usize, usize) {
    let at = |x: f32, y: f32| point(origin.x + px(x * k), origin.y + px(y * k));
    for quad in &drawing.quads {
        let (top_left, bottom_right) = (at(quad.x, quad.y), at(quad.right(), quad.bottom()));
        window.paint_quad(fill(Bounds::new(top_left, size(bottom_right.x - top_left.x, bottom_right.y - top_left.y)), ink));
    }
    let mut paths = 0;
    for eye in &drawing.eyes {
        let mut path = PathBuilder::fill();
        for (ix, &(x, y)) in eye.iter().enumerate() {
            if ix == 0 {
                path.move_to(at(x, y));
            } else {
                path.line_to(at(x, y));
            }
        }
        path.close();
        if let Ok(path) = path.build() {
            window.paint_path(path, ground);
            paths += 1;
        }
    }
    (drawing.quads.len(), paths)
}

/// The layer: a canvas over the whole pane that finds where the room's boxes are, and paints `state` in the corner if the creature may stand
/// there, and that puts up the listeners of the pointer and the wheel that count as input (`rhythm::listen`) for the frame.
fn layer(state: State, theme: Theme, room: Rc<Room>, heard: Rc<Heard>, view: WeakEntity<ChatView>) -> AnyElement {
    let (ink, ground) = (theme.text_dim, pane(theme));
    let look = figure_of(theme);
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            rhythm::listen(window, bounds, &heard, &view);
            let k = scale::factor();
            let pane = Rect::new(0.0, 0.0, scale::design(f32::from(bounds.size.width)), scale::design(f32::from(bounds.size.height)));
            let stands = room.seen(bounds.origin, k).and_then(|(composer, starters)| place(pane, content(composer, starters)));
            heard.set_seen(stands.map(|at| Seen { at, state }));
            let Some(at) = stands else {
                probe::forget_exact(MARK);
                #[cfg(test)]
                LAST.with(|last| *last.borrow_mut() = None);
                return;
            };
            let drawing = drawing(look, state, at);
            let (quads, paths) = paint(&drawing, bounds.origin, k, ink, ground, window);
            let corner = point(bounds.origin.x + px(at.x * k), bounds.origin.y + px(at.y * k));
            probe::note(MARK, Bounds::new(corner, size(px(at.w * k), px(at.h * k))));
            #[cfg(test)]
            LAST.with(|last| *last.borrow_mut() = Some(Painted { at, state, drawing, ink, ground, quads, paths }));
            #[cfg(not(test))]
            let _ = (quads, paths);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// The creature going out (F06): the look it had in the last frame that drew it (`seen`), in the same two colours at `1 - leave(gone)` of their strength, over `GOES_OUT`
/// (`gone` is how much of that time has gone). It is a picture and no more: no listener, no name for a script (`MARK` is gone in the frame that the room ended in, as the
/// creature of the room is), no input that it counts, no frame of its own beyond the ones that `room` asks for while it goes.
fn leaving_layer(seen: Seen, gone: f32, theme: Theme) -> AnyElement {
    let alpha = 1.0 - widgets::Motion::leave(gone);
    let (ink, ground) = (crate::design::fade(theme.text_dim, alpha), crate::design::fade(pane(theme), alpha));
    let look = figure_of(theme);
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            paint(&drawing(look, seen.state, seen.at), bounds.origin, scale::factor(), ink, ground, window);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// What the Thread's frame gives the room's creature: the state to draw is worked out (and the one task that asks for the next frame is set,
/// `rhythm::Mascot::frame`), the field and the starters are given a mark each, and the layer is made. `on` is whether this frame is a room
/// that has the creature: a plain empty Thread with its field in the middle, no sheet over it and its agent up. Where it is not, the layer is
/// not made at all, so the creature of the room is gone in the very frame that the room ends in, with its name and its task, and no mark is put in the tree; a
/// creature that stood a frame before goes out over `GOES_OUT` as a picture of its own (`leaving_layer`), which no later frame of the room waits for.
pub fn room(view: &mut ChatView, on: bool, composer: Div, hang: Option<AnyElement>, window: &mut Window, cx: &mut Context<ChatView>) -> (Div, Option<AnyElement>, Option<AnyElement>) {
    if !on {
        // Every Thread asks this in every frame, so a Thread that has no creature spends nothing on it: no focus is looked at and no pane id read.
        view.mascot.frame(false, false, 0, cx);
        probe::forget_exact(MARK);
        #[cfg(test)]
        LAST.with(|last| *last.borrow_mut() = None);
        // A creature that stood a frame ago goes out over `GOES_OUT` instead of being gone in the frame that the room ended in (F06); a frame is asked for while it goes,
        // unless the clock is stepped by hand (a `tick` is a frame there). With no creature to see out, this is one look at a field that is `None`.
        return match view.mascot.leaving(cx) {
            Some((seen, gone)) => {
                if !widgets::step_mode() {
                    window.request_animation_frame();
                }
                (composer, hang, Some(leaving_layer(seen, gone, view.theme)))
            }
            None => (composer, hang, None),
        };
    }
    // In front by the window's own word, or by a script's (`active yes`): an offscreen window is never in front, and every other part of the window
    // asks `notify::window_active`, which is the window's word where nobody pretends.
    let keyed = crate::notify::window_active(window) && rhythm::keyboard_is_here(view, window, cx);
    let seed = u64::from(view.terminal.read(cx).pane_id());
    let state = view.mascot.frame(true, keyed, seed, cx);
    let room = Rc::new(Room::default());
    let composer = composer.child(mark(&room, Part::Composer));
    let hang = hang.map(|hang| div().relative().child(hang).child(mark(&room, Part::Starters)).into_any_element());
    let layer = layer(state, view.theme, room, view.mascot.heard(), cx.entity().downgrade());
    (composer, hang, Some(layer))
}

/// How far an eye reaches along its own length, in points: the thickness of a dash when it is shut (the eye leans, so this is not the height of
/// its box). For the tests, which hold the two looks to the 3 points that a shut eye may be.
#[cfg(test)]
pub fn thickness(eye: &[(f32, f32); OUTLINE_POINTS], lean_degrees: f32) -> f32 {
    let lean = lean_degrees.to_radians();
    let along = (lean.sin(), -lean.cos());
    let reach: Vec<f32> = eye.iter().map(|&(x, y)| x * along.0 + y * along.1).collect();
    reach.iter().cloned().fold(f32::MIN, f32::max) - reach.iter().cloned().fold(f32::MAX, f32::min)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_ui::mascot::engine::{REST, REST_CORNER};

    /// The pane of a window `w` by `h`, from its own corner.
    fn pane_of(w: f32, h: f32) -> Rect {
        Rect::new(0.0, 0.0, w, h)
    }

    /// The room as the window lays it out: the field's box over the whole width of the pane, 130 high, with the middle of the block in the middle
    /// of the pane, and the starters hanging 40 under it, as in `new_room.rs`.
    fn room_in(pane: Rect) -> Rect {
        let block = 28.0 + 130.0;
        let top = ((pane.h - block) / 2.0).max(0.0);
        content(Rect::new(0.0, top + 28.0, pane.w, 130.0), Some(Rect::new(0.0, top + block + 4.0, pane.w, 36.0)))
    }

    #[test]
    fn the_column_is_the_width_of_the_pane_less_a_margin_and_no_wider_than_it_ever_is() {
        let at = |w: f32| content(Rect::new(0.0, 100.0, w, 130.0), None);
        assert_eq!(at(1440.0), Rect::new(330.0, 100.0, 780.0, 130.0), "a wide pane has the column centred");
        assert_eq!(at(500.0), Rect::new(16.0, 100.0, 468.0, 130.0), "a narrow one has its margin at each side");
        assert_eq!(at(20.0).w, 0.0, "and a pane too narrow for a margin has no column");
        let hung = content(Rect::new(0.0, 100.0, 900.0, 130.0), Some(Rect::new(0.0, 234.0, 900.0, 36.0)));
        assert_eq!((hung.y, hung.bottom()), (100.0, 270.0), "what hangs under the field is in it, down to its foot");
    }

    #[test]
    fn where_the_room_reaches_the_corners_rows_the_corner_is_free_from_1050_points_and_not_under() {
        // The study's rule: the creature's box begins 111 from the right edge and the column ends at (W + 780) / 2, so 24 apart is W = 1,050.
        // The pane is 400 high, where the block that is in the middle of it reaches down past the top of the box.
        let stands = |w: f32| {
            let pane = pane_of(w, 400.0);
            place(pane, room_in(pane)).is_some()
        };
        assert!(stands(1050.0), "1,050 is the first width that has it");
        assert!(!stands(1049.0), "a point less has not");
        assert!(stands(1440.0) && stands(2000.0));
        assert!(!stands(900.0) && !stands(410.0) && !stands(320.0));
    }

    #[test]
    fn a_pane_tall_enough_has_the_corner_under_the_room_whatever_its_width() {
        let stands = |w: f32, h: f32| {
            let pane = pane_of(w, h);
            place(pane, room_in(pane)).is_some()
        };
        assert!(stands(1440.0, 400.0), "the room is above the corner's rows and beside it: wide enough is enough");
        assert!(!stands(410.0, 500.0), "a phone's width in a pane that is not tall enough to put the corner under the starters");
        assert!(stands(410.0, 900.0), "the same width in a tall pane has the corner below the starters, 24 points clear of them");
        // The box is 140 from the foot of the pane up to its top, and the starters hang 119 under the middle of a block like this one.
        assert!(!stands(410.0, 565.0) && stands(410.0, 566.0), "the height at which the starters end 24 points over the box");
    }

    #[test]
    fn it_is_not_drawn_where_the_box_would_not_fit_in_the_pane() {
        let pane = pane_of(1440.0, 150.0);
        let nothing = Rect::new(0.0, 0.0, 0.0, 0.0);
        assert!(place(pane, nothing).is_none(), "under 164 points high the box is over the top of the pane: 96 + 44 + {CLEAR}");
        assert!(place(pane_of(1440.0, 164.0), nothing).is_some());
        assert!(place(pane_of(100.0, 900.0), nothing).is_none(), "and a pane narrower than the 111 that the box needs is not wide enough");
    }

    #[test]
    fn the_place_is_the_corners_box_and_nothing_else() {
        let pane = Rect::new(0.0, 0.0, 1440.0, 900.0);
        let at = place(pane, room_in(pane)).expect("a wide pane has it");
        assert_eq!(at, engine::corner_box(pane));
        assert_eq!((at.h, at.w), (96.0, 79.0));
        assert_eq!((pane.right() - at.right(), pane.bottom() - at.bottom()), (32.0, 44.0), "32 from the right edge and 44 over the foot");
    }

    #[test]
    fn a_drawing_is_a_hundred_to_two_hundred_quads_and_two_eyes_of_one_outline_each() {
        let at = engine::corner_box(pane_of(1440.0, 900.0));
        for look in [engine::figure(true), engine::figure(false)] {
            for pose in -6..=6 {
                let drawing = drawing(look, State { pose, ..REST }, at);
                let count = drawing.quads.len();
                assert!((100..=200).contains(&count), "pose {pose}: {count} quads");
                assert_eq!(drawing.eyes.len(), 2);
                assert!(drawing.quads.iter().all(|quad| quad.w > 0.0 && quad.h > 0.0), "pose {pose}: a quad with no area");
            }
        }
    }

    #[test]
    fn the_quads_lie_inside_the_box_and_the_eyes_inside_the_body() {
        let at = engine::corner_box(pane_of(1440.0, 900.0));
        let look = engine::figure(true);
        let drawing = drawing(look, REST_CORNER, at);
        // The grid is 79.06 points across at 96 high and the box is 79 (the engine pins that within 0.1).
        let edge = 0.1;
        for quad in &drawing.quads {
            assert!(quad.x >= at.x - edge && quad.y >= at.y - edge && quad.right() <= at.right() + edge && quad.bottom() <= at.bottom() + edge, "{quad:?} is out of {at:?}");
        }
        for eye in &drawing.eyes {
            for &(x, y) in eye {
                assert!(x >= at.x && x <= at.right() && y >= at.y && y <= at.bottom(), "({x}, {y}) is out of {at:?}");
            }
        }
    }

    #[test]
    fn a_drawing_is_the_same_wherever_the_box_is_but_moved() {
        let look = engine::figure(false);
        let (here, there) = (Rect::new(10.0, 20.0, 79.0, 96.0), Rect::new(110.0, 220.0, 79.0, 96.0));
        let (a, b) = (drawing(look, REST_CORNER, here), drawing(look, REST_CORNER, there));
        assert_eq!(a.quads.len(), b.quads.len());
        for (one, other) in a.quads.iter().zip(&b.quads) {
            assert!((one.x + 100.0 - other.x).abs() < 1e-3 && (one.y + 200.0 - other.y).abs() < 1e-3 && (one.w - other.w).abs() < 1e-3, "{one:?} {other:?}");
        }
    }

    #[test]
    fn an_eye_that_is_shut_is_a_dash_of_three_points_or_less_and_one_that_is_open_is_a_pill() {
        let at = engine::corner_box(pane_of(1440.0, 900.0));
        for look in [engine::figure(true), engine::figure(false)] {
            let shut = drawing(look, State { open: 0.08, ..REST }, at);
            let open = drawing(look, REST, at);
            for (shut, open) in shut.eyes.iter().zip(&open.eyes) {
                let dash = thickness(shut, look.lean);
                assert!(dash <= 3.0, "the shut eye is {dash} points thick");
                assert!(thickness(open, look.lean) > 15.0, "an open eye is a pill that is long: {}", thickness(open, look.lean));
            }
        }
    }

    #[test]
    fn the_white_creature_is_for_the_dark_schemes_and_the_black_one_for_the_light_ones() {
        use crate::theme::schemes;
        let dark = Theme::new(Appearance::Dark);
        let light = Theme::new(Appearance::Light);
        let tokyo = Theme::from_scheme(schemes::find("tokyo-night").expect("a scheme of the list"));
        assert!(std::ptr::eq(figure_of(dark), engine::figure(true)) && std::ptr::eq(figure_of(tokyo), engine::figure(true)), "the white creature on a dark ground");
        assert!(std::ptr::eq(figure_of(light), engine::figure(false)), "the black one on a light ground");
    }
}
