//! What the panel at the right of the panes remembers for each Tab: how wide it was made, and which page it showed (the files, the changes,
//! the branch against its base, the staged changes, or a plugin's tab). `build100_g3`, t1 and t2; bb #6402 and #4437 and Synara remote.38
//! keep the side panel for each tab in the same way.
//!
//! The panel itself still has one width and one page at a time (`FilesPanel::width`, `Card::view`, `Card::changes_scope`): those are the
//! values of the Tab in front, so every reader of them is as it was. What this file adds is the memory of the others. When another Tab
//! comes to the front (by a click, a key, a close, a move: the window looks once in each frame, `follow_panel_memory`), the values of the Tab
//! that was in front are put away under its id, and the new front Tab's own are taken. A Tab that has none of its own (a new one, or one that
//! was never in front since this window began) goes on with what the panel shows now: it takes the width and the page that were used last, and
//! keeps them as its own from then on.
//!
//! The window's own `files_ratio` and `files_view` are still written, and are the front Tab's: a layout from before this reads, and an old
//! build that reads a layout of this one finds the panel as the front Tab had it. A width in points (`files_width`, the Tab's `width`) is what a layout from before the panel took a
//! share of the room kept: it is read as the width the panel begins at and written only until a frame has turned it into a share (`files_panel::Made`).

use super::card::{Card, ReviewScope, View};
use super::files_panel::Made;
use super::*;
use crate::config::PanelState;

/// The page of the panel at the right.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Page {
    Files,
    /// The Changes, with the scope that its switch is at: `Uncommitted`, `Branch` (against its base) or `Staged`.
    Changes(ReviewScope),
    /// A panel that a plugin draws.
    Plugin { plugin: String, panel: String },
}

impl Page {
    /// The page that a layout's word says: the files for none, and for a word that this build does not know (a newer build's page).
    pub(super) fn of_saved(word: Option<&str>) -> Page {
        match word {
            Some("changes") => Page::Changes(ReviewScope::Uncommitted),
            Some("branch") => Page::Changes(ReviewScope::BranchVsBase),
            Some("staged") => Page::Changes(ReviewScope::StagedOnly),
            Some(word) => match plugin_panels::tab_of_saved(word) {
                Some((plugin, panel)) => Page::Plugin { plugin, panel },
                None => Page::Files,
            },
            None => Page::Files,
        }
    }

    /// How the page is written in a layout: none for the files, which is what a layout that says nothing shows.
    pub(super) fn saved(&self) -> Option<String> {
        match self {
            Page::Files => None,
            Page::Changes(ReviewScope::Uncommitted) => Some("changes".to_string()),
            Page::Changes(ReviewScope::BranchVsBase) => Some("branch".to_string()),
            Page::Changes(ReviewScope::StagedOnly) => Some("staged".to_string()),
            Page::Plugin { plugin, panel } => Some(plugin_panels::saved_of_tab(plugin, panel)),
        }
    }

    /// The page that the panel shows now.
    pub(super) fn of_card(card: &Card) -> Page {
        match card.view {
            View::Changes => Page::Changes(card.changes_scope),
            View::Plugin => match &card.plugin {
                Some((plugin, panel)) => Page::Plugin { plugin: plugin.clone(), panel: panel.clone() },
                None => Page::Files,
            },
            // The sessions are the panel at the left and never the page of this one.
            View::Files | View::Sessions => Page::Files,
        }
    }

    /// The page needs a repository to have anything to say (it is not there in a folder that has none).
    pub(super) fn needs_repository(&self) -> bool {
        matches!(self, Page::Changes(_))
    }
}

/// The width and the page of the panel for one Tab.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct TabPanel {
    /// How wide, once the edge was taken; none is half of the room.
    pub(super) width: Option<Made>,
    pub(super) page: Page,
}

impl TabPanel {
    /// What a layout says that a Tab had. A width is a number that can be drawn: a layout that was written by hand, or by a build that kept another thing there, may say nothing of the kind
    /// (`Made::of_saved`), and the panel is then as wide as it begins. How wide it is allowed to be at most is said where it is drawn (`fit_docks_for`: the panes keep their 320 points), so
    /// a share that is too wide is cut there and never believed.
    pub(super) fn of_saved(saved: &PanelState) -> TabPanel {
        TabPanel { width: Made::of_saved(saved.ratio, saved.width), page: Page::of_saved(saved.page.as_deref()) }
    }

