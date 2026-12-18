//! The places of Settings that a person has been to, to walk back and forward over (`build104` t3: the two quiet buttons at the left of the head,
//! `settings-back` and `settings-forward`, and ⌘[ and ⌘] in the window). It is a list in memory and nothing of it is written: a window that
//! opens again starts with one place. A page reached by the search is a visit as a press on the sidebar is, because both go through `go`.
//!
//! A place is more than a page: it is how the person left it, so that Back puts the window where it was. What stood in the search (the results of it are what Back comes to after a row
//! was opened from them), the line the keyboard was on in them, how far the body was scrolled, the part of the page that stood (the agent whose page was open) and the row that a
//! search or a door took the window to. The state of a place is taken when it is LEFT (`keep`), never as it is typed or focused, so a search that is typed letter by letter, or a field
//! that is entered and left, adds nothing to the list: only a way to another place does (`arrive`).

use super::*;

/// What a visit has changed, to list and to put back. The window's strip and tray of it are `changed.rs`.
pub(super) mod changes;

/// The most places kept. The 33rd visit lets the oldest go, so a long afternoon in Settings never grows the list.
pub(super) const MOST: usize = 32;

/// The part of a page that stands, where a page has parts that a walk back has to put back. A page that is one page has none (`Whole`); its folds are the window's own and stay as they were.
/// A page with parts of its own adds ONE variant at the END, and says in `SettingsView::section_now` and `SettingsView::stand_in_section` how its part is read and put back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Section {
    #[default]
    Whole,
    /// The Agents tab and its selected agent travel together through Back and Forward.
    Agent(agent_card::Tab, Option<crate::vendors::VendorId>),
}

/// One place of the walk: a page, and how the person left it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Place {
    pub(super) page: Page,
    /// The row that a search or a door took the window to, by the title the page says it with: it is lit again (where it stands, without moving the page) where the place is walked to.
    pub(super) target: Option<&'static str>,
    /// What was typed in the search when the place was left. Not empty, the place is the results of it.
    pub(super) query: String,
    /// The line of those results that the keyboard was on.
    pub(super) cursor: usize,
    /// How far the body was scrolled, in the scroller's own number: zero at the top, below it negative.
    pub(super) scroll: f32,
    pub(super) section: Section,
}

impl Place {
    /// A place that was just reached: the top of `page`, or the row `target` of it.
    fn reached(page: Page, target: Option<&'static str>) -> Self {
        Place { page, target, query: String::new(), cursor: 0, scroll: 0.0, section: Section::Whole }
    }

