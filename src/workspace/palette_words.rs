//! Two lines of the palette that Rex Beta has and that this window says in its own words (his b4163): `Refresh sessions` reads the sessions that are over again now, and `Copy diagnostics report` puts the report that
//! the page Diagnostics copies for an issue on the clipboard. (`Focus filter` is the foot's own door, `foot_filter.rs`; `Set update channel...` and `Set update automation...` are lists of values,
//! `setting_lists.rs`.) None of the five has a key of its own, and none shows a word of anything a person said to an agent.

use super::*;
use crate::doctor::standing::{self, Look, PluginLine};

impl Workspace {
    /// Whether some sessions are shown that a new reading would change: the rows of the tab list while the switch `Past sessions` is on, or the card or panel that a door to the sessions opened. A window of
    /// another computer that has no way to it reads none.
    pub(super) fn refresh_sessions_offered(&self) -> bool {
        if self.machine.is_some() && self.far.is_none() {
            return false;
        }
        self.sessions_shown() || (self.vertical() && self.sidebar.past)
    }

    /// `Refresh sessions`: what was read of the earlier sessions is let go of and they are read again now, and not when they are due (the button of a trouble in reading them does the same). The rows and the
    /// card are drawn from what comes in.
    pub(super) fn refresh_sessions(&mut self, cx: &mut Context<Self>) {
        self.card_again(cx);
        cx.emit(WorkspaceEvent::Tell(tr!("Reading the sessions again").to_string()));
    }

    /// `Copy diagnostics report`: the computer is looked at out of the window's way (it asks the session server, which may take its time) and the report of the page Diagnostics goes on the clipboard when the look is in.
    /// A test is not given a look (it would ask the real session server): it says what the look found (`debug_info_found`).
    pub(super) fn copy_debug_info(&mut self, cx: &mut Context<Self>) {
        if cfg!(test) {
            return;
        }
        let plugins: Vec<PluginLine> = self.plugins().iter().map(PluginLine::of).collect();
        let hosted = self.plugins_known();
        cx.spawn(async move |this, cx| {
            let look = cx.background_executor().spawn(async move { Look::read() }).await;
            let _ = this.update(cx, |this, cx| this.debug_info_found(&look, &plugins, hosted, cx));
        })
        .detach();
    }

    /// The look is in: the report goes on the clipboard, as `Copy report` puts it there (the home folder is written `~` in it, and a key or a token that a program said is taken out), and a line says so.
    pub(super) fn debug_info_found(&mut self, look: &Look, plugins: &[PluginLine], hosted: bool, cx: &mut Context<Self>) {
        let home = crate::os_paths::home_dir().to_string_lossy().into_owned();
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(standing::report_text(look, plugins, hosted, &home)));
        cx.emit(WorkspaceEvent::Tell(tr!("Copied the diagnostics report").to_string()));
    }
}
