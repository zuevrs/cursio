//! Zen mode: the window puts away what is not the work and keeps one view, the pane that has the keyboard, over all of the window.
//!
//! It is not a layout of its own. For as long as it is on it holds in force what the window can already do (a zoomed pane, the list of the tabs and the panels
//! beside the panes put away, the window drawn in one row), and each of those is put back as it was when Zen ends, so a window that leaves Zen is the window the
//! person had. While it is on:
//!
//! - the tab in front shows ONE pane, the one that has the keyboard (a float stands for the pane it floats over). The others go on running behind it, as they do
//!   under a zoom. The zoom is Zen's to hold and not the tab's: what the tab had zoomed is kept (`Zen::keep`) and is what the layout file saves, so a window that
//!   is closed in Zen opens as it was, unless the keyboard went to another pane while Zen held the view: asking for a pane lets the zoom on another one go outside
//!   Zen, and it does the same inside;
//! - the list and the strip of the tabs, the panels (Sessions, Files, Changes) and the drawers and ears that bring them over the panes from an edge are not there
//!   (`side_width`, `docks`, `strip_below`, `strip_hides` and the ears ask `zen_on`);
//! - on a Mac the bar is not drawn either: the window is in one row, so the head of the pane wears the corner for the window's buttons, and the corner keeps ONE
//!   button, the way out. A Windows window keeps its bar, which is its caption.
//!
//! The ways out are the command again, Escape twice in a row and the corner's button. The first Escape is the pane's own, as it always was (it closes a menu or
//! stops a turn), so it reaches it; the second, within `ESCAPE_TWICE`, leaves Zen and goes no further. A key between the two does not count, and neither does an
//! Escape that something over the window took (the palette, a sheet, a menu). A command that brings the chrome back (the panels, the list) ends Zen first, so that
//! what it does is seen and not done behind the window's back.

use super::*;

/// How long after an Escape a second one still goes with it: two Escapes this close leave Zen, and one alone does what it always did.
pub(super) const ESCAPE_TWICE: Duration = Duration::from_millis(500);

/// What a window keeps while it is in Zen mode.
#[derive(Default)]
pub(super) struct Zen {
    /// Each tab that Zen held to one pane, with the pane it had zoomed before (none for a tab that showed all its panes). They are put back when Zen ends, and the layout
    /// file saves them in place of what Zen holds.
    before: Vec<(u64, Option<PaneId>)>,
    /// When the last Escape was heard that no other key has come after: the first of the two that leave.
    escape: Option<Instant>,
    /// Zen that nothing leaves: the window of an agent that was taken out of another one has no list, no panel and no bar to go back to (`agent_window.rs`), so it has no key, no
    /// command and no corner button that ends it.
    locked: bool,
}

impl Zen {
    /// The Zen of a window that never leaves it.
    #[cfg(test)]
    pub(super) fn locked() -> Zen {
        Zen { locked: true, ..Zen::default() }
    }

    /// The zoom that tab `tab` had before Zen held it, kept the first time Zen holds the tab and never again, so that what Zen holds is not taken for what the tab had.
    pub(super) fn keep(&mut self, tab: u64, zoomed: Option<PaneId>) {
        if !self.before.iter().any(|(held, _)| *held == tab) {
            self.before.push((tab, zoomed));
        }
    }

    /// What tab `tab` had zoomed before Zen held it: none where Zen has not held the tab.
    pub(super) fn zoom_before(&self, tab: u64) -> Option<Option<PaneId>> {
        self.before.iter().find(|(held, _)| *held == tab).map(|(_, zoomed)| *zoomed)
    }

    /// An Escape was pressed at `now`: whether it is the second of two, which leaves Zen. The first is remembered, and the second takes it away, so that three presses
    /// are two and then a new first, not two and a third that counts again.
    pub(super) fn escape_at(&mut self, now: Instant) -> bool {
        match self.escape.take() {
            Some(first) if now.saturating_duration_since(first) <= ESCAPE_TWICE => true,
            _ => {
                self.escape = Some(now);
                false
            }
        }
    }

    /// Any other key was pressed: an Escape before it is no longer the first of two.
    pub(super) fn other_key(&mut self) {
        self.escape = None;
    }
}

/// Whether a command shows something that Zen puts away (a panel, the list of the tabs): it ends Zen first, so that what it does is seen.
pub(super) fn brings_chrome_back(command: Command) -> bool {
    matches!(
        command,
        Command::Files | Command::Sessions | Command::Changes | Command::ShowTabList | Command::HideTabList | Command::HideTabListUntilNeeded
    )
}

