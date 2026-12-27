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

    /// How many places lie forward that `forward` would pass over in turn: the places the person is that many places back from.
    pub(super) fn places_forward(&self, now: &Place, mut usable: impl FnMut(&Place) -> bool) -> usize {
        (self.at + 1..self.places.len()).filter(|ix| !self.places[*ix].same_as(now) && usable(&self.places[*ix])).count()
    }

    /// The places that Back (`forward` false) or Forward would pass over in turn, the nearest first: the number of each in the list, and the place. The place the person is in (`now`) and the ones that
    /// `usable` says cannot be gone to are passed over by `back` and `forward`, and so they are not here.
    pub(super) fn ahead(&self, forward: bool, now: &Place, mut usable: impl FnMut(&Place) -> bool) -> Vec<(usize, Place)> {
        let range = if forward { self.at + 1..self.places.len() } else { 0..self.at.min(self.places.len()) };
        let mut found: Vec<(usize, Place)> = range.filter(|ix| !self.places[*ix].same_as(now) && usable(&self.places[*ix])).map(|ix| (ix, self.places[ix].clone())).collect();
        if !forward {
            found.reverse();
        }
        found
    }

    /// The cursor is put on the place with this number (a row of the list of places was picked), and the place is given back. None when the list has no such place, and the cursor stays.
    pub(super) fn jump(&mut self, ix: usize) -> Option<Place> {
        let place = self.places.get(ix)?.clone();
        self.at = ix;
        Some(place)
    }
}

/// Whether a place can be gone to: its tab is still open, and its file, if it has one, is still there. A file of another computer cannot
/// be looked at from here (`remote`), so it is taken to be there, and the window that opens it says if it is not.
fn usable(tabs: &[Tab], remote: bool, place: &Place) -> bool {
    tabs.iter().any(|tab| tab.id == place.tab) && place.file.as_ref().is_none_or(|file| remote || file_is_there(file))
}

/// Whether the file of a place is still there, as the folder that holds it says within a blink (`stuck_disk`): a press of Back asks it of the places in turn, and the badge of a run of steps asks it of all
/// the places forward in every frame that draws it, so a file on a mount that does not answer must hold neither. A folder that has not answered has not said that the file is gone: the place is taken to be there,
/// as a place of another computer is, and the window that opens it says if it is not.
fn file_is_there(file: &Path) -> bool {
    crate::stuck_disk::exists_in("place", file).unwrap_or(true)
}

/// What the window keeps for Back and Forward.
#[derive(Default)]
pub(super) struct Nav {
    pub(super) journal_return: Option<super::assistant_space::run_history::Return>,
    pub(super) history: History,
    /// The panes that had the keyboard, newest first: the list of Go to recent pane and Focus back (`pane_trail.rs`).
    pub(super) trail: super::pane_trail::Trail,
    /// A place is being gone to: the moves that this makes (the tab selected, the keyboard given to its pane, the file opened) are not
    /// new places.
    restoring: bool,
    /// What the capsule of Back and Forward keeps (`nav_buttons.rs`): the run of steps that its badge counts, and the half that is held down.
    pub(super) buttons: super::nav_buttons::Buttons,
    /// The pane that the chip of a quote was pressed in, or that a result found by the search (a task, a message, a session) was gone to from (`keep_the_way_back`), and the pane that it took the keyboard to (`open_quote_source`): a tab
    /// holds both, and a step from one pane to another is no place of the history, so Back goes to the first by this while the keyboard is still in the second (`quote_way_back`).
    pub(super) quote_return: Option<(PaneId, PaneId)>,
    /// The search that a message or a task was picked in (the page, whole, with its words, its filters, its row and how far it was scrolled), the pane that the Thread of that pick came to, and what was picked: Back brings
    /// the search in front again, once, while the keyboard is still in that pane (`search_way_back`) and the Thread of the pick is not another account's than the one in use now (`nav_go`).
    pub(super) search_return: Option<(Entity<Palette>, PaneId, Picked)>,
}

