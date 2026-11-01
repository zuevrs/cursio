//! The Rail page of the settings: the rail that shows the agents at an edge of the window, and the five things to say about it
//! (when it shows, which edge, where along the edge, how long an answer can be taken back, and whether the agents that were not
//! started in Cursio are on it). They were the first section of the Agents page; that page is for the agents themselves, and the
//! rail has a page of its own.

use super::*;

impl SettingsView {
    /// The five rows of the rail, in one card. Their titles, controls and the words that find them are what the Agents page had.
    pub(super) fn rail_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let config = &self.config;
        let undo = config.rail.undo;
        let show = self.segments(
            "rail-show",
            &[("Smart", RailShow::Auto), ("Always", RailShow::Always), ("Off", RailShow::Never)],
            config.rail.show,
            Pick::RailShow,
            cx,
        );
        let side = self.segments(
            "rail-side",
            &[("Left", RailSide::Left), ("Right", RailSide::Right)],
            config.rail.side,
            Pick::RailSide,
            cx,
        );
        let undo_stepper = self.stepper(
            "undo",
            if undo <= 0.0 { "Off".to_string() } else { crate::elapsed::took(std::time::Duration::from_secs_f32(undo)) },
            (undo - UNDO_STEP >= UNDO_SECONDS.0).then_some(Pick::RailUndo(undo - UNDO_STEP)),
            (undo + UNDO_STEP <= UNDO_SECONDS.1).then_some(Pick::RailUndo(undo + UNDO_STEP)),
            cx,
        );
        let outside = self.switch("rail-outside", config.rail.outside, Pick::RailOutside, cx);
        let activity_idle = self.switch("activity-idle", config.activity_idle, Pick::ActivityIdle, cx);
        let activity_each = self.switch("activity-each-process", config.activity_each_process, Pick::ActivityEachProcess, cx);
        let middle = named(
            widgets::button("rail-position-middle", "Middle", Kind::Secondary, self.theme)
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::RailMiddle))),
            || "rail-position-middle".to_string(),
        );
        vec![
            self.row(
                "Show",
                "Smart shows it only while Cursio is behind",
                "rail edge pill strip notch smart auto always never off point at it to open it in front too",
                show,
            ),
            self.row("Side", "Which edge of the window the rail sits on", "rail left right edge drag move across", side),
            self.row(
                "Position",
                "Drag the rail along its edge, or put it back in the middle",
                "rail middle center drag move reset along the edge to the other one",
                middle,
            ),
            self.row("Take an answer back for", "Esc takes a picked answer back", "undo esc", undo_stepper),
            self.row(
                "Show agents started outside Cursio",
                "In iTerm or an editor’s terminal, once set up",
                "outside elsewhere iterm cursor vscode terminal ssh under the others with the app they run in",
                outside,
            ),
            Item::Heading("Vertical tabs"),
            Item::About("The eye at the top of the list shows only the tabs where something goes on. These say what counts as that, and how a tab shows it."),
            self.row(
                "Idle processes in activity",
                "Also a tab with a program running, and one whose program ended until you see it",
                "activity idle processes eye only what the agents do vertical tabs list program running ended finished quiet seen shell cargo make npm build server",
                activity_idle,
            ),
            self.row(
                "Each process in a tab",
                "A tab with several busy panes has a line for each of them under its name",
                "each process tab panes busy line under the name vertical tabs list activity eye agent program running one row for each pane several",
                activity_each,
            ),
        ]
    }
}
