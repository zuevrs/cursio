//! What the strip of tabs keeps from one frame to the next for the two things that follow a chip: the rubber band that holds a carried chip with the strip
//! (b3337, `tabs::band`) and the plate that glides to the tab picked (b3313, `model::plate`). The strip is drawn through `&self`, so what it keeps is in
//! cells that the chips' closures and canvases share.

use super::*;
use crate::design;
use crate::sidebar::plate::Spot;
use crate::tabs::band::Reach;
use gpui_kit::{BorderStyle, Bounds, ContentMask, Corners, Pixels, fill, linear_color_stop, linear_gradient, outline, size};
use std::cell::RefCell;

#[derive(Default)]
pub(super) struct StripMoves {
    /// The box that the pinned chips take, in the window's own points, as the last frame that drew them found it: none while no tab is pinned.
    pins: Cell<Option<Bounds<Pixels>>>,
    /// Where the chip of the tab in front stands in this frame, found while the frame is laid out (the plate's canvas forgets the last one first, and is drawn after
    /// every chip is placed).
    picked: Cell<Option<Bounds<Pixels>>>,
    /// The tab whose chip wears the plate in this frame, if one does: told by the chips as they are made. A pinned chip and a chip that was chosen with others keep a
    /// pill of their own, and so does the chip of a tab that is carried out of the row.
    front: Cell<Option<u64>>,
    /// Where each family of chips stands in this frame (`tabs::family_runs`, by the run's number): the box that holds the chips that said they are in it, found while the frame is laid out and
    /// forgotten with the plate's last chip.
    runs: RefCell<Vec<Option<Bounds<Pixels>>>>,
    /// How wide each chip of helpers came out when a frame drew it, by the number of its Manager's tab: the words it said, in a key, and its width in the window's own points. The strip shares
    /// its room out once the chips have theirs, and what a chip's words come to is for the person's language to say, so a chip that was drawn is told by its width and not by a guess
    /// (`strip_helpers::chip_room` is the guess for one that was not, or whose words have changed since).
    chips: RefCell<std::collections::HashMap<u64, (String, f32)>>,
    /// Where the capsule that holds the strip stands in this frame, as it said when it was laid out: none while the strip stands flat on the bar. The rim of that capsule lies under the top and the
    /// bottom of a run's hairline and bends away at the capsule's two ends, where the hairline of a run that begins or ends would be a second arc beside the rim's own (`paint_families`).
    capsule: Cell<Option<Bounds<Pixels>>>,
    /// The plate as the frames before left it.
    plate: super::sidebar::PlateMemory,
}

impl StripMoves {
    /// The window is drawn once more (`PlateMemory::pass`).
    pub(super) fn pass(&self) {
        self.plate.pass();
    }

    /// The frame is about to make the chips: no chip wears the plate yet.
    pub(super) fn begin(&self) {
        self.front.set(None);
        self.capsule.set(None);
    }

    /// The tab whose chip wears the plate is told, and where the plate is on its way the chip keeps the look of one that is pointed at until it has come (`still`).
    pub(super) fn wear(&self, tab: u64) {
        self.front.set(Some(tab));
    }

    /// No tab is pinned in this frame: there is no row of pinned chips to be held with.
    pub(super) fn no_pins(&self) {
        self.pins.set(None);
    }

    /// A chip of the family run `run` says where it stands: the run's box grows to hold it.
    fn member(&self, run: usize, bounds: Bounds<Pixels>) {
        let mut runs = self.runs.borrow_mut();
        if runs.len() <= run {
            runs.resize(run + 1, None);
        }
        runs[run] = Some(runs[run].map_or(bounds, |held| held.union(&bounds)));
    }

    /// The chip of helpers of the Manager whose tab is `head` came out `width` wide (in the window's own points) with what `key` says it held.
    pub(super) fn chip_drawn(&self, head: u64, key: &str, width: f32) {
        let mut chips = self.chips.borrow_mut();
        if chips.get(&head).is_none_or(|(held, was)| held != key || *was != width) {
            chips.insert(head, (key.to_string(), width));
        }
    }

    /// How wide that chip was when it was drawn with what `key` says it holds now: none if it was not drawn, or held something else.
    pub(super) fn chip_width(&self, head: u64, key: &str) -> Option<f32> {
        self.chips.borrow().get(&head).filter(|(held, _)| held == key).map(|(_, width)| *width)
    }

    /// Whether the plate is still on its way to the chip that it will wear.
    pub(super) fn flying(&self) -> bool {
        self.plate.flying()
    }

