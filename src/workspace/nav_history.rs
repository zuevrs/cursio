//! Back and Forward over the places a person has been in the window (`build99`, t1): the tabs he went to and the files he opened
//! beside them, as a browser has its pages. `⌥⌘[` goes back to the place before this one, `⌥⌘]` forward again, and each is a command
//! of the palette and of the Window menu. (`⌘[` and `⌘]` stay Previous and Next pane: they are an old key of the owner's.)
//!
//! A PLACE is a tab, the pane that had the keyboard in it, and the file that was open over it (none, mostly). The window gives the
//! keyboard to a pane in one place (`focus_current`), which every way to a tab goes through: a click, a number, the next tab, a Sessions
//! row, a bell, the palette. That is where a place is noted, and so a place is noted once however it was come to. Stepping from pane to
//! pane inside one tab is no new place (the pane is only remembered), and nor is putting a file away: it is the same place with the
//! file gone. Opening a file is one (it is the one move that is made within a tab and is a place of its own).
//!
//! The list holds `CAP` places, the oldest let go of first. A place that is come to by hand while the cursor is not at the end cuts off
//! what lay forward, as a browser does. Back and Forward pass over a place that cannot be gone to any more (its tab was closed, or its
//! Worktree archived with it, or its file was deleted) and over a place that is the one the person is in.
//!
//! Nothing here is kept between runs: a window opens with no history, and it is no state of the layout.

use super::*;

/// How many places the window remembers.
pub(super) const CAP: usize = 64;

/// One place: a tab (by its id, which a closed tab takes away for good), the pane that had the keyboard in it, and the file that was
/// open over it, as the person opened it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Place {
    pub(super) tab: u64,
    pub(super) pane: PaneId,
    pub(super) file: Option<PathBuf>,
}

impl Place {
    /// Whether the person is in this place when he is in `other`: the tab and the file, not the pane, which is only where in the tab.
    fn same_as(&self, other: &Place) -> bool {
        self.tab == other.tab && self.file == other.file
    }
}

/// The places, oldest first, and the one the person is in.
#[derive(Default)]
pub(super) struct History {
    places: Vec<Place>,
    at: usize,
}

impl History {
    /// The place the person is in, as it was last noted.
    #[cfg(test)]
    pub(super) fn here(&self) -> Option<&Place> {
        self.places.get(self.at)
    }

    /// How many places there are, which a test reads.
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.places.len()
    }

    /// The keyboard was given to `here`. A place in the tab that is the last one is the same place, and only has the pane the keyboard is
    /// in and the file open now noted over it; one in another tab (or a file opened, `opened`) is a new place that goes after the last
    /// and cuts off what lay forward. The place that is left keeps the pane that its tab had the keyboard in when it was left
    /// (`pane_of` asks the tabs), and the file that was open then.
    pub(super) fn note(&mut self, here: Place, opened: bool, pane_of: impl Fn(u64) -> Option<PaneId>) {
        let Some(head) = self.places.get_mut(self.at) else {
            self.places.clear();
            self.places.push(here);
            self.at = 0;
            return;
        };
        let same_tab = head.tab == here.tab;
        if same_tab && !(opened && head.file != here.file) {
            head.pane = here.pane;
            head.file = here.file;
            return;
        }
        if let Some(pane) = pane_of(head.tab) {
            head.pane = pane;
        }
        if !same_tab && !opened {
            head.file = here.file.clone();
        }
        self.places.truncate(self.at + 1);
        self.places.push(here);
        if self.places.len() > CAP {
            self.places.remove(0);
        }
        self.at = self.places.len() - 1;
    }

    /// The nearest place before the one the person is in that `usable` says can be gone to, and that is not the place he is in (`now`):
    /// the cursor is put there. None when there is none, and the cursor stays.
    pub(super) fn back(&mut self, now: &Place, mut usable: impl FnMut(&Place) -> bool) -> Option<Place> {
        let found = (0..self.at.min(self.places.len())).rev().find(|ix| !self.places[*ix].same_as(now) && usable(&self.places[*ix]))?;
        self.at = found;
        Some(self.places[found].clone())
    }

    /// The same, the nearest place after.
    pub(super) fn forward(&mut self, now: &Place, mut usable: impl FnMut(&Place) -> bool) -> Option<Place> {
        let found = (self.at + 1..self.places.len()).find(|ix| !self.places[*ix].same_as(now) && usable(&self.places[*ix]))?;
        self.at = found;
        Some(self.places[found].clone())
    }

    /// Whether `back` would find a place (the palette lists Back only then). Asks the same as `back` does and moves nothing.
    pub(super) fn can_back(&self, now: &Place, mut usable: impl FnMut(&Place) -> bool) -> bool {
        (0..self.at.min(self.places.len())).rev().any(|ix| !self.places[ix].same_as(now) && usable(&self.places[ix]))
    }

    /// Whether `forward` would find a place.
    pub(super) fn can_forward(&self, now: &Place, mut usable: impl FnMut(&Place) -> bool) -> bool {
        (self.at + 1..self.places.len()).any(|ix| !self.places[ix].same_as(now) && usable(&self.places[ix]))
    }
}

