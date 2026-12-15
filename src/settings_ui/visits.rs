//! The pages of Settings that a person has been to, to walk back and forward over (`build104` t3: the two quiet buttons at the left of the head,
//! `settings-back` and `settings-forward`, and ⌘[ and ⌘] in the window). It is a list in memory and nothing of it is written: a window that
//! opens again starts with one page. A page reached by the search is a visit as a press on the sidebar is, because both go through `go`.

use super::*;

/// What a visit has changed, to list and to put back. Built for tests until the view keeps one (the module says how).
#[cfg(test)]
pub(super) mod changes;

/// The most pages kept. The 33rd visit lets the oldest go, so a long afternoon in Settings never grows the list.
pub(super) const MOST: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Visits {
    pages: Vec<Page>,
    /// Which of `pages` is the page the window shows. It is the last one until the person has walked back.
    at: usize,
}

impl Visits {
    /// A window that has just opened on `first`.
    pub(super) fn new(first: Page) -> Self {
        Visits { pages: vec![first], at: 0 }
    }

    /// The person went to `page`: it is the newest visit, and what was ahead of the place they stood in is gone (the way a browser's Forward
    /// is, after a new link). Going to the page that is shown already is no visit, so a second press on the same row of the sidebar adds nothing.
    pub(super) fn visit(&mut self, page: Page) {
        if self.pages.get(self.at) == Some(&page) {
            return;
        }
        self.pages.truncate(self.at + 1);
        self.pages.push(page);
        if self.pages.len() > MOST {
            self.pages.remove(0);
        }
        self.at = self.pages.len() - 1;
    }

    /// Whether there is a page before this one: Back is off at the first.
    pub(super) fn can_back(&self) -> bool {
        self.at > 0
    }

    /// Whether there is a page after this one: Forward is off until the person has walked back.
    pub(super) fn can_forward(&self) -> bool {
        self.at + 1 < self.pages.len()
    }

    /// One step back: the page that is now the place, or none at the first page (and nothing moves).
    pub(super) fn back(&mut self) -> Option<Page> {
        if !self.can_back() {
            return None;
        }
        self.at -= 1;
        self.pages.get(self.at).copied()
    }

    /// One step forward: the page that is now the place, or none at the last (and nothing moves).
    pub(super) fn forward(&mut self) -> Option<Page> {
        if !self.can_forward() {
            return None;
        }
        self.at += 1;
        self.pages.get(self.at).copied()
    }

    /// How many pages are kept, for a test.
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.pages.len()
    }
}

impl Visits {
    /// For the scripts: how many pages are kept and which way there is to go.
    pub(super) fn told(&self) -> String {
        let word = |yes: bool| if yes { "yes" } else { "no" };
        format!("  pages visited: {}, back {}, forward {}\n", self.pages.len(), word(self.can_back()), word(self.can_forward()))
    }
}

/// Which way a key walks over the pages that were visited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Walk {
    Back,
    Forward,
}

/// The keys that walk back over the pages, and forward: the keys of a browser's history on the system the window runs on, `⌘[` and `⌘]` on a Mac and `Alt+Left` and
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
    /// One step back over the pages that were visited, if there is one (the button `settings-back`, and ⌘[). The page is opened as any page is,
    /// and `go` does not count it as a new visit because it is the one the list stands on.
    pub(super) fn visit_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(page) = self.visits.back() {
            self.go(page, window, cx);
        }
    }

    /// One step forward, if there is one (the button `settings-forward`, and ⌘]).
    pub(super) fn visit_forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(page) = self.visits.forward() {
            self.go(page, window, cx);
        }
    }

    /// The two quiet buttons at the left of the head, the halves of the capsule that the head draws round them (`page_head`), drawn as the halves of the first window's capsule of
    /// the same two steps are (`workspace::nav_buttons`: the bar's button in a plate, the small chevron). Back is off at the first page of the window and Forward until the person has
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
        assert_eq!(visits.pages.first(), Some(&Page::Terminal), "the first page of the window went long ago");
        assert_eq!(visits.pages.last(), Some(&Page::Agents));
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