    /// Where a chip that is carried from the strip is held with (`tabs::band`): the strip's box, taken back to the first pinned chip where there are some (the pinned tabs
    /// are one row with the others, and a tab carried from either is carried among both). The box reaches the room that the strip's shadows have past its tabs
    /// (`SHADOW_ROOM`) at each end, which is as far as the strip's own clip goes.
    pub(super) fn reach(&self, strip: &ScrollHandle) -> Option<Reach> {
        let view = strip.bounds();
        let left = self.pins.get().map_or(view.origin.x, |pins| pins.origin.x.min(view.origin.x));
        Reach::of_row(f32::from(left), f32::from(view.origin.y), f32::from(view.origin.x + view.size.width - left), f32::from(view.size.height))
    }
}

/// A canvas that takes no room: it gives the box of what it is in to `give` while the frame is laid out. Its insets are said (`top_0`, `left_0`): an absolute box with none stands
/// where its parent's alignment puts it, and a chip that centres what it holds with more room before than after it (the tab with no cell, `justify_center`) put the canvas a few
/// points off the chip, and the plate that lay where the canvas said was off its chip by as much (found by the whole suite on 2026-11-24: two tests of `strip_plate_tests`).
fn measuring(give: impl Fn(Bounds<Pixels>) + 'static) -> gpui_kit::AnyElement {
    canvas(move |bounds, _, _| give(bounds), |_, _, _, _| {}).absolute().top_0().left_0().size_full().into_any_element()
}

/// The part of the strip's view in which the hairline of a run is drawn: all of it where the strip stands flat on the bar, and inside a capsule only what lies between the two places where that
/// capsule's rim stops bending (`bend` from each of its ends). The run's top and bottom lie on that rim, so a hairline that went on into a bend would stand out over the capsule's corner, and a run
/// that ends in a bend would close with an arc a point or two inside the capsule's own. A capsule that goes on past the view's edge (the pinned chips before the strip, the list's chip after it)
/// has no bend there, and one too short for its two bends leaves nothing.
fn drawn_between(view: Bounds<Pixels>, capsule: Option<Bounds<Pixels>>, bend: Pixels) -> Bounds<Pixels> {
    let Some(capsule) = capsule else {
        return view;
    };
    let left = view.origin.x.max(capsule.origin.x + bend);
    let right = (view.origin.x + view.size.width).min(capsule.origin.x + capsule.size.width - bend).max(left);
    Bounds::new(point(left, view.origin.y), size(right - left, view.size.height))
}

/// The box of the hairline round a run of chips that stands at `run` while the strip shows `view`: the run with `room` round it, and where the run goes on past the view at an end, that end moved out
/// of sight by the height of the line, so that what is seen there is the straight line going on under the strip's fade and no arc. The arc of an end that the view cuts is the cut of the clip and not the
/// end of the run, and beside the capsule that holds the strip it stood as a second line (his case at 860 points, where the Manager's tab is scrolled out and its chip is the first thing seen).
fn run_outline(run: Bounds<Pixels>, view: Bounds<Pixels>, room: Pixels) -> Bounds<Pixels> {
    let (top, height) = (run.origin.y - room, run.size.height + room * 2.0);
    let (mut left, mut right) = (run.origin.x - room, run.origin.x + run.size.width + room);
    if left < view.origin.x {
        left = view.origin.x - height;
    }
    if right > view.origin.x + view.size.width {
        right = view.origin.x + view.size.width + height;
    }
    Bounds::new(point(left, top), size(right - left, height))
}

/// Whether the chip of a tab wears the plate that glides to the tab in front (b3313) and so fills no pill of its own: the tab in front, in the row that scrolls, with no others chosen beside it.
/// A pinned chip is in a row that the plate does not cross, and a tab chosen with others keeps a pill each; the picture of a tab that was closed takes the same answer from here.
pub(super) fn wears_the_plate(front: bool, pinned: bool, chosen: bool) -> bool {
    front && !pinned && !chosen
}

impl Workspace {
    /// The row of the pinned chips measures itself, for `StripMoves::reach`.
    pub(super) fn measure_pins(&self) -> gpui_kit::AnyElement {
        let moves = self.strip_moves.clone();
        measuring(move |bounds| moves.pins.set(Some(bounds)))
    }

    /// The chip of the tab in front, which wears the plate, measures itself: the plate lies where this frame has put it.
    pub(super) fn measure_picked(&self) -> gpui_kit::AnyElement {
        let moves = self.strip_moves.clone();
        measuring(move |bounds| moves.picked.set(Some(bounds)))
    }

    /// A chip that stands in a family of chips (`tabs::family_runs`: a Manager's tab, its chip of helpers and the helpers that stay in the strip) says where it stands, for the hairline that is
    /// drawn round the run (`StripMoves::paint_families`).
    pub(super) fn measure_member(&self, run: usize) -> gpui_kit::AnyElement {
        let moves = self.strip_moves.clone();
        measuring(move |bounds| moves.member(run, bounds))
    }

