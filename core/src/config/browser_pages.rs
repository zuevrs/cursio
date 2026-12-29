//! The person's own pages that the Browser had open when the layout was written (`State::browser_pages`), so that a restart opens them again: their addresses in the order of the tabs, which of them
//! was in front, and how each was looked at (how far it was zoomed and how wide it was laid out). Nothing a page held of its own is kept (where it was scrolled to, what was typed into a form), and
//! the person's logins live in the web view's own store.

use serde::{Deserialize, Deserializer, Serialize};

/// How many pages a layout keeps. A person who has more open gets this many back (the ones round the page that was in front), so that a restart does not ask the system for dozens of pages
/// at once and the layout file does not grow with a window that was left open.
pub const KEPT: usize = 24;

/// How a page was looked at: how far it was zoomed (per cent) and how wide it was laid out (CSS pixels). A look belongs to the tab, so two pages keep two looks. None says the page has what a new
/// page has, the zoom that pages open at (`browser_zoom`) and the panel's own width, and a page that was never zoomed nor narrowed writes nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct PageLook {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zoom: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
}

impl PageLook {
    /// Whether the page has the look that a new page has.
    pub fn is_plain(&self) -> bool {
        self.zoom.is_none() && self.width.is_none()
    }
}

/// The pages that were open: the address of each, the place among them of the tab that was in front, and the look of each.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct BrowserPages {
    pub urls: Vec<String>,
    pub front: usize,
    /// The look of each page, one for each address and in the same order; none at all where no page was zoomed or narrowed (a file from before has none, and a build that does not know them skips the key).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub looks: Vec<PageLook>,
}

impl BrowserPages {
    /// The pages as a test says them first: none was zoomed nor narrowed.
    #[cfg(any(test, test_support))]
    pub fn kept(urls: Vec<String>, front: usize) -> Option<BrowserPages> {
        BrowserPages::kept_with(urls, Vec::new(), front)
    }

    /// These pages as a layout keeps them: an address that is empty is no page, no more than `KEPT` stay (those round the front one), and the front one is a place among them (the page that was in
    /// front, the next one where that was no page, the last where none is after it). None where no page is left, which writes no key. `looks[n]` is the look of `urls[n]` (a page that has no entry has
    /// the look of a new page); a page that is left out takes its look with it, and a layout where every page is plain keeps none.
    pub fn kept_with(urls: Vec<String>, looks: Vec<PageLook>, front: usize) -> Option<BrowserPages> {
        let front = front.min(urls.len().saturating_sub(1));
        let mut kept: Vec<String> = Vec::with_capacity(urls.len().min(KEPT + 1));
        let mut kept_looks: Vec<PageLook> = Vec::with_capacity(kept.capacity());
        let mut kept_front = None;
        for (place, url) in urls.into_iter().enumerate() {
            if url.trim().is_empty() {
                continue;
            }
            if place >= front && kept_front.is_none() {
                kept_front = Some(kept.len());
            }
            kept.push(url);
            kept_looks.push(looks.get(place).copied().unwrap_or_default());
        }
        if kept.is_empty() {
            return None;
        }
        let mut front = kept_front.unwrap_or(kept.len() - 1);
        if kept.len() > KEPT {
            let start = front.saturating_sub(KEPT / 2).min(kept.len() - KEPT);
            kept.drain(..start);
            kept.truncate(KEPT);
            kept_looks.drain(..start);
            kept_looks.truncate(KEPT);
            front -= start;
        }
        let looks = if kept_looks.iter().all(PageLook::is_plain) { Vec::new() } else { kept_looks };
        Some(BrowserPages { urls: kept, front, looks })
    }
}

/// Reads the key as the layout's other lists of the person's own are read (`viewed_ticks`): a shape that is none of this one's (a build that came after changed it, a hand wrote it) is no pages
/// and costs only this key, never the layout; an entry that is no address is left out, and takes its look with it; a place that is not among the addresses is the last of them; a look that is
/// not a zoom and a width in whole numbers is the look of a new page; and what else an object of a newer shape holds is not read.
pub(super) fn read_pages<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<BrowserPages>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    let Some(list) = value.get("urls").and_then(serde_json::Value::as_array) else { return Ok(None) };
    let said = value.get("looks").and_then(serde_json::Value::as_array);
    let mut urls: Vec<String> = Vec::with_capacity(list.len());
    let mut looks: Vec<PageLook> = Vec::with_capacity(list.len());
    for (place, url) in list.iter().enumerate() {
        let Some(url) = url.as_str() else { continue };
        urls.push(url.to_string());
        looks.push(said.and_then(|said| said.get(place)).map(read_look).unwrap_or_default());
    }
    let front = value.get("front").and_then(serde_json::Value::as_u64).map_or(0, |front| usize::try_from(front).unwrap_or(usize::MAX));
    Ok(BrowserPages::kept_with(urls, looks, front))
}

