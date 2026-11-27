//! The edges of the list of tabs. Where more rows continue past an edge of the list's window, the rows that come near that edge fade out, and at the edge where the list
//! ends, or when the list holds no more than its window shows, nothing fades.
//!
//! GPUI has no mask that carries an alpha: a clip is a rectangle, and a gradient laid over the list in the colour of its ground is tinted twice on the Glass, where the
//! ground is the window's own see-through fill (the strip of the horizontal tabs has no fade there for that reason, `strip_fade_window_tests`). So the rows carry the fade in
//! their own opacity, as the title of a tab does (`tab_title.rs`): a row is as clear as its middle is far from the edge, whichever ground it stands on, and what shows through
//! is the desktop on the Glass and the panel's own tone on the Classic look. A row is one step of that where a mask would be a slope across it; the rows are 32 points tall and
//! the ramp is 18, so that a row is mostly clear, mostly gone or half of each.

use super::*;

/// How far in from an edge the rows fade, in design points.
pub(in crate::workspace) const RAMP: f32 = 18.0;
/// A window that is not much taller than the ramp gives it at most this share of its height, so that the two ramps of a short window never meet.
pub(in crate::workspace) const RAMP_SHARE: f32 = 0.45;
/// How far from its end a list may be and still be at it: a fraction of a point of scroll is no row past the edge.
const AT_EDGE: f32 = 1.0;
/// How much further in than the ramp a row that the list turns to is put, in design points: a little air, so that the row stands in the clear and not on the line where the fade ends.
const REVEAL_AIR: f32 = 4.0;

/// How far in from an edge of a window `view` tall a row `height` tall is put when the list is turned to it: the ramp that window fades over and `REVEAL_AIR` more, so that the row a key, a
/// click or a door brought into view is whole and clear, and not under the fade that the rows at that edge are already in. Never so far that the row does not fit between the two edges. At the
/// very top and the very end of the list nothing fades, and the list cannot be turned past them: the first and the last row stand where they always stood.
pub(in crate::workspace) fn reveal_margin(view: f32, height: f32) -> f32 {
    let ramp = RAMP.min(RAMP_SHARE * view);
    (ramp + REVEAL_AIR).min(((view - height) / 2.0).max(0.0))
}

/// `tabs::scroll_to_show` for the list of tabs, whose window fades at its edges: the offset to give the list so that the row `row_top` (from the top of the window, as the list stands now, which
/// is `current` from its start) and `row_height` is in the window clear of the ramp, by the least move, or `None` when it is there already. `view` is how tall the window is.
pub(in crate::workspace) fn scroll_to_show(row_top: f32, row_height: f32, view: f32, current: f32) -> Option<f32> {
    let margin = reveal_margin(view, row_height);
    tabs::scroll_to_show(row_top, row_height, margin, view - 2.0 * margin, current)
}

/// Which edges of the list's window fade in a frame, and where the window stands along the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::workspace) struct Fade {
    /// How far down the list's content its window begins, in design points.
    top: f32,
    /// How tall the window is, in design points.
    height: f32,
    /// More rows continue above the window's top edge.
    above: bool,
    /// More rows continue under the window's bottom edge.
    below: bool,
}

impl Fade {
    /// The window `height` tall that is `top` down a list that can be scrolled `most` far: it fades at an edge only where the list goes on past it. The window itself reads its handle
    /// (`of_scroll`); this is the arithmetic with the numbers given, for the tests of it.
    #[cfg(test)]
    pub(in crate::workspace) fn of(top: f32, height: f32, most: f32) -> Self {
        let most = most.max(0.0);
        let top = top.clamp(0.0, most);
        Self { top, height, above: top > AT_EDGE, below: most - top > AT_EDGE }
    }

    /// The window of a scroll area that was laid out and drawn, `height` tall: where it is scrolled to and how far it can go are what the last frame left in the handle.
    pub(in crate::workspace) fn of_scroll(scroll: &ScrollHandle, height: f32) -> Self {
        // The scroll area has `LIST_END` points of room of its own under the last row (its bottom padding), so a list that fits its window can be scrolled by that much too (the line `list: scrolled 0 of 20` of
        // a list of three tabs): those points are no row that goes on under the edge, so the bottom edge fades only where the list can go further than that. The window stays where the handle has it: the
        // last `LIST_END` points of the scroll are still a scroll, and the rows near the top edge are as far in as they are.
        let long = crate::scale::design(f32::from(scroll.max_offset().y)).max(0.0);
        let top = crate::scale::design(-f32::from(scroll.offset().y)).clamp(0.0, long);
        Self { top, height, above: top > AT_EDGE, below: long - LIST_END - top > AT_EDGE }
    }

    /// Whether the top edge fades, and whether the bottom edge does.
    pub(in crate::workspace) fn edges(&self) -> (bool, bool) {
        (self.above, self.below)
    }

    /// How far in from an edge the rows fade in this window.
    pub(in crate::workspace) fn ramp(&self) -> f32 {
        RAMP.min(RAMP_SHARE * self.height)
    }

    /// How much of itself a row keeps, from none (its middle is at the edge or past it) to all (its middle is a ramp in from every edge that fades). The row stands `top` down
    /// the list's content and is `height` tall.
    pub(in crate::workspace) fn clearness(&self, top: f32, height: f32) -> f32 {
        let ramp = self.ramp();
        if ramp <= 0.0 || !(self.above || self.below) {
            return 1.0;
        }
        let middle = top + height / 2.0 - self.top;
        let mut clear = 1.0_f32;
        if self.above {
            clear = clear.min(middle / ramp);
        }
        if self.below {
            clear = clear.min((self.height - middle) / ramp);
        }
        clear.clamp(0.0, 1.0)
    }

    /// The row as the list shows it at this place: the element itself when it is clear, and the element inside a box of the same width that is as opaque as the row keeps.
    pub(in crate::workspace) fn wrap(&self, top: f32, height: f32, element: gpui_kit::AnyElement) -> gpui_kit::AnyElement {
        let clear = self.clearness(top, height);
        if clear >= 1.0 {
            return element;
        }
        div().w_full().flex_none().flex().flex_col().opacity(clear).child(element).into_any_element()
    }
}

impl Workspace {
    /// Which edges of the list fade, as the last frame left them, in the words of the line that a script that scrolls the list is told (`describe_sidebar`), and none for a list that fades nowhere.
    pub(in crate::workspace) fn describe_fade(&self) -> Option<&'static str> {
        let scroll = &self.sidebar.scroll;
        match Fade::of_scroll(scroll, crate::scale::design(f32::from(scroll.bounds().size.height))).edges() {
            (false, false) => None,
            (true, false) => Some("above"),
            (false, true) => Some("below"),
            (true, true) => Some("above and below"),
        }
    }
}
