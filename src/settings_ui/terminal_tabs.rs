//! The five tabs of the Terminal page: Text, Cursor, Input and scroll, Commands, Display. The page was one long list of folds; a tab holds the folds that its name says (`TABS`), the strip of the
//! tabs and the sample stand over every tab, and only the folds of the tab that is open are laid out. The rows of the other tabs are still in the page's items (`terminal_items`), so the table that a
//! search reads and the page keep agreeing about every row (`window_tests/terminal_fold_rows.rs`), and what a person typed in a field of a tab that is not shown is kept by the field, as it is for a
//! fold that is shut.
//!
//! Which tab is open is the window's own state and no setting: it is kept while the window lives, a door that goes to a row of the page opens the tab that holds the row (`show_terminal_tab_of`), and
//! the first group of each tab is open when the page is entered (`TABS`, `open_first_groups`) while the others stay as the person left them.

use super::terminal_folds::{COLORS_ID, CODE_ID, COMMANDS_ID, CURSOR_ID, DISPLAY_ID, FONT_ID, HISTORY_ID, KEYS_ID, PANES_ID, PASTING_ID, SCROLLING_ID};
use super::*;
use crate::design::{Form, Shaped as _};

/// The tabs, in the order of the strip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Tab {
    #[default]
    Text,
    Cursor,
    Input,
    Commands,
    Display,
}

/// What the page knows of one tab.
pub(super) struct TabInfo {
    pub(super) tab: Tab,
    /// The word on the strip.
    pub(super) title: &'static str,
    /// What the scripts call the tab, `terminal-tab-{word}`.
    pub(super) word: &'static str,
    /// The folds that stand in it, in the order they are drawn (`terminal_folds::FOLDS` keeps the same order).
    pub(super) folds: &'static [&'static str],
    /// The folds that are open when the page is entered: the group of rows that the tab is for. The others are shut until a person opens them (or a value that was set, or a search, does).
    pub(super) first: &'static [&'static str],
}

/// The tabs. Every fold of the page is in one tab, and the first group of a tab is the one that its name says.
pub(super) const TABS: [TabInfo; 5] = [
    TabInfo { tab: Tab::Text, title: tr_const!("Text"), word: "text", folds: &[FONT_ID, CODE_ID], first: &[FONT_ID] },
    TabInfo { tab: Tab::Cursor, title: tr_const!("Cursor"), word: "cursor", folds: &[CURSOR_ID], first: &[CURSOR_ID] },
    TabInfo { tab: Tab::Input, title: tr_const!("Input & scroll"), word: "input", folds: &[PASTING_ID, KEYS_ID, SCROLLING_ID], first: &[PASTING_ID, KEYS_ID] },
    TabInfo { tab: Tab::Commands, title: tr_const!("Commands"), word: "commands", folds: &[COMMANDS_ID], first: &[COMMANDS_ID] },
    TabInfo { tab: Tab::Display, title: tr_const!("Display"), word: "display", folds: &[COLORS_ID, DISPLAY_ID, PANES_ID, HISTORY_ID], first: &[COLORS_ID, DISPLAY_ID] },
];

impl Tab {
    pub(super) const ALL: [Tab; 5] = [Tab::Text, Tab::Cursor, Tab::Input, Tab::Commands, Tab::Display];

    pub(super) fn info(self) -> &'static TabInfo {
        &TABS[Tab::ALL.iter().position(|tab| *tab == self).unwrap_or(0)]
    }

    /// The place on the strip.
    pub(super) fn at(self) -> usize {
        Tab::ALL.iter().position(|tab| *tab == self).unwrap_or(0)
    }

    /// The tab that holds the fold called `id`.
    pub(super) fn of_fold(id: &str) -> Option<Tab> {
        TABS.iter().find(|info| info.folds.contains(&id)).map(|info| info.tab)
    }

    /// The tab that its script word names (`terminal-tab-{word}`); the tests ask it.
    #[cfg(test)]
    pub(super) fn from_word(word: &str) -> Option<Tab> {
        TABS.iter().find(|info| info.word == word).map(|info| info.tab)
    }
}

/// What the window keeps of the tabs of the page.
#[derive(Default)]
pub(super) struct Tabs {
    /// The tab that is open.
    pub(super) active: Tab,
    /// Every tab laid out at once, as the page was before it had tabs. Only a test asks for it: the windows that go to a control of the page by its name, which a tab that is not open does not draw.
    #[cfg(test)]
    pub(super) every: bool,
}

