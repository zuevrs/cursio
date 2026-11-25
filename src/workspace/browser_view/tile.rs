//! When the globe at the left of a Browser pane's head is drawn while nobody has the pointer on the head. The tile is the pane's tab icon: beside the address it says which tab this is, and it
//! is what the pane is picked up by. It is drawn at rest only where the window names its tabs, in the list or in the strip along the top. With the list put away or hiding itself it waits for the
//! pointer on the head as the parts of a Thread's head do (`pane_view::with_head`: clear and not gone, so it is still where the pane is picked up by, and nothing in the head moves when it comes),
//! and it does so whether the pane has a strip of tabs of its own or not (his A1085b, «иконку таба не надо показывать когда скрыто все», and again with a picture of a pane with two tabs and the
//! list put away, A1092a: «при скрытом сайдбаре не показывало иконку таба браузера»).

use super::*;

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