    /// The capsule that holds the strip says where it stands, for the hairline of a run to leave the bends of its rim to it (`StripMoves::paint_families`).
    pub(super) fn measure_capsule(&self) -> gpui_kit::AnyElement {
        let moves = self.strip_moves.clone();
        measuring(move |bounds| moves.capsule.set(Some(bounds)))
    }

    /// The plate under the chips (b3313): the pill of the picked tab is ONE piece, painted under the chips as the list's plate is, which glides to the chip of the tab
    /// picked (`model::plate`) and not a pill that each chip draws, which jumped from chip to chip. It is the first child of the strip's box, so every chip is drawn over it,
    /// and it takes no press. It is painted, not laid out: where a chip stands is only known once the chips are placed, and a plate that was put where the frame before
    /// found it would trail the chips by a frame while the strip moves. The canvas forgets the last chip in its own prepaint, which comes before the chips'.
    ///
    /// `flat` is whether the tabs stand in a capsule of their own (`strip_capsules.rs`): the pill then casts no shadow, for the capsule has the rim already (`Surface::picked_pill_in_plate`).
    pub(super) fn strip_plate(&self, flat: bool) -> gpui_kit::AnyElement {
        let moves = &self.strip_moves;
        let (front, theme, scroll) = (moves.front.get(), self.theme, self.tab_scroll.clone());
        let (forget, draw) = (moves.clone(), moves.clone());
        canvas(
            move |_, _, _| {
                forget.picked.set(None);
                forget.runs.borrow_mut().clear();
            },
            move |_, (), window, _| {
                draw.paint_families(&scroll, &theme, window);
                draw.paint_plate(front, &scroll, &theme, flat, window);
            },
        )
        .absolute()
        .size_full()
        .into_any_element()
    }
}

impl StripMoves {
    /// The hairline round each family of chips: a capsule as tall as the capsule of a row (`strip_capsules::height`, the chips with the room of a plate on each side) in the one rim of what floats
    /// (`design::edge`), and no fill, no shadow and no second line. A Manager's tab, its chip and the helpers that stay with them are inside it as one thing; where the strip floats in a capsule
    /// of its own the run's top and bottom lie on that capsule's rim, the same one opaque colour over itself, and the hairline is drawn only between the places where that rim stops bending
    /// (`drawn_between`): a run that begins or ends in a bend has the capsule's rim for its end, and a second arc a point or two inside it would be two outlines. It is painted under the chips and
    /// the plate, from where this frame put the chips.
    fn paint_families(&self, scroll: &ScrollHandle, theme: &Theme, window: &mut Window) {
        let runs = self.runs.borrow();
        if runs.iter().all(Option::is_none) {
            return;
        }
        let room = gpui_kit::px(crate::scale::lens(design::rhythm::PLATE_ROOM));
        let ink = design::edge(theme, design::Tone::Floating);
        // The run is `room` taller than the strip's own view on each side, and a mask that is the view alone cut the ends of its arcs short of the rim (seen on the Light Glass, whose capsule has
        // no rim to meet them).
        let view = scroll.bounds();
        let capsule = self.capsule.get();
        let bend = capsule.map_or(gpui_kit::px(0.0), |capsule| gpui_kit::px(crate::scale::lens(design::capsule_corner(crate::scale::design(f32::from(capsule.size.height))))));
        let drawn = drawn_between(view, capsule, bend);
        let mask = Bounds::new(point(drawn.origin.x, view.origin.y - room), size(drawn.size.width, view.size.height + room * 2.0));
        window.with_content_mask(Some(ContentMask { bounds: mask }), |window| {
            for run in runs.iter().flatten() {
                let bounds = run_outline(*run, drawn, room);
                let corner = gpui_kit::px(crate::scale::lens(design::capsule_corner(crate::scale::design(f32::from(run.size.height + room * 2.0)))));
                // The line's own colour, with no alpha, behind it: `outline` has transparent black there, and the quad's edge is mixed between its background and its border, so on an arc every
                // pixel that was not whole came out darker than the ink (178 of 255 where the rim of a plate reads 228 on the Light look, and nothing to see on the Dark one).
                window.paint_quad(outline(bounds, ink, BorderStyle::default()).corner_radii(Corners::all(corner)).background(Hsla { a: 0.0, ..ink }));
            }
        });
    }