/// The items of the page as they are laid out while `active` is the open tab: everything that is not a fold (the strip and the sample) and the folds of that tab.
pub(super) fn in_view(items: Vec<Item>, active: Tab) -> Vec<Item> {
    items
        .into_iter()
        .filter(|item| match item {
            Item::Advanced(fold) => Tab::of_fold(fold.id) == Some(active),
            _ => true,
        })
        .collect()
}

/// The tab that holds the key `key` of the strip walks to from `at`, by the one rule of the arrows over a row of choices (`controls::walk`): left and right go round the ends and Home and End go to them.
/// Up and down are the page's own (they scroll it), so the strip leaves them.
pub(super) fn walked(key: &str, at: Tab, held: bool) -> Option<Tab> {
    if !matches!(key, "left" | "right" | "home" | "end") {
        return None;
    }
    keys::choice_key(key, at.at(), Tab::ALL.len(), held).map(|to| Tab::ALL[to])
}

impl SettingsView {
    /// What the page lays out of `items`: the folds of the tab that is open.
    pub(super) fn in_view(&self, items: Vec<Item>) -> Vec<Item> {
        #[cfg(test)]
        if self.terminal_tabs.every {
            return items;
        }
        if self.page == Page::Terminal { in_view(items, self.terminal_tabs.active) } else { items }
    }

    /// The first group of every tab is open when the page is entered (`TabInfo::first`), so that a tab shows its rows and not one line that opens them. What a person shut stays shut until the page is entered again,
    /// as it is for every fold.
    pub(super) fn open_first_groups(&mut self) {
        self.expanded_advanced.extend(TABS.iter().flat_map(|info| info.first.iter().copied()));
    }

    /// The tab `tab` is open. The page starts at its top, where the strip stands, so that what a person sees is the tab that they chose and not the middle of the one before.
    pub(super) fn show_terminal_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if self.terminal_tabs.active != tab {
            self.terminal_tabs.active = tab;
            self.scroll.set_offset(point(px(0.0), px(0.0)));
        }
        cx.notify();
    }

    /// The tab that holds the row called `title` is open, for a door that goes to the row (a search that was pressed, a line of the palette): a row that stands in a fold is in the tab of the fold, and a row that the
    /// page itself has (the sample) is in none and leaves the tab as it is.
    pub(super) fn show_terminal_tab_of(&mut self, title: &'static str, group: Option<&'static str>) {
        let fold = group.or_else(|| self.searchable_of(Page::Terminal).into_iter().find(|(shown, ..)| *shown == title).and_then(|(.., group)| group));
        if let Some(tab) = fold.and_then(Tab::of_fold) {
            self.terminal_tabs.active = tab;
        }
    }

    /// The tab that holds the fold called `id` is open: a door that opens a fold of the page by its name (the history file that a script types into) shows it.
    pub(super) fn show_terminal_tab_of_fold(&mut self, id: &str) {
        if let Some(tab) = Tab::of_fold(id) {
            self.terminal_tabs.active = tab;
        }
    }

    /// What a script reads of the tabs: which one is open.
    pub(super) fn describe_terminal_tab(&self) -> String {
        format!("  terminal tab: {}\n", self.terminal_tabs.active.info().word)
    }

    /// The strip of the tabs, as the first thing on the page: the words in a line, the open one dark and underlined, and the line under them all. It is ONE stop of the Tab key; Left and Right (and Home and End)
    /// walk over the tabs as they do over any row of choices, and the tab that is walked to opens at once. Where the window is too narrow for the words they go on to a second line.
    pub(super) fn terminal_tab_strip(&self, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let active = self.terminal_tabs.active;
        let tabs = TABS.iter().map(|info| {
            let (tab, chosen) = (info.tab, info.tab == active);
            let title = SharedString::from(tr!(info.title));
            let el = div()
                .id(SharedString::from(format!("terminal-tab-{}", info.word)))
                .relative()
                .flex_none()
                .h(px(TAB_HEIGHT))
                .px(px(TAB_SIDE))
                .flex()
                .items_center()
                .cursor_pointer()
                .shaped(Form::Control)
                .when(!chosen, |tab| tab.lit_shaped(&theme, Lit::Tab))
                .text_size(px(13.0))
                .font_weight(if chosen { crate::theme::medium() } else { gpui_kit::FontWeight::NORMAL })
                .text_color(controls::ink(if chosen { controls::State::Active } else { controls::State::Rest }, &theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    let stop = this.stop("terminal-tabs", cx);
                    window.focus(&stop, cx);
                    this.show_terminal_tab(tab, cx);
                }))
                .child(title.clone())
                .when(chosen, |tab| tab.child(div().absolute().left(px(TAB_SIDE)).right(px(TAB_SIDE)).bottom_0().h(px(2.0)).rounded_t(px(1.0)).bg(theme.text)));
            let el = el.role(gpui_kit::Role::Tab).aria_label(title).aria_selected(chosen).aria_position_in_set(info.tab.at() + 1).aria_size_of_set(TABS.len());
            probe::named(el, move || format!("terminal-tab-{}", info.word))
        });
        let line = div().absolute().left_0().right_0().bottom_0().h(px(1.0)).bg(design::line(&theme, Tone::Card));
        let strip = div().id("terminal-tab-list").w_full().relative().flex().flex_wrap().items_center().gap_x(px(controls::XS)).pb(px(1.0)).children(tabs).child(line).role(gpui_kit::Role::TabList);
        let stop = self.stop_of(
            "terminal-tabs",
            Form::Control.corner(),
            move |this, event, _, cx| {
                let Some(to) = walked(event.keystroke.key.as_str(), this.terminal_tabs.active, event.is_held) else { return false };
                this.show_terminal_tab(to, cx);
                true
            },
            strip,
            cx,
        );
        let body = named(div().w_full().child(stop.w_full()), || "terminal-tabs".to_string()).into_any_element();
        Item::Block { label: "", #[cfg(test)] words: "", body }
    }
}

