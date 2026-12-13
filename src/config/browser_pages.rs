//! The person's own pages that the Browser had open when the layout was written (`State::browser_pages`), so that a restart opens them again: their addresses in the order of the tabs, and
//! which of them was in front. Nothing a page held of its own is kept (where it was scrolled to, what was typed into a form), and the person's logins live in the web view's own store.

use serde::{Deserialize, Deserializer, Serialize};

/// How many pages a layout keeps. A person who has more open gets this many back (the ones round the page that was in front), so that a restart does not ask the system for dozens of pages
/// at once and the layout file does not grow with a window that was left open.
pub const KEPT: usize = 24;

/// The pages that were open: the address of each, and the place among them of the tab that was in front.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct BrowserPages {
    pub urls: Vec<String>,
    pub front: usize,
}

impl BrowserPages {
    /// These pages as a layout keeps them: an address that is empty is no page, no more than `KEPT` stay (those round the front one), and the front one is a place among them (the page that was in
    /// front, the next one where that was no page, the last where none is after it). None where no page is left, which writes no key.
    pub fn kept(urls: Vec<String>, front: usize) -> Option<BrowserPages> {
        let front = front.min(urls.len().saturating_sub(1));
        let mut kept: Vec<String> = Vec::with_capacity(urls.len().min(KEPT + 1));
        let mut kept_front = None;
        for (place, url) in urls.into_iter().enumerate() {
            if url.trim().is_empty() {
                continue;
            }
            if place >= front && kept_front.is_none() {
                kept_front = Some(kept.len());
            }
            kept.push(url);
        }
        if kept.is_empty() {
            return None;
        }
        let mut front = kept_front.unwrap_or(kept.len() - 1);
        if kept.len() > KEPT {
            let start = front.saturating_sub(KEPT / 2).min(kept.len() - KEPT);
            kept.drain(..start);
            kept.truncate(KEPT);
            front -= start;
        }
        Some(BrowserPages { urls: kept, front })
    }
}

/// Reads the key as the layout's other lists of the person's own are read (`viewed_ticks`): a shape that is none of this one's (a build that came after changed it, a hand wrote it) is no pages
/// and costs only this key, never the layout; an entry that is no address is left out; a place that is not among the addresses is the last of them; and what else an object of a newer
/// shape holds is not read.
pub(super) fn read_pages<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<BrowserPages>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    let Some(list) = value.get("urls").and_then(serde_json::Value::as_array) else { return Ok(None) };
    let urls: Vec<String> = list.iter().filter_map(|url| url.as_str()).map(str::to_string).collect();
    let front = value.get("front").and_then(serde_json::Value::as_u64).map_or(0, |front| usize::try_from(front).unwrap_or(usize::MAX));
    Ok(BrowserPages::kept(urls, front))
}
