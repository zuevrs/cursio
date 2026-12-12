//! What the two resets of the Diagnostics page do in the shell (his b6168). `Reset window sizes` puts the panels of every window back to the widths they begin with (`Workspace::reset_panel_sizes`), the first
//! window to the size it opens at (the `[window]` of the config) and the settings window, where it is open, to the size it opens at. A window keeps its place, and one that fills the screen has no size of a
//! hand's to take back. The saved frame of a window is not cleared: it is written again from the window at every frame (`note_window`, and the settings window's own at each move), so the one thing that
//! works is to make the window that size now, and the frame that is kept then says so. `Forget saved answers` takes back the yes that the first window kept (`Workspace::forget_saved_answers`).

use super::*;
use crate::settings_ui;
use gpui_kit::size;

impl Shell {
    /// `Reset window sizes`, answered yes on the Diagnostics page. `window` is the first window.
    pub(super) fn reset_window_sizes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let workspaces: Vec<Entity<Workspace>> = self
            .list
            .iter()
            .filter_map(|machine| match &machine.slot {
                Slot::Ready { workspace, .. } => Some(workspace.clone()),
                _ => None,
            })
            .collect();
        for workspace in workspaces {
            workspace.update(cx, |workspace, cx| workspace.reset_panel_sizes(cx));
        }
        if !window.is_fullscreen() && !window.is_maximized() {
            window.resize(size(px(self.config.window.width), px(self.config.window.height)));
        }
        // The settings window is the one that the press was made in, so it is resized from inside its own turn.
        self.in_settings_window(cx, |_, own, cx| {
            let now = own.bounds();
            let room = own.display(cx).map(|display| display.visible_bounds());
            let (wide, high) = room.map_or((f32::from(now.size.width), f32::from(now.size.height)), |room| (f32::from(room.size.width), f32::from(room.size.height)));
            let (across, down) = settings_ui::opening_size(wide, high);
            own.resize(size(px(across), px(down)));
        });
        cx.notify();
    }

    /// `Forget saved answers`, answered yes on the Diagnostics page.
    pub(super) fn forget_saved_answers(&mut self, cx: &mut Context<Self>) {
        self.local().update(cx, |workspace, cx| workspace.forget_saved_answers(cx));
    }
}
