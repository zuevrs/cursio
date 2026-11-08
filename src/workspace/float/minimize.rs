//! Putting a float away and bringing it back (`b681`: the minus in a float's head, `Minimize floating pane`, `Minimize all floating panes`, a
//! press on a chip of the strip, `strip.rs`).
//!
//! A minimized float is in `Floats` still, with its corner and its size, so that every place that asks a tab "which panes are yours" finds it
//! (the rail, the dots of a tab, counting, closing, saving) and its program goes on; only what is DRAWN leaves it: its frame, its place in the
//! layout of a narrow tab, its box in a miniature. Because its corner and size are kept, bringing it back puts it in the same box.
//!
//! The one rule that keeps this safe is the one a float that is closed or parked already keeps: the keyboard is never in a pane that is not
//! drawn (a focus handle that is outside the tree that is drawn takes the window's key context with it). Putting a float away gives the keyboard
//! to the pane it floats over, and every way that gives it to a pane by its number (`focus_current`, which the rail, a bell and a card of the
//! Board all end in) brings a float that is put away back first.

use super::*;

impl Workspace {
    /// The float `id` is put away: it is not drawn and a chip of the strip stands for it. The keyboard goes where closing it would give it. Whether
    /// the pane was a float that was drawn.
    pub(in crate::workspace) fn minimize_float(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(ix) = self.tab_of_pane(id) else { return false };
        if !self.put_away(ix, id) {
            return false;
        }
        self.after_float(window, cx);
        true
    }

    /// `Minimize floating pane`: the float that has the keyboard. A pane that is not a float is told so, in the words of the palette's own row.
    pub(in crate::workspace) fn minimize_focused_float(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        if !self.minimize_float(id, window, cx) {
            self.say_here("Only a floating pane can be minimized".to_string(), true, cx);
        }
    }

    /// `Minimize all floating panes`: every float of the tab in front that is drawn. How many were put away.
    pub(in crate::workspace) fn minimize_all_floats(&mut self, window: &mut Window, cx: &mut Context<Self>) -> usize {
        let Some(tab) = self.tabs.get(self.active) else { return 0 };
        let drawn: Vec<PaneId> = self.float.drawn(tab.id).map(|float| float.pane).collect();
        let put_away = drawn.into_iter().filter(|id| self.put_away(self.active, *id)).count();
        if put_away > 0 {
            self.after_float(window, cx);
        }
        put_away
    }

    /// The float `id` comes back out of the strip to the box it had and has the keyboard. Whether it was minimized.
    pub(in crate::workspace) fn restore_float(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(ix) = self.tab_of_pane(id) else { return false };
        let tab_id = self.tabs[ix].id;
        let Some(float) = self.float.get_mut(tab_id, id).filter(|float| float.minimized) else { return false };
        float.minimized = false;
        self.tabs[ix].focused = id;
        self.after_float(window, cx);
        true
    }

    /// The keyboard is in a float that is put away, and is asked for as it is (a bell, the rail, a card of the Board gave it by the pane's number):
    /// the float comes back before the keyboard goes to it. Only the tab in front has the keyboard.
    pub(in crate::workspace) fn show_the_focused_float(&mut self) {
        let Some((tab, focused)) = self.tabs.get(self.active).map(|tab| (tab.id, tab.focused)) else { return };
        if let Some(float) = self.float.get_mut(tab, focused) {
            float.minimized = false;
        }
    }

    /// What putting the float `id` of the tab at `ix` away changes, with no window: it is minimized, a resize that held it is let go, and the keyboard
    /// leaves it for the pane it floats over, or the zoomed pane when the tab is zoomed (that tab draws no other tile: `float_left` says the same of
    /// a float that is closed). False for a pane that is not a float, or is put away already.
    fn put_away(&mut self, ix: usize, id: PaneId) -> bool {
        let Some(tab) = self.tabs.get(ix) else { return false };
        let Some(float) = self.float.get(tab.id, id).copied().filter(|float| !float.minimized) else { return false };
        let owner = layout::keep_zoom(tab.zoomed, &tab.root).unwrap_or_else(|| self.float.owner(tab, &float));
        let tab_id = tab.id;
        if let Some(float) = self.float.get_mut(tab_id, id) {
            float.minimized = true;
        }
        if self.float.grab.is_some_and(|grab| grab.pane == id) {
            self.float.grab = None;
        }
        let tab = &mut self.tabs[ix];
        if tab.focused == id {
            tab.focused = owner;
        }
        true
    }
}
