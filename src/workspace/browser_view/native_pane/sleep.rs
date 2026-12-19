//! The system's web view, let go of when the system is short of memory and no pane of the Browser is in front (`memory_notice.rs` says when), and when no pane of it has been in front for ten
//! minutes (`rest.rs` asks the same call, with its own wait).
//!
//! The web view is what the window holds for the person's pages: its helper processes weigh tens of megabytes each even for a page that weighs nothing, and the window held them from the
//! first draw of a page to the end of its life, however long the Browser had been out of view. When the system says it is short they go (`native_stop`, as when the file asks for the
//! pictures); the addresses of the pages are kept in `Giving`, and the first frame that draws a pane of the Browser again makes the web view (`native_follow_pages`), where `native_begin`
//! opens the pages again (`native_wake_pages`): in their order, and the one that was in front is in front. What a page held of its own (where it was scrolled to, what was typed into a form,
//! how far back its history went, a sound that was playing) goes with the view; the person's logins live in a store of their own and stay.

use super::*;
use crate::config::{BrowserPages, PageLook};
use crate::workspace::memory_notice::SleepingPages;

/// One line for the window's log, for whoever reads it to see what the window did about the system's word; the person is shown none of it.
fn log(words: &str) {
    window_says(words);
}

impl Workspace {
    /// Whether the window holds the system's web view while no pane of the Browser is in front, and the pane was showing the person's own pages when it went out of view: `memory_tick` times how
    /// long it has been so. A Browser that was showing the agent's browser keeps its web view: what comes back after one is let go of is the person's pages, so the pane would no longer show the
    /// agent's page that the person left it on.
    pub(in crate::workspace) fn native_pages_unseen(&self) -> bool {
        self.native_person() && !self.browser_shown()
    }

    /// Lets go of the system's web view because the system is short of memory, if no pane of the Browser has been in front for `hidden_for` as of `now` (`Duration::ZERO` asks no wait).
    /// The pages that it held open again by themselves when the Browser is next shown. Whether the web view was let go of.
    pub(in crate::workspace) fn native_sleep_for_memory(&mut self, hidden_for: Duration, now: Instant, cx: &mut Context<Self>) -> bool {
        if !self.native_pages_unseen() {
            self.giving.pages_unseen_since = None;
            return false;
        }
        let since = *self.giving.pages_unseen_since.get_or_insert(now);
        if now.saturating_duration_since(since) < hidden_for {
            return false;
        }
        let asleep = self.native_pages_to_keep();
        let count = asleep.as_ref().map_or(0, |pages| pages.urls.len());
        // The tab of the Browser keeps the name of its page while the pages are away: `native_stop` clears where the page is, which is for the file's change to the pictures, and not for this.
        let at = std::mem::take(&mut self.browser.at);
        self.native_stop(cx);
        self.browser.at = at;
        self.giving.pages_unseen_since = None;
        self.giving.pages_asleep = asleep;
        log(&format!("browser: the system is short of memory and the Browser is out of view: its web view is let go of, {count} pages open again when it is shown"));
        true
    }

    /// The web view ended (`Event::Down`): the pages that it held are kept for the layout, which would otherwise be written with none, as if the person had closed them. They are the pages of the next start
    /// and not of this window, which makes no other web view in its life (`native_failed`): they do not wait for one (`pages_asleep` is for a web view that is made again, and its tab says that it rests). It is
    /// called before the web view is let go of, which is what holds them (`native_pages_to_keep`). A web view that held no page keeps none, and heard again with no web view it leaves what it kept.
    #[cfg(any(all(windows, feature = "native-browser"), all(test, feature = "offscreen")))]
    pub(in crate::workspace) fn native_pages_went_down(&mut self) {
        if self.browser.native.is_some() {
            self.giving.pages_down = self.native_pages_to_keep().filter(|held| !held.urls.is_empty());
        }
    }

