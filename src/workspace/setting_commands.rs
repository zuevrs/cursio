//! The switches of the Terminal and Notifications pages as palette commands (`build106`, t3): `Enable bell`, `Disable visual bell`, found by
//! typing `set bell` or by their own words as any command.
//!
//! The rows are made from the table of the switches (`settings_ui::switches`), by the state each is in now, so a switch that a page gains
//! is a command with no edit here. A row goes to the state it says (it sets and never flips), the pick is the one the page's own switch
//! makes, and the window writes it to the file as it does for the page (`WorkspaceEvent::Setting`): a Settings window that is open
//! shows the new state at once, because it is told what the file now says.

use super::*;
use crate::palette::Entry;
use crate::settings_ui::{Page, rows, switches};

impl Workspace {
    /// A row for each switch, by the state it is in. A switch that hangs under another that is off says so under its title.
    pub(super) fn setting_rows(&self) -> Vec<Entry> {
        switches::facts(&self.config)
            .iter()
            .map(|fact| Entry::setting(&fact.id, &fact.title, fact.to, &fact.words, fact.page, fact.blocked))
            .collect()
    }

    /// A line for each row of the settings pages that no switch and no command of its own is the door to (`settings_ui::rows`, b3180): found by the name of the row, never listed at rest, and a pick
    /// takes Settings to the row. The pages are in the order of the table, which `set ` keeps. A row that the page leaves out for this window's tabs has no door (`rows::listed_for`).
    pub(super) fn setting_doors(&self) -> Vec<Entry> {
        rows::listed_for(&self.config).into_iter().map(|door| Entry::setting_row(door.page, door.page_title(), door.title, door.group)).collect()
    }

    /// What a door does: Settings open at the page of the row, the row lit, and the group of advanced settings that holds it open (`Shell`, `SettingsView::show_setting_row`).
    pub(super) fn run_setting_row(&mut self, page: Page, title: &'static str, group: Option<&'static str>, cx: &mut Context<Self>) {
        cx.emit(WorkspaceEvent::SettingRow { page, title, group });
    }

    /// What a row of a switch does: it sets the switch to the state the row said. Where the switch hangs under another that is off, nothing
    /// is written, and the window says why in its own line. A row that a second window listed before the first one changed the switch sets
    /// it to what it is already, which writes the same word again.
    pub(super) fn run_setting(&mut self, id: &str, to: bool, cx: &mut Context<Self>) {
        if let Some(why) = switches::blocked(id, &self.config) {
            self.notice(tr_f!("{why}: nothing was changed", why = why), false, cx);
            return;
        }
        if let Some(pick) = switches::pick_for(id, to) {
            cx.emit(WorkspaceEvent::Setting(pick));
        }
    }
}
