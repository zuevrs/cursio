//! The bar at the window's foot (`strip_at = "bottom"`, the owner's A1039f: «у них можно даже снизу табы показывать»; his A1163a: «почему когда я выбрал отображение снизу - ушли только табы а не вся шапка?»).
//! With `tabs = "horizontal"` the bar is ONE thing that stands at the edge a person chose, with its tabs and its buttons: along the top it is the row beside the traffic lights, and at the foot it is the LAST row
//! of the window, under the panes, with every piece the top one has, in the same order (the clock of the Sessions, Back and Forward, the chip of the project, the machines, the tabs, the list of all tabs, the free
//! end, the plugins' chips, the project, the mark of an update, the key mode, then the search, the board, the plus, the files and the one menu). `render_bar` makes it once and `bar_at_foot` says where it stands;
//! nothing is drawn at both edges. What the top keeps is the room of the window's own buttons and nothing more: the head of the first pane is the row there, as it is in a window whose list of the tabs is put
//! away (`one_row.rs`, `OneRow::bare`), so a window that has its bar at the foot has no second bar over its cards. A window of Windows keeps its bar at the top whatever the key says: its three buttons of the caption
//! stand in that row (`one_row::one_row_allowed`), and the place of the bar there is the Windows chrome's to decide.
//!
//! The row is `foot_row()` tall (the strip's own row in `design::top_row`, the very height it has along the top, with its own room before the first piece, `foot_lead`; its capsules and its chips are the strip's,
//! since the foot is the bar along the top turned over and not a second drawing, his A1176b and A1336: what is turned is only the way its shapes cast, `design::RowEdge`) and takes that much of the cards' height (`strip_foot`: the three places that lay the
//! cards out, `render`, `card_room` and `focus_areas`, are given the window less this much, so there is ONE sum of the room and the notices, the pill and the panels that stand over the foot of the panes follow it by
//! themselves). With `tabs_hide = "auto"` the row is not in the layout: it comes over the panes (`strip_hide.rs`). With `tabs = "vertical"` the key does nothing, as `tabs_side` does nothing with the strip.
//! What hangs from one of the bar's buttons (a menu, the card of the Sessions, the eye's card) rises from it at the foot, where at the top it hangs under it (`menu_rises_from`, `card_rises_from`).

use super::*;
use crate::config::{StripAt, TabsLayout};
use crate::design;

/// Whether the bar of a window stands at the foot: the tabs are along the top (`tabs = "horizontal"`) and `strip_at` says `bottom`, in a window that is not in Zen mode (which has no bar at all) and is not a window
/// of Windows (its bar is its caption). A window with the list of the vertical tabs has no strip to put anywhere, and a window under 480 points that is asked for the list shows its strip in the bar at the top, as ever.
pub(super) fn bar_at_foot_for(tabs: TabsLayout, at: StripAt, zen: bool, windows: bool) -> bool {
    tabs == TabsLayout::Horizontal && at == StripAt::Bottom && !zen && !windows
}

impl Workspace {
    /// Whether the whole bar stands at the window's foot (`bar_at_foot_for`, asked of this window): the one answer that the drawing of the bar, the room of the cards, the window's own buttons, what hangs from
    /// the bar's buttons and the reveal of a bar that hides all follow.
    pub(super) fn bar_at_foot(&self) -> bool {
        bar_at_foot_for(self.config.tabs, self.config.strip_at, self.zen_on(), crate::caption::windows_window())
    }

    /// Whether the strip hides until it is asked for (`tabs_hide = "auto"` or `"hidden"` with the tabs along the top, or `Always` with a bar that a hand put away: `StripHiding::away`): the list's key read for
    /// the strip. With `auto` or a bar put away the pointer at its edge asks; with `hidden` only a hand does (`tabs_hidden.rs`).
    pub(super) fn strip_hides(&self) -> bool {
        self.config.tabs == TabsLayout::Horizontal && (self.strip_hide().hides() || self.sidebar.hiding.strip.away) && !self.zen_on()
    }

    /// The word that hides the tabs where they stand: the strip's (`strip_hide`) with the tabs along the top or the foot, the list's own key with the tabs in the list.
    pub(super) fn tabs_hide_word(&self) -> crate::config::TabsHide {
        self.strip_hide()
    }

