//! The rows of the Terminal page that are about the panes of a tab (`build107_rex_p1a_panes_focus_and_fade`): how they share the room (t1). The page and its
//! search read the same words, as the cursor's and the scrolling's rows do (`terminal_page.rs`).

use super::*;

/// What the row of autobalance says under its title, and the words a search for it goes by.
pub(super) const AUTOBALANCE: (&str, &str) = (
    "Evens out a tab's panes whenever one opens or closes",
    "autobalance auto balance equalize even same size equal split pane panes resize open close new automatic share width height divider drag",
);

impl SettingsView {
    /// The part of the Terminal page that is about the panes of a tab.
    pub(super) fn pane_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let autobalance = self.switch("autobalance-panes", self.config.autobalance_panes, Pick::AutobalancePanes, cx);
        vec![Item::Heading("Panes"), self.row("Keep panes even", AUTOBALANCE.0, AUTOBALANCE.1, autobalance)]
    }

    /// What the rows of the panes say, for tests and scripts: what is chosen.
    pub(super) fn describe_panes(&self) -> String {
        format!("  panes: autobalance {}\n", if self.config.autobalance_panes { "on" } else { "off" })
    }
}
