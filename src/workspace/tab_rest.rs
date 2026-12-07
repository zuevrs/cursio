//! Whether a tab is asleep, for every list that shows tabs: the vertical list, the strip's pills, the rail's tiles, the list of all tabs and the Board.
//!
//! One place asks the panes of a tab how they stand (`pane_rest`) and folds the answers (`mark::Sleep::of_panes`), so that two lists never say different things of one tab. What a list
//! DRAWS for the answer is its own: a crescent after the name, the name set quieter, and where it has a second line the word. Nothing here has a timer: the lists are drawn again when a
//! Thread's agent is let go of or brought back (`Event::Asleep` is news to the window) and when a screen's stage changes, which is when the answer changes.

use super::*;

impl Workspace {
    /// How the pane stands as to sleep.
    /// - A Thread: asleep while its agent is let go of, waking until it says it is up, up otherwise (a Thread whose agent cannot come back is up for as long as it runs, and one whose program has ended says nothing).
    /// - A page of the Browser: asleep while the system's web view is let go of (`Giving::pages_asleep`, window-wide: the Browser is one for the window), up otherwise.
    /// - An agent on a terminal screen: asleep or waking as the window's watch of its screen says (`screen_sleep`), up while it says how it stands (`Pane::status`), plain otherwise.
    pub(super) fn pane_rest(&self, id: PaneId, cx: &gpui_kit::App) -> mark::Rest {
        let Some(pane) = self.panes.get(&id) else {
            return mark::Rest::Plain;
        };
        if pane.browser.is_some() {
            return if self.giving.pages_asleep.is_some() { mark::Rest::Asleep } else { mark::Rest::Up };
        }
        let terminal = pane.terminal.read(cx);
        if let Some(log) = terminal.chat() {
            return match (log.over, log.asleep, log.waking) {
                (true, _, _) => mark::Rest::Plain,
                (_, true, _) => mark::Rest::Asleep,
                (_, _, true) => mark::Rest::Waking,
                _ => mark::Rest::Up,
            };
        }
        match self.screen_sleep(id) {
            Some(mark::Sleep::Asleep) => mark::Rest::Asleep,
            Some(mark::Sleep::Waking) => mark::Rest::Waking,
            None if terminal.status.is_some() => mark::Rest::Up,
            None => mark::Rest::Plain,
        }
    }

    /// How one pane stands as to sleep, as the tab folds it (`mark::Sleep::of_panes`): none for a pane that is up and for one that cannot sleep. The rail asks it of each of its agents.
    pub(super) fn pane_sleep(&self, id: PaneId, cx: &gpui_kit::App) -> Option<mark::Sleep> {
        mark::Sleep::of_panes([self.pane_rest(id, cx)])
    }

    /// What the tab says of sleep: from every pane of it, those under another and those that float over it too (`float.panes`).
    pub(super) fn tab_sleep(&self, tab: &Tab, cx: &gpui_kit::App) -> Option<mark::Sleep> {
        mark::Sleep::of_panes(self.float.panes(tab).into_iter().map(|id| self.pane_rest(id, cx)))
    }
}

/// The ONE mark of a tab that sleeps, the same after the name in the vertical list, in the strip's pills and (in a disc at the corner of a tile) in the rail: a crescent at `ICON_SMALL`.
/// `id` and `probe_name` are the element's and the script's name for it in the list that draws it; `tip` is false where a menu is open over the list (a tip under a menu is noise).
pub(super) fn moon_mark(sleep: mark::Sleep, id: (&'static str, u64), probe_name: String, tip: bool, theme: Theme) -> gpui_kit::AnyElement {
    probe::named(
        div()
            .id(id)
            .flex_none()
            .flex()
            .items_center()
            .when(tip, |this| {
                this.tooltip(widgets::tip(sleep.word(), matches!(sleep, mark::Sleep::Asleep).then(|| tr!("Let go to save memory")), None, theme))
            })
            .child(glyph(assets::MOON, controls::ICON_SMALL, sleep.ink(theme))),
        move || probe_name.clone(),
    )
    .into_any_element()
}

/// The crescent of a pinned chip that sleeps, which is a tile and nothing else: at the corner of the tile, in the box where the dot of every other state stands (`widgets::STATUS_BOX`), as the rail
/// has its own at the corner of its tiles (`rail_ui::corner::moon`). The tile under it goes quiet (`mark::SLEEP_TILE`) where the chip calls for it, and the crescent keeps its own ink.
pub(super) fn corner_moon(sleep: mark::Sleep, probe_name: String, theme: Theme) -> gpui_kit::Div {
    let reach = widgets::STATUS_BOX / 2.0 - 1.0;
    probe::named(
        div()
            .absolute()
            .top(px(-reach))
            .right(px(-reach))
            .size(px(widgets::STATUS_BOX))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .child(glyph(assets::MOON, controls::ICON_SMALL, sleep.ink(theme))),
        move || probe_name.clone(),
    )
}
