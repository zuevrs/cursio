//! The row `Default zoom` in `More` of the Tools page (pack_wv_set_links, item 3): how far a page of the Browser is zoomed when it opens (the key `browser_zoom`). It stands with the browser's
//! other rows, after `Open browser panel` and before the browsers that were found and the profile, and not at the head of the page. What it does is `native_pane`'s: a new tab is given the
//! zoom, and `Actual size` comes back to it; the window takes it at once, because the workspace reads the config that it was last given (`workspace/settings.rs`).

use super::*;
use crate::browser::native::model;

/// The title of the row, what stands under it, and the words that find it besides.
pub(super) const ZOOM_TITLE: &str = tr_const!("Default zoom");
pub(super) const ZOOM_ABOUT: &str = tr_const!("How far a page is zoomed when it opens; Actual size comes back to it");
pub(super) const ZOOM_WORDS: &str = "zoom default page pages size percent bigger smaller larger magnify text browser actual";

/// The step of a page's own zoom that is next above (`by` 1) or below (`by` -1) a zoom in percent: the one that the keys of a page would go to (`model::step_zoom`). None where there is
/// no step beyond it, so that a button at the end of the steps has nothing to write.
fn zoom_step(percent: u32, by: i32) -> Option<u32> {
    let to = model::percent(model::step_zoom(f64::from(percent) / 100.0, by));
    (to != percent).then_some(to)
}

impl SettingsView {
    /// The row `Default zoom`: the percent that a page opens at, with the buttons that go one step down and up of the steps that a page's own zoom goes by.
    pub(super) fn browser_zoom_row(&self, cx: &mut Context<Self>) -> Item {
        let now = self.config.browser_zoom;
        let stepper = self.stepper("browser-zoom", format!("{now}%"), Some(Pick::BrowserZoom(now)), zoom_step(now, -1).map(Pick::BrowserZoom), zoom_step(now, 1).map(Pick::BrowserZoom), cx);
        self.row(tr!(ZOOM_TITLE), tr!(ZOOM_ABOUT), ZOOM_WORDS, stepper)
    }

    /// The row as the search reads it; `fold` is the fold it is in.
    pub(super) fn browser_zoom_searchable(&self, fold: Option<&'static str>) -> (&'static str, String, &'static str, Option<&'static str>) {
        (tr!(ZOOM_TITLE), tr!(ZOOM_ABOUT).to_string(), ZOOM_WORDS, fold)
    }

    /// The line a script reads for the row: the zoom in percent.
    pub(super) fn browser_zoom_describe(&self) -> String {
        format!("  browser zoom: {}\n", self.config.browser_zoom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_goes_to_the_step_beyond_the_zoom_and_has_none_at_the_end_of_the_steps() {
        assert_eq!((zoom_step(100, 1), zoom_step(100, -1)), (Some(110), Some(90)), "the steps that a page's own zoom has");
        assert_eq!((zoom_step(300, 1), zoom_step(300, -1)), (None, Some(250)), "nothing above the largest step");
        assert_eq!((zoom_step(50, 1), zoom_step(50, -1)), (Some(67), None), "nothing below the least");
        assert_eq!((zoom_step(130, 1), zoom_step(130, -1)), (Some(150), Some(125)), "a number between two steps goes to the one beyond it");
    }
}