    /// The pages that the web view holds, as they would be opened again: the addresses of the tabs that have a page of the web, in the order of the tabs, the place among them of the tab
    /// in front (the last of them where the tab in front has none), and how each tab was looked at, its zoom and its width, which are the tab's own and are not in the address. No addresses
    /// where no tab has a page: a blank tab opens as a blank tab, which a new web view makes by itself, but that the web view was let go of is kept all the same (`native_asleep_takes`).
    /// None where there is no web view.
    fn native_pages_to_keep(&self) -> Option<SleepingPages> {
        let native = self.browser.native.as_ref()?;
        let opening = model::opening_zoom(self.config.browser_zoom);
        let mut urls = Vec::new();
        let mut looks = Vec::new();
        let mut front = None;
        for tab in &native.tabs {
            if !model::allowed_page(&tab.page.url) {
                continue;
            }
            if tab.id == native.current {
                front = Some(urls.len());
            }
            urls.push(tab.page.url.clone());
            // A zoom that is the one pages open at is no look of this page: it follows the file if the person changes it, as a page that was never zoomed does.
            looks.push(PageLook { zoom: ((tab.page.zoom - opening).abs() > 0.001).then(|| model::percent(tab.page.zoom)), width: tab.width.css() });
        }
        let front = front.unwrap_or(urls.len().saturating_sub(1));
        if looks.iter().all(PageLook::is_plain) {
            looks.clear();
        }
        Some(SleepingPages { front, urls, looks })
    }

    /// The pages that the Browser holds open, for the layout (`State::browser_pages`), so that a restart opens them again: the addresses of the tabs that have a page of the web, in their order,
    /// and the one in front (a page that did not load is its address, and fails or loads again where it is opened). A web view that was let go of has them in `Giving`, and so has one that ended
    /// (`native_pages_went_down`): a layout is not written without the pages that the person had open for what the system's view did. None where no pane is the Browser, where the Browser holds no page
    /// (a blank tab is no page: the pages the person closed are not asked back), and where the window shows the agent's pictures and has no pages of its own.
    pub(in crate::workspace) fn browser_pages_saved(&self) -> Option<BrowserPages> {
        if self.browsers_saved().is_empty() {
            return None;
        }
        let held = self
            .native_pages_to_keep()
            .filter(|held| !held.urls.is_empty())
            .or_else(|| self.giving.pages_asleep.clone())
            .or_else(|| self.giving.pages_down.clone())?;
        BrowserPages::kept_with(held.urls, held.looks, held.front)
    }

    /// The pages that a layout kept are the Browser's again: they wait where the pages of a web view that was let go of wait, and the frame that makes the web view opens them (`native_wake_pages`),
    /// in their order, with the one that was in front in front. Nothing where the window has no pane that is the Browser, where its web view is made already or its pages wait already, and for an
    /// address that is no page of the web (a layout written by hand).
    pub(in crate::workspace) fn browser_pages_restored(&mut self, saved: Option<&BrowserPages>) {
        let Some(saved) = saved else { return };
        if self.browser_pane().is_none() || self.browser.native.is_some() || self.giving.pages_asleep.is_some() {
            return;
        }
        let mut urls = Vec::new();
        let mut looks = Vec::new();
        let mut front = None;
        for (place, url) in saved.urls.iter().enumerate() {
            if !model::allowed_page(url) {
                continue;
            }
            if place >= saved.front && front.is_none() {
                front = Some(urls.len());
            }
            urls.push(url.clone());
            // A page that is left out takes its look with it: the look of the page after it is its own.
            looks.push(saved.looks.get(place).copied().unwrap_or_default());
        }
        if urls.is_empty() {
            return;
        }
        let front = front.unwrap_or(urls.len() - 1);
        if looks.iter().all(PageLook::is_plain) {
            looks.clear();
        }
        self.giving.pages_asleep = Some(SleepingPages { urls, front, looks });
    }

