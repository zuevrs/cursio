//! What Windows says of transparency, followed while the window is open (`build213`). Transparency effects turned off in Settings, Battery saver and high contrast each take the
//! see-through from a window (`access::windows_says`): the window is solid then, and it is as it was when the switch is turned back, with no restart. A Mac tells no one when its
//! switch is turned, so it reads its own once at the start; Windows is looked at every second, which is three reads that cost a few microseconds each.

use super::*;
use crate::access::{self, Display};

/// How often the switches are looked at: the longest a person waits for the window to follow one. The window's log says it is every second, and this keeps that true.
const LOOK_EVERY: Duration = Duration::from_millis(1000);
const _: () = assert!(LOOK_EVERY.as_millis() == 1000);

impl Shell {
    /// Begins to look at what the system says, for as long as the window lives. Only Windows has switches that change while a window is open, and a test does not look: a test says
    /// what the system says (`display_told`).
    pub(super) fn watch_display(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !cfg!(windows) || cfg!(test) {
            return;
        }
        crate::window_log::note("display: the switches of Windows that take the see-through from a window are looked at every second");
        self.display_watch = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK_EVERY).await;
                if this.update_in(cx, |this, window, cx| this.display_looked_at(window, cx)).is_err() {
                    break;
                }
            }
        }));
    }

    fn display_looked_at(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.display_told(access::read(), window, cx);
    }

    /// The system says this of transparency and contrast. When it is not what the window goes by, every window is dressed again at once (the Glass or the Mica of the look, or the
    /// solid ground of Classic, and the material behind the window), and what shows the look (the settings, which say why Glass is not worn, the welcome, the import sheet and the
    /// rail) is told as it is when the look changes. Nothing is written. True when the window was dressed again.
    pub(crate) fn display_told(&mut self, said: Display, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !access::tell(said) {
            return false;
        }
        crate::window_log::note(&format!("display: the system says reduce transparency {}, increase contrast {}; the window is dressed again", said.reduce_transparency, said.increase_contrast));
        for machine in &self.list {
            if let Slot::Ready { workspace, .. } = &machine.slot {
                workspace.update(cx, |workspace, cx| {
                    workspace.dress_again(window, cx);
                    workspace.dress_agent_windows_again(cx);
                });
            }
        }
        // The settings window is beside the first one and wears the look that is kept while the first only tries colours on; the sheet of Customize is over it and wears what it wears.
        let (theme, beside) = {
            let workspace = self.local().read(cx);
            (workspace.theme, workspace.theme_for_the_settings_window())
        };
        self.in_settings_window(cx, |settings, _, cx| settings.set_theme(beside, cx));
        if let Some(sheet) = &self.customize {
            sheet.update(cx, |sheet, cx| sheet.set_theme(theme, cx));
        }
        // The sheets over the first window wear the look that it keeps while the picker only tries one on it (`theme_for_the_sheets`).
        let sheets = self.theme_for_the_sheets(cx);
        if let Some(welcome) = &self.welcome {
            welcome.update(cx, |welcome, cx| welcome.set_theme(sheets, cx));
        }
        if let Some(import) = &self.import {
            import.update(cx, |import, cx| import.set_theme(sheets, cx));
        }
        self.refresh_rail(window, cx);
        cx.notify();
        true
    }
}
