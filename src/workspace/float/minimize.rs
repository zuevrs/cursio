//! Putting a float away and bringing it back (`b681`: the minus in a float's head, `Minimize floating pane`, `Minimize all floating panes`, a
//! press on a chip of the strip, `strip.rs`; `b2272`: the all-press is a toggle, and the first row `Show all` of the menu of a chip brings every float back).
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
            self.say_here(tr!("Only a floating pane can be minimized").to_string(), true, cx);
        }
    }

    /// Every float of the tab in front that is drawn is put away, and the tab remembers which (`Floats::away_by_all`), so that `toggle_all_floats` brings
    /// back those and no float that was put away by hand. How many were put away.
    pub(in crate::workspace) fn minimize_all_floats(&mut self, window: &mut Window, cx: &mut Context<Self>) -> usize {
        let Some(tab) = self.tabs.get(self.active) else { return 0 };
        let tab_id = tab.id;
        let drawn: Vec<PaneId> = self.float.drawn(tab_id).map(|float| float.pane).collect();
        let put_away: Vec<PaneId> = drawn.into_iter().filter(|id| self.put_away(self.active, *id)).collect();
        if !put_away.is_empty() {
            self.float.remember_put_away(tab_id, &put_away);
            self.after_float(window, cx);
        }
        put_away.len()
    }

    /// `Minimize all floating panes`, which is a toggle (b2272; Rex's `pane.minimize_all_floating` «minimizes every floating window, or shows them all
    /// again», Tern's `stash-all` «or brings them all back»): while a float of the tab in front is drawn, every drawn float is put away; when none is
    /// drawn, the floats that the press put away come back, each to its box, and a float that was put away by hand stays where it is. The keyboard stays
    /// where it is (a press on a chip is the one that says which float is wanted). How many were put away or brought back.
    pub(in crate::workspace) fn toggle_all_floats(&mut self, window: &mut Window, cx: &mut Context<Self>) -> usize {
        let Some(tab_id) = self.tabs.get(self.active).map(|tab| tab.id) else { return 0 };
        if self.float.drawn(tab_id).next().is_some() {
            return self.minimize_all_floats(window, cx);
        }
        let back = self.float.put_away_by_all(tab_id);
        self.show_floats(self.active, back, window, cx)
    }

    /// `Show all`, the first row of the menu of a chip and of the `+N` chip: every float of the tab that holds the pane `id` that is put away comes back to
    /// its box, the ones that were put away by hand too. How many came back.
    pub(in crate::workspace) fn show_all_floats(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> usize {
        let Some(ix) = self.tab_of_pane(id) else { return 0 };
        let away: Vec<PaneId> = self.float.minimized(self.tabs[ix].id).map(|float| float.pane).collect();
        self.show_floats(ix, away, window, cx)
    }

    /// The floats `panes` of the tab at `ix` that are put away come back to the boxes they had. How many did.
    fn show_floats(&mut self, ix: usize, panes: Vec<PaneId>, window: &mut Window, cx: &mut Context<Self>) -> usize {
        let Some(tab_id) = self.tabs.get(ix).map(|tab| tab.id) else { return 0 };
        let mut shown = 0;
        for pane in panes {
            if let Some(float) = self.float.get_mut(tab_id, pane).filter(|float| float.minimized) {
                float.minimized = false;
                shown += 1;
            }
            self.float.came_back(tab_id, pane);
        }
        if shown > 0 {
            self.after_float(window, cx);
        }
        shown
    }

    /// The float `id` comes back out of the strip to the box it had and has the keyboard. Whether it was minimized.
    pub(in crate::workspace) fn restore_float(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(ix) = self.tab_of_pane(id) else { return false };
        let tab_id = self.tabs[ix].id;
        let Some(float) = self.float.get_mut(tab_id, id).filter(|float| float.minimized) else { return false };
        float.minimized = false;
        self.float.came_back(tab_id, id);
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
        self.float.came_back(tab, focused);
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