    /// Whether the person was looking at the results of a search when they left.
    pub(super) fn is_results(&self) -> bool {
        !self.query.trim().is_empty()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Visits {
    places: Vec<Place>,
    /// Which of `places` is the one the window shows. It is the last one until the person has walked back.
    at: usize,
}

impl Visits {
    /// A window that has just opened on `first`.
    pub(super) fn new(first: Page) -> Self {
        Visits { places: vec![Place::reached(first, None)], at: 0 }
    }

    /// The person went to `page`, as a press on the sidebar goes: the top of it (`arrive` has the rest).
    #[cfg(test)]
    pub(super) fn visit(&mut self, page: Page) {
        self.arrive(page, None);
    }

    /// The person went to `page`, to its row `target` where a search or a door named one: it is the newest place, and what was ahead of the place they stood in is gone (the way a
    /// browser's Forward is, after a new link). Where they already are is no new place: the page that is shown (a second press on the same row of the sidebar), or the row of it that was gone to
    /// already. A way out of the results of a search is always one, even to the page that stood under them, because Back is how those results come again. Whether a place was added.
    pub(super) fn arrive(&mut self, page: Page, target: Option<&'static str>) -> bool {
        let here = &mut self.places[self.at];
        let same = here.page == page && !here.is_results() && (target.is_none() || here.target == target);
        if same {
            // The top of the page that is shown is what a press on it asks for: the row that was gone to is behind it now.
            if target.is_none() {
                here.target = None;
            }
            return false;
        }
        self.places.truncate(self.at + 1);
        self.places.push(Place::reached(page, target));
        if self.places.len() > MOST {
            self.places.remove(0);
        }
        self.at = self.places.len() - 1;
        true
    }

    /// How the place that is being left stood, said just before the way out of it is taken: what was in the search, the line the keyboard was on, how far the body was scrolled and the part of
    /// the page that stood. This is the only time any of it is written, so a person who types or enters a field makes no entry.
    pub(super) fn keep(&mut self, query: String, cursor: usize, scroll: f32, section: Section) {
        let here = &mut self.places[self.at];
        here.query = query;
        here.cursor = cursor;
        here.scroll = scroll;
        here.section = section;
    }

    /// The place the window shows.
    pub(super) fn here(&self) -> &Place {
        &self.places[self.at]
    }

    /// Whether there is a place before this one: Back is off at the first.
    pub(super) fn can_back(&self) -> bool {
        self.at > 0
    }

    /// Whether there is a place after this one: Forward is off until the person has walked back.
    pub(super) fn can_forward(&self) -> bool {
        self.at + 1 < self.places.len()
    }

    /// One step back: the page of the place that is now the one (`here` has the rest of it), or none at the first place (and nothing moves).
    pub(super) fn back(&mut self) -> Option<Page> {
        if !self.can_back() {
            return None;
        }
        self.at -= 1;
        self.places.get(self.at).map(|place| place.page)
    }

    /// One step forward: the page of the place that is now the one, or none at the last (and nothing moves).
    pub(super) fn forward(&mut self) -> Option<Page> {
        if !self.can_forward() {
            return None;
        }
        self.at += 1;
        self.places.get(self.at).map(|place| place.page)
    }

    /// How many places are kept, for a test.
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.places.len()
    }
}

impl Visits {
    /// For the scripts: how many places are kept and which way there is to go.
    pub(super) fn told(&self) -> String {
        let word = |yes: bool| if yes { "yes" } else { "no" };
        format!("  pages visited: {}, back {}, forward {}\n", self.places.len(), word(self.can_back()), word(self.can_forward()))
    }
}

/// How a page is opened, for what the walk over the places has to know of it.
pub(super) enum Way {
    /// A press on a page of the list, or a door that names a page and no row.
    Page,
    /// A search or a door that names a row of the page: the row is a part of the place.
    Row(&'static str),
    /// Back or Forward: the place that the walk came to, which is put back as it was left. The place that was left was kept before the walk moved.
    Walk(Place),
}

/// Which way a key walks over the places that were visited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Walk {
    Back,
    Forward,
}

/// The keys that walk back over the places, and forward: the keys of a browser's history on the system the window runs on, `⌘[` and `⌘]` on a Mac and `Alt+Left` and
/// `Alt+Right` on a PC (`walk_of` is what `key_down` of the window reads, and the buttons' tips say them).
pub(super) fn back_keys() -> &'static str {
    crate::keymap::live::chord_or("\u{2318}[", "alt-left")
}

pub(super) fn forward_keys() -> &'static str {
    crate::keymap::live::chord_or("\u{2318}]", "alt-right")
}

/// The way that `key` walks with `held` down, for a window of a PC (`pc`) or not, and none for a key that is not one of the two. A Mac's are the bare Command with a bracket; a
/// PC's are the bare Alt with the left or the right arrow, which every browser and Explorer on Windows read the same way. (The windows of Settings have none of the panes' moves,
/// so Alt with an arrow is nobody else's there.)
pub(super) fn walk_of(pc: bool, key: &str, held: &gpui_kit::Modifiers) -> Option<Walk> {
    let (back, forward, alone) = if pc {
        ("left", "right", held.alt && !held.control && !held.platform && !held.shift)
    } else {
        ("[", "]", crate::keymap::windows::secondary_alone_as(false, held))
    };
    if !alone {
        None
    } else if key == back {
        Some(Walk::Back)
    } else if key == forward {
        Some(Walk::Forward)
    } else {
        None
    }
}