    /// What a layout keeps of it. A share within a thousandth of half, which is what the panel begins with, is none, as the window's own is.
    pub(super) fn saved(&self) -> PanelState {
        let (ratio, width) = Made::saved(self.width);
        PanelState { width, ratio, page: self.page.saved() }
    }
}

/// What the Tabs that have been in front kept of the panel, and which Tab the panel's own values belong to now.
#[derive(Default)]
pub(super) struct PanelMemory {
    /// The Tab whose width and page the panel shows now (its id): those are the values of the panel, and not in `kept`.
    front: Option<u64>,
    /// What each other Tab kept, by its id.
    kept: HashMap<u64, TabPanel>,
    /// The page of the Tab in front was taken from what it kept and has not yet been found to be there: it is looked at when the folder
    /// of the Tab's pane is the one that the panel shows (`follow_page`).
    unproven: bool,
}

impl PanelMemory {
    /// A Tab that was restored from a layout has what the layout said it had.
    pub(super) fn restore(&mut self, tab: u64, saved: &PanelState) {
        self.kept.insert(tab, TabPanel::of_saved(saved));
    }

    /// Another Tab (or none) is in front now, and the panel shows `live`, which is of the Tab that was in front. The `live` values are put
    /// away for it when it is still one of `alive`, the Tabs that go on being there are the only ones that keep anything, and what the new
    /// front Tab kept is given back: none where it kept nothing, and the panel then goes on as it is.
    pub(super) fn change_front(&mut self, to: Option<u64>, live: TabPanel, alive: &[u64]) -> Option<TabPanel> {
        if let Some(left) = self.front.filter(|left| alive.contains(left)) {
            self.kept.insert(left, live);
        }
        self.kept.retain(|tab, _| alive.contains(tab));
        self.front = to;
        let own = to.and_then(|tab| self.kept.remove(&tab));
        self.unproven = own.as_ref().is_some_and(|own| own.page.needs_repository());
        own
    }

    /// What the layout keeps for `tab`: the panel's own values for the Tab in front (`live`), and what it put away for the others.
    pub(super) fn saved_for(&self, tab: u64, live: impl FnOnce() -> TabPanel) -> Option<PanelState> {
        if self.front == Some(tab) { Some(live().saved()) } else { self.kept.get(&tab).map(TabPanel::saved) }
    }

    /// Every width that the Tabs put away is let go of, and the page of each stays: a Tab then has the panel as wide as it begins (`Reset window sizes`). True when a Tab had one.
    pub(super) fn forget_widths(&mut self) -> bool {
        let mut had = false;
        for panel in self.kept.values_mut() {
            had |= panel.width.take().is_some();
        }
        had
    }

    /// How many Tabs have put something away: a window with a Tab that was closed does not hold on to its panel.
    #[cfg(test)]
    pub(super) fn held(&self) -> usize {
        self.kept.len()
    }
}

impl Workspace {
    /// The width and the page that the panel has now.
    pub(super) fn panel_now(&self) -> TabPanel {
        TabPanel { width: self.files.width, page: Page::of_card(&self.files.card) }
    }

    /// What the layout keeps of the panel for the Tab `tab`.
    pub(super) fn panel_saved_for(&self, tab: u64) -> Option<PanelState> {
        self.files.memory.saved_for(tab, || self.panel_now())
    }

    /// Looks at which Tab is in front, and when it is another than the one the panel's width and page are of, puts those away for the Tab
    /// that was in front and takes the new one's own. Called with every frame before the panels are laid out, and does something only when
    /// the Tab in front is another.
    pub(super) fn follow_panel_memory(&mut self) {
        let front = self.tabs.get(self.active).map(|tab| tab.id);
        if front == self.files.memory.front {
            return;
        }
        // A tab that two compared panes will go back to is away, not gone: it has its panel as it left it when it comes back.
        let alive: Vec<u64> = self.tabs.iter().map(|tab| tab.id).chain(self.tabs_away().into_iter().map(|(tab, _)| tab)).collect();
        let live = self.panel_now();
        let own = self.files.memory.change_front(front, live, &alive);
        if let Some(own) = own {
            self.files.width = own.width;
            self.files.card.take_page(own.page);
        }
    }

