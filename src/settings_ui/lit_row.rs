//! Where the page goes when a door names a row of it (the settings search, `show_teach`): the row is in sight when the page has come to rest,
//! and not only the head of the group that holds it. A group of rows is ONE child of the page's scroller (`lay_out`), and GPUI's
//! `scroll_to_top_of_item` knows the scroller's children and not the rows inside one, so a row far down a long group (`Show thinking` in
//! `More`, the ninth row of a card that is taller than the window) stood under the fold with its light on it, where nobody looked.
//!
//! The row tells where it stands as it is drawn (`Stand`, written by the mark inside its light: `SettingsView::lit_mark`), and the next frame
//! decides here what the page does about it (`aim`): it goes to the head of the group, as it always did, where that shows the row whole, and
//! to the row itself where it does not. Everything here is a plain number in the points that the scroller lays its children out in (the
//! window's, with the scroll taken out), so that the frame's own numbers can be set against each other and a test can say what is meant.

use super::{Page, SettingsView, probe};
use gpui_kit::{AnyElement, Bounds, IntoElement as _, Pixels, Styled as _, point};

/// How far under the top of the page's window a row is put when the page is taken to it, in the points of the chrome (`controls::XL`; the
/// scale follows it): a little room over the row, so that its light is whole and the row above it shows that this is a list.
pub(super) const LEAD: f32 = crate::controls::XL;

/// What the pixel rounding of the layout may take off a comparison of two places.
const HALF: f32 = 0.5;

/// Where a row stood in the frame that drew it: the top and the height of its own box, without the scroll.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stand {
    pub(super) top: f32,
    pub(super) height: f32,
}

impl Stand {
    /// The row's box as the frame drew it (`own`, in the window's points) and how far the page was scrolled in that frame: where the row stands
    /// in what the scroller lays out, which is where `ScrollHandle::bounds_for_item` says the groups stand.
    pub(super) fn of(own: Bounds<Pixels>, scrolled: f32) -> Stand {
        Stand { top: f32::from(own.origin.y) - scrolled, height: f32::from(own.size.height) }
    }
}

/// The box of a row from the box of its light, which stands `bleed` beyond the row on every side.
pub(super) fn own_box(light: Bounds<Pixels>, bleed: f32) -> Bounds<Pixels> {
    let (bleed, none) = (gpui_kit::px(bleed), gpui_kit::px(0.0));
    Bounds::new(
        gpui_kit::point(light.origin.x + bleed, light.origin.y + bleed),
        gpui_kit::size((light.size.width - bleed * 2.0).max(none), (light.size.height - bleed * 2.0).max(none)),
    )
}

/// What the scroller said of itself in the frame that drew the row: where its window stands (the top and the height), how far down it can
/// go, and where the head of the group that holds the row is laid out (none when the scroller has no such child).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Seen {
    pub(super) top: f32,
    pub(super) height: f32,
    pub(super) most: f32,
    pub(super) group: Option<f32>,
}

/// What the page is asked to do for the row that was gone to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Aim {
    /// The head of the group that holds it goes to the top of the window (`ScrollHandle::scroll_to_top_of_item`), as it always went: the
    /// row is not known yet (the first frame of a page), or that already shows it.
    Group,
    /// The page is set to this offset (negative: how far it is taken down), so that the row itself is `lead` under the top of the window.
    Offset(f32),
}

/// What to do for the row that was gone to, from what the frame before knew. The head of the group is kept wherever it shows the row whole
/// (or, for a row taller than the window, its top): what worked is not moved, and the group's own first rows stay over the row. Where it
/// does not, the page is taken to the row: its top `lead` under the top of the window, and never past what the page can go. A row that fits the window with less than `lead` to spare
/// has less over it, so that its foot is in sight too (a row of 415 in a window of 435 stood 24 under the top and 4 points under the foot); a row taller than the window keeps the
/// `lead`, since its top is what is shown.
pub(super) fn aim(seen: Seen, row: Option<Stand>, lead: f32) -> Aim {
    let Some(row) = row else { return Aim::Group };
    let most = seen.most.max(0.0);
    let by_the_head = seen.group.map(|group| (seen.top - group).clamp(-most, 0.0));
    if by_the_head.is_some_and(|by| in_sight(row.top + by, row.height, seen.top, seen.height)) {
        Aim::Group
    } else {
        let over = if row.height > seen.height { lead } else { lead.min(seen.height - row.height) };
        Aim::Offset((seen.top + over - row.top).clamp(-most, 0.0))
    }
}

