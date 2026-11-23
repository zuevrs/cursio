//! The panel of files and changes that fills the window (b3556): Cursor's `enterEditorPanelFullscreen` and `exitEditorPanelFullscreen`, which share Shift-Command-M in Rex Beta and in
//! Cursor. The panes are not laid out again: the panel is drawn over them and over the panel of the sessions, after the panes (as the card of a crossing is, `render_files_layers`),
//! so that no program in a pane is told another size and what the panes were is there when the panel is put back. A window in one row (its tab list put away) lends its first card to the
//! window's own buttons, and the panel does not lie over that card: there the key says so.

use super::tabs_side::Room;
use super::*;

/// The room that the panel takes when it fills the window: from the first card to the last, as high as the cards are. None where no panel is drawn.
pub(super) fn fill_room(room: &Room) -> Option<Rect> {
    let files = room.files?;
    let (mut left, mut top, mut right, mut bottom) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    for card in [Some(room.panes), room.sessions, Some(files)].into_iter().flatten() {
        left = left.min(card.x);
        top = top.min(card.y);
        right = right.max(card.x + card.w);
        bottom = bottom.max(card.y + card.h);
    }
    Some(Rect::new(left, top, right - left, bottom - top))
}

impl Workspace {
    /// Where the panel is drawn in this frame, when it fills the window: the room of all the cards (`fill_room`) while the person asked for it. What cannot be honoured ends it: a panel put
    /// away or with no room in a window this narrow, and a window in one row, so that it does not come back by itself when the room does.
    pub(super) fn files_fill_rect(&mut self, room: &Room, one_row: bool) -> Option<Rect> {
        if !self.files.open || one_row || room.files.is_none() {
            self.files.fills = false;
        }
        self.files.fills.then(|| fill_room(room)).flatten()
    }

    /// The panel as it is drawn while it fills the window: over everything that the panes' layer holds, with a backing that keeps a press and the pointer from the panes under it.
    pub(super) fn render_files_fill(&self, rect: Rect, window: &Window, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let backing = div().absolute().left(px(rect.x)).top(px(rect.y)).w(px(rect.w)).h(px(rect.h)).occlude();
        let layer = div().absolute().top_0().left_0().size_full().child(self.render_files(rect, window, cx));
        vec![backing.into_any_element(), layer.into_any_element()]
    }

    /// Whether the panel fills the window as the next frame will draw it: asked for, open, drawn at this width and not in a window in one row (`files_fill_rect` ends the ask at the frame
    /// that finds otherwise).
    fn fill_stands(&self, window: &Window) -> bool {
        self.files.fills && self.files.open && self.dock_drawn(files_panel::Side::Right, window) && !self.one_row(f32::from(crate::scale::viewport(window).width))
    }

    /// The keyboard is never in a pane that nobody sees: while the panel fills the window, what would give it to the pane (a palette that goes away, a tab that is opened, a file that is put
    /// away) leaves it with the panel, on the view that the panel shows. True when it did; false where the panel fills nothing now, or has no stop that holds the keyboard (the files of no
    /// folder, a plugin's page, which keeps its own).
    pub(super) fn keep_the_keyboard_in_the_fill(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.files.fills || self.files.fill_keeps {
            return false;
        }
        let view = self.files.card.view;
        let held = match view {
            card::View::Changes => true,
            card::View::Files => self.files.tree.is_some(),
            _ => false,
        };
        if !held || !self.fill_stands(window) {
            return false;
        }
        self.files.fill_keeps = true;
        match view {
            card::View::Changes => self.focus_changes_panel(window, cx),
            _ => self.focus_files_panel(window, cx),
        }
        self.files.fill_keeps = false;
        true
    }

    /// The key and the palette's row: the panel fills the window, or is put back where it fills it. With no panel open the key opens it first; a window with no room for it says so, as
    /// the key that opens it does. A window in one row says why it does not fill. The keyboard goes with the panel, for the panes are out of sight, and comes back to the pane when the
    /// panel is put back.
    pub(super) fn toggle_files_fill(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.fills && self.files.open {
            self.files.fills = false;
            self.focus_current(window, cx);
            self.touch(cx);
            cx.notify();
            return;
        }
        if self.files.open {
            self.say_if_no_room(files_panel::Side::Right, window, cx);
        } else {
            self.toggle_files(window, cx);
        }
        if !self.dock_drawn(files_panel::Side::Right, window) {
            return;
        }
        if self.one_row(f32::from(crate::scale::viewport(window).width)) {
            self.say_here(tr!("The files fill the window only while the tab list is on show: the window's own buttons stand on the first card").to_string(), true, cx);
            return;
        }
        self.files.fills = true;
        // The keyboard goes to the view that the panel shows (the files' tree or the changes' list), and not to the other one.
        self.keep_the_keyboard_in_the_fill(window, cx);
        self.touch(cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(panes: Rect, sessions: Option<Rect>, files: Option<Rect>) -> Room {
        Room { panes, sessions, files }
    }

    #[test]
    fn the_room_that_the_panel_fills_is_that_of_all_the_cards_at_either_edge() {
        let panes = Rect::new(210.0, 8.0, 500.0, 700.0);
        let sessions = Some(Rect::new(8.0, 8.0, 194.0, 700.0));
        let files_at_the_right = Some(Rect::new(718.0, 8.0, 300.0, 700.0));
        assert_eq!(fill_room(&room(panes, sessions, files_at_the_right)), Some(Rect::new(8.0, 8.0, 1010.0, 700.0)));
        assert_eq!(fill_room(&room(panes, None, files_at_the_right)), Some(Rect::new(210.0, 8.0, 808.0, 700.0)));
        // With the list at the right the panel stands at the left of the panes, after the sessions.
        let files_at_the_left = Some(Rect::new(210.0, 8.0, 300.0, 700.0));
        let panes_after = Rect::new(518.0, 8.0, 500.0, 700.0);
        assert_eq!(fill_room(&room(panes_after, sessions, files_at_the_left)), Some(Rect::new(8.0, 8.0, 1010.0, 700.0)));
    }

    #[test]
    fn a_panel_that_is_not_drawn_fills_nothing() {
        assert_eq!(fill_room(&room(Rect::new(8.0, 8.0, 500.0, 700.0), None, None)), None);
    }
}