/// One look as a file says it: a number above nothing that fits a `u32`, for each of the two, and none for anything else.
fn read_look(value: &serde_json::Value) -> PageLook {
    let number = |key: &str| value.get(key).and_then(serde_json::Value::as_u64).and_then(|number| u32::try_from(number).ok()).filter(|number| *number > 0);
    PageLook { zoom: number("zoom"), width: number("width") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn urls(addresses: &[&str]) -> Vec<String> {
        addresses.iter().map(|url| url.to_string()).collect()
    }

    fn read(text: &str) -> Option<BrowserPages> {
        read_pages(&mut serde_json::Deserializer::from_str(text)).expect("a value is read")
    }

    #[test]
    fn a_page_that_was_zoomed_or_narrowed_keeps_its_own_look_and_the_others_keep_theirs() {
        let looks = vec![PageLook { zoom: Some(125), width: Some(390) }, PageLook::default(), PageLook { zoom: None, width: Some(768) }];
        let pages = BrowserPages::kept_with(urls(&["https://a.example/", "https://b.example/", "https://c.example/"]), looks.clone(), 1).expect("pages");
        assert_eq!(pages.looks, looks, "each page has the look of its own tab");
        let text = serde_json::to_string(&pages).expect("pages are written");
        assert_eq!(read(&text), Some(pages), "and they are read back as they were written: {text}");
    }

    #[test]
    fn pages_that_were_never_zoomed_nor_narrowed_write_the_file_of_before() {
        let plain = BrowserPages::kept_with(urls(&["https://a.example/", "https://b.example/"]), vec![PageLook::default(); 2], 1).expect("pages");
        assert!(plain.looks.is_empty(), "no look is kept where every page is plain");
        assert_eq!(serde_json::to_string(&plain).expect("pages"), r#"{"urls":["https://a.example/","https://b.example/"],"front":1}"#);
        let one = PageLook { zoom: Some(150), width: None };
        let text = serde_json::to_string(&BrowserPages::kept_with(urls(&["https://a.example/"]), vec![one], 0).expect("pages")).expect("pages");
        assert_eq!(text, r#"{"urls":["https://a.example/"],"front":0,"looks":[{"zoom":150}]}"#, "a look says only what it holds");
    }

    #[test]
    fn a_page_that_is_left_out_takes_its_look_with_it_and_the_pages_that_are_cut_keep_theirs() {
        let looks = vec![PageLook { zoom: Some(90), width: None }, PageLook { zoom: Some(110), width: None }, PageLook { zoom: None, width: Some(500) }];
        let pages = BrowserPages::kept_with(urls(&["", "https://b.example/", "https://c.example/"]), looks, 2).expect("pages");
        assert_eq!(pages.urls, urls(&["https://b.example/", "https://c.example/"]));
        assert_eq!(pages.looks, vec![PageLook { zoom: Some(110), width: None }, PageLook { zoom: None, width: Some(500) }], "the look of the empty address is gone, not given to the next page");
        assert_eq!(pages.front, 1);
        let many: Vec<String> = (0..60).map(|n| format!("https://site{n}.example/")).collect();
        let marked: Vec<PageLook> = (0..60).map(|n| PageLook { zoom: Some(50 + n), width: None }).collect();
        let kept = BrowserPages::kept_with(many.clone(), marked, 40).expect("pages");
        assert_eq!(kept.urls.len(), KEPT);
        assert_eq!(kept.looks.len(), KEPT, "a look for each page that stays");
        let at = kept.front;
        assert_eq!((kept.urls[at].as_str(), kept.looks[at].zoom), (many[40].as_str(), Some(90)), "the page in front has its own look after the cut");
    }

    #[test]
    fn a_layout_from_before_the_looks_reads_with_plain_pages_and_a_look_that_is_no_look_is_a_plain_page() {
        let older = read(r#"{"urls":["https://a.example/","https://b.example/"],"front":1}"#).expect("pages");
        assert!(older.looks.is_empty());
        let odd = read(r#"{"urls":["https://a.example/",3,"https://b.example/","https://c.example/"],"front":0,"looks":[{"zoom":125},{"zoom":900},{"zoom":"big","width":-4},[1,2]]}"#).expect("pages");
        assert_eq!(odd.urls, urls(&["https://a.example/", "https://b.example/", "https://c.example/"]));
        assert_eq!(
            odd.looks,
            vec![PageLook { zoom: Some(125), width: None }, PageLook { zoom: None, width: None }, PageLook { zoom: None, width: None }],
            "the entry that is no address took its look with it, and a look that is no number is a plain one"
        );
        assert_eq!(read(r#"{"urls":["https://a.example/"],"front":0,"looks":"wide"}"#).expect("pages").looks, Vec::new());
    }
}
