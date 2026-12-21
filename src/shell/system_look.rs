//! The system's light and dark, and the windows that follow it (`build104` t1). `system_look.rs` (the crate's, not this one) watches
//! macOS and sends `summon::Command::SystemLook`; the script step `system` calls the same function with no macOS to ask.

use super::*;
use crate::theme::Appearance;

impl Shell {
    /// The system turned light or dark, or the pair of looks in the file was edited: the shell asks what the system is in now
    /// (`theme_pair::system_appearance`) and puts the windows on that side (`system_look_is`).
    pub(crate) fn system_look_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let system = crate::workspace::theme_pair::system_appearance(cx);
        self.system_look_is(system, window, cx);
    }

    /// The system is on the side `system`: every window in `auto` with a look of its own for a side (`Workspace::follow_system`) puts on
    /// the look of that side, and what shows the look (the settings, the welcome, the import sheet, the rail) is told as it is when the
    /// file changes the look. A window that is not in `auto`, or has a look picked by hand, stays as it is. Nothing is written. The side
    /// is a value that is given, not read here, so that a test says each of the two (a test platform is always light) and a window of
    /// Windows, which is told the side by the system, says the side it was told (`follow_the_system_look`).
    pub(crate) fn system_look_is(&mut self, system: Appearance, window: &mut Window, cx: &mut Context<Self>) {
        let mut moved = false;
        let editing = self.theme_editor.as_ref().map(|open| open.on.entity_id());
        for machine in &self.list {
            if let Slot::Ready { workspace, .. } = &machine.slot {
                // The sheet that edits a look is trying colours on this window: the side is not taken from under it, it is taken up when the sheet is put away.
                if editing == Some(workspace.entity_id()) {
                    if let Some(open) = &mut self.theme_editor {
                        open.flipped = Some(system);
                    }
                } else {
                    moved |= workspace.update(cx, |workspace, cx| workspace.follow_system(system, window, cx));
                }
                // The windows that hold an agent taken out of this one are windows of the app: they are no part of the list, and turn with the system as it does.
                moved |= workspace.update(cx, |workspace, cx| workspace.follow_system_in_agent_windows(system, cx));
            }
        }
        if !moved {
            return;
        }
        if self.settings_window.is_some() || self.customize.is_some() {
            // The sheet of Customize is over the first window and wears what that wears; the settings window is beside it and wears the look that is kept while the first window only tries colours on.
            let (theme, beside, choice) = {
                let workspace = self.local().read(cx);
                (workspace.theme, workspace.theme_for_the_settings_window(), workspace.theme_choice())
            };
            let config = self.config.clone();
            let tell = |settings: &mut SettingsView, theme: crate::theme::Theme, cx: &mut Context<SettingsView>| {
                settings.set_theme(theme, cx);
                settings.show(&config, choice, cx);
            };
            self.in_settings_window(cx, |settings, _, cx| tell(settings, beside, cx));
            if let Some(sheet) = self.customize.clone() {
                sheet.update(cx, |sheet, cx| tell(sheet, theme, cx));
            }
        }
        // The sheets over the first window wear the look that it keeps while the picker only tries one on it (`theme_for_the_sheets`).
        let theme = self.theme_for_the_sheets(cx);
        if let Some(welcome) = &self.welcome {
            welcome.update(cx, |welcome, cx| welcome.set_theme(theme, cx));
        }
        if let Some(import) = &self.import {
            import.update(cx, |import, cx| import.set_theme(theme, cx));
        }
        self.refresh_rail(window, cx);
        cx.notify();
    }

    /// A window of Windows is told by the system when it turns light or dark (the platform's `ImmersiveColorSet` message, which GPUI turns into
    /// a change of the window's appearance), and follows it at once, with no restart, as a Mac's does by the watcher of `system_look.rs`:
    /// the appearance of the window is the system's there, and `appearance_of` reads it as the side. The subscription lives as long as the shell.
    #[cfg(windows)]
    pub(crate) fn follow_the_system_look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self._subscriptions.push(cx.observe_window_appearance(window, |shell, window, cx| {
            let system = crate::workspace::theme_pair::appearance_of(window.appearance());
            shell.system_look_is(system, window, cx);
        }));
    }
}