    /// What the tabs along the top or the foot do about hiding: the key of the tabs (`tabs_hide`) and the key of the window's top row (`chrome`) both ask, because the strip is part of that row, so the stronger
    /// word wins (`TabsHide::with_row`): a row that comes under the pointer takes the strip with it, and a row that waits for a hand does too. With the tabs in the list the list's own key is all there is.
    pub(super) fn strip_hide(&self) -> crate::config::TabsHide {
        if self.config.tabs == TabsLayout::Horizontal { self.config.tabs_hide.with_row(self.config.chrome_shows()) } else { self.config.tabs_hide }
    }

    /// How much of the window's height the bar's row takes in the LAYOUT: the whole row where the bar stands at the foot and does not hide, nothing everywhere else (a bar along the top is the row that the cards
    /// begin under, or, where it hides, comes over them).
    pub(super) fn strip_foot(&self) -> f32 {
        if self.bar_at_foot() && !self.strip_hides() { foot_row() } else { 0.0 }
    }

    /// How tall the row is that the bar stands in, wherever that row is: the foot's own, or the bar's where the tabs are along the top.
    pub(super) fn strip_own_row(&self) -> f32 {
        if self.bar_at_foot() {
            foot_row()
        } else if self.bar_is_a_host() {
            // In full screen the band takes in the menu bar's place (`fullscreen_host.rs`).
            super::fullscreen_host::band(self.sidebar.hiding.strip.menu_bar(), strip_row())
        } else {
            strip_row()
        }
    }

    /// How much of the window's foot a bar that stands there keeps for itself under what lies over the panes (the Board): its row, whether the bar is in the layout or hides (a bar that hides is reached
    /// from the foot's edge, and what covers the panes must not lie over that edge). Nothing for a bar along the top.
    pub(super) fn foot_kept(&self) -> f32 {
        if self.bar_at_foot() { foot_row() } else { 0.0 }
    }

    /// The window's height as the cards have it: less the row at the foot.
    pub(super) fn cards_height(&self, height: f32) -> f32 {
        (height - self.strip_foot()).max(0.0)
    }

    /// How far over the window's bottom edge the lower edge of a card stands that hangs from one of the bar's buttons (the Sessions from the clock, the eye's card), in design points, when the bar is at the foot:
    /// `OPENS_CLEAR` over the top of the capsules, as a menu of the bar is (`opens_from.rs`; the cards stood 16 over them and the menus 3). None for a bar along the top, whose cards hang under it (`bar_menu_top`).
    pub(super) fn card_rises_from(&self) -> Option<f32> {
        self.bar_at_foot().then(|| opens_from::rise_from_foot(foot_row(), self.capsule_height()))
    }

    /// How far over the window's bottom edge a menu that hangs from one of the bar's buttons rises from, in design points, when the bar is at the foot: the same as a card's (`card_rises_from`), `OPENS_CLEAR`
    /// over the capsule, as it hangs that far under it at the top (`bar_menu_top`). None for a bar along the top.
    pub(super) fn menu_rises_from(&self) -> Option<f32> {
        self.card_rises_from()
    }

    /// Where a menu of the bar's buttons begins, in REAL points from the window's top (a menu layer takes them as they are): `OPENS_CLEAR` under the capsule along the top (`bar_menu_top`), and in the middle of the
    /// row where the bar stands at the foot, which is a place in the row that `menu_stands` makes rise.
    pub(super) fn bar_menu_y(&self, window: &Window) -> gpui_kit::Pixels {
        if self.bar_at_foot() {
            gpui_kit::px(f32::from(window.viewport_size().height) - crate::scale::lens(foot_row() / 2.0))
        } else {
            crate::scale::px(self.bar_menu_top())
        }
    }

    /// The place and the corner of a menu asked for at `at` (REAL points): in the row of a bar that stands at the foot the menu rises from the button or the tab that was pressed, its lower left corner
    /// `menu_rises_from` over the window's bottom edge (the window keeps it inside), and anywhere else it hangs from where it was asked for, its upper left corner there (no corner given).
    pub(super) fn menu_stands(&self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &Window) -> (gpui_kit::Point<gpui_kit::Pixels>, Option<gpui_kit::Anchor>) {
        let Some(rise) = self.menu_rises_from() else {
            return (at, None);
        };
        let height = f32::from(window.viewport_size().height);
        if f32::from(at.y) < height - crate::scale::lens(foot_row()) {
            return (at, None);
        }
        (gpui_kit::point(at.x, gpui_kit::px(height - crate::scale::lens(rise))), Some(gpui_kit::Anchor::BottomLeft))
    }

