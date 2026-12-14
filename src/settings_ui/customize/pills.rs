//! The one row of the strip of Customize that goes sideways: the tabs of the kinds, and after them the agents as chips (or the one chip that opens their list in a narrow window). It does
//! not wrap: a second line of chips under the tabs crowded the strip, and a Russian tab name wrapped at 560 points. Where there is more of it on a side, that side gives way to the page's
//! own ground over its last points, so that a pill that the edge cuts is seen to go on and not to end there, and a pill that was chosen (a tab pressed, an agent picked by a door) is brought
//! into view with room beside it, so that it is not under the soft edge. Cursor's row of pills does the same (`m04899_CustomizeManageControls.tsx.js`: the edge is 48 points or a quarter of
//! the row at the most, line 80; it is there where the row is more than 4 points from that end, lines 49-51; the chosen pill is brought in with that much room, lines 36-45); the numbers
//! and the rules here are written from reading it.

use super::*;
use gpui_kit::{Bounds, Hsla, ScrollHandle};

/// How wide the soft edge over an end of the row is at the most, in points: a row that is less than four times it gives each end a quarter.
pub(super) const BAND: f32 = 48.0;

/// How far from an end the row must be taken before that end says there is more: a point or two of play is not more.
const SLACK: f32 = 4.0;

/// How many pieces the edge is painted in: a gradient has two colours, so the curve is painted as pieces that are each straight, `BAND / BANDS` points wide or less.
const BANDS: usize = 12;

/// How wide the soft edge is on a row `row` points wide.
pub(super) fn band_of(row: f32) -> f32 {
    BAND.min(row.max(0.0) / 4.0)
}

/// Whether there is more of the row before its left end and after its right one, from how far it was taken (`at`, never below 0) and how far it can go (`most`).
pub(super) fn edges_of(at: f32, most: f32) -> (bool, bool) {
    (at > SLACK, most - at > SLACK)
}

/// Where the row is to be taken so that a pill is in it with room beside it, or `None` where it stands in the clear already. `at` is how far the row was taken, `row` its width, and `left` and
/// `right` the pill's ends as they are seen now, from the row's own left end. A pill that is wider than the clear part of the row is brought to the middle of it; one that is cut at the left
/// is brought in only where there is something to bring it from; the answer is never before the start of the row (`most` is where its end is).
pub(super) fn bring_into_view(at: f32, row: f32, left: f32, right: f32, most: f32) -> Option<f32> {
    let room = band_of(row);
    let wanted = if right - left > row - 2.0 * room {
        at + (left + right) / 2.0 - row / 2.0
    } else if left < room && at > 0.0 {
        at + left - room
    } else if right > row - room {
        at + right - (row - room)
    } else {
        return None;
    };
    let wanted = wanted.clamp(0.0, most.max(0.0));
    ((wanted - at).abs() >= 0.5).then_some(wanted)
}