impl SettingsView {
    /// One step back over the places that were visited, if there is one (the button `settings-back`, and ⌘[). The place that is left is kept as it stands (its search, its line, its scroll),
    /// the one that is walked to is put back as it was kept, and `go_to` does not count it as a new visit because it is the one the list stands on.
    pub(super) fn visit_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.visits.can_back() {
            return;
        }
        self.keep_place(cx);
        if let Some(page) = self.visits.back() {
            let place = self.visits.here().clone();
            self.go_to(page, Way::Walk(place), window, cx);
        }
    }

    /// One step forward, if there is one (the button `settings-forward`, and ⌘]).
    pub(super) fn visit_forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.visits.can_forward() {
            return;
        }
        self.keep_place(cx);
        if let Some(page) = self.visits.forward() {
            let place = self.visits.here().clone();
            self.go_to(page, Way::Walk(place), window, cx);
        }
    }

    /// Back or Forward by a key: the same step as the button, and a place that has a row has the keyboard brought to it, as a Return on a result brings it (`arrival.rs`). The button
    /// leaves the keyboard where it was.
    pub(super) fn walk_by_key(&mut self, walk: Walk, window: &mut Window, cx: &mut Context<Self>) {
        self.arrival.armed = true;
        match walk {
            Walk::Back => self.visit_back(window, cx),
            Walk::Forward => self.visit_forward(window, cx),
        }
        self.arrival.armed = false;
    }

    /// How the place the window shows stands, written down as it is about to be left (`Visits::keep`).
    pub(super) fn keep_place(&mut self, cx: &mut Context<Self>) {
        let query = self.search.read(cx).text().to_string();
        let scroll = f32::from(self.scroll.offset().y);
        let section = self.section_now();
        self.visits.keep(query, self.cursor, scroll, section);
    }

    /// The part of the page that stands now, for the place to say.
    fn section_now(&self) -> Section {
        match self.page {
            Page::Agents => Section::Agent(self.catalogue.agent_page.tab(), self.catalogue.agent_page.selected_vendor()),
            _ => Section::Whole,
        }
    }

    /// A place that the walk came to, put back as it was left: the part of the page, then the search with its results and the line the keyboard was on, or else the row that was gone to,
    /// lit again where it stands, and last how far the body was scrolled. The row is looked for among what the page lists now: a row that a setting hid since (it stands only while another
    /// is on) leaves the page open and lights nothing, as a door of the palette does.
    pub(super) fn restore_place(&mut self, place: &Place, window: &mut Window, cx: &mut Context<Self>) {
        match place.section {
            Section::Agent(tab, vendor) if place.page == Page::Agents => self.agent_page_show(tab, vendor, window, cx),
            _ => {}
        }
        if place.is_results() {
            self.search.update(cx, |field, cx| field.preset(&place.query, window, cx));
            self.filters_look(true, cx);
            self.cursor = place.cursor;
            // The keys of the results (the arrows, Return) are the search's: the keyboard is there, as it was when they were found.
            if !self.sheet {
                let typing = self.search.read(cx).focus.clone();
                window.focus(&typing, cx);
            }
        } else if let Some(title) = place.target {
            // Tools is two tabs: a row is put back on the tab that has it, whichever tab the page was left on since.
            if place.page == Page::Tools {
                self.tools_tab_for_row(title);
            }
            let group = self.searchable_of(place.page).into_iter().find(|(shown, ..)| *shown == title).map(|(_, _, _, group)| group);
            if let Some(group) = group {
                self.expanded_advanced.extend(group);
                self.flash_row(place.page, title, true, cx);
                // A key that walked here has the keyboard brought to the row again (`walk_by_key`).
                self.arrive_by_key(place.page, title, cx);
            }
        }
        self.scroll.set_offset(point(px(0.0), px(place.scroll)));
    }

    /// The two quiet buttons at the left of the head, the halves of the capsule that the head draws round them (`page_head`), drawn as the halves of the first window's capsule of
    /// the same two steps are (`workspace::nav_buttons`: the bar's button in a plate, the small chevron). Back is off at the first place of the window and Forward until the person has
    /// walked back; a press on one that is off does nothing.
    pub(super) fn visit_buttons(&self, cx: &mut Context<Self>) -> [AnyElement; 2] {
        let theme = self.theme;
        let back = named(
            controls::bar_button("settings-back", assets::CHEVRON_LEFT, theme)
                .in_plate(true)
                .icon_size(controls::ICON_SMALL)
                .disabled(!self.visits.can_back())
                .tip(tr!("Back"), Some(back_keys()))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.visit_back(window, cx))),
            || "settings-back".to_string(),
        );
        let forward = named(
            controls::bar_button("settings-forward", assets::CHEVRON_RIGHT, theme)
                .in_plate(true)
                .icon_size(controls::ICON_SMALL)
                .disabled(!self.visits.can_forward())
                .tip(tr!("Forward"), Some(forward_keys()))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.visit_forward(window, cx))),
            || "settings-forward".to_string(),
        );
        [back.into_any_element(), forward.into_any_element()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_window_has_one_page_and_neither_button_is_on() {
        let visits = Visits::new(Page::Appearance);
        assert!(!visits.can_back() && !visits.can_forward());
        assert_eq!(visits.len(), 1);
    }

    #[test]
    fn back_and_forward_walk_the_pages_in_the_order_they_were_visited() {
        let mut visits = Visits::new(Page::Appearance);
        visits.visit(Page::Terminal);
        visits.visit(Page::Agents);
        assert!(visits.can_back() && !visits.can_forward());
        assert_eq!(visits.back(), Some(Page::Terminal));
        assert_eq!(visits.back(), Some(Page::Appearance));
        assert_eq!(visits.back(), None, "Back is off at the first page, and nothing moves");
        assert!(!visits.can_back() && visits.can_forward());
        assert_eq!(visits.forward(), Some(Page::Terminal));
        assert_eq!(visits.forward(), Some(Page::Agents));
        assert_eq!(visits.forward(), None, "Forward is off at the last");
    }

    #[test]
    fn a_new_visit_after_walking_back_drops_what_was_ahead() {
        let mut visits = Visits::new(Page::Appearance);
        visits.visit(Page::Terminal);
        visits.visit(Page::Agents);
        visits.back();
        visits.back();
        visits.visit(Page::About);
        assert!(!visits.can_forward(), "the pages that were ahead are gone");
        assert_eq!(visits.back(), Some(Page::Appearance));
        assert_eq!(visits.forward(), Some(Page::About));
    }

    #[test]
    fn the_page_that_is_shown_is_no_visit_and_a_revisit_is() {
        let mut visits = Visits::new(Page::Appearance);
        visits.visit(Page::Appearance);
        assert_eq!(visits.len(), 1, "a press on the page that is open adds nothing");
        visits.visit(Page::Terminal);
        visits.visit(Page::Appearance);
        assert_eq!(visits.len(), 3, "a page that was visited before is a visit again");
        assert_eq!(visits.back(), Some(Page::Terminal));
    }

    #[test]
    fn thirty_two_are_kept_and_the_oldest_goes_first() {
        let mut visits = Visits::new(Page::Appearance);
        // Two pages that take turns, so that every press is a visit: 200 of them.
        for press in 0..200 {
            visits.visit(if press % 2 == 0 { Page::Terminal } else { Page::Agents });
        }
        assert_eq!(visits.len(), MOST);
        assert_eq!(visits.places.first().map(|place| place.page), Some(Page::Terminal), "the first page of the window went long ago");
        assert_eq!(visits.places.last().map(|place| place.page), Some(Page::Agents));
        let mut steps = 0;
        while visits.back().is_some() {
            steps += 1;
        }
        assert_eq!(steps, MOST - 1, "from the newest to the oldest that is kept");
    }

    #[test]
    fn every_page_can_be_visited_once_and_walked_back_over_in_the_order_it_was_reached() {
        // Mended to the new fact (build242): slot 0 of `ALL` is General now and was Appearance. The walk does not name the first page, it takes
        // whichever stands there and walks the others after it, so it holds for either.
        let mut visits = Visits::new(Page::ALL[0]);
        for page in Page::ALL.iter().skip(1) {
            visits.visit(*page);
        }
        let mut walked = Vec::new();
        while let Some(page) = visits.back() {
            walked.push(page);
        }
        let mut expected: Vec<Page> = Page::ALL[..Page::ALL.len() - 1].to_vec();
        expected.reverse();
        assert_eq!(walked, expected);
    }

    /// The row that a search went to is a part of the place it reached, and what stood in the search when it was left is a part of the place it was left from: Back comes to the results,
    /// Forward to the row.
    #[test]
    fn a_row_opened_from_the_results_of_a_search_is_one_place_and_back_comes_to_the_results() {
        let mut visits = Visits::new(Page::General);
        // Typing is no visit: the state of the place is written only as it is left.
        visits.keep("font".to_string(), 2, -120.0, Section::Whole);
        assert!(visits.arrive(Page::Terminal, Some("Terminal font")), "a row of another page is a place");
        assert_eq!(visits.len(), 2);
        assert_eq!(visits.here().target, Some("Terminal font"));
        assert_eq!(visits.back(), Some(Page::General));
        let origin = visits.here();
        assert_eq!((origin.query.as_str(), origin.cursor, origin.scroll), ("font", 2, -120.0), "the search, its line and its scroll are as they were left");
        assert!(origin.is_results());
        assert_eq!(visits.forward(), Some(Page::Terminal));
        assert_eq!(visits.here().target, Some("Terminal font"), "the row that was gone to is the place's own");
    }

    /// A row of the page that is open is a place when the person came to it from results (Back brings the results again) or when it is another row; the same row asked for again is not.
    #[test]
    fn a_row_of_the_page_that_is_shown_is_a_place_only_when_it_adds_a_way_back() {
        let mut visits = Visits::new(Page::General);
        assert!(!visits.arrive(Page::General, None), "the page that is shown is no place");
        assert!(visits.arrive(Page::General, Some("Display language")), "a row of it is another place");
        assert!(!visits.arrive(Page::General, Some("Display language")), "the same row again is none");
        assert!(visits.arrive(Page::General, Some("Open at login")), "another row is one");
        assert_eq!(visits.len(), 3);
        // A press on the page itself is the top of it: the row is left behind, and nothing is added.
        assert!(!visits.arrive(Page::General, None));
        assert_eq!(visits.here().target, None);
        assert_eq!(visits.len(), 3);
        // From the results of a search a way out is always a place, even to the page that stood under them.
        visits.keep("login".to_string(), 0, 0.0, Section::Whole);
        assert!(visits.arrive(Page::General, Some("Open at login")));
        assert_eq!(visits.len(), 4);
        assert_eq!(visits.back(), Some(Page::General));
        assert_eq!(visits.here().query, "login", "Back comes to what was typed");
    }

    /// Typing, entering a field and leaving it write no place: only `arrive` does, and `keep` only changes how the place that is shown stands.
    #[test]
    fn keeping_how_a_place_stands_adds_no_place_however_often_it_is_kept() {
        let mut visits = Visits::new(Page::Terminal);
        for typed in ["f", "fo", "fon", "font"] {
            visits.keep(typed.to_string(), 0, 0.0, Section::Whole);
        }
        assert_eq!(visits.len(), 1);
        assert!(!visits.can_back() && !visits.can_forward());
        assert_eq!(visits.here().query, "font", "the last is what stands");
    }

    /// Walking back and then going somewhere else is a new branch: what was ahead is gone, as a browser has it, and the places before the branch keep how they were left.
    #[test]
    fn a_new_way_after_walking_back_cuts_the_branch_and_keeps_the_places_before_it() {
        let mut visits = Visits::new(Page::General);
        visits.keep(String::new(), 0, -40.0, Section::Whole);
        visits.arrive(Page::Terminal, Some("Terminal font"));
        visits.keep(String::new(), 0, -300.0, Section::Whole);
        visits.arrive(Page::Agents, None);
        assert_eq!(visits.back(), Some(Page::Terminal));
        assert_eq!(visits.back(), Some(Page::General));
        visits.arrive(Page::About, None);
        assert!(!visits.can_forward(), "the branch that was ahead is gone");
        assert_eq!(visits.len(), 2);
        assert_eq!(visits.back(), Some(Page::General));
        assert_eq!(visits.here().scroll, -40.0, "the place before the branch is as it was left");
    }

    /// A selected agent survives a visit to a tab shared by all agents.
    #[test]
    fn the_part_of_a_page_that_stood_is_kept_with_the_place() {
        let mut visits = Visits::new(Page::Agents);
        let agent = crate::vendors::VendorId::ALL.first().copied();
        visits.keep(String::new(), 0, 0.0, Section::Agent(agent_card::Tab::Workers, agent));
        visits.arrive(Page::General, None);
        assert_eq!(visits.back(), Some(Page::Agents));
        assert_eq!(visits.here().section, Section::Agent(agent_card::Tab::Workers, agent));
    }

    fn held(control: bool, alt: bool, shift: bool, platform: bool) -> gpui_kit::Modifiers {
        gpui_kit::Modifiers { control, alt, shift, platform, function: false }
    }

    /// A Mac walks with the bare Command and a bracket, and a PC with the bare Alt and the left or the right arrow, as a browser does: and the other system's key is none of it.
    #[test]
    fn a_mac_walks_with_command_and_the_brackets_and_a_pc_with_alt_and_the_arrows() {
        let (command, alt) = (held(false, false, false, true), held(false, true, false, false));
        assert_eq!(walk_of(false, "[", &command), Some(Walk::Back));
        assert_eq!(walk_of(false, "]", &command), Some(Walk::Forward));
        assert_eq!(walk_of(true, "left", &alt), Some(Walk::Back));
        assert_eq!(walk_of(true, "right", &alt), Some(Walk::Forward));
        // The keys of the other system, and the arrows of a Mac and the brackets of a PC, are nobody's here.
        assert_eq!(walk_of(false, "left", &alt), None);
        assert_eq!(walk_of(true, "[", &held(true, false, false, false)), None, "a PC's Ctrl and the bracket is not the history");
        assert_eq!(walk_of(true, "[", &alt), None);
        assert_eq!(walk_of(false, "[", &held(true, false, false, false)), None, "a Mac's Control and the bracket is not the history");
        // Nothing else held: with Shift, Control or the Windows key it is another chord (Alt with Shift and the arrow selects in a field).
        assert_eq!(walk_of(true, "left", &held(false, true, true, false)), None);
        assert_eq!(walk_of(true, "left", &held(true, true, false, false)), None);
        assert_eq!(walk_of(true, "left", &held(false, true, false, true)), None);
        assert_eq!(walk_of(true, "left", &gpui_kit::Modifiers::none()), None);
        assert_eq!(walk_of(false, "[", &held(false, false, true, true)), None);
    }

    /// The tips of the two buttons say what the window reads: nothing of a Mac's on a PC.
    #[test]
    fn the_tips_of_back_and_forward_say_the_keys_of_the_system_and_not_a_macs_on_a_pc() {
        assert_eq!((back_keys(), forward_keys()), ("\u{2318}[", "\u{2318}]"), "a test is a Mac's window");
        crate::keymap::windows::as_a_pc(|| {
            assert_eq!((back_keys(), forward_keys()), ("Alt+Left", "Alt+Right"));
        });
    }

    /// The keys that the tips say are the ones that `walk_of` reads: the chord of a tip, parsed, is the press that walks.
    #[test]
    fn the_keys_of_a_pcs_tips_are_the_presses_that_walk() {
        let alt = held(false, true, false, false);
        crate::keymap::windows::as_a_pc(|| {
            for (said, key, walk) in [(back_keys(), "left", Walk::Back), (forward_keys(), "right", Walk::Forward)] {
                assert!(said.starts_with("Alt+"), "{said}");
                assert!(said.to_lowercase().ends_with(key), "{said} is the {key} arrow");
                assert_eq!(walk_of(true, key, &alt), Some(walk));
            }
        });
    }
}