/// Whether a place can be gone to: its tab is still open, and its file, if it has one, is still there. A file of another computer cannot
/// be looked at from here (`remote`), so it is taken to be there, and the window that opens it says if it is not.
fn usable(tabs: &[Tab], remote: bool, place: &Place) -> bool {
    tabs.iter().any(|tab| tab.id == place.tab) && place.file.as_ref().is_none_or(|file| remote || std::fs::metadata(file).is_ok())
}

/// What the window keeps for Back and Forward.
#[derive(Default)]
pub(super) struct Nav {
    pub(super) history: History,
    /// The panes that had the keyboard, newest first: the list of Go to recent pane and Focus back (`pane_trail.rs`).
    pub(super) trail: super::pane_trail::Trail,
    /// A place is being gone to: the moves that this makes (the tab selected, the keyboard given to its pane, the file opened) are not
    /// new places.
    restoring: bool,
}

impl Workspace {
    /// The place the person is in now: the tab in front, the pane that has the keyboard in it, and the file that is open over it.
    pub(super) fn place_now(&self) -> Option<Place> {
        let tab = self.tabs.get(self.active)?;
        Some(Place { tab: tab.id, pane: tab.focused, file: self.preview_path() })
    }

    /// The keyboard was given to a pane, or a file was opened (`opened`): note the place (see `History::note`).
    pub(super) fn note_place(&mut self, opened: bool) {
        if self.nav.restoring {
            return;
        }
        let Some(here) = self.place_now() else { return };
        let tabs = &self.tabs;
        self.nav.history.note(here, opened, |id| tabs.iter().find(|tab| tab.id == id).map(|tab| tab.focused));
    }

    /// Whether Back (`forward` false) or Forward has a place to go to, for the palette.
    pub(super) fn nav_can(&self, forward: bool) -> bool {
        let Some(now) = self.place_now() else { return false };
        let (tabs, remote) = (&self.tabs, self.machine.is_some() || self.far.is_some());
        let usable = |place: &Place| usable(tabs, remote, place);
        if forward { self.nav.history.can_forward(&now, usable) } else { self.nav.history.can_back(&now, usable) }
    }

    /// Back to the place before this one, or Forward to the place after (`⌥⌘[`, `⌥⌘]`). With nowhere to go the window says so.
    pub(super) fn nav_go(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(now) = self.place_now() else { return };
        // What the person did since the last note (a pane clicked, a file shut) is part of where he is.
        self.note_place(false);
        let found = {
            let (tabs, remote) = (&self.tabs, self.machine.is_some() || self.far.is_some());
            let usable = |place: &Place| usable(tabs, remote, place);
            if forward { self.nav.history.forward(&now, usable) } else { self.nav.history.back(&now, usable) }
        };
        let Some(place) = found else {
            self.say_here(if forward { tr!("Nothing to go forward to") } else { tr!("Nothing to go back to") }.to_string(), false, cx);
            return;
        };
        self.go_to_place(place, window, cx);
    }