/// How much of the page's own colour is left at `along` the edge, from 1 where it begins at the end of the row to 0 where it is gone: a straight line from the colour to nothing shows where it
/// starts and where it ends, a smooth curve through the same two points has neither.
fn left_of(along: f32) -> f32 {
    let t = along.clamp(0.0, 1.0);
    1.0 - t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// The names that a script knows the two soft edges by while they are drawn.
const BEFORE: &str = "customize-pills-fade-before";
const AFTER: &str = "customize-pills-fade-after";

/// The soft edges of the row, painted over it from its scroll in the frame that laid it out (what a view reads of a scroll when it is built is the last frame's, and a row that has just come in
/// would show no edge until something else moved). It paints over the whole box of the row and takes no press (a canvas has no hit of its own); a side that has no more leaves no probe.
fn edges(scroll: ScrollHandle, ground: Hsla) -> AnyElement {
    gpui_kit::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (before, after) = edges_of(-f32::from(scroll.offset().x), f32::from(scroll.max_offset().x));
            let wide = px(band_of(f32::from(bounds.size.width)));
            for (name, drawn, side) in [(BEFORE, before, false), (AFTER, after, true)] {
                if !drawn || wide <= px(0.0) {
                    crate::probe::forget_exact(name);
                    continue;
                }
                let piece = wide / BANDS as f32;
                for ix in 0..BANDS {
                    // Where this piece begins and ends along the edge, from the end of the row.
                    let (near, far) = (left_of(ix as f32 / BANDS as f32), left_of((ix + 1) as f32 / BANDS as f32));
                    let (from, to) = if side { (1.0 - near, 1.0 - far) } else { (near, far) };
                    let ink = |left: f32| Hsla { a: ground.a * left, ..ground };
                    let x = if side { bounds.right() - wide + piece * ix as f32 } else { bounds.origin.x + piece * ix as f32 };
                    let at = Bounds::new(gpui_kit::point(x, bounds.origin.y), gpui_kit::size(piece, bounds.size.height));
                    let fade = gpui_kit::linear_gradient(90.0, gpui_kit::linear_color_stop(ink(from), 0.0), gpui_kit::linear_color_stop(ink(to), 1.0));
                    window.paint_quad(gpui_kit::fill(at, fade));
                }
                let origin = if side { gpui_kit::point(bounds.right() - wide, bounds.origin.y) } else { bounds.origin };
                crate::probe::note(name, Bounds::new(origin, gpui_kit::size(wide, bounds.size.height)));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

impl SettingsView {
    /// The row: the pills in a line that does not wrap and goes sideways under the wheel and the fingers (a wheel that only moves up and down moves it along too: GPUI gives such a row the
    /// vertical wheel), with no bar, and the soft edges over it. The pill that was chosen last (`active_tab` and `active_agent` are the places of the two that are lit among the pills) is brought
    /// into view with room beside it.
    pub(super) fn customize_pills(&self, pills: Vec<AnyElement>, active_tab: Option<usize>, active_agent: Option<usize>) -> Div {
        let theme = self.theme;
        self.customize_follow(active_tab, active_agent);
        let scroll = self.customize.pills.clone();
        // The page's own ground, which the sheet and the window both stand on (`render`: the page is the whole of its Raised).
        let ground = Hsla { a: 1.0, ..crate::design::fill(&theme, Tone::Raised) };
        // A script moves it with the wheel by this name (`ctlscroll customize-pills 3`).
        let row = named(
            div().id("customize-pills").w_full().h_full().flex().items_center().gap(px(controls::XS)).overflow_x_scroll().track_scroll(&scroll).children(pills),
            || "customize-pills".to_string(),
        );
        // A little room over and under the pills, so that a ring or a shadow round one is not cut by the box that scrolls.
        div().relative().w_full().flex_none().h(px(controls::CONTROL + 2.0 * ROOM)).child(row).child(edges(scroll, ground))
    }

    /// The thing between the tabs and the agents: a short line, so that the two kinds of pill are not read as one.
    pub(super) fn customize_pills_divider(&self) -> AnyElement {
        div().flex_none().w(px(1.0)).h(px(16.0)).mx(px(controls::XS)).bg(crate::design::line(&self.theme, Tone::Raised)).into_any_element()
    }

    /// What was chosen last, brought into view: a tab that was pressed, an agent that a door picked. The first frame asks for the tab that is lit. The row's own places are the last frame's
    /// (a scroll that has not been laid out says nothing yet), so a request waits for the frame that knows them.
    fn customize_follow(&self, active_tab: Option<usize>, active_agent: Option<usize>) {
        let now = (self.customize.sort, self.customize.filter);
        let last = self.customize.pills_for.replace(Some(now));
        if last != Some(now) {
            let want = match last {
                Some((sort, _)) if sort == now.0 => active_agent,
                _ => active_tab,
            };
            self.customize.pills_want.set(want);
        }
        let Some(ix) = self.customize.pills_want.get() else { return };
        let scroll = &self.customize.pills;
        let view = scroll.bounds();
        let Some(pill) = scroll.bounds_for_item(ix) else { return };
        if view.size.width <= px(0.0) {
            return;
        }
        self.customize.pills_want.set(None);
        // The pill's ends from the row's own left end, as they are seen now: where it stands in the line, less how far the line was taken.
        let at = -f32::from(scroll.offset().x);
        let left = f32::from(pill.left() - view.left()) - at;
        let right = f32::from(pill.right() - view.left()) - at;
        if let Some(to) = bring_into_view(at, f32::from(view.size.width), left, right, f32::from(scroll.max_offset().x)) {
            scroll.set_offset(gpui_kit::point(px(-to), px(0.0)));
        }
    }
}

/// The room over and under the pills in the row.
const ROOM: f32 = 2.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edge_is_a_quarter_of_a_short_row_and_never_more_than_the_band() {
        assert_eq!(band_of(1000.0), BAND);
        assert_eq!(band_of(192.0), BAND);
        assert_eq!(band_of(120.0), 30.0);
        assert_eq!(band_of(0.0), 0.0);
        assert_eq!(band_of(-5.0), 0.0);
    }

    #[test]
    fn an_end_says_there_is_more_only_past_a_few_points_of_play() {
        assert_eq!(edges_of(0.0, 300.0), (false, true));
        assert_eq!(edges_of(3.0, 300.0), (false, true), "three points of play is not more before the start");
        assert_eq!(edges_of(150.0, 300.0), (true, true));
        assert_eq!(edges_of(297.0, 300.0), (true, false), "three points short of the end is the end");
        assert_eq!(edges_of(0.0, 0.0), (false, false), "a row that fits has no edge");
        assert_eq!(edges_of(0.0, 3.0), (false, false));
    }

    #[test]
    fn a_pill_that_is_in_the_clear_is_left_where_it_is() {
        // A row of 400 points has 48 on each side; a pill at 100 to 200 is clear of both.
        assert_eq!(bring_into_view(0.0, 400.0, 100.0, 200.0, 600.0), None);
        assert_eq!(bring_into_view(120.0, 400.0, 60.0, 160.0, 600.0), None);
    }

    #[test]
    fn a_pill_under_the_right_edge_is_brought_in_with_room_beside_it_and_never_past_the_end() {
        // The pill is seen at 330 to 430 in a row of 400: it ends 30 points past the clear part, which is 352 (400 less 48).
        let to = bring_into_view(0.0, 400.0, 330.0, 430.0, 600.0).expect("it moves");
        assert!((to - 78.0).abs() < 0.01, "{to}");
        // Near the end of the line there is no more to bring it with.
        assert_eq!(bring_into_view(590.0, 400.0, 340.0, 420.0, 600.0), Some(600.0));
        assert_eq!(bring_into_view(600.0, 400.0, 350.0, 400.0, 600.0), None, "at the end of the row the pill is where it can be");
    }

    #[test]
    fn a_pill_under_the_left_edge_is_brought_in_only_where_the_row_was_taken() {
        let to = bring_into_view(200.0, 400.0, 10.0, 90.0, 600.0).expect("it moves");
        assert!((to - 162.0).abs() < 0.01, "{to}");
        // A row at its start has nothing to bring a pill from, and a pill at its left end stays there.
        assert_eq!(bring_into_view(0.0, 400.0, 10.0, 90.0, 600.0), None);
    }

    #[test]
    fn a_pill_wider_than_the_clear_part_is_brought_to_the_middle() {
        // 400 less two edges is 304; a pill of 350 cannot have room on both sides.
        let to = bring_into_view(100.0, 400.0, 20.0, 370.0, 900.0).expect("it moves");
        assert!((to - 95.0).abs() < 0.01, "{to}");
    }
}
