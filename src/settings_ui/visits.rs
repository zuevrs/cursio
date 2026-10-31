//! The pages of Settings that a person has been to, to walk back and forward over (`build104` t3: the two quiet buttons at the left of the head,
//! `settings-back` and `settings-forward`, and ⌘[ and ⌘] in the window). It is a list in memory and nothing of it is written: a window that
//! opens again starts with one page. A page reached by the search is a visit as a press on the sidebar is, because both go through `go`.

use super::*;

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

    /// The two quiet buttons at the left of the head. Back is off at the first page of the window and Forward until the person has walked back;
    /// a press on one that is off does nothing.
    pub(super) fn visit_buttons(&self, cx: &mut Context<Self>) -> [AnyElement; 2] {
        let theme = self.theme;
        let back = named(
            controls::icon_button("settings-back", assets::ARROW_LEFT, theme)
                .disabled(!self.visits.can_back())
                .tip("Back", Some("\u{2318}["))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.visit_back(window, cx))),
            || "settings-back".to_string(),
        );
        let forward = named(
            controls::icon_button("settings-forward", assets::ARROW_RIGHT, theme)
                .disabled(!self.visits.can_forward())
                .tip("Forward", Some("\u{2318}]"))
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
}