    pub(super) fn on_go_back(&mut self, _: &GoBack, window: &mut Window, cx: &mut Context<Self>) {
        self.nav_go(false, window, cx);
    }

    pub(super) fn on_go_forward(&mut self, _: &GoForward, window: &mut Window, cx: &mut Context<Self>) {
        self.nav_go(true, window, cx);
    }

    /// Takes the person to a place: its tab in front, the keyboard in the pane that had it (where that pane is still held), and its file
    /// open, or none, as it was. None of it is noted as a place of its own.
    fn go_to_place(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        self.nav.restoring = true;
        if let Some(ix) = self.tabs.iter().position(|tab| tab.id == place.tab) {
            if ix != self.active {
                self.select_tab_at(ix, window, cx);
            }
            if self.tabs.get(ix).is_some_and(|tab| self.float.holds(tab, place.pane)) {
                self.focus_pane(place.pane, window, cx);
            }
        }
        match &place.file {
            Some(file) => {
                if self.preview_path().as_ref() != Some(file) {
                    self.preview_open(file, window, cx);
                }
            }
            None => self.preview_close(window, cx),
        }
        self.nav.restoring = false;
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(tab: u64) -> Place {
        Place { tab, pane: 1, file: None }
    }

    fn with_file(tab: u64, file: &str) -> Place {
        Place { tab, pane: 1, file: Some(PathBuf::from(file)) }
    }

    fn any_pane(_: u64) -> Option<PaneId> {
        None
    }

    fn walk(history: &mut History, tabs: &[u64]) {
        for tab in tabs {
            history.note(at(*tab), false, any_pane);
        }
    }

    fn all(_: &Place) -> bool {
        true
    }

    #[test]
    fn a_new_tab_is_a_new_place_and_the_same_tab_again_is_not() {
        let mut history = History::default();
        history.note(at(1), false, any_pane);
        history.note(at(1), false, any_pane);
        history.note(at(2), false, any_pane);
        history.note(at(2), false, any_pane);
        assert_eq!(history.len(), 2, "the keyboard given to a pane twice is one place");
    }

    #[test]
    fn back_and_forward_walk_the_places_and_stop_at_the_ends() {
        let mut history = History::default();
        walk(&mut history, &[1, 2, 3]);
        assert_eq!(history.back(&at(3), all), Some(at(2)));
        assert_eq!(history.back(&at(2), all), Some(at(1)));
        assert_eq!(history.back(&at(1), all), None, "nothing is before the first");
        assert_eq!(history.forward(&at(1), all), Some(at(2)));
        assert_eq!(history.forward(&at(2), all), Some(at(3)));
        assert_eq!(history.forward(&at(3), all), None, "and nothing after the last");
        assert_eq!(history.here(), Some(&at(3)));
    }

    #[test]
    fn a_place_come_to_by_hand_after_going_back_cuts_off_what_lay_forward() {
        let mut history = History::default();
        walk(&mut history, &[1, 2, 3]);
        history.back(&at(3), all);
        history.back(&at(2), all);
        history.note(at(4), false, any_pane);
        assert_eq!(history.len(), 2, "1 and 4: the places 2 and 3 are cut off");
        assert_eq!(history.forward(&at(4), all), None);
        assert_eq!(history.back(&at(4), all), Some(at(1)));
    }

    #[test]
    fn it_holds_sixty_four_places_and_lets_go_of_the_oldest() {
        let mut history = History::default();
        let tabs: Vec<u64> = (0..200).collect();
        walk(&mut history, &tabs);
        assert_eq!(history.len(), CAP);
        let mut gone = 0;
        let mut now = at(199);
        while let Some(place) = history.back(&now, all) {
            gone += 1;
            now = place;
        }
        assert_eq!(gone, CAP - 1, "every place that is held can be gone back to");
        assert_eq!(now, at(200 - CAP as u64), "and the oldest held is the 137th: the rest was let go of");
    }

    #[test]
    fn a_place_that_cannot_be_gone_to_is_passed_over_both_ways() {
        let mut history = History::default();
        walk(&mut history, &[1, 2, 3, 4]);
        let not_two_or_three = |place: &Place| place.tab != 2 && place.tab != 3;
        assert_eq!(history.back(&at(4), not_two_or_three), Some(at(1)), "the closed tabs are skipped");
        assert!(!history.can_back(&at(1), all), "and nothing is before the first place");
        assert_eq!(history.forward(&at(1), not_two_or_three), Some(at(4)));
        assert!(!history.can_forward(&at(4), all));
        assert!(history.can_back(&at(4), all));
        assert!(!history.can_back(&at(4), |_: &Place| false), "when none can be gone to there is no Back");
    }

    #[test]
    fn a_place_that_is_the_one_the_person_is_in_is_not_gone_back_to() {
        let mut history = History::default();
        walk(&mut history, &[1, 2, 1]);
        // The person is in tab 1 again (the third place): the second place is tab 2, and the first is tab 1, where he is.
        assert_eq!(history.back(&at(1), all), Some(at(2)));
        assert_eq!(history.back(&at(2), all), Some(at(1)));
        let mut again = History::default();
        walk(&mut again, &[1, 2, 1]);
        assert_eq!(again.back(&at(1), |place| place.tab != 2), None, "tab 2 is closed and the first place is the one he is in");
        assert_eq!(again.here(), Some(&at(1)), "the cursor did not move");
    }

    #[test]
    fn a_file_opened_is_a_place_of_its_own_and_a_file_shut_is_not() {
        let mut history = History::default();
        history.note(at(1), false, any_pane);
        history.note(with_file(1, "/p/a.rs"), true, any_pane);
        assert_eq!(history.len(), 2, "the file opened over a tab is a place");
        history.note(at(1), false, any_pane);
        assert_eq!(history.len(), 2, "shutting it is the same place without its file");
        assert_eq!(history.here(), Some(&at(1)));
        assert_eq!(history.back(&at(1), all), None, "the place before is the tab as it is: he is in it");
    }

    #[test]
    fn going_back_from_a_file_lands_on_the_tab_it_was_opened_in_and_forward_opens_the_file_again() {
        let mut history = History::default();
        history.note(at(1), false, any_pane);
        history.note(with_file(1, "/p/a.rs"), true, any_pane);
        assert_eq!(history.back(&with_file(1, "/p/a.rs"), all), Some(at(1)));
        assert_eq!(history.forward(&at(1), all), Some(with_file(1, "/p/a.rs")));
    }

    #[test]
    fn the_place_that_is_left_keeps_the_pane_the_keyboard_was_in() {
        let mut history = History::default();
        history.note(Place { tab: 1, pane: 3, file: None }, false, any_pane);
        // The keyboard was moved to pane 7 by a click, which noted nothing; the tab is then left.
        history.note(at(2), false, |tab| (tab == 1).then_some(7));
        assert_eq!(history.back(&at(2), all), Some(Place { tab: 1, pane: 7, file: None }));
    }

    #[test]
    fn the_first_place_of_a_window_with_no_history_is_noted_and_has_nowhere_to_go() {
        let mut history = History::default();
        assert!(history.here().is_none());
        assert_eq!(history.back(&at(1), all), None);
        assert_eq!(history.forward(&at(1), all), None);
        history.note(at(1), false, any_pane);
        assert_eq!(history.back(&at(1), all), None);
        assert_eq!(history.forward(&at(1), all), None);
    }

    #[test]
    fn a_window_that_goes_between_two_tabs_all_day_holds_no_more_than_the_cap() {
        let mut history = History::default();
        for round in 0..500 {
            history.note(at(1 + (round % 2)), false, any_pane);
        }
        assert_eq!(history.len(), CAP, "each change of tab is a place: the oldest go");
    }
}