    /// An address is to be opened in the person's pages while the web view is let go of (a link of a Thread, a port, a menu: `browser_navigate_url` asks this before it looks at whether there are
    /// pages). A typed address takes the place of the page that was in front, as it does in the pages themselves (`native_navigate`); a link is a page of its own after the others, or the one of them that
    /// has that address (the one in front first, then the others in their order), and is the page in front (`native_open_link`). The frame that draws the Browser makes the view and opens it with the rest. A window whose Browser was never drawn has no view yet,
    /// and the address that makes its first pane (the `Open` chip of a Thread's local server) is the first page of the new view: it waits as the one page of a view that was let go of, for it went to the
    /// browser of the pictures before, and the pane stood on a blank page. False where the web view is there, or where the pages are not the person's to open it in (the file asks for the pictures, or a
    /// web view could not be made).
    pub(in crate::workspace) fn native_asleep_takes(&mut self, url: &str, by: By) -> bool {
        let wanted = self.browser.native_seen.is_some_and(|(_, wanted)| wanted);
        if self.browser.native.is_some() || self.browser.native_failed || !wanted {
            return false;
        }
        let asleep = self.giving.pages_asleep.get_or_insert_with(SleepingPages::default);
        if by == By::Link {
            // The page in front is looked at first and then the others in their order, as the pages themselves do (`tab_for_link`): two pages at one address are two pages, and a link to
            // that address leaves the one that was in front in front.
            let in_front = asleep.urls.get(asleep.front).filter(|kept| same_address(kept, url)).map(|_| asleep.front);
            match in_front.or_else(|| asleep.urls.iter().position(|kept| same_address(kept, url))) {
                Some(at) => asleep.front = at,
                None => {
                    asleep.push(url.to_string());
                    asleep.front = asleep.urls.len() - 1;
                }
            }
            return true;
        }
        // A typed address takes the place of the page in front and the tab keeps its look, as the tab of a web view does (`native_navigate`).
        let front = asleep.front;
        if front < asleep.urls.len() {
            asleep.urls[front] = url.to_string();
        } else {
            asleep.push(url.to_string());
            asleep.front = asleep.urls.len() - 1;
        }
        true
    }

    /// A web view that was made after one was let go of for want of memory (`native_begin` calls it, with the blank tab that a new view starts with): the pages that the old one held are
    /// opened, in the order they had, each with the zoom and the width that its tab had (a look is the tab's own: another tab does not take it), the one that was in front is selected, and the
    /// blank tab goes, as the person's tabs are not to have one that they never opened. A page that the host would not open is told of once and is not asked for again; where it was the one in front, the next
    /// page that opened is in front, or the last one (as for a tab that is closed, and for the front page of a layout: `BrowserPages::kept_with`).
    pub(in crate::workspace) fn native_wake_pages(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(SleepingPages { urls, front, looks }) = self.giving.pages_asleep.take() else { return };
        let Some(blank) = self.browser.native.as_ref().and_then(|native| native.tabs.first().map(|tab| tab.id)) else { return };
        // The tabs that opened, each with the place that its page had among the pages that waited: `front` is a place among those, and not among the ones that opened.
        let mut opened = Vec::new();
        for (place, url) in urls.into_iter().enumerate() {
            let held = self.browser.native.as_ref().map_or(0, |native| native.tabs.len());
            self.native_open_tab(Some(url), window, cx);
            let Some(native) = self.browser.native.as_ref() else { return };
            // A page that the host would not open is not a tab (`native_open_tab` says so to the person).
            if native.tabs.len() > held {
                let id = native.current;
                opened.push((place, id));
                if let Some(look) = looks.get(place).copied() {
                    self.native_give_look(id, look);
                }
            }
        }
        if opened.is_empty() {
            return;
        }
        let at = opened.iter().position(|(place, _)| *place >= front).unwrap_or(opened.len() - 1);
        self.native_select_tab(opened[at].1, window, cx);
        self.native_close_tab(blank, window, cx);
        log(&format!("browser: the pages that were let go of for want of memory are opened again, {} of them", opened.len()));
    }

    /// The tab `id` that was made again takes the look its page had (`SleepingPages::looks`): the zoom is told to the web view as a step of it is, and the width is the tab's own, as when
    /// it was chosen. A page that had none of either keeps what a new page has.
    fn native_give_look(&mut self, id: TabId, look: PageLook) {
        let Some(native) = self.browser.native.as_mut() else { return };
        let Some(tab) = native.tabs.iter_mut().find(|tab| tab.id == id) else { return };
        if let Some(percent) = look.zoom {
            let zoom = model::opening_zoom(percent);
            if (zoom - tab.page.zoom).abs() > 0.001 {
                tab.page.zoom = zoom;
                native.host.zoom(id, zoom);
            }
        }
        if let Some(css) = look.width {
            tab.width = crate::browser::native::width::PageWidth::chosen(css);
        }
    }
}
