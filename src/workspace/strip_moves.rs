//! What the strip of tabs keeps from one frame to the next for the two things that follow a chip: the rubber band that holds a carried chip with the strip
//! (b3337, `tabs::band`) and the plate that glides to the tab picked (b3313, `model::plate`). The strip is drawn through `&self`, so what it keeps is in
//! cells that the chips' closures and canvases share.

use super::*;
use crate::design;
use crate::sidebar::plate::Spot;
use crate::tabs::band::Reach;
use gpui_kit::{BorderStyle, BoxShadow, Bounds, ContentMask, Corners, Pixels, fill, outline, size};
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
    /// Which ends of the strip are an end of its capsule, as this frame laid the bar out (`strip_cut::round_ends`): a plate of a family that the strip cuts there follows the capsule's round end.
    round: Cell<(bool, bool)>,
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
    }

    /// The tab whose chip wears the plate is told, and where the plate is on its way the chip keeps the look of one that is pointed at until it has come (`still`).
    pub(super) fn wear(&self, tab: u64) {
        self.front.set(Some(tab));
    }

    /// No tab is pinned in this frame: there is no row of pinned chips to be held with.
    pub(super) fn no_pins(&self) {
        self.pins.set(None);
    }

    /// Which ends of the strip are an end of its capsule in this frame (`strip_cut::round_ends`).
    pub(super) fn ends(&self, round: (bool, bool)) {
        self.round.set(round);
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

    /// The memory keeps the chips that stand now (`heads`, the numbers of their Managers' tabs): the width of a chip whose tab is gone, or that has nothing behind a chip any more, is forgotten,
    /// so that the memory does not grow with every Manager that the window has had.
    pub(super) fn keep_chips(&self, heads: &[u64]) {
        self.chips.borrow_mut().retain(|head, _| heads.contains(head));
    }

    /// How many chips the memory holds: what a test reads to see that the memory is the chips that stand now.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn chips_remembered(&self) -> usize {
        self.chips.borrow().len()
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

/// The box of the plate under a run of chips that stands at `run` while the strip shows `view`: the run with `room` round it, and where the run goes on past the view at an end, that end moved out
/// of sight by the height of the plate, so that what is seen there is the plate going on under the strip's fade and no arc. The arc of an end that the view cuts is the cut of the clip and not the
/// end of the run, and at the strip's edge it stood as a second line (his case at 860 points, where the Manager's tab is scrolled out and its chip is the first thing seen).
///
/// `round` says which ends of the view are an end of the strip's capsule (`strip_cut::round_ends`): the capsule's own end is round, and the clip is a box, so a plate that went on under the fade
/// there showed its square corners outside the arc of the capsule. At such an end the plate stops at the view, with the arc of its own height, which lies in the capsule's: the capsule's end
/// seems filled by it, and the fade lies over it as it lies over the capsule. Where the strip ends in the middle of the capsule the fade is square and the plate goes on under it.
fn run_outline(run: Bounds<Pixels>, view: Bounds<Pixels>, room: Pixels, round: (bool, bool)) -> Bounds<Pixels> {
    let (top, height) = (run.origin.y - room, run.size.height + room * 2.0);
    let (mut left, mut right) = (run.origin.x - room, run.origin.x + run.size.width + room);
    if left < view.origin.x {
        left = if round.0 { view.origin.x } else { view.origin.x - height };
    }
    if right > view.origin.x + view.size.width {
        right = if round.1 { view.origin.x + view.size.width } else { view.origin.x + view.size.width + height };
    }
    Bounds::new(point(left, top), size(right - left, height))
}

/// What the shadow of the plate is cut to: the strip's `view`, and `room` more at an end where no tab is out of sight beyond it. While the tabs fit, the view reaches that room already
/// (`bar::SHADOW_ROOM`); a strip that scrolls has none at its edges, because a tab that is scrolled out of sight would stand in it, so the pill of the tab at its first or its last place had its
/// shadow cut off straight at the box's edge, where nothing hides it (b3088, on the Light look). `slid` is how far the strip is scrolled (nothing or less) and `most` how far it can be; half a
/// point is the strip's own rounding.
fn plate_clip(view: Bounds<Pixels>, slid: Pixels, most: Pixels, room: Pixels) -> Bounds<Pixels> {
    let (none, half) = (gpui_kit::px(0.0), gpui_kit::px(0.5));
    let before = if slid > -half { room } else { none };
    let after = if -slid > most - half { room } else { none };
    Bounds::new(point(view.origin.x - before, view.origin.y), size(view.size.width + before + after, view.size.height))
}

/// The shadow of the plate, made to fit the room that the strip leaves above and below it (`above` and `below` are the points between the plate and the strip's edge). `picked_look` casts it with
/// a blur of seven points and GPUI lays three blurs of it round the shape, while the strip is 46 points high and the plate 30 of them: eight points of bar under the plate, and then the card of the
/// panes begins. What the strip draws is cut at its foot, so the shadow ended in a straight line along the plate's foot where it was still a fifth of its strength (13 levels of 255 on the Light
/// look, the same cut that b3088 saw at the strip's end). So the blur is taken down until two of it fit in the room on the nearer side, which leaves a few per cent of the shadow where the strip
/// ends; a bar with room to spare keeps the shadow it had, and one with none a blur of one point.
fn fitted_shadow(shadow: BoxShadow, above: Pixels, below: Pixels) -> BoxShadow {
    let down = f32::from(shadow.offset.y);
    let room = (f32::from(below) - down).min(f32::from(above) + down);
    BoxShadow { blur_radius: gpui_kit::px(f32::from(shadow.blur_radius).min(room / 2.0).max(1.0)), ..shadow }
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

    /// A chip that stands in a family of chips (`tabs::family_runs`: a Manager's tab, the helpers that stay in the strip and the end of the group) says where it stands, for the quiet plate that is
    /// laid under the run (`StripMoves::paint_groups`).
    pub(super) fn measure_member(&self, run: usize) -> gpui_kit::AnyElement {
        let moves = self.strip_moves.clone();
        measuring(move |bounds| moves.member(run, bounds))
    }

    /// The plate under the chips (b3313): the pill of the picked tab is ONE piece, painted under the chips as the list's plate is, which glides to the chip of the tab
    /// picked (`model::plate`) and not a pill that each chip draws, which jumped from chip to chip. It is the first child of the strip's box, so every chip is drawn over it,
    /// and it takes no press. It is painted, not laid out: where a chip stands is only known once the chips are placed, and a plate that was put where the frame before
    /// found it would trail the chips by a frame while the strip moves. The canvas forgets the last chip in its own prepaint, which comes before the chips'.
    ///
    /// `in_capsule` is whether the tabs stand in a capsule of their own (`strip_capsules.rs`): the capsule is the holder, with the one hairline, and the plate of the open tab draws none of its own
    /// (`Surface::picked_pill_in_plate`); the plates of the families never have a line, in a capsule or out of it.
    pub(super) fn strip_plate(&self, in_capsule: bool) -> gpui_kit::AnyElement {
        let moves = &self.strip_moves;
        let (front, theme, scroll, edge) = (moves.front.get(), self.theme, self.tab_scroll.clone(), self.row_edge());
        let (forget, draw) = (moves.clone(), moves.clone());
        canvas(
            move |_, _, _| {
                forget.picked.set(None);
                forget.runs.borrow_mut().clear();
            },
            move |_, (), window, _| {
                draw.paint_groups(&scroll, &theme, window);
                draw.paint_plate(front, &scroll, &theme, in_capsule, edge, window);
            },
        )
        .absolute()
        .size_full()
        .into_any_element()
    }
}

impl StripMoves {
    /// The quiet plate under each family of chips: ONE fill (`design::group_fill`) as tall as the Manager's chip, which is the tallest of the run (the helpers' pills are a step smaller and lie in it, `strip_capsules::helper_pill`),
    /// with the corner of its own half height, and no rim, no shadow and no line of its own. It is the same where the tabs stand in a capsule and where they stand flat on the bar, so that a Manager and its
    /// helpers read as one thing at either edge and never as peers of the tabs beside them. It is painted under the chips and the plate of the open tab, from where this frame put the chips, and in the strip's own
    /// clip: a run that goes on past the view has that end out of sight (`run_outline`), so that no arc is cut at the strip's edge, or, where that edge is the capsule's own round end, it ends in the
    /// capsule's arc and no square corner stands out of it.
    fn paint_groups(&self, scroll: &ScrollHandle, theme: &Theme, window: &mut Window) {
        let runs = self.runs.borrow();
        if runs.iter().all(Option::is_none) {
            return;
        }
        let ink = design::group_fill(theme);
        let (view, round) = (scroll.bounds(), self.round.get());
        window.with_content_mask(Some(ContentMask { bounds: view }), |window| {
            for run in runs.iter().flatten() {
                let bounds = run_outline(*run, view, gpui_kit::px(0.0), round);
                // A run that lies wholly past an end that is the capsule's has nothing in view.
                if bounds.size.width <= gpui_kit::px(0.0) {
                    continue;
                }
                let corner = gpui_kit::px(crate::scale::lens(design::capsule_corner(crate::scale::design(f32::from(bounds.size.height)))));
                window.paint_quad(fill(bounds, ink).corner_radii(Corners::all(corner)));
            }
        });
    }

    /// The plate of this frame: told where the chip in front stands, it follows (`Plate::follow`), and is ONE flat fill (`design::picked_fill`) with the corner of the chip's own half height, so
    /// that it runs with the end of the chip that it lies under. Where nothing holds it (the tabs stand flat on the bar and the chip is in no family) it carries the one hairline of what floats
    /// (`design::edge`) round the fill; held by the capsule of the tabs (`in_capsule`) or by the hairline of a family, the holder's line is the one line and the plate has none: a ring inside a ring
    /// was what stood there (his A1151b). The shadow of a plate on the bar falls from the row's `edge` toward the panes (`design::RowEdge`): down from the strip along the top and up from the strip at the foot.
    fn paint_plate(&self, front: Option<u64>, scroll: &ScrollHandle, theme: &Theme, in_capsule: bool, edge: design::RowEdge, window: &mut Window) {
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
        let corner = gpui_kit::px(crate::scale::lens(design::capsule_corner(crate::scale::design(f32::from(chip.size.height)))));
        let corners = Corners::all(corner);
        let held = in_capsule || self.runs.borrow().iter().flatten().any(|run| run.contains(&chip.center()));
        let ink = design::edge(theme, design::Tone::Floating);
        // Inside what the strip clips to, as the pill of a chip was: the strip's edge cuts it where it cuts the chips, and where no chip is cut the shadow has the room it falls in.
        let clip = plate_clip(view, slid, scroll.max_offset().x, gpui_kit::px(crate::scale::lens(super::bar::SHADOW_ROOM)));
        crate::probe::note("tab-plate-clip", clip);
        window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
            // A plate that stands on the bar itself is lifted off it by the shadow of `picked_look`, the one the pill of a picked tab has everywhere else (the sidebar's rows, a chip that is chosen with others),
            // and it is the same at the top and at the foot because this is the one place that paints it, told which way the row casts. A plate held by a capsule or a family casts none: the holder has the
            // rim and the shadow, and a second shadow inside it was a dark line beside the rim (his A1144f, A1151b).
            if !held {
                let (above, below) = (bounds.origin.y - view.origin.y, view.origin.y + view.size.height - (bounds.origin.y + bounds.size.height));
                window.paint_drop_shadows(bounds, corners, &[fitted_shadow(edge.cast(design::picked_look(theme).shadow), above, below)]);
            }
            window.paint_quad(gpui_kit::PaintQuad { corner_radii: corners, ..fill(bounds, design::picked_fill(theme, in_capsule)) });
            if !held {
                window.paint_quad(outline(bounds, ink, BorderStyle::default()).corner_radii(corners).background(Hsla { a: 0.0, ..ink }));
            }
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
        for round in [(false, false), (true, true)] {
            let outline = run_outline(run, view, room, round);
            assert_eq!(outline.origin, point(run.origin.x - room, run.origin.y - room));
            assert_eq!(outline.size, size(run.size.width + room * 2.0, run.size.height + room * 2.0));
        }
    }

    #[test]
    fn a_run_that_goes_on_past_the_view_has_that_end_out_of_sight_so_that_no_arc_is_cut_at_the_edge() {
        let (view, room) = (at(100.0, 400.0), px(2.0));
        let (left_run, right_run, both_run) = (at(60.0, 200.0), at(300.0, 400.0), at(50.0, 700.0));
        let left = run_outline(left_run, view, room, (false, false));
        assert!(left.origin.x <= view.origin.x - left.size.height, "the arc is as wide as the line is tall, and it lies out of the view");
        assert_eq!(left.origin.x + left.size.width, left_run.origin.x + left_run.size.width + room, "the end that is in view stays where it was");
        let right = run_outline(right_run, view, room, (false, false));
        assert!(right.origin.x + right.size.width >= view.origin.x + view.size.width + right.size.height);
        assert_eq!(right.origin.x, right_run.origin.x - room);
        let both = run_outline(both_run, view, room, (false, false));
        assert!(both.origin.x <= view.origin.x - both.size.height && both.origin.x + both.size.width >= view.origin.x + view.size.width + both.size.height);
        assert_eq!((both.origin.y, both.size.height), (left.origin.y, left.size.height), "the line keeps its height");
    }

    #[test]
    fn a_run_that_the_capsules_own_end_cuts_stops_at_the_view_and_a_run_wholly_past_it_has_nothing_in_view() {
        let (view, room) = (at(100.0, 400.0), px(0.0));
        let (left_run, right_run, both_run) = (at(60.0, 200.0), at(300.0, 400.0), at(50.0, 700.0));
        let left = run_outline(left_run, view, room, (true, false));
        assert_eq!((left.origin.x, left.origin.x + left.size.width), (view.origin.x, left_run.origin.x + left_run.size.width), "the cut end is the view's edge, the other end stays");
        let right = run_outline(right_run, view, room, (false, true));
        assert_eq!((right.origin.x, right.origin.x + right.size.width), (right_run.origin.x, view.origin.x + view.size.width));
        let both = run_outline(both_run, view, room, (true, true));
        assert_eq!((both.origin.x, both.size.width), (view.origin.x, view.size.width), "a run that goes on past both ends fills the view");
        let past = run_outline(at(-300.0, 200.0), view, room, (true, true));
        assert!(past.size.width <= px(0.0), "a run wholly before the view has no width in it");
        // An end that is not the capsule's is moved out of sight whichever way the other end is.
        let mixed = run_outline(both_run, view, room, (true, false));
        assert_eq!(mixed.origin.x, view.origin.x);
        assert!(mixed.origin.x + mixed.size.width >= view.origin.x + view.size.width + mixed.size.height);
    }

    #[test]
    fn the_shadow_of_the_plate_is_let_out_of_the_view_only_at_an_end_where_no_tab_is_out_of_sight() {
        let (view, room) = (at(100.0, 400.0), px(10.0));
        let ends = |clip: Bounds<Pixels>| (clip.origin.x, clip.origin.x + clip.size.width);
        // A strip that scrolls, at its first place: nothing hides at the left and tabs stand beyond the right, which the clip keeps.
        assert_eq!(ends(plate_clip(view, px(0.0), px(300.0), room)), (view.origin.x - room, view.origin.x + view.size.width));
        // Between the two, and a half point from either (the strip's own rounding): the view, no more.
        assert_eq!(plate_clip(view, px(-120.0), px(300.0), room), view);
        assert_eq!(plate_clip(view, px(-1.0), px(300.0), room), view);
        assert_eq!(plate_clip(view, px(-299.0), px(300.0), room), view);
        // At its last place.
        assert_eq!(ends(plate_clip(view, px(-300.0), px(300.0), room)), (view.origin.x, view.origin.x + view.size.width + room));
        // Tabs that fit have nothing out of sight at either end.
        assert_eq!(ends(plate_clip(view, px(0.0), px(0.0), room)), (view.origin.x - room, view.origin.x + view.size.width + room));
        // Up and down the clip is the view's.
        let first = plate_clip(view, px(0.0), px(300.0), room);
        assert_eq!((first.origin.y, first.size.height), (view.origin.y, view.size.height));
    }

    #[test]
    fn the_shadow_of_the_plate_is_taken_in_until_two_of_its_blurs_fit_the_nearer_room_and_is_never_made_bigger() {
        let seven = BoxShadow { color: gpui_kit::hsla(0.0, 0.0, 0.0, 0.2), offset: point(px(0.0), px(2.0)), blur_radius: px(7.0), spread_radius: px(0.0), inset: false };
        let fitted = |above: f32, below: f32| fitted_shadow(seven.clone(), px(above), px(below));
        // Where the room is short the blur is what fits: two of it, and the offset, lie within the nearer side.
        for (above, below) in [(8.0_f32, 8.0_f32), (6.0, 10.0), (14.0, 5.0), (12.0, 12.0)] {
            let shadow = fitted(above, below);
            let nearer = (below - 2.0).min(above + 2.0);
            assert!(f32::from(shadow.blur_radius) * 2.0 <= nearer + 1e-3, "above {above}, below {below}: a blur of {:?}", shadow.blur_radius);
            assert!(shadow.blur_radius <= seven.blur_radius);
        }
        // A bar with room to spare keeps the shadow it was given, whole.
        assert_eq!(fitted(40.0, 40.0), seven);
        // More room never gives a smaller blur, and none gives the least that a blur is.
        let blurs: Vec<f32> = [0.0_f32, 3.0, 6.0, 9.0, 12.0, 20.0, 40.0].iter().map(|room| f32::from(fitted(*room, *room).blur_radius)).collect();
        assert!(blurs.windows(2).all(|pair| pair[0] <= pair[1]), "{blurs:?}");
        assert_eq!(blurs[0], 1.0);
        // What the shadow is besides its blur is its own.
        let shadow = fitted(8.0, 8.0);
        assert_eq!((shadow.color, shadow.offset, shadow.spread_radius, shadow.inset), (seven.color, seven.offset, seven.spread_radius, seven.inset));
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod window_tests {
    use crate::config::TabsLayout;
    use crate::workspace::Workspace;
    use crate::workspace::door_tests::{quiet_workspace, tab_of};
    use crate::workspace::popover_kit::window;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{AppContext as _, Entity, TestAppContext};

    fn remembered(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
        cx.update(|cx| view.read(cx).strip_moves.chips_remembered())
    }

    #[gpui_kit::test]
    fn the_memory_of_chip_widths_is_the_chips_that_stand_and_forgets_the_chip_of_a_tab_that_is_gone(cx: &mut TestAppContext) {
        let (_guard, handle, view) = window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            ws.config.tabs = TabsLayout::Horizontal;
            tab_of(&mut ws, &[1], "one", window, cx);
            tab_of(&mut ws, &[2], "two", window, cx);
            ws.active = 0;
            ws
        });
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(1440.0), gpui_kit::px(900.0)));
            window.bounds_changed(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        // A chip of helpers was drawn for a Manager's tab that is closed since: no tab has its number now, and no tab has helpers behind a chip.
        cx.update(|cx| view.read(cx).strip_moves.chip_drawn(9_000, "2 helpers", 80.0));
        assert_eq!(remembered(cx, &view), 1, "the width of the chip was kept when it was drawn");
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        assert_eq!(remembered(cx, &view), 0, "the next frame draws no such chip, so it does not keep the width of one");
    }
}
