//! The tabs by when they were in front (b3647, b3648; Cursor's `Ctrl+Tab` and `Ctrl+Shift+Tab`): a list of the open tabs, the one in front first, then the one that was in front before
//! it, and so on (`Goto::visited`, which closing a tab and `Go to recent tab` read too). It is a palette of its own (`Palette::switcher`); what is new in it is the key that is HELD. A key with
//! a modifier (Control-Tab once a person has given it to `recent-tabs`) opens the list on the tab before this one; the same key again, with the modifier still held, goes on down it, the key
//! of the other end goes back up, and letting the modifier go brings the tab that is lit to the front. Escape leaves the list and the tab where it was. Opened from the palette nothing
//! is held and the list is one like the others: Return takes the lit row.
//!
//! The two rows are one list opened from its two ends: `Recently used tabs, newest first` lights the second row (the tab before this one), `oldest first` lights the last.

use super::*;
use gpui_kit::{Modifiers, ModifiersChangedEvent};

/// Which end of the list the lit row starts at, and which way the key that opened it walks on from there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Order {
    Newest,
    Oldest,
}

impl Order {
    /// How many rows a press of this order's key moves the lit row: down the list to older tabs for the newest first, up it for the oldest first.
    pub(super) fn step(self) -> isize {
        match self {
            Order::Newest => 1,
            Order::Oldest => -1,
        }
    }
}

/// The modifiers that a key held when it opened the list, Shift left out (Shift says which end the list was opened from: Control-Shift-Tab is the key of the other end). Letting go of any of them
/// takes the lit tab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Hold {
    control: bool,
    alt: bool,
    platform: bool,
    function: bool,
}

impl Hold {
    /// What is held now, as a key that opens the list finds it.
    pub(super) fn of(modifiers: Modifiers) -> Hold {
        Hold { control: modifiers.control, alt: modifiers.alt, platform: modifiers.platform, function: modifiers.function }
    }

    /// Nothing is held: the list was opened from the palette, or by a key that has no modifier.
    pub(super) fn is_empty(self) -> bool {
        self == Hold::default()
    }

    /// Whether every modifier of the hold is down yet.
    pub(super) fn still_down(self, now: Modifiers) -> bool {
        (!self.control || now.control) && (!self.alt || now.alt) && (!self.platform || now.platform) && (!self.function || now.function)
    }
}

/// What the window keeps for the list while it is open: the hold of the key that opened it, if one was held. In memory, never saved.
#[derive(Default)]
pub(super) struct Recent {
    hold: Option<Hold>,
}

impl Recent {
    /// The hold that the list that is open was opened with.
    pub(super) fn hold(&self) -> Option<Hold> {
        self.hold
    }
}

/// The places of the tabs in the order of the list: the tab in front (`active`), then the others by when they were in front, the latest first; a tab that was never in front comes after those, in the
/// order the tabs stand in. `ids` are the ids of the tabs in their order and `visited` the ids of the tabs that were in front, the latest first (`Goto::visited`).
pub(super) fn listed(ids: &[u64], visited: &[u64], active: usize) -> Vec<usize> {
    let mut places: Vec<usize> = (0..ids.len()).filter(|at| *at != active).collect();
    // The sort keeps the order of what compares as equal: the tabs that were never in front stay as the strip has them.
    places.sort_by_key(|at| visited.iter().position(|id| *id == ids[*at]).unwrap_or(usize::MAX));
    if active < ids.len() {
        places.insert(0, active);
    }
    places
}

impl Workspace {
    /// The rows of the list: the rows of the list of the tabs, in the order of `listed`.
    pub(super) fn recent_tab_entries(&self, cx: &gpui_kit::App) -> Vec<Entry> {
        let ids: Vec<u64> = self.tabs.iter().map(|tab| tab.id).collect();
        let order = listed(&ids, self.goto.visited(), self.active);
        let mut entries = self.tab_entries(cx);
        entries.sort_by_key(|entry| match entry.choice {
            Choice::Tab(index) => order.iter().position(|at| *at == index).unwrap_or(usize::MAX),
            _ => usize::MAX,
        });
        entries
    }

    /// Opens the list of the tabs by when they were in front from the end that `order` says (one that is open is put away first). `hold` is what a key held to open it; the palette's row holds
    /// nothing. With one tab there is no other to go to, and nothing opens.
    pub(super) fn open_recent_tabs(&mut self, order: Order, hold: Hold, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.len() < 2 {
            return;
        }
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let entries = self.recent_tab_entries(cx);
        let (theme, last) = (self.theme, order == Order::Oldest);
        let palette = cx.new(|cx| Palette::switcher(entries, last, theme, window, cx));
        self.recent_tabs.hold = (!hold.is_empty()).then_some(hold);
        self.show_palette(palette, window, cx);
    }

