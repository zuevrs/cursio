//! Where `Update` of Cursio's row on the Updates page goes. The card of the same update downloads it, checks it and offers `Restart`; the button of the page opened the page of the release for every
//! build, so a person pressed `Update` here and nothing on the page moved. A build that brings a newer one in beside itself asks the window; one that cannot keeps the page of the release.

use crate::settings_ui::updates_page::{Go, update_go};

#[test]
fn a_build_that_installs_itself_asks_the_window_and_one_that_cannot_opens_the_page_of_the_release() {
    let page = "https://example.invalid/releases/tag/v9";
    assert_eq!(update_go(true, page), Go::InWindow);
    assert_eq!(update_go(false, page), Go::Page(page.to_string()));
}
