//! The person's pages on Windows: the system's own web view (WebView2) in the pane, standing in the layer that the window's own composition gives (GPUI Fast, DirectComposition). It does what `Host`
//! says, as `macos.rs` does, against the same rules (`model`), and this file only delegates: each part of the work is in the file that is named for it. `layer` is the container that the pages
//! stand in and `place` is where they stand in it; the others (`runtime`, `tabs`, `nav`, `state`, `keys`, `mouse`, `text`, `pick`) are declared here at once, and each says which part it is for
//! until that part is written.
//!
//! What is made so far is the layer and the placing of the pages in it: the page of the tab in front is hung on its surface, put in the pane's card and fitted to it at the window's scale, and
//! every other page is hidden and its surface left empty; a page is hung again when the window's composition has rebuilt its surface after the graphics device was lost. It is chosen by nothing
//! yet: `caps()` says that the system cannot keep a person's logins between runs, so `resolve` gives the pictures, as it does where no web view is made at all.

mod keys;
mod layer;
mod mouse;
mod nav;
mod pick;
mod place;
mod runtime;
mod state;
mod tabs;
mod text;

use super::model::{Caps, TabId};
use super::{Go, Host};
use gpui_kit::{Bounds, Pixels, Window};
use std::rc::Rc;

/// What this system can do for a native page.
pub fn caps() -> Caps {
    Caps { composition: layer::composition(), persistent_store: false }
}

/// The pages of a window on Windows: the leaves that they stand on, one for each tab, and the surface that the next tab's page will stand on.
pub struct Page {
    placing: Rc<place::Placing>,
    /// A tab is opened (`open`) where there is no window, and a surface can only be made with one (the window's composition is borrowed from it), so the first tab's surface is made ahead, with the page.
    spare: layer::Surface,
}

impl Page {
    /// A host in `window`. Takes the window into composition and makes the layer; either can fail, and the window then keeps its pictures.
    pub fn new(window: &Window) -> Result<Page, String> {
        if !caps().persistent_store {
            return Err("this system cannot keep the person's logins between runs here yet".to_string());
        }
        // The layer comes first among the things that are made: a window that cannot make one leaves nothing of the person's behind.
        let (spare, _visual) = layer::Surface::new(window)?;
        Ok(Page { placing: place::Placing::new(Vec::new()), spare })
    }
}

impl Drop for Page {
    /// A page that is let go of leaves nothing of the person's in the window: every page is hidden and every surface is emptied.
    fn drop(&mut self) {
        self.placing.place(1.0, None);
        if let Some(surface) = self.spare.attachment() {
            layer::take_away(surface);
        }
    }
}

impl Host for Page {
    fn place(&self, window: &mut Window, bounds: Option<Bounds<Pixels>>) {
        self.placing.place(window.scale_factor(), bounds);
    }

    fn open(&self, _tab: TabId, _url: &str) -> Result<(), String> {
        Err("a page is not made on this system yet".to_string())
    }

    fn select(&self, tab: TabId) {
        self.placing.select(tab);
    }

    fn close(&self, tab: TabId) {
        self.placing.release(tab);
    }

    fn go(&self, _tab: TabId, _to: Go) {}

    fn zoom(&self, _tab: TabId, _zoom: f64) {}

    fn find(&self, _tab: TabId, _text: &str, _backwards: bool) {}

    fn script(&self, _tab: TabId, _source: &str) {}

    fn inspect(&self, _tab: TabId) -> bool {
        false
    }

    fn focus(&self, _on: bool) {}

    fn has_focus(&self) -> bool {
        false
    }

    fn clear_data(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::native::model::resolve;
    use crate::config::BrowserView;

    #[test]
    fn the_layer_is_there_where_the_setting_leaves_it_and_the_page_stays_the_pictures() {
        if std::env::var_os("GPUI_DISABLE_DIRECT_COMPOSITION").is_none() {
            assert!(caps().composition, "a build with the layers in the window says it can");
        }
        assert!(!caps().persistent_store, "nothing keeps a person's logins on this system yet");
        assert_eq!(resolve(None, caps()), BrowserView::Mirror, "the default view is the system's own, and it is not given where the store is not there");
        assert_eq!(resolve(Some(BrowserView::Native), caps()), BrowserView::Mirror);
    }
}