/// What a search was gone from, as much of it as Back needs to ask again whose Thread it was (`nav_go`).
pub(super) enum Picked {
    /// A message of the words of the Threads: its file says whose Thread it is.
    Message(Box<crate::session_index::Hit>),
    /// A task of an assistant, with the account that its row was pressed on (`AccountAtPress`; none where the row names no Thread and its agent is one that Cursio has no sessions of): the Thread of a task that
    /// only its record knows has no file of its own to say whose it is.
    Task(Option<crate::assistant_find::access::AccountAtPress>),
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
        if self.nav.journal_return.as_ref().is_some_and(|back| back.pane != here.pane) {
            self.nav.journal_return = None;
        }
        let tabs = &self.tabs;
        self.nav.history.note(here, opened, |id| tabs.iter().find(|tab| tab.id == id).map(|tab| tab.focused));
    }

    /// The pane that Back goes to first: where the chip of a quote was pressed, while the keyboard is still where the quote took it and that pane is still held by a tab.
    fn quote_way_back(&self) -> Option<PaneId> {
        let (from, to) = self.nav.quote_return?;
        let focused = self.tabs.get(self.active)?.focused;
        (focused == to && from != to && self.tabs.iter().any(|tab| self.float.holds(tab, from))).then_some(from)
    }

    /// A result that the search found (a task, a message or a session) took the keyboard from the pane `from` (its tab with it, as it was before the jump) to another pane of the same tab. The history does not note a step from pane to pane as a
    /// place, so Back is told where the person was, once, while the keyboard is still where the jump took it (`quote_way_back`). A jump to another tab is a place of the history already, and one that moved
    /// nobody (a result that was refused, or whose Thread is the pane that had the keyboard) leaves nothing to go back to.
    pub(super) fn keep_the_way_back(&mut self, from: Option<(u64, PaneId)>) {
        let Some((was_tab, was_pane)) = from else { return };
        let Some((now_tab, now_pane)) = self.tabs.get(self.active).map(|tab| (tab.id, tab.focused)) else { return };
        if now_tab == was_tab && now_pane != was_pane {
            self.nav.quote_return = Some((was_pane, now_pane));
        }
    }

    /// The search that Back brings in front: the one that a message or a task was picked in, while the keyboard is still in the pane that the Thread of the pick came to and nothing else is in front.
    fn search_way_back(&self) -> Option<Entity<Palette>> {
        let (page, pane, _) = self.nav.search_return.as_ref()?;
        let focused = self.tabs.get(self.active)?.focused;
        (focused == *pane && self.palette.is_none() && self.panes.contains_key(pane)).then(|| page.clone())
    }

    /// The Thread of the pane that has the keyboard, while a citation has taken its list to the passage that it cites and it has not come back (`ChatView::cite_back`).
    fn cite_way_back(&self, cx: &gpui_kit::App) -> Option<Entity<ChatView>> {
        let focused = self.tabs.get(self.active)?.focused;
        let pane = self.panes.get(&focused)?;
        let chat = pane.chat.as_ref().filter(|_| pane.shows_chat())?;
        chat.read(cx).cite_returns().then(|| chat.clone())
    }

    /// `nav_can`, with the way back that the Thread in front keeps counted: a link or a row of the line under the last row took its list away, and Back puts it where it stood (`cite_way_back`), though
    /// the window has no other place to go to. What the capsule of Back and the palette ask.
    pub(super) fn nav_can_here(&self, forward: bool, cx: &gpui_kit::App) -> bool {
        (!forward && (self.history_back_here() || self.cite_way_back(cx).is_some() || self.task_way_back(cx).is_some())) || self.nav_can(forward)
    }

    /// Whether Back (`forward` false) or Forward has a place to go to, for the palette.
    pub(super) fn nav_can(&self, forward: bool) -> bool {
        if !forward && (self.quote_way_back().is_some() || self.search_way_back().is_some()) {
            return true;
        }
        let Some(now) = self.place_now() else { return false };
        let (tabs, remote) = (&self.tabs, self.machine.is_some() || self.far.is_some());
        let usable = |place: &Place| usable(tabs, remote, place);
        if forward { self.nav.history.can_forward(&now, usable) } else { self.nav.history.can_back(&now, usable) }
    }

    /// The ids of the tabs that are in the project that the tab `id` is in; none when that tab is in no project, so that `Back in project` has no place to go to from a tab of none.
    fn tabs_of_the_project_of(&self, id: u64) -> Vec<u64> {
        let Some(root) = self.tabs.iter().find(|tab| tab.id == id).and_then(|tab| self.tab_group(tab)) else { return Vec::new() };
        self.tabs.iter().filter(|tab| self.tab_group(tab) == Some(root)).map(|tab| tab.id).collect()
    }

    /// Whether `Back in project` has a place to go to, for the palette: the same question `Back` asks of the places, and only of the places in the tabs of the project that the tab in front is in.
    pub(super) fn nav_can_in_project(&self) -> bool {
        let Some(now) = self.place_now() else { return false };
        let of_the_project = self.tabs_of_the_project_of(now.tab);
        let (tabs, remote) = (&self.tabs, self.machine.is_some() || self.far.is_some());
        self.nav.history.can_back(&now, |place: &Place| usable(tabs, remote, place) && of_the_project.contains(&place.tab))
    }

    /// How many places back the person is: the places that Forward would pass over, which is none at the newest place (b5274, `place_back.rs`).
    pub(super) fn places_back(&self) -> usize {
        let Some(now) = self.place_now() else { return 0 };
        let (tabs, remote) = (&self.tabs, self.machine.is_some() || self.far.is_some());
        self.nav.history.places_forward(&now, |place| usable(tabs, remote, place))
    }

    /// Back to the place before this one, or Forward to the place after (`⌥⌘[`, `⌥⌘]`). With nowhere to go the window says so.
    pub(super) fn nav_go(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !forward && self.history_back_here() {
            self.return_to_history(window, cx);
            return;
        }
        // A message or a task that the search found took the person to its Thread: Back is the search as it was left, once. Unless the account moved since: the search holds what the other account said, it is not
        // brought back, and Back is the place before.
        if !forward && let Some(page) = self.search_way_back() {
            let picked = self.nav.search_return.take().map(|(_, _, picked)| picked);
            let another = match &picked {
                Some(Picked::Message(hit)) => self.is_of_another_account(hit),
                Some(Picked::Task(on)) => on.as_ref().is_some_and(|on| on.turned()),
                None => false,
            };
            if !another {
                self.reopen_search(page, window, cx);
                return;
            }
        }
        // A quote that was pressed took the person to the Thread it came from: Back is the pane it was pressed in, once.
        if !forward && let Some(from) = self.quote_way_back() {
            self.nav.quote_return = None;
            self.reveal(from, window, cx);
            return;
        }
        // A citation took the list of the Thread in front to its source: Back is where the list and the keyboard were, once.
        if !forward && let Some(chat) = self.cite_way_back(cx) {
            chat.update(cx, |chat, cx| chat.cite_back(window, cx));
            return;
        }
        if !forward && let Some(chat) = self.task_way_back(cx) {
            chat.update(cx, |chat, cx| chat.show_space(cx));
            self.focus_current(window, cx);
            return;
        }
        self.nav_walk(forward, false, window, cx);
    }

    /// `Back in project` (Rex Beta's `Go Back One Tab in Session`): Back, passing over the places that are in the tabs of another project than the one the tab in front is in. It is one history and not a second:
    /// the cursor is put on the place that is found, so Forward comes back over the places that were passed.
    pub(super) fn nav_go_in_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.nav_walk(false, true, window, cx);
    }

    /// `nav_go`, and `Back in project` (`in_project`): the places that count are those whose tab is in the project of the tab in front.
    fn nav_walk(&mut self, forward: bool, in_project: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(now) = self.place_now() else { return };
        // What the person did since the last note (a pane clicked, a file shut) is part of where he is.
        self.note_place(false);
        let of_the_project = in_project.then(|| self.tabs_of_the_project_of(now.tab));
        let found = {
            let (tabs, remote) = (&self.tabs, self.machine.is_some() || self.far.is_some());
            let usable = |place: &Place| usable(tabs, remote, place) && of_the_project.as_ref().is_none_or(|ids| ids.contains(&place.tab));
            if forward { self.nav.history.forward(&now, usable) } else { self.nav.history.back(&now, usable) }
        };
        // A press that goes nowhere is a press of the run all the same: it holds the badge, and adds no step to it.
        self.nav.buttons.walk.press(widgets::now(), found.is_some());
        self.keep_walk_badge(cx);
        let Some(place) = found else {
            let said = if in_project {
                tr!("Nothing to go back to in this project")
            } else if forward {
                tr!("Nothing to go forward to")
            } else {
                tr!("Nothing to go back to")
            };
            self.say_here(said.to_string(), false, cx);
            return;
        };
        self.go_to_place(place, window, cx);
    }

    /// The places that a hold on Back (`forward` false) or on Forward lists, the nearest first: the number of each in the history, the name of its tab, and under it where in the tab it was: the
    /// pane that had the keyboard (named where the tab has several) and the file that was open over it, or the folder of the tab where there is nothing else to say.
    pub(super) fn nav_rows(&self, forward: bool, cx: &gpui_kit::App) -> Vec<(usize, String, String)> {
        let Some(now) = self.place_now() else { return Vec::new() };
        let (tabs, remote) = (&self.tabs, self.machine.is_some() || self.far.is_some());
        self.nav
            .history
            .ahead(forward, &now, |place| usable(tabs, remote, place))
            .into_iter()
            .filter_map(|(index, place)| {
                let at = self.tabs.iter().position(|tab| tab.id == place.tab)?;
                let (name, folder) = self.tab_label(at, cx);
                let panes = self.tabs[at].root.leaves();
                let mut parts: Vec<String> = Vec::new();
                if panes.len() > 1 && panes.contains(&place.pane) {
                    parts.push(self.pane_name(place.pane, cx));
                }
                if let Some(file) = place.file.as_ref().and_then(|file| file.file_name()) {
                    parts.push(file.to_string_lossy().into_owned());
                }
                if parts.is_empty() {
                    parts.extend(folder);
                }
                Some((index, name, parts.join(" \u{b7} ")))
            })
            .collect()
    }

    /// A row of the list of places was picked: the menu goes and the person is in that place, as if the presses that lead to it had been made (the run counts it as one step).
    pub(super) fn nav_menu_do(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        // The keyboard goes back to the pane that has it, which notes where the person is now (`focus_current`), so that the place that is left keeps the pane it had.
        self.focus_current(window, cx);
        let Some(place) = self.nav.history.jump(index) else { return };
        self.go_to_place(place, window, cx);
        self.nav.buttons.walk.press(widgets::now(), true);
        self.keep_walk_badge(cx);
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

    /// The numbers of the places that a list of rows names.
    fn numbers(rows: &[(usize, Place)]) -> Vec<usize> {
        rows.iter().map(|(ix, _)| *ix).collect()
    }

    #[test]
    fn the_places_that_a_hold_lists_are_the_ones_a_press_would_pass_nearest_first_and_a_tab_that_was_in_twice_is_two_rows() {
        let mut history = History::default();
        walk(&mut history, &[1, 2, 3, 2, 4, 5]);
        let back = history.ahead(false, &at(5), all);
        assert_eq!(back.iter().map(|(_, place)| place.tab).collect::<Vec<_>>(), [4, 2, 3, 2, 1], "the nearest first");
        assert_eq!(numbers(&back), [4, 3, 2, 1, 0]);
        assert!(history.ahead(true, &at(5), all).is_empty(), "nothing lies after the last place, so Forward has no list");
        // A closed tab is passed over, as `back` passes it over.
        let not_three = |place: &Place| place.tab != 3;
        assert_eq!(numbers(&history.ahead(false, &at(5), not_three)), [4, 3, 1, 0]);
        assert_eq!(history.back(&at(5), not_three).map(|place| place.tab), Some(4), "and the nearest of the list is where a press goes");
    }

    #[test]
    fn a_row_of_the_list_puts_the_cursor_on_its_place_and_both_ways_have_places_from_the_middle() {
        let mut history = History::default();
        walk(&mut history, &[1, 2, 3, 2, 4, 5]);
        assert_eq!(history.jump(2), Some(at(3)), "the place that the third row names");
        assert_eq!(history.here(), Some(&at(3)));
        assert_eq!(numbers(&history.ahead(false, &at(3), all)), [1, 0], "back from there: the two before it, the nearest first");
        assert_eq!(numbers(&history.ahead(true, &at(3), all)), [3, 4, 5], "and forward the three after it, the nearest first");
        // The place that is the one the person is in is not a row, wherever it stands in the list.
        assert_eq!(numbers(&history.ahead(true, &at(2), all)), [4, 5], "the fourth place is tab 2, where he is");
        assert_eq!(history.jump(9), None, "a number that the list has not is no place");
        assert_eq!(history.here(), Some(&at(3)), "and the cursor stayed");
    }

    #[test]
    fn a_file_in_a_folder_that_does_not_answer_is_taken_to_be_there_and_holds_no_press() {
        use crate::testkit::stuck_disk::{hold_out, until_back};
        let dir = crate::testkit::scratch::fresh("nav-stuck");
        let (here, gone) = (dir.join("here.rs"), dir.join("gone.rs"));
        std::fs::write(&here, "fn main() {}\n").unwrap();
        assert!(file_is_there(&here), "the disk answers: the file is there");
        assert!(!file_is_there(&gone), "and the file that is not is not");
        // The folder that holds the files stops answering.
        let place = crate::stuck_disk::place_of("place", &dir);
        let release = hold_out(&place);
        let began = std::time::Instant::now();
        assert!(file_is_there(&gone), "a folder that has not answered has not said that the file is gone");
        assert!(file_is_there(&here));
        assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_millis(500)), "the press was held by a disk that does not answer");
        release.send(()).unwrap();
        until_back(&place);
        assert!(!file_is_there(&gone), "and once the folder has answered a file that is gone is gone");
    }
}
