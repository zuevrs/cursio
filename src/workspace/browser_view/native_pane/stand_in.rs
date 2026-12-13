//! The person's pages in a scripted run (`CURSIO_NATIVE_STAND_IN`): a host that draws nothing and says what a web view says, so that the pane around a page (its head, its strip of tabs, the place
//! a page that is not there leaves) is the pane a person sees. A scripted run cannot make the system's web view (its window is not on a screen), and until now drew the pictures of the agent's browser
//! in the pane's place instead, whose head and strip are another pane's. Here the page's place stays empty, which is what the pane shows before a page paints, and nothing of a page is drawn.
//!
//! WHAT IT SAYS. An address that is opened or typed comes back as the web view's own changes: the address, that it loads, its title, that it stopped, and which way its history goes. The titles are the ones
//! that the file `native-stand-in.txt` of the data folder lists, one line for each page, the address, a tab and the title; a title that starts with `~` is of a page that goes on loading, and one that
//! starts with `!` is of a page that did not load (what follows is what the system said). A page that is not listed is called by its host. Nothing here reaches a network or starts a program.
use super::*;
use crate::browser::native::model::Change;
use crate::browser::native::Event;
use gpui_kit::{Bounds, Pixels, Window};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// The file of the data folder that lists the pages of the run.
const TABLE: &str = "native-stand-in.txt";

/// Whether the run asks for these pages: the variable is set to something that is not nothing and not `0`. A scene says it in its header (`# env:`).
pub(super) fn asked() -> bool {
    static ASKED: OnceLock<bool> = OnceLock::new();
    *ASKED.get_or_init(|| std::env::var(crate::browser::native::STAND_IN_VARIABLE).is_ok_and(|asked| !asked.is_empty() && asked != "0"))
}

/// What the file says a page is: its title, whether it goes on loading, or why it did not load.
#[derive(Clone, Debug, PartialEq)]
enum Page {
    Loaded(String),
    Loading(String),
    Failed(String),
}

/// Reads one line of the file: the address and what the title says it is.
fn parse(line: &str) -> Option<(String, Page)> {
    let (address, title) = line.split_once('\t')?;
    let (address, title) = (address.trim(), title.trim());
    if address.is_empty() || address.starts_with('#') {
        return None;
    }
    let page = match title.chars().next() {
        Some('~') => Page::Loading(title[1..].trim().to_string()),
        Some('!') => Page::Failed(title[1..].trim().to_string()),
        _ => Page::Loaded(title.to_string()),
    };
    Some((address.to_string(), page))
}

/// The host of an address, the title of a page that the file does not list.
fn host_of(address: &str) -> String {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    rest.split(['/', '?', '#']).next().unwrap_or_default().to_string()
}

/// Where a tab has been, and where in that it stands now.
#[derive(Default)]
struct Trail {
    seen: Vec<String>,
    at: usize,
}

/// The stand-in for the system's web view: one trail for each tab, and the keyboard.
pub(super) struct Pages {
    events: Arc<Events>,
    listed: Vec<(String, Page)>,
    trails: RefCell<HashMap<TabId, Trail>>,
    keyboard: Cell<bool>,
}

impl Pages {
    pub(super) fn new(events: Arc<Events>) -> Pages {
        let listed = std::fs::read_to_string(crate::config::data_dir().join(TABLE)).map(|text| text.lines().filter_map(parse).collect()).unwrap_or_default();
        Pages { events, listed, trails: RefCell::new(HashMap::new()), keyboard: Cell::new(false) }
    }

    fn say(&self, tab: TabId, change: Change) {
        self.events.push(Event::Page { tab, change });
    }

    /// What the page at `address` is: the line of the file that names it, or a loaded page called by its host.
    fn page_at(&self, address: &str) -> Page {
        let same = |listed: &str| listed.trim_end_matches('/') == address.trim_end_matches('/');
        let named = self.listed.iter().find(|(listed, _)| same(listed)).or_else(|| self.listed.iter().find(|(listed, _)| address.starts_with(listed.as_str())));
        named.map_or_else(|| Page::Loaded(host_of(address)), |(_, page)| page.clone())
    }

    /// The page at `address` is in front in the tab: what a web view tells in the moments after a navigation.
    fn arrive(&self, tab: TabId, address: &str) {
        self.say(tab, Change::Url(address.to_string()));
        self.say(tab, Change::Loading(true));
        match self.page_at(address) {
            Page::Loaded(title) => {
                self.say(tab, Change::Title(title));
                self.say(tab, Change::Loading(false));
            }
            Page::Loading(title) => self.say(tab, Change::Title(title)),
            Page::Failed(why) => {
                self.say(tab, Change::Failed(why));
                self.say(tab, Change::Loading(false));
            }
        }
        self.tell_history(tab);
    }