/// How tall a tab of the strip is, and the room at each side of its word, in points.
pub(super) const TAB_HEIGHT: f32 = 34.0;
pub(super) const TAB_SIDE: f32 = 12.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// Every fold of the page is in one tab and no fold is in two, in the order that the page draws them; the folds that are open at the start are folds of their own tab.
    #[test]
    fn every_fold_stands_in_one_tab_in_the_order_of_the_page() {
        let in_tabs: Vec<&str> = TABS.iter().flat_map(|info| info.folds.iter().copied()).collect();
        assert_eq!(in_tabs, terminal_folds::ids(), "the tabs hold the folds of the page, once each, in its order");
        for info in &TABS {
            assert!(!info.first.is_empty() && info.first.iter().all(|id| info.folds.contains(id)), "{}: its first group is one of its folds", info.word);
            assert!(info.first.contains(&info.folds[0]), "{}: the first fold of a tab is open at the start", info.word);
        }
        let words: Vec<&str> = TABS.iter().map(|info| info.word).collect();
        let mut sorted = words.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), TABS.len(), "no two tabs have the same name: {words:?}");
        assert_eq!(TABS.iter().map(|info| info.tab).collect::<Vec<_>>(), Tab::ALL, "the table keeps the order of the strip");
    }

    #[test]
    fn a_fold_knows_its_tab_and_a_word_knows_its_tab() {
        assert_eq!(Tab::of_fold(FONT_ID), Some(Tab::Text));
        assert_eq!(Tab::of_fold(CODE_ID), Some(Tab::Text));
        assert_eq!(Tab::of_fold(CURSOR_ID), Some(Tab::Cursor));
        assert_eq!(Tab::of_fold(SCROLLING_ID), Some(Tab::Input));
        assert_eq!(Tab::of_fold(COMMANDS_ID), Some(Tab::Commands));
        assert_eq!(Tab::of_fold(HISTORY_ID), Some(Tab::Display));
        assert_eq!(Tab::of_fold("agents"), None, "a fold of another page is in no tab");
        for tab in Tab::ALL {
            assert_eq!(Tab::from_word(tab.info().word), Some(tab));
        }
        assert_eq!(Tab::from_word("nothing"), None);
    }

    /// The arrows go over the tabs as over any row of choices: round the ends, Home and End to the ends, a held key stops at an end; up and down are the page's.
    #[test]
    fn the_keys_of_the_strip_walk_over_the_tabs_and_leave_up_and_down_to_the_page() {
        assert_eq!(walked("right", Tab::Text, false), Some(Tab::Cursor));
        assert_eq!(walked("left", Tab::Text, false), Some(Tab::Display));
        assert_eq!(walked("right", Tab::Display, false), Some(Tab::Text));
        assert_eq!(walked("right", Tab::Display, true), Some(Tab::Display), "a held key stops at the end");
        assert_eq!(walked("home", Tab::Commands, false), Some(Tab::Text));
        assert_eq!(walked("end", Tab::Commands, false), Some(Tab::Display));
        assert_eq!(walked("down", Tab::Text, false), None);
        assert_eq!(walked("up", Tab::Text, false), None);
        assert_eq!(walked("a", Tab::Text, false), None);
    }
}