    /// The bar at the window's foot, made once by `render_bar` (which sets its place: as wide as the window, `foot_row()` tall, standing on the window's foot, `foot_slide` of it below the edge while it comes, with the
    /// room before the first piece that the look keeps, `foot_lead`, and the window's own rim at its end) and given what is the foot's own here. A bar that hides lies OVER the panes, so it occludes (what is under it
    /// does not hover or take a press). It has no fill, shadow or line of its own: what lies under it is the scrim of `fullscreen_host.rs`, the one the bar along the top comes on, turned over. The fade is the
    /// row's own (`bar_row_hides`), which `render_bar` has put on it already.
    pub(super) fn bar_on_the_foot(&self, bar: gpui_kit::Div) -> gpui_kit::AnyElement {
        let over = self.strip_hides();
        probe::named(bar.when(over, |this| this.occlude()), || "strip-foot".to_string()).into_any_element()
    }

    /// How far below the window's bottom edge the bar at the foot begins to stand while `out` of it is there: the slide of the strip (`design::STRIP_SLIDE`, toward its own edge) for what is missing.
    pub(super) fn foot_slide(out: f32) -> f32 {
        design::STRIP_SLIDE * (1.0 - out.clamp(0.0, 1.0))
    }

    /// The key `strip_at` was changed (or the layout of the tabs): what the old edge had (a bar that was up, the fade that was on its way) is let go, and the bar is drawn at the other edge from the next frame.
    pub(super) fn strip_at_changed(&mut self, cx: &mut Context<Self>) {
        self.sidebar.hiding.strip.forget();
        cx.notify();
    }

    /// What the scripted run reads of the bar's place (`describe`): where it stands and whether it hides, and nothing for the bar along the top that never hides, which is what every window had until `strip_at`
    /// and the hiding strip: the line is there only where it tells something new.
    pub(super) fn describe_strip(&self) -> String {
        if self.config.tabs != TabsLayout::Horizontal || (!self.bar_at_foot() && !self.strip_hides()) {
            return String::new();
        }
        let at = if self.bar_at_foot() { "bottom" } else { "top" };
        if self.strip_hides() {
            format!("strip: at the {at}, hides: {}\n", self.describe_strip_hiding().trim_end())
        } else {
            format!("strip: at the {at}\n")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_is_at_the_foot_only_for_horizontal_tabs_that_say_bottom_in_a_window_that_has_a_bar_to_move() {
        use StripAt::{Bottom, Top};
        use TabsLayout::{Horizontal, Vertical};
        assert!(bar_at_foot_for(Horizontal, Bottom, false, false));
        // The three that keep it at the top: the key says top, the tabs are in a list (the key does nothing there), and a window that has no bar (Zen).
        assert!(!bar_at_foot_for(Horizontal, Top, false, false));
        assert!(!bar_at_foot_for(Vertical, Bottom, false, false));
        assert!(!bar_at_foot_for(Horizontal, Bottom, true, false));
        // A window of Windows has its three buttons of the caption in the bar's row, so its bar stays where they are whatever the key says.
        assert!(!bar_at_foot_for(Horizontal, Bottom, false, true));
    }

    #[test]
    fn the_bar_slides_toward_the_foot_for_what_is_missing_of_it_and_not_at_all_when_it_is_whole() {
        assert_eq!(Workspace::foot_slide(1.0), 0.0);
        assert_eq!(Workspace::foot_slide(0.0), design::STRIP_SLIDE);
        assert_eq!(Workspace::foot_slide(0.5), design::STRIP_SLIDE / 2.0);
        // Never outside the move: a fade that overshoots does not pull the bar off the window or lift it.
        assert_eq!(Workspace::foot_slide(1.5), 0.0);
        assert_eq!(Workspace::foot_slide(-1.0), design::STRIP_SLIDE);
    }
}
