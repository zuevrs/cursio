//! Focus follows the mouse (`focus_follows_mouse`, item t4 of `build107_rex_p1a_panes_focus_and_fade`): with the setting on, a pointer that moves over
//! a pane gives that pane the keyboard, without a click. It is off by default, and then nothing here runs: no pane listens to the pointer.
//!
//! It is careful, because a pointer is a thing that goes everywhere. It takes the keyboard only from another PANE: a keyboard that is in a card's field, in a
//! sheet, in a menu, in the palette or in the name of a tab is where a person typed or chose to be, and the pointer passing over a pane on its way to
//! somewhere else leaves it alone. Nothing moves while something is open (a menu, a sheet, the palette, a pane or a divider that is held), while the window is
//! not the one in front, or from a pane that asks the person for something. It never goes to a pane that is not drawn, and a pane that moved under a pointer
//! that did not (a split, a close) is not "the pointer coming to it": only a move of the pointer itself counts.

use super::*;
use super::panes::pane_hud_popover;

/// What the window knows when the pointer moves over a pane.
#[derive(Clone, Copy, Debug)]
pub(super) struct Moved {
    /// The setting `focus_follows_mouse`.
    pub(super) on: bool,
    /// The window is the one in front.
    pub(super) in_front: bool,
    /// The pointer is at a place other than the one of the last move that was looked at.
    pub(super) really_moved: bool,
    /// The pane the pointer is over.
    pub(super) over: PaneId,
    /// The pane that the keyboard is in, or none when it is not in a pane (a card's field, a sheet, a menu, the palette, the name of a tab).
    pub(super) keyboard_in: Option<PaneId>,
    /// Something is open that the pointer is meant for: a menu, a sheet, the palette, a pane or a divider that is held.
    pub(super) busy: bool,
    /// The pane that has the keyboard shows a card that asks the person for something.
    pub(super) asking: bool,
    /// The pane the pointer is over is one that can have the keyboard: a Terminal or a Thread of the tab in front, that is drawn.
    pub(super) takes_it: bool,
}

/// Whether the pane that the pointer is over is to be given the keyboard.
pub(super) fn follows(moved: Moved) -> bool {
    moved.on
        && moved.in_front
        && moved.really_moved
        && !moved.busy
        && !moved.asking
        && moved.takes_it
        && moved.keyboard_in.is_some_and(|inside| inside != moved.over)
}

/// What the window remembers between two moves of the pointer: where it was at the last one.
#[derive(Default)]
pub(super) struct Pointer {
    last: Option<(f32, f32)>,
}

impl Pointer {
    /// Whether the pointer is at another place than at the last move that was told here; it is told this one.
    pub(super) fn moved_to(&mut self, x: f32, y: f32) -> bool {
        let moved = self.last != Some((x, y));
        self.last = Some((x, y));
        moved
    }
}

impl Workspace {
    /// Whether something is open that the pointer is for, so that it must not carry the keyboard away from it: what Esc puts away (`over_the_window`: the
    /// palette, a form, a menu, the overview, a rename), and what only a pointer is doing (the design gallery, a pane or a divider that is held, the browser's
    /// window, a card of the pane's head).
    fn hover_is_busy(&self) -> bool {
        self.over_the_window() || self.gallery || self.carrying.is_some() || self.drag.is_some() || self.browser.window_open || pane_hud_popover().is_some()
    }

    /// The pane that has the keyboard asks the person for something, or has a sheet of settings open over it.
    fn keyboard_pane_asks(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        let Some(pane) = self.panes.get(&id) else {
            return false;
        };
        pane.omp_sheet.is_some() || pane.agent_sheet.is_some() || self.pane_asks_the_person(id, cx)
    }

    /// The pointer moved over pane `over`, which is at `at` in the window: gives it the keyboard when `focus_follows_mouse` says so.
    pub(super) fn pointer_over_pane(&mut self, over: PaneId, at: (f32, f32), window: &mut Window, cx: &mut Context<Self>) {
        if !self.config.focus_follows_mouse {
            return;
        }
        let really_moved = self.pointer.moved_to(at.0, at.1);
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        let keyboard_in = self.float.panes(tab).into_iter().find(|id| self.panes.get(id).is_some_and(|pane| pane.focus_handle(cx).is_focused(window)));
        let moved = Moved {
            on: true,
            in_front: notify::window_active(window),
            really_moved,
            over,
            keyboard_in,
            busy: self.hover_is_busy(),
            asking: keyboard_in.is_some_and(|id| self.keyboard_pane_asks(id, cx)),
            takes_it: self.panes.contains_key(&over) && self.layout.rect_of(over).is_some() && self.float.holds(tab, over),
        };
        if follows(moved) {
            self.focus_pane(over, window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_good() -> Moved {
        Moved { on: true, in_front: true, really_moved: true, over: 2, keyboard_in: Some(1), busy: false, asking: false, takes_it: true }
    }

    #[test]
    fn a_pointer_that_moves_over_another_pane_gives_it_the_keyboard() {
        assert!(follows(all_good()));
    }

    #[test]
    fn each_thing_that_is_wrong_keeps_the_keyboard_where_it_is() {
        for (what, moved) in [
            ("the setting is off", Moved { on: false, ..all_good() }),
            ("the window is not in front", Moved { in_front: false, ..all_good() }),
            ("the pointer did not move", Moved { really_moved: false, ..all_good() }),
            ("something is open", Moved { busy: true, ..all_good() }),
            ("the pane with the keyboard asks", Moved { asking: true, ..all_good() }),
            ("the pane cannot have it", Moved { takes_it: false, ..all_good() }),
            ("the keyboard is not in a pane", Moved { keyboard_in: None, ..all_good() }),
            ("the pane has it already", Moved { keyboard_in: Some(2), ..all_good() }),
        ] {
            assert!(!follows(moved), "{what}");
        }
    }

    #[test]
    fn a_place_that_is_told_twice_is_one_move() {
        let mut pointer = Pointer::default();
        assert!(pointer.moved_to(10.0, 20.0), "the first place is a move");
        assert!(!pointer.moved_to(10.0, 20.0), "the same place again is not");
        assert!(pointer.moved_to(10.5, 20.0));
        assert!(pointer.moved_to(10.0, 20.0), "and back is a move");
    }
}
