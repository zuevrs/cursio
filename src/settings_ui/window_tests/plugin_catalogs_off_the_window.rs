//! The catalogs of the Plugins page are git repositories: one that was never read is cloned and an old one is fetched again, which waits on a network. The page asks for them off the window's thread,
//! is drawn at once, and shows what they hold when it is there. The catalog of these tests is a folder, which is read with no network; the read that never ends is the stand-in of `read_later`.

use super::*;
use crate::read_later::stood;

/// A configuration whose one catalog is a folder with one plugin in its `index.toml`.
fn config_with_a_catalog(name: &str) -> Config {
    let dir = crate::testkit::scratch::fresh(name);
    std::fs::write(dir.join("index.toml"), "[[plugin]]\nid = \"ci-watch\"\nname = \"CI Watcher\"\nsource = \"owner/ci-watch\"\n").expect("the catalog is written");
    let mut config = Config::default();
    config.plugins.catalogs = vec![dir.display().to_string()];
    config
}

#[gpui_kit::test]
fn catalogs_that_never_come_leave_the_page_drawn_and_are_not_asked_for_again(cx: &mut TestAppContext) {
    let config = config_with_a_catalog("plugin-catalogs-stalled");
    // The network does not answer: what the page asks of its catalogs never returns.
    let _stalled = stood::hold();
    let before = stood::asked();
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &config);
    cx.run_until_parked();
    let boxes = drawn(cx, handle);
    assert!(!boxes.0.is_empty(), "the page is drawn while the catalogs are asked for");
    let first = stood::asked();
    assert!(first > before, "the catalogs were asked for off the window's thread");
    drawn(cx, handle);
    drawn(cx, handle);
    assert_eq!(stood::asked(), first, "and a frame does not ask for them again");
    let told = said(cx, &view);
    assert!(!told.contains("catalog ci-watch"), "nothing of them is shown yet: {told}");
}

#[gpui_kit::test]
fn what_the_catalogs_hold_is_shown_when_it_has_been_read(cx: &mut TestAppContext) {
    let config = config_with_a_catalog("plugin-catalogs-read");
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &config);
    // The window of the app says that the server of this Mac hosts plugins (`shell/settings_window.rs`); a page that has not been told is the page of an older server, which has no `More` to open.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_plugins(Vec::new(), true, cx))).expect("the window is open");
    drawn(cx, handle);
    cx.run_until_parked();
    let told = said(cx, &view);
    assert!(told.contains("catalog ci-watch: CI Watcher"), "the entry of the catalog is shown when it comes: {told}");
    fold_open(cx, handle, &view, super::plugins_page::MORE_ID);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("catalog-install-ci-watch"), "and has the button that puts it in; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
}