/// Whether a row (its top and height) is in the window (its top and height): all of it, or for a row that is taller than the window, its top.
/// What the tests of the doors ask of every row that a door goes to.
pub(super) fn in_sight(top: f32, height: f32, from: f32, tall: f32) -> bool {
    top >= from - HALF && if height > tall { top < from + tall } else { top + height <= from + tall + HALF }
}

impl SettingsView {
    /// The mark inside the light, which takes no room and draws nothing: it says where the row that is lit stands in what the page lays out
    /// (`Flash::stand`, for the next frame to take the page to the row, `aim`; the first light of a frame is the one that is kept) and, to a
    /// script, `settings-lit`, the row's own box (its light stands `bleed` beyond it on every side).
    pub(super) fn lit_mark(&self, bleed: f32) -> Option<AnyElement> {
        let stand = self.flash.as_ref()?.stand.clone();
        let (scroll, bleed) = (self.scroll.clone(), crate::scale::lens(bleed));
        Some(
            gpui_kit::canvas(
                move |light, _, _| {
                    let own = own_box(light, bleed);
                    if stand.get().is_none() {
                        stand.set(Some(Stand::of(own, f32::from(scroll.offset().y))));
                    }
                    probe::note("settings-lit", own);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .into_any_element(),
        )
    }

    /// The rows over the row that is lit on `page` changed their height after the page was taken to it, so the two turns that were made went by the page as it was: they are made
    /// again, for as long as the row stays lit. The four frames of an agent's page are blocks of no height until its files are read, a moment after the page is drawn, and then they
    /// take everything under them down by their own height (`agent_page_got`).
    pub(super) fn lit_row_moved(&self, page: Page) {
        if let Some(flash) = self.flash.as_ref().filter(|flash| flash.page == page) {
            flash.scrolled.set(0);
        }
    }

    /// Takes the page to the row that was gone to. `at` is the child of the page that holds it (a group of rows is one child) and `stood`
    /// is where the row stood in the frame before; `aim` says whether the head of that child shows the row, and if it does not, the page is
    /// set so that the row itself is in sight.
    pub(super) fn scroll_to_lit(&self, at: usize, stood: Option<Stand>) {
        #[cfg(test)]
        let stood = stood.filter(|_| !is_old_way());
        let window = self.scroll.bounds();
        let seen = Seen {
            top: f32::from(window.origin.y),
            height: f32::from(window.size.height),
            most: f32::from(self.scroll.max_offset().y),
            group: self.scroll.bounds_for_item(at).map(|group| f32::from(group.origin.y)),
        };
        match aim(seen, stood, crate::scale::lens(LEAD)) {
            Aim::Group => self.scroll.scroll_to_top_of_item(at),
            Aim::Offset(y) => self.scroll.set_offset(point(gpui_kit::px(0.0), gpui_kit::px(y))),
        }
    }
}

#[cfg(test)]
thread_local! {
    static OLD_WAY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A test says that the page goes to the head of the group alone and that no door takes it to a control, as it was before this file: the faults
/// that the walk over every row that the search can find counts (`window_tests/lit_rows_walk.rs`) and the doors that miss their form
/// (`window_tests/doors_to_a_row.rs`), which the way of this file mends. It is the old way until the guard goes.
#[cfg(test)]
pub(super) fn old_way() -> OldWay {
    OLD_WAY.with(|way| way.set(true));
    OldWay
}

/// The old way of going to a row, while it is held.
#[cfg(test)]
pub(super) struct OldWay;

#[cfg(test)]
impl Drop for OldWay {
    fn drop(&mut self) {
        OLD_WAY.with(|way| way.set(false));
    }
}

/// Whether the old way is asked for, in this test.
#[cfg(test)]
pub(super) fn is_old_way() -> bool {
    OLD_WAY.with(std::cell::Cell::get)
}
