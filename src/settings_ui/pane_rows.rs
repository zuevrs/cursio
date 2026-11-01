//! The rows of the Terminal page that are about the panes of a tab (`build107_rex_p1a_panes_focus_and_fade`): how they share the room (t1) and how the ones that
//! are not in front look (t2). The page and its search read the same words, as the cursor's and the scrolling's rows do (`terminal_page.rs`).

use super::*;
use crate::config::{FADE_STEPS, FadeInactive, fade_step};

/// What the row of autobalance says under its title, and the words a search for it goes by.
pub(super) const AUTOBALANCE: (&str, &str) = (
    "Evens out a tab's panes whenever one opens or closes",
    "autobalance auto balance equalize even same size equal split pane panes resize open close new automatic share width height divider drag",
);

/// The row of the fade of the panes that do not have the keyboard.
pub(super) const FADE: (&str, &str) = (
    "Draws the panes that do not have the keyboard less clear: Surface is the frame and head, Content is what is in the pane",
    "fade inactive panes dim dimmed dull surface content both frame head background text screen terminal thread unfocused focus front back less clear",
);

/// The row of how much the fade takes away.
pub(super) const FADE_AMOUNT: (&str, &str) = (
    "How much of a faded pane is taken away; it does nothing while no pane is set to fade",
    "fade amount strength light medium strong opacity dim how much",
);

/// The row of the fade of every pane while the window is not in front.
pub(super) const FADE_WINDOW: (&str, &str) = (
    "Draws every pane less clear while another window or app is in front",
    "fade window inactive background unfocused behind other app away all panes dim",
);

impl SettingsView {
    /// The part of the Terminal page that is about the panes of a tab.
    pub(super) fn pane_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let autobalance = self.switch("autobalance-panes", self.config.autobalance_panes, Pick::AutobalancePanes, cx);
        let fade = self.segments(
            "fade-inactive",
            &[("None", FadeInactive::None), ("Surface", FadeInactive::Surface), ("Content", FadeInactive::Content), ("Both", FadeInactive::Both)],
            self.config.fade_inactive,
            Pick::FadeInactive,
            cx,
        );
        // The amount does nothing while no pane is set to fade, and its choice has the look of what cannot be used then. It still works, so that the amount
        // can be chosen first and the fade after it.
        let amount = self.segments("fade-amount", &FADE_STEPS, fade_step(self.config.fade_amount), Pick::FadeAmount, cx);
        let amount = if self.fade_matters_for_panes() { amount } else { amount.opacity(controls::DISABLED) };
        let window = self.switch("fade-window-inactive", self.config.fade_window_inactive, Pick::FadeWindowInactive, cx);
        vec![
            Item::Heading("Panes"),
            self.row("Keep panes even", AUTOBALANCE.0, AUTOBALANCE.1, autobalance),
            self.row("Fade panes that are not in front", FADE.0, FADE.1, fade),
            self.row("Amount of the fade", FADE_AMOUNT.0, FADE_AMOUNT.1, amount),
            self.row("Fade panes when the window is in the back", FADE_WINDOW.0, FADE_WINDOW.1, window),
        ]
    }

    /// Whether the amount can show: it is the fade's, and nothing fades while the panes are set to `none` and the window's fade is off.
    fn fade_matters_for_panes(&self) -> bool {
        self.config.fade_inactive != FadeInactive::None || self.config.fade_window_inactive
    }

    /// What the rows of the panes say, for tests and scripts: what is chosen, and whether the amount has the look of what does nothing.
    pub(super) fn describe_panes(&self) -> String {
        let on = |yes: bool| if yes { "on" } else { "off" };
        format!(
            "  panes: autobalance {}, fade {} amount {:.1}{} window {}\n",
            on(self.config.autobalance_panes),
            self.config.fade_inactive.word(),
            fade_step(self.config.fade_amount),
            if self.fade_matters_for_panes() { "" } else { " (dimmed: nothing fades)" },
            on(self.config.fade_window_inactive),
        )
    }
}
