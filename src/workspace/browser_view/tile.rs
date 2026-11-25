//! When the globe at the left of a Browser pane's head is drawn while nobody has the pointer on the head. The tile is the pane's tab icon: beside the address it says which tab this is, and it
//! is what the pane is picked up by. It is drawn at rest where something else of the window says it too and the person can tell the tab by that: the pane's own strip of tabs (the tab chip
//! wears the same icon) or the window's own tabs, in the list or in the strip along the top. Where all of them are hidden (one tab in a pane, a window whose list is put away or hides itself,
//! the calm look) it says nothing there, and it waits for the pointer on the head as the parts of a Thread's head do (`pane_view::with_head`: clear and not gone, so it is still where the pane is
//! picked up by, and nothing in the head moves when it comes).

use super::*;

/// Whether the tile is drawn while the pointer is not on the head: the pane's strip of tabs is drawn, or the window names its tabs.
pub(super) fn tile_at_rest(strip_drawn: bool, window_names_tabs: bool) -> bool {
    strip_drawn || window_names_tabs
}

impl Workspace {
    /// Whether the window shows its tabs at all, apart from the pane's own strip: the list of the vertical tabs is on its screen, or the tabs are along the top (the setting, or a window too
    /// narrow for the list) and the strip is drawn (it does not hide, or it is up). Not while the list is put away by hand or hides itself until it is needed (what stands in the bar then is
    /// the front tab's name, not the tabs), and not in Zen mode, which puts the window's chrome away for good.
    pub(super) fn window_names_its_tabs(&self, window: &Window) -> bool {
        if self.zen_on() {
            return false;
        }
        let width = f32::from(crate::scale::viewport(window).width);
        if self.vertical() && self.list_room(width) > 0.0 {
            return !self.sidebar.away && !self.tabs_hide_on();
        }
        self.strip_shown()
    }
}