    /// The page that the Tab in front remembered is one that is not there: the Changes of a folder that is no repository (it was one when
    /// the Tab last showed it, or the folder was moved, or the layout is another computer's). The files are shown, quietly, as they are
    /// for a plugin's tab that is gone (`plugin_tab_follow`). It is looked at once the panel shows the folder of the pane in front, and
    /// not before: the folder that the panel had before is another Tab's. A page that the person picked is not asked: the Changes of a
    /// folder with no repository say so, and he asked for them.
    pub(super) fn follow_page(&mut self, cx: &mut Context<Self>) {
        if !self.files.memory.unproven || !self.card_shown() {
            return;
        }
        let (Some(tree), Some(folder)) = (self.files.tree.as_ref(), self.current_directory(cx)) else { return };
        if self.files.following.as_ref() != Some(&folder) {
            return;
        }
        self.files.memory.unproven = false;
        if !self.in_repository(tree) && Page::of_card(&self.files.card).needs_repository() {
            self.files.card.take_page(Page::Files);
            // The scope that came with the page is the layout's and not the person's: the Changes that he asks for next begin as they do.
            self.files.card.changes_scope = ReviewScope::Uncommitted;
            self.touch(cx);
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Tab's panel with the share `width` of the room (none is half), and its page.
    fn panel(width: Option<f32>, page: Page) -> TabPanel {
        TabPanel { width: width.map(Made::Share), page }
    }

    #[test]
    fn every_page_is_written_as_a_word_and_read_back_as_the_same_page() {
        let pages = [
            Page::Files,
            Page::Changes(ReviewScope::Uncommitted),
            Page::Changes(ReviewScope::BranchVsBase),
            Page::Changes(ReviewScope::StagedOnly),
            Page::Plugin { plugin: "prs".into(), panel: "open".into() },
        ];
        let words: Vec<_> = pages.iter().map(Page::saved).collect();
        assert_eq!(
            words,
            [None, Some("changes".to_string()), Some("branch".to_string()), Some("staged".to_string()), Some("plugin:prs:open".to_string())]
        );
        for page in pages {
            assert_eq!(Page::of_saved(page.saved().as_deref()), page);
        }
    }

    #[test]
    fn a_word_that_no_page_has_is_the_files() {
        for word in ["", "sessions", "rigs", "Changes", "plugin:", "plugin:a", "plugin::b", "plugin:a:b:c", "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}", "\u{202e}branch"] {
            assert_eq!(Page::of_saved(Some(word)), Page::Files, "{word:?}");
        }
    }

    // Mended to the new fact (his A1089a, rule 8): the panel's width is a share of the room (`ratio`), and the Tab's `width` in points is what a layout from before kept.
    #[test]
    fn a_width_or_a_share_that_cannot_be_drawn_is_none() {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -5.0, -0.0] {
            let saved = PanelState { width: Some(bad), ratio: None, page: None };
            assert_eq!(TabPanel::of_saved(&saved).width, None, "{bad}");
        }
        for bad in [f32::NAN, f32::INFINITY, 0.0, -0.2, 1.5] {
            let saved = PanelState { width: None, ratio: Some(bad), page: None };
            assert_eq!(TabPanel::of_saved(&saved).width, None, "{bad}");
        }
        let kept = TabPanel::of_saved(&PanelState { width: Some(9_999_999.0), ratio: None, page: Some("changes".into()) });
        // A width that is wider than any window is kept as it was said and is cut where the panel is drawn (`fit_docks_for`).
        assert_eq!(kept.width, Some(Made::Points(9_999_999.0)));
        assert_eq!(kept.saved().width, Some(9_999_999.0));
        // A share is the newer word, and what a layout says is read as a share.
        let both = TabPanel::of_saved(&PanelState { width: Some(300.0), ratio: Some(0.4), page: None });
        assert_eq!(both.width, Some(Made::Share(0.4)));
        assert_eq!(both.saved(), PanelState { width: None, ratio: Some(0.4), page: None }, "the old width is let go once there is a share");
    }

    #[test]
    fn the_share_the_panel_begins_with_is_written_as_none() {
        assert_eq!(panel(Some(PANEL_SHARE), Page::Files).saved(), PanelState { width: None, ratio: None, page: None });
        assert_eq!(panel(Some(PANEL_SHARE + 0.0004), Page::Files).saved().ratio, None);
        assert_eq!(panel(Some(PANEL_SHARE + 0.002), Page::Files).saved().ratio, Some(PANEL_SHARE + 0.002));
    }

    #[test]
    fn a_tab_that_kept_nothing_goes_on_with_the_panel_and_a_tab_that_did_keep_has_its_own() {
        let mut memory = PanelMemory::default();
        let one = panel(Some(0.4), Page::Changes(ReviewScope::BranchVsBase));
        // The first frame: Tab 1 is in front and kept nothing; the panel is as it is.
        assert_eq!(memory.change_front(Some(1), one.clone(), &[1, 2]), None);
        // Tab 2 comes to the front: nothing of its own, so the panel stays as Tab 1 left it, and Tab 1 has what it had.
        assert_eq!(memory.change_front(Some(2), one.clone(), &[1, 2]), None);
        assert_eq!(memory.saved_for(1, || unreachable!()), Some(one.saved()));
        // The person makes it narrower in Tab 2 and goes back to Tab 1, which has its own width and page.
        let two = panel(Some(0.3), Page::Files);
        assert_eq!(memory.change_front(Some(1), two.clone(), &[1, 2]), Some(one.clone()));
        // And back to Tab 2: what it kept.
        assert_eq!(memory.change_front(Some(2), one, &[1, 2]), Some(two));
    }

    #[test]
    fn a_tab_that_is_gone_keeps_nothing_and_the_one_that_goes_on_is_not_given_its_values() {
        let mut memory = PanelMemory::default();
        let all = [1, 2, 3];
        // Tab 1 is in front first; Tab 2 comes with the panel as Tab 1 left it (0.6), then Tab 3 with it as Tab 2 left it (0.26).
        memory.change_front(Some(1), panel(None, Page::Files), &all);
        memory.change_front(Some(2), panel(Some(0.6), Page::Files), &all);
        memory.change_front(Some(3), panel(Some(0.26), Page::Files), &all);
        assert_eq!(memory.held(), 2);
        // Tab 3 is in front and is closed: the panel's values go with it (the 0.9 is not put away for anyone), and Tab 2 has its own.
        let given = memory.change_front(Some(2), panel(Some(0.9), Page::Files), &[1, 2]);
        assert_eq!(given, Some(panel(Some(0.26), Page::Files)));
        assert_eq!(memory.held(), 1);
        assert_eq!(memory.saved_for(3, || panel(None, Page::Files)), None, "Tab 3 is gone");
        // Tab 2 is closed while it is in front, and Tab 1 has what it kept.
        let given = memory.change_front(Some(1), panel(Some(0.26), Page::Files), &[1]);
        assert_eq!(given, Some(panel(Some(0.6), Page::Files)));
        assert_eq!(memory.held(), 0, "the Tab in front has the panel's values, and no other is kept");
    }

    #[test]
    fn two_hundred_tabs_are_two_hundred_widths_and_no_more() {
        let mut memory = PanelMemory::default();
        let alive: Vec<u64> = (1..=200).collect();
        let share = |tab: u64| 0.2 + tab as f32 / 1000.0;
        for tab in 1..=200u64 {
            memory.change_front(Some(tab), panel(Some(share(tab)), Page::Files), &alive);
        }
        assert_eq!(memory.held(), 199);
        // What the panel had when it left Tab 7 was put away for Tab 7: it was Tab 8's share when Tab 8 came.
        assert_eq!(memory.saved_for(7, || unreachable!()).and_then(|saved| saved.ratio), Some(share(8)));
        // All but three are closed.
        memory.change_front(Some(1), panel(Some(0.9), Page::Files), &[1, 2, 3]);
        assert_eq!(memory.held(), 2);
    }

    #[test]
    fn a_restored_tab_has_what_the_layout_said_and_a_page_that_needs_a_repository_is_looked_at() {
        let mut memory = PanelMemory::default();
        memory.restore(7, &PanelState { width: None, ratio: Some(0.4), page: Some("branch".into()) });
        memory.restore(8, &PanelState { width: None, ratio: None, page: None });
        memory.restore(9, &PanelState { width: Some(333.0), ratio: None, page: None });
        let given = memory.change_front(Some(7), panel(None, Page::Files), &[7, 8, 9]).expect("Tab 7 kept its panel");
        assert_eq!(given, panel(Some(0.4), Page::Changes(ReviewScope::BranchVsBase)));
        assert!(memory.unproven, "the Changes are looked for a repository");
        let given = memory.change_front(Some(8), given, &[7, 8, 9]).expect("an empty panel of a Tab is a panel: the files, as wide as it begins");
        assert_eq!(given, panel(None, Page::Files));
        assert!(!memory.unproven);
        // A Tab of a layout from before the share has its width in points, until a frame makes it a share.
        let given = memory.change_front(Some(9), given, &[7, 8, 9]).expect("Tab 9 kept its panel");
        assert_eq!(given, TabPanel { width: Some(Made::Points(333.0)), page: Page::Files });
    }
}