    /// The plate of this frame: told where the chip in front stands, it follows (`Plate::follow`), and is painted as the pill of a picked chip is (`design::picked_look`).
    fn paint_plate(&self, front: Option<u64>, scroll: &ScrollHandle, theme: &Theme, flat: bool, window: &mut Window) {
        let (view, slid) = (scroll.bounds(), scroll.offset().x);
        let chip = self.picked.get();
        // The chip's place in points from where the strip's row begins: what a scroll does not change, so that a strip that is scrolled moves the plate with its chips and
        // only a different tab glides. `Spot` is a place on a line, its `top` the near end and its `height` the length, here along the row.
        let chosen = front.zip(chip).map(|(tab, chip)| {
            let at = crate::scale::design(f32::from(chip.origin.x - view.origin.x - slid));
            (tab, Spot::new(at, crate::scale::design(f32::from(chip.size.width))))
        });
        let now = widgets::now();
        let plate = self.plate.step(chosen, now);
        if plate.is_some_and(|plate| plate.wants_frame(now)) {
            window.request_animation_frame();
        }
        let (Some(plate), Some(chip)) = (plate, chip) else {
            return;
        };
        let spot = plate.drawn(now);
        let left = view.origin.x + slid + gpui_kit::px(crate::scale::lens(spot.top));
        let bounds = Bounds::new(point(left, chip.origin.y), size(gpui_kit::px(crate::scale::lens(spot.height)), chip.size.height));
        let look = design::picked_look(theme);
        let corner = gpui_kit::px(crate::scale::lens(design::capsule_corner(crate::scale::design(f32::from(chip.size.height)))));
        let corners = Corners::all(corner);
        let shade = linear_gradient(180.0, linear_color_stop(look.top, 0.0), linear_color_stop(look.bottom, 1.0));
        // Inside what the strip clips to, as the pill of a chip was: the strip's edge cuts it where it cuts the chips.
        window.with_content_mask(Some(ContentMask { bounds: view }), |window| {
            if !flat {
                window.paint_drop_shadows(bounds, corners, &[look.shadow]);
            }
            window.paint_quad(gpui_kit::PaintQuad { corner_radii: corners, ..fill(bounds, shade) });
        });
        crate::probe::note("tab-plate", bounds);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{point, px, size};

    fn at(x: f32, width: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(10.0)), size(px(width), px(34.0)))
    }

    #[test]
    fn a_run_that_stands_whole_in_the_view_is_outlined_with_its_room_and_nothing_else() {
        let (view, run, room) = (at(0.0, 600.0), at(100.0, 300.0), px(2.0));
        let outline = run_outline(run, view, room);
        assert_eq!(outline.origin, point(run.origin.x - room, run.origin.y - room));
        assert_eq!(outline.size, size(run.size.width + room * 2.0, run.size.height + room * 2.0));
    }

    #[test]
    fn a_strip_that_stands_flat_draws_its_hairlines_over_the_whole_view() {
        let view = at(100.0, 400.0);
        assert_eq!(drawn_between(view, None, px(18.0)), view);
    }

    #[test]
    fn inside_a_capsule_the_hairlines_stop_where_its_rim_stops_bending() {
        let (capsule, view, bend) = (at(90.0, 420.0), at(93.0, 414.0), px(18.0));
        let drawn = drawn_between(view, Some(capsule), bend);
        assert_eq!(drawn.origin.x, capsule.origin.x + bend, "the bend lies further in than the view's own edge");
        assert_eq!(drawn.origin.x + drawn.size.width, capsule.origin.x + capsule.size.width - bend);
        assert_eq!((drawn.origin.y, drawn.size.height), (view.origin.y, view.size.height), "only the ends are taken in");
        let wide = at(0.0, 600.0);
        let drawn = drawn_between(view, Some(wide), bend);
        assert_eq!((drawn.origin.x, drawn.size.width), (view.origin.x, view.size.width), "a capsule that goes on past the view has no bend where the view ends");
        let short = at(100.0, 20.0);
        assert!(drawn_between(view, Some(short), bend).size.width >= px(0.0), "two bends that do not fit leave nothing, never a width below nothing");
    }

    #[test]
    fn a_run_that_goes_on_past_the_view_has_that_end_out_of_sight_so_that_no_arc_is_cut_at_the_edge() {
        let (view, room) = (at(100.0, 400.0), px(2.0));
        let (left_run, right_run, both_run) = (at(60.0, 200.0), at(300.0, 400.0), at(50.0, 700.0));
        let left = run_outline(left_run, view, room);
        assert!(left.origin.x <= view.origin.x - left.size.height, "the arc is as wide as the line is tall, and it lies out of the view");
        assert_eq!(left.origin.x + left.size.width, left_run.origin.x + left_run.size.width + room, "the end that is in view stays where it was");
        let right = run_outline(right_run, view, room);
        assert!(right.origin.x + right.size.width >= view.origin.x + view.size.width + right.size.height);
        assert_eq!(right.origin.x, right_run.origin.x - room);
        let both = run_outline(both_run, view, room);
        assert!(both.origin.x <= view.origin.x - both.size.height && both.origin.x + both.size.width >= view.origin.x + view.size.width + both.size.height);
        assert_eq!((both.origin.y, both.size.height), (left.origin.y, left.size.height), "the line keeps its height");
    }
}
