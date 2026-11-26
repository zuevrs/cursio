//! A tab torn out into a window of its own (`tabs::tear`, Rex Beta's way): carried far from its row and let go where no place takes it, the tab of an agent becomes a window of that agent under
//! the pointer. It is the window that "Move to window" makes (`agent_window.rs`), asked for by a drop and not by a line of a menu, so what happens to the agent, its tab and the way back is that: the
//! agent is the same program in the new window, and closing the new window gives it back as a tab. What this adds is the place of the new window and the picture that is carried: while the tab
//! would be torn out where the pointer is, `tabs::TabGhost` and `tab_hook::HookGhost` draw the window it will be in the place of the chip.
//!
//! Where a tab is taken is the places that already take one: the strip, the list, the plus and the free end of the bar, and the room of the panes while it offers to take a tab in (`tab_merge.rs`).
//! A tab is torn out only where none of them is under the pointer, so that no drop that did something is changed: over the panes that is the tab in front, which they do not offer to, and
//! the rim, the docks and the outside of the window for any tab. The window can draw nothing where the pointer is outside it, so the picture is seen only inside, and a tab let go outside is torn out
//! as it would have been just inside.
//!
//! Only the tab of one agent is torn. The tab of a plain shell has no program to hand over, and a tab with several panes would leave some of them behind or take them all, which is a design of
//! its own; each is let go as it always was.

use super::*;
use crate::tabs::band::Reach;
use crate::tabs::tear;
use gpui_kit::{Bounds, MouseUpEvent, Pixels, Point};

impl Workspace {
    /// Whether the tab `id` can be torn out into a window of its own: it holds one pane, and that is an agent that this window can take out (`can_move_to_window`).
    pub(super) fn can_tear(&self, id: u64, cx: &gpui_kit::App) -> bool {
        self.tabs.iter().find(|tab| tab.id == id).is_some_and(|tab| matches!(tab.root.leaves()[..], [pane] if self.can_move_to_window(pane, cx)))
    }

    /// The box of the row that the tab `id` is being carried from, in the window's points: the strip's, taken on to the window's edge (the free end of the bar takes a tab to the end of the row),
    /// where the strip has the carry, and the list's where the list has it. None where neither has: no row says how far the pointer is, and a tab is not torn.
    fn row_of_carry(&self, id: u64, window_width: f32) -> Option<Reach> {
        if self.tab_gap.as_ref().is_some_and(|gap| gap.carried == id && !gap.closing) {
            self.strip_moves.reach(&self.tab_scroll).map(|reach| tear::row_of_strip(reach, window_width))
        } else if self.sidebar.carry.as_ref().is_some_and(|carry| carry.tab == id) {
            let view = self.sidebar.scroll.bounds();
            Reach::of_row(f32::from(view.origin.x), f32::from(view.origin.y), f32::from(view.size.width), f32::from(view.size.height))
        } else {
            None
        }
    }

    /// Whether the room of the panes takes the tab `id` at `pointer`: it offers to while the tab is not the one in front (`render_tab_offer`), over the whole room that the panes have.
    fn offer_takes(&self, id: u64, pointer: (f32, f32)) -> bool {
        let Some(from) = self.tabs.iter().position(|tab| tab.id == id) else {
            return false;
        };
        let room = self.pane_room.get();
        let (x, y) = (crate::scale::design(pointer.0), crate::scale::design(pointer.1));
        self.can_merge_into_front(from) && x >= room.x && x < room.right() && y >= room.y && y < room.bottom()
    }

    /// Whether the tab `id`, carried by a pointer at `pointer` (the window's points), would be torn out into a window if it were let go: it can be, the pointer is far from the row it was taken from
    /// (`tear::torn`) and none of the places that take a tab is under it. The one question that the picture that is carried and the drop both ask.
    pub(super) fn would_tear(&self, id: u64, pointer: (f32, f32), window_width: f32, cx: &gpui_kit::App) -> bool {
        tear::torn(self.row_of_carry(id, window_width), pointer) && !self.offer_takes(id, pointer) && self.can_tear(id, cx)
    }

    /// The pointer moved while the tab `id` is carried: whether it would be torn out where it is is told to the picture that follows the pointer (`tear_flag`), which draws the window it would become.
    pub(super) fn tear_aim(&mut self, id: u64, at: Point<Pixels>, window: &Window, cx: &mut Context<Self>) {
        let would = self.would_tear(id, (f32::from(at.x), f32::from(at.y)), f32::from(window.viewport_size().width), cx);
        self.tear_flag.set(would);
    }

    /// The tab `id` was let go with the pointer at `at`, in the window's points. Where it would be torn out the agent goes out into a window of its own, centred on the pointer with its bar under it
    /// and kept on the screen. Whether it did.
    pub(super) fn tear_off(&mut self, id: u64, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let pointer = (f32::from(at.x), f32::from(at.y));
        if !self.would_tear(id, pointer, f32::from(window.viewport_size().width), cx) {
            return false;
        }
        let Some(pane) = self.tabs.iter().find(|tab| tab.id == id).map(|tab| tab.focused) else {
            return false;
        };
        let here = window.window_bounds().get_bounds();
        let size = (f32::from(here.size.width), f32::from(here.size.height));
        let corner = tear::corner((f32::from(here.origin.x), f32::from(here.origin.y)), pointer, size);
        let screen = window.display(cx).map(|display| display.bounds());
        let corner = screen.map_or(corner, |screen| {
            tear::on_screen(corner, size, (f32::from(screen.left()), f32::from(screen.top()), f32::from(screen.right()), f32::from(screen.bottom())))
        });
        self.move_pane_to_window_at(pane, Some(gpui_kit::point(gpui_kit::px(corner.0), gpui_kit::px(corner.1))), window, cx)
    }

    /// A tab was let go over the window at a place that no row, bar or pane takes it at (the root hears it last): it is torn out where it would be.
    pub(super) fn tear_drop(&mut self, carried: &DraggedTab, window: &mut Window, cx: &mut Context<Self>) {
        let at = window.mouse_position();
        self.tear_off(carried.id, at, window, cx);
    }

    /// A tab was let go with the pointer outside the window, where no place of it can take the tab: it is torn out as it would have been just inside. A release inside the window is for the places
    /// that take it (`tear_drop`), including one that an overlay covers.
    pub(super) fn tear_release(&mut self, event: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !cx.has_active_drag() || Bounds::new(Point::default(), window.viewport_size()).contains(&event.position) {
            return;
        }
        if let Some(id) = self.carried_tab() {
            self.tear_off(id, event.position, window, cx);
        }
    }
}
