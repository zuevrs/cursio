//! The row `Search engine` in `More` of the Tools page (pack_wv_set_links, item 2): which engine the address field of the Browser searches with when what is typed is no address (the key
//! `browser_search`). It stands with the browser's other rows, after `Open browser panel` and before the browsers that were found and the profile, and not at the head of the page. What it
//! does is `browser::stream::typed_address_with`; the window takes it at once, because the workspace reads the config that it was last given (`workspace/settings.rs`).

use super::*;
use crate::config::SearchEngine;

/// The title of the row, what stands under it, and the words that find it besides.
pub(super) const SEARCH_TITLE: &str = tr_const!("Search engine");
pub(super) const SEARCH_ABOUT: &str = tr_const!("Where the address field looks up what is not an address");
pub(super) const SEARCH_WORDS: &str = "search engine address bar field web duckduckgo google bing brave look up query phrase";

impl SettingsView {
    /// The row `Search engine`: the four engines, a chip and a list under it (a choice of four words is never a track).
    pub(super) fn browser_search_row(&self, cx: &mut Context<Self>) -> Item {
        let options = SearchEngine::ALL.map(|engine| (engine.name(), engine));
        let control = self.segments("settings-browser-search", &options, self.config.browser_search, Pick::BrowserSearch, cx);
        self.row(tr!(SEARCH_TITLE), tr!(SEARCH_ABOUT), SEARCH_WORDS, control)
    }

    /// The row as the search reads it; `fold` is the fold it is in.
    pub(super) fn browser_search_searchable(&self, fold: Option<&'static str>) -> (&'static str, String, &'static str, Option<&'static str>) {
        (tr!(SEARCH_TITLE), tr!(SEARCH_ABOUT).to_string(), SEARCH_WORDS, fold)
    }

    /// The line a script reads for the row: the engine.
    pub(super) fn browser_search_describe(&self) -> String {
        format!("  browser search: {}\n", self.config.browser_search.word())
    }
}