/// What the corner's one button says in Zen: it is the way out.
pub(super) const LEAVE_ZEN: &str = tr_const!("Leave Zen mode");

impl Workspace {
    /// Whether the window is in Zen mode now.
    pub(super) fn zen_on(&self) -> bool {
        self.zen.is_some()
    }

    /// Whether the window is in a Zen that nothing ends (`Zen::locked`).
    pub(super) fn zen_locked(&self) -> bool {
        self.zen.as_ref().is_some_and(|zen| zen.locked)
    }

    /// The zoom that a tab is saved with: what it had before Zen held it, where Zen does, and else its own.
    pub(super) fn zoom_to_save(&self, tab: &Tab) -> Option<PaneId> {
        match self.zen.as_ref().and_then(|zen| zen.zoom_before(tab.id)) {
            Some(before) => self.zoom_after_zen(tab, before),
            None => layout::keep_zoom(tab.zoomed, &tab.root),
        }
    }

    /// What a tab has zoomed when Zen lets go of it, from what it had before: the same, unless the keyboard went to another pane while Zen held the view. Asking for a
    /// pane lets the zoom on another one go (`focus_pane`; a float is over the zoomed pane already and lets nothing go), and a person who moved on in Zen has moved on.
    fn zoom_after_zen(&self, tab: &Tab, before: Option<PaneId>) -> Option<PaneId> {
        layout::keep_zoom(before, &tab.root).filter(|zoomed| *zoomed == tab.focused || self.float.get(tab.id, tab.focused).is_some())
    }

    /// The key of the command, or a press of its row in the palette: in when it is out, out when it is in.
    pub(super) fn toggle_zen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.zen.is_some() {
            self.leave_zen(window, cx);
        } else {
            self.enter_zen(window, cx);
        }
    }

    /// A window with no tab has no view to keep, and Zen is not begun there.
    fn enter_zen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_empty_window() {
            return;
        }
        self.zen = Some(Zen::default());
        self.zen_hold();
        // The keyboard is in the pane that is kept: a list or a panel that had it is not drawn any more.
        self.focus_current(window, cx);
        self.say_here(tr!("Zen mode: press Escape twice to leave").to_string(), false, cx);
        cx.notify();
    }

    /// What each tab had zoomed is put back and the chrome comes back with the next frame. The keyboard stays where it is.
    pub(super) fn leave_zen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.zen_locked() {
            return;
        }
        let Some(zen) = self.zen.take() else { return };
        let back: Vec<(u64, Option<PaneId>)> = zen
            .before
            .iter()
            .filter_map(|(id, before)| Some((*id, self.zoom_after_zen(self.tabs.iter().find(|tab| tab.id == *id)?, *before))))
            .collect();
        for (id, zoomed) in back {
            if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
                tab.zoomed = zoomed;
            }
        }
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }

    /// Looked at in each frame before anything is laid out: the tab in front shows one pane, the one that has the keyboard, or the pane that a float is over where the
    /// keyboard is in a float. A tab of one pane has nothing to hold.
    pub(super) fn zen_hold(&mut self) {
        let Some(zen) = self.zen.as_mut() else { return };
        let Some(tab) = self.tabs.get_mut(self.active) else { return };
        zen.keep(tab.id, tab.zoomed);
        let focused = tab.focused;
        let view = self.float.get(tab.id, focused).map_or(focused, |float| self.float.owner(tab, float));
        tab.zoomed = tab.root.zoomable(view).then_some(view);
    }

    /// A key went down in the window, before anything under it has seen it: the second of two Escapes leaves Zen. The first goes on to the pane, as it always did.
    pub(super) fn zen_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.zen.is_none() || self.zen_locked() || event.is_held {
            return;
        }
        let keys = &event.keystroke;
        let held = keys.modifiers;
        let plain = keys.key == "escape" && !(held.control || held.alt || held.platform || held.shift || held.function);
        let counts = plain && !self.covers_the_window();
        let now = widgets::now();
        let leaves = match self.zen.as_mut() {
            Some(zen) if counts => zen.escape_at(now),
            Some(zen) => {
                zen.other_key();
                false
            }
            None => false,
        };
        if leaves {
            self.leave_zen(window, cx);
            cx.stop_propagation();
        }
    }

    /// What a script reads of the window: a line only while Zen is on.
    pub(super) fn describe_zen(&self) -> String {
        if self.zen.is_some() { "zen: on\n".to_string() } else { String::new() }
    }
}
