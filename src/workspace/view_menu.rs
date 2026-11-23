//! The View menu's submenus (b3181): where the tabs stand, the colour scheme, the style of the pane heads and the interface style. Each line of a submenu is a way of picking
//! what Customize View picks (`customize_view.rs`) and what the page of Settings picks, by the same doors: a line asks the shell to save the choice (`WorkspaceEvent::Setting`) or
//! keeps the scheme or the style as the picker does (`keep_scheme`, `keep_style`), so no way of choosing has a rule of its own.
//!
//! The menu is the application's and its ticks are fixed when it is built, so the window tells the app which way is in force (`note_view_ticks`, from each frame: whatever door
//! changed the choice, the file, Settings, the palette or one of these lines, is seen there) and the app builds the menus again when that is another way than it was.

use super::*;
use crate::app::{self, ViewTicks};
use crate::config::TabsPlace;
use crate::config_edit::Pick;
use crate::theme::schemes;

impl Workspace {
    /// A line of the submenu `Tabs`: the tabs go to that place, written as the row `Tab position` of Settings writes it.
    pub(super) fn on_place_tabs(&mut self, action: &PlaceTabs, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(WorkspaceEvent::Setting(Pick::TabsPlace(action.0)));
    }

    /// A line of the submenu `Pane Style`.
    pub(super) fn on_style_panes(&mut self, action: &StylePanes, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(WorkspaceEvent::Setting(Pick::PaneStyle(action.0)));
    }

    /// A line of the submenu `Interface Style`: worn at once and kept, as the line of Customize View does it.
    pub(super) fn on_style_interface(&mut self, action: &StyleInterface, window: &mut Window, cx: &mut Context<Self>) {
        self.keep_style(action.0, window, cx);
    }

    /// A line of the submenu `Color Scheme`. A scheme that the picker no longer lists was taken away after the menu was built, and its line does nothing.
    pub(super) fn on_pick_scheme(&mut self, action: &PickScheme, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(scheme) = schemes::find(&action.0) {
            self.keep_scheme(scheme.id, window, cx);
        }
    }

    /// The ways that are in force now, as the submenus tick them.
    pub(super) fn view_ticks(&self) -> ViewTicks {
        ViewTicks { place: TabsPlace::of(&self.config), scheme: self.kept_scheme(), pane_style: self.config.pane_style, interface_style: self.look.style() }
    }

    /// What this frame found of the choices: the menu is told when they are others than the last frame's, after the frame (`defer`), as the full screen line is
    /// (`note_full_screen`). With two windows in two states the menu shows the one that changed last.
    pub(super) fn note_view_ticks(&self, cx: &mut Context<Self>) {
        let now = self.view_ticks();
        if self.view_ticked.replace(Some(now)) != Some(now) {
            cx.defer(move |cx| app::show_view_ticks(now, cx));
        }
    }
}