    /// Which way the tab's history goes from where it stands.
    fn tell_history(&self, tab: TabId) {
        let trails = self.trails.borrow();
        if let Some(trail) = trails.get(&tab) {
            self.say(tab, Change::History { back: trail.at > 0, forward: trail.at + 1 < trail.seen.len() });
        }
    }

    /// A new address in the tab: what lay ahead in its history is gone.
    fn visit(&self, tab: TabId, address: &str) {
        {
            let mut trails = self.trails.borrow_mut();
            let trail = trails.entry(tab).or_default();
            if !trail.seen.is_empty() {
                trail.seen.truncate(trail.at + 1);
            }
            trail.seen.push(address.to_string());
            trail.at = trail.seen.len() - 1;
        }
        self.arrive(tab, address);
    }

    /// One step along the tab's history, if there is one that way.
    fn step(&self, tab: TabId, back: bool) {
        let address = {
            let mut trails = self.trails.borrow_mut();
            let Some(trail) = trails.get_mut(&tab) else { return };
            let to = if back { trail.at.checked_sub(1) } else { Some(trail.at + 1).filter(|to| *to < trail.seen.len()) };
            let Some(to) = to else { return };
            trail.at = to;
            trail.seen[to].clone()
        };
        self.arrive(tab, &address);
    }

    /// The address the tab is at now.
    fn here(&self, tab: TabId) -> Option<String> {
        let trails = self.trails.borrow();
        trails.get(&tab).and_then(|trail| trail.seen.get(trail.at).cloned())
    }
}

impl Host for Pages {
    fn place(&self, _window: &mut Window, _bounds: Option<Bounds<Pixels>>) {}
    fn open(&self, tab: TabId, url: &str) -> Result<(), String> {
        self.trails.borrow_mut().insert(tab, Trail::default());
        if !url.is_empty() {
            self.visit(tab, url);
        }
        Ok(())
    }
    fn select(&self, _tab: TabId) {}
    fn close(&self, tab: TabId) {
        self.trails.borrow_mut().remove(&tab);
    }
    fn go(&self, tab: TabId, to: Go) {
        match to {
            Go::Url(url) => self.visit(tab, &url),
            Go::Back => self.step(tab, true),
            Go::Forward => self.step(tab, false),
            Go::Reload | Go::HardReload => {
                if let Some(address) = self.here(tab) {
                    self.arrive(tab, &address);
                }
            }
            Go::Stop => self.say(tab, Change::Loading(false)),
        }
    }
    fn zoom(&self, _tab: TabId, _zoom: f64) {}
    /// The stand-in has no page to look in. Words that hold `nothing` are said not to be on the page, and any other words are said to be there, so that a scripted run draws both answers of the find card.
    fn find(&self, tab: TabId, text: &str, _backwards: bool) {
        if !text.is_empty() {
            self.events.push(Event::Found { tab, found: !text.contains("nothing") });
        }
    }
    fn script(&self, _tab: TabId, _source: &str) {}
    fn inspect(&self, _tab: TabId) -> bool {
        false
    }
    fn focus(&self, on: bool) {
        self.keyboard.set(on);
    }
    fn has_focus(&self) -> bool {
        self.keyboard.get()
    }
    fn clear_data(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_of_the_file_says_what_the_page_is() {
        assert_eq!(parse("https://a.test/\tA page"), Some(("https://a.test/".to_string(), Page::Loaded("A page".to_string()))));
        assert_eq!(parse("https://a.test/\t~Slow"), Some(("https://a.test/".to_string(), Page::Loading("Slow".to_string()))));
        assert_eq!(parse("https://a.test/\t!Not found"), Some(("https://a.test/".to_string(), Page::Failed("Not found".to_string()))));
        assert_eq!(parse("# a comment\tnothing"), None, "a line that starts with # is a comment");
        assert_eq!(parse("no tab here"), None);
    }

    #[test]
    fn a_page_that_is_not_listed_is_called_by_its_host() {
        assert_eq!(host_of("https://example.com/a/b?c=d"), "example.com");
        assert_eq!(host_of("http://localhost:3000"), "localhost:3000");
        assert_eq!(host_of("example.com/x"), "example.com");
    }
}
