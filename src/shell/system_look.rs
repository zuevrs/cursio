//! The system's light and dark, and the windows that follow it (`build104` t1). `system_look.rs` (the crate's, not this one) watches
//! macOS and sends `summon::Command::SystemLook`; the script step `system` calls the same function with no macOS to ask.

use super::*;

impl Shell {
    /// The system turned light or dark, or the pair of looks in the file was edited: every window in `auto` with a look of its own for
    /// a side (`Workspace::follow_system`) puts on the look of the side the system is on, and what shows the look (the settings, the
    /// welcome, the import sheet, the rail) is told as it is when the file changes the look. A window that is not in `auto`, or has a
    /// look picked by hand, stays as it is. Nothing is written.
    pub(crate) fn system_look_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let system = crate::workspace::theme_pair::system_appearance(cx);
        let mut moved = false;
        for machine in &self.list {
            if let Slot::Ready { workspace, .. } = &machine.slot {
                moved |= workspace.update(cx, |workspace, cx| workspace.follow_system(system, window, cx));
            }
        }
        if !moved {
            return;
        }
        if let Some(settings) = &self.settings {
            let (theme, choice) = {
                let workspace = self.local().read(cx);
                (workspace.theme, workspace.theme_choice())
            };
            let config = self.config.clone();
            settings.update(cx, |settings, cx| {
                settings.set_theme(theme, cx);
                settings.show(&config, choice, cx);
            });
        }
        let theme = self.local().read(cx).theme;
        if let Some(welcome) = &self.welcome {
            welcome.update(cx, |welcome, cx| welcome.set_theme(theme, cx));
        }
        if let Some(import) = &self.import {
            import.update(cx, |import, cx| import.set_theme(theme, cx));
        }
        self.refresh_rail(window, cx);
        cx.notify();
    }
}
