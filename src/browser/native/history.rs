//! The pages that the person visited in the native Browser, newest first: what the `History…` row of the `…` menu lists and the address field remembers. It is the person's alone,
//! in a file of the folder that holds their store (`profile`), and it is never read by anything that works for an agent. It is bounded, and only pages of the web are in it.

use super::model::allowed_page;
use crate::atomic_file::{self, PRIVATE};
use crate::graphemes;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The most pages kept. The oldest go first.
pub const MOST: usize = 500;
const MOST_TITLE: usize = 160;
const MOST_URL: usize = 1_000;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Visit {
    pub url: String,
    #[serde(default)]
    pub title: String,
    /// Seconds since the epoch, when the page was last seen.
    #[serde(default)]
    pub at: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct History {
    #[serde(default)]
    visits: Vec<Visit>,
}

/// A title on one line, within its limit.
fn tidy(title: &str) -> String {
    let one_line: String = title.chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
    graphemes::head(one_line.split_whitespace().collect::<Vec<_>>().join(" ").as_str(), MOST_TITLE).to_string()
}

impl History {
    /// What the file holds, or nothing where it holds nothing that reads (a file that does not read is kept aside before the next save takes it away).
    pub fn load(path: &Path) -> History {
        atomic_file::keep_what_cannot_be_read::<History>(path);
        let history = std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice::<History>(&bytes).ok()).unwrap_or_default();
        history.bounded()
    }

    /// Writes the history whole, for the person alone. It does not wait for the disk: it is written on the window's own thread, after a page.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        atomic_file::write_quick(path, &serde_json::to_vec(self).map_err(std::io::Error::other)?, PRIVATE)
    }

    /// The same history with every entry inside its limit, the ones that are not pages of the web gone, and no address twice.
    fn bounded(mut self) -> History {
        let mut seen = std::collections::HashSet::new();
        self.visits.retain(|visit| allowed_page(&visit.url) && visit.url.chars().count() <= MOST_URL && seen.insert(visit.url.clone()));
        for visit in &mut self.visits {
            visit.title = tidy(&visit.title);
        }
        self.visits.truncate(MOST);
        self
    }

    /// A page was seen at `at`. A page of the web goes to the top; the page that is already at the top is only brought up to date. False when nothing changed (and nothing need be written).
    pub fn visit(&mut self, url: &str, title: &str, at: u64) -> bool {
        let url = url.trim();
        if !allowed_page(url) || url.chars().count() > MOST_URL {
            return false;
        }
        let title = tidy(title);
        if let Some(top) = self.visits.first_mut()
            && top.url == url
        {
            if title.is_empty() || top.title == title {
                return false;
            }
            top.title = title;
            top.at = at;
            return true;
        }
        self.visits.retain(|visit| visit.url != url);
        self.visits.insert(0, Visit { url: url.to_string(), title, at });
        self.visits.truncate(MOST);
        true
    }

    /// The title that the page at `url` has now (a page's title comes after its address). False when the page is not in the history or has this title.
    pub fn retitle(&mut self, url: &str, title: &str) -> bool {
        let title = tidy(title);
        if title.is_empty() {
            return false;
        }
        match self.visits.iter_mut().find(|visit| visit.url == url.trim()) {
            Some(visit) if visit.title != title => {
                visit.title = title;
                true
            }
            _ => false,
        }
    }

    /// The pages that every word of `query` is in the title or the address of, newest first (all of them for no words), at most `most`.
    pub fn list(&self, query: &str, most: usize) -> Vec<&Visit> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        self.visits
            .iter()
            .filter(|visit| {
                let haystack = format!("{} {}", visit.title, visit.url).to_lowercase();
                words.iter().all(|word| haystack.contains(word))
            })
            .take(most)
            .collect()
    }

    /// Takes every page away. False when there was none.
    pub fn clear(&mut self) -> bool {
        let had = !self.visits.is_empty();
        self.visits.clear();
        had
    }

    pub fn len(&self) -> usize {
        self.visits.len()
    }

    pub fn is_empty(&self) -> bool {
        self.visits.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(history: &History) -> Vec<&str> {
        history.visits.iter().map(|visit| visit.url.as_str()).collect()
    }

    #[test]
    fn the_newest_page_is_first_and_a_page_is_in_once() {
        let mut history = History::default();
        assert!(history.visit("https://a.example/", "A", 1));
        assert!(history.visit("https://b.example/", "B", 2));
        assert!(history.visit("https://a.example/", "A again", 3));
        assert_eq!(seen(&history), ["https://a.example/", "https://b.example/"]);
        assert_eq!(history.list("", 10)[0].title, "A again");
        assert_eq!(history.len(), 2);
    }

    #[test]
    fn the_page_at_the_top_is_only_brought_up_to_date() {
        let mut history = History::default();
        assert!(history.visit("https://a.example/", "", 1));
        assert!(!history.visit("https://a.example/", "", 2), "nothing new, nothing to write");
        assert!(history.visit("https://a.example/", "Title", 3), "a title that came after the page");
        assert!(!history.visit("https://a.example/", "Title", 4));
        assert!(!history.visit("https://a.example/", "", 5), "an empty title never takes a title away");
        assert_eq!(history.list("", 10)[0].title, "Title");
        assert_eq!(history.len(), 1);
    }

    #[test]
    fn only_pages_of_the_web_are_kept_and_never_one_that_is_long_or_wears_a_login() {
        let mut history = History::default();
        for bad in ["", "about:blank", "file:///etc/passwd", "javascript:alert(1)", "data:text/html,x", "https://user:pass@example.com/", "https://example.com/a b"] {
            assert!(!history.visit(bad, "T", 1), "{bad:?}");
        }
        let long = format!("https://example.com/{}", "a".repeat(MOST_URL));
        assert!(!history.visit(&long, "T", 1));
        assert!(history.is_empty());
    }

    #[test]
    fn the_oldest_go_first_when_there_are_too_many() {
        let mut history = History::default();
        for n in 0..MOST + 25 {
            history.visit(&format!("https://example.com/{n}"), "", n as u64);
        }
        assert_eq!(history.len(), MOST);
        assert_eq!(seen(&history)[0], format!("https://example.com/{}", MOST + 24));
        assert!(!seen(&history).contains(&"https://example.com/0"));
    }

    #[test]
    fn a_title_is_one_line_within_its_limit() {
        let mut history = History::default();
        history.visit("https://a.example/", "  two\nlines\tand\u{7} a bell  ", 1);
        assert_eq!(history.list("", 1)[0].title, "two lines and a bell");
        history.visit("https://b.example/", &"x".repeat(MOST_TITLE * 3), 2);
        assert_eq!(history.list("", 1)[0].title.chars().count(), MOST_TITLE);
    }

    #[test]
    fn a_title_that_comes_after_its_page_is_put_to_it() {
        let mut history = History::default();
        history.visit("https://a.example/", "", 1);
        history.visit("https://b.example/", "", 2);
        assert!(history.retitle("https://a.example/", "A"));
        assert!(!history.retitle("https://a.example/", "A"));
        assert!(!history.retitle("https://c.example/", "C"), "a page that is not there");
        assert!(!history.retitle("https://a.example/", "  "), "nothing to put");
        assert_eq!(history.list("", 10)[1].title, "A");
    }

    #[test]
    fn a_search_wants_every_word_in_the_title_or_the_address_whatever_the_case() {
        let mut history = History::default();
        history.visit("https://docs.example.com/guide", "The Guide", 1);
        history.visit("https://news.example.org/today", "Headlines", 2);
        assert_eq!(history.list("guide", 10).len(), 1);
        assert_eq!(history.list("GUIDE docs", 10).len(), 1);
        assert_eq!(history.list("example", 10).len(), 2);
        assert_eq!(history.list("example", 1).len(), 1, "at most as many as were asked");
        assert!(history.list("guide headlines", 10).is_empty(), "both words must be in one page");
        assert_eq!(history.list("  ", 10).len(), 2, "no words, every page");
    }

    #[test]
    fn it_is_written_for_the_person_alone_and_read_back_whole() {
        let dir = std::env::temp_dir().join(format!("cursio-history-{}", std::process::id()));
        let file = dir.join("history.json");
        let mut history = History::default();
        history.visit("https://a.example/", "A", 7);
        history.save(&file).expect("saved");
        assert_eq!(History::load(&file), history);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(std::fs::metadata(&file).expect("there").permissions().mode() & 0o077, 0);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_does_not_read_is_nothing_and_a_hand_edit_cannot_put_in_what_is_not_a_page() {
        let dir = std::env::temp_dir().join(format!("cursio-history-bad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("made");
        let file = dir.join("history.json");
        std::fs::write(&file, "{ not json").expect("written");
        assert!(History::load(&file).is_empty());
        std::fs::write(&file, r#"{"visits":[{"url":"file:///etc/passwd","title":"x","at":1},{"url":"https://ok.example/","title":"ok\n","at":2},{"url":"https://ok.example/","title":"again","at":3}]}"#).expect("written");
        let loaded = History::load(&file);
        assert_eq!(seen(&loaded), ["https://ok.example/"]);
        assert_eq!(loaded.list("", 1)[0].title, "ok");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clearing_says_whether_there_was_anything() {
        let mut history = History::default();
        assert!(!history.clear());
        history.visit("https://a.example/", "A", 1);
        assert!(history.clear());
        assert!(history.is_empty());
    }
}