    /// The key of one end of the list was pressed: with the list open it goes on in its own direction, else it opens the list from its end, holding the modifiers that are down now.
    pub(super) fn recent_tabs_key(&mut self, order: Order, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(palette) = self.palette.clone().filter(|palette| palette.read(cx).is_switcher()) {
            palette.update(cx, |palette, cx| palette.walk(order.step(), cx));
            return;
        }
        self.open_recent_tabs(order, Hold::of(window.modifiers()), window, cx);
    }

    pub(super) fn on_recent_tabs(&mut self, _: &RecentTabs, window: &mut Window, cx: &mut Context<Self>) {
        self.recent_tabs_key(Order::Newest, window, cx);
    }

    pub(super) fn on_recent_tabs_oldest(&mut self, _: &RecentTabsOldest, window: &mut Window, cx: &mut Context<Self>) {
        self.recent_tabs_key(Order::Oldest, window, cx);
    }

    /// The key of `Go to recent tab` (b3540): the tab that was in front before this one, as the palette's command of the same name goes to it (`goto.rs`).
    pub(super) fn on_go_to_recent_tab(&mut self, _: &GoToRecentTab, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_recent_tab(window, cx);
    }

    /// The modifiers of the keyboard changed (the root of the window hears it wherever the keyboard is): when the key that held the list open is let go of, the tab that is lit comes to the front.
    pub(super) fn on_recent_tabs_modifiers(&mut self, event: &ModifiersChangedEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hold) = self.recent_tabs.hold() else {
            return;
        };
        // The list went away by another way (Escape, a row picked with the pointer): nothing is held for it any more.
        let Some(palette) = self.palette.clone().filter(|palette| palette.read(cx).is_switcher()) else {
            self.recent_tabs.hold = None;
            return;
        };
        if hold.still_down(event.modifiers) {
            return;
        }
        self.recent_tabs.hold = None;
        palette.update(cx, |palette, cx| palette.accept(window, cx));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tab_in_front_is_first_and_the_others_follow_by_when_they_were_in_front() {
        // Tabs 10, 20, 30, 40 stand in that order; the person was in 30, then 10, then 40, and is in 20 now, which `visited` has first.
        let ids = [10, 20, 30, 40];
        assert_eq!(listed(&ids, &[20, 40, 10, 30], 1), [1, 3, 0, 2]);
        // The tab in front is first even where `visited` does not know it yet (a window that has not given the keyboard to a pane).
        assert_eq!(listed(&ids, &[40, 10], 1), [1, 3, 0, 2]);
    }

    #[test]
    fn a_tab_that_was_never_in_front_comes_after_those_that_were_in_the_order_of_the_strip() {
        let ids = [10, 20, 30, 40, 50];
        assert_eq!(listed(&ids, &[30, 50], 2), [2, 4, 0, 1, 3]);
    }

    #[test]
    fn a_tab_that_visited_remembers_and_is_gone_is_no_row_and_no_place_is_out_of_range() {
        let ids = [10, 20];
        assert_eq!(listed(&ids, &[99, 20, 10], 0), [0, 1], "an id that no tab has is passed over");
        assert_eq!(listed(&[], &[1], 0), Vec::<usize>::new());
    }

    #[test]
    fn the_hold_is_the_modifiers_of_the_key_without_shift_and_ends_when_any_of_them_goes() {
        let control = Modifiers { control: true, ..Modifiers::none() };
        let control_shift = Modifiers { control: true, shift: true, ..Modifiers::none() };
        let hold = Hold::of(control_shift);
        assert_eq!(hold, Hold::of(control), "Shift only says which end of the list the key is for");
        assert!(!hold.is_empty());
        assert!(hold.still_down(control) && hold.still_down(control_shift), "Control is down, with Shift or without");
        assert!(!hold.still_down(Modifiers::none()), "Control let go of");
        assert!(Hold::of(Modifiers::none()).is_empty(), "no key with a modifier was held: the list is one like the others");
        let two = Hold::of(Modifiers { control: true, alt: true, ..Modifiers::none() });
        assert!(two.still_down(Modifiers { control: true, alt: true, ..Modifiers::none() }));
        assert!(!two.still_down(control), "either of two modifiers going ends the hold");
        assert!(!two.still_down(Modifiers { alt: true, ..Modifiers::none() }));
    }

    #[test]
    fn a_key_of_each_end_walks_the_way_it_names() {
        assert_eq!(Order::Newest.step(), 1, "down the list, to the older tabs");
        assert_eq!(Order::Oldest.step(), -1, "up the list, to the newer tabs");
    }
}
