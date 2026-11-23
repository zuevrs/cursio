//! The way to the docs at the foot of the list of pages (b3523, after Rex Beta's `Docs` at the foot of its list): it is drawn in the wide list and in a narrow window without covering the way to the file, it is a stop of the
//! Tab key after the file's, and a press opens the guide where the app's links open (`guide::open`), which the test platform only writes down.

use super::welcome_settings::narrow;
use super::*;

/// A key as a person presses it, through the window's own dispatch.
fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_keystroke(crate::testkit::keys::parse(keys).expect("a keystroke"), cx);
    })
    .expect("the window is open");
    drawn(cx, handle);
}

/// Who has the keyboard, as the window says it.
fn keyboard_is(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    let said = said(cx, view);
    let line = said.lines().find_map(|line| line.trim().strip_prefix("keyboard: ")).expect("the window says where the keyboard is");
    line.strip_suffix(" (ring)").unwrap_or(line).to_string()
}

/// Whether two boxes are side by side or one above the other, never one over the other.
fn apart(a: Spot, b: Spot) -> bool {
    a.right() <= b.x + 0.5 || b.right() <= a.x + 0.5 || a.bottom() <= b.y + 0.5 || b.bottom() <= a.y + 0.5
}

#[gpui_kit::test]
fn the_wide_list_has_the_docs_and_a_press_opens_the_guide(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::General, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("open-docs"), "the way to the docs is drawn: {:?}", boxes.0.keys().filter(|name| name.starts_with("open-")).collect::<Vec<_>>());
    let (file, docs) = (boxes.at("open-config"), boxes.at("open-docs"));
    assert!(apart(file, docs), "the two links do not cover each other: {file:?} {docs:?}");
    assert_eq!(cx.opened_url(), None, "nothing is opened by the link being drawn");
    click(cx, handle, "open-docs");
    let page = cx.opened_url().expect("the press opened an address");
    assert!(page.starts_with("https://") && page.ends_with("docs/GUIDE.md"), "the page of the guide: {page}");
}

#[gpui_kit::test]
fn a_narrow_window_has_the_docs_over_the_page_and_not_over_the_way_to_the_file(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::General, &Config::default());
    let boxes = narrow(cx, handle, 640.0, 800.0);
    let (file, docs, body) = (boxes.at("open-config"), boxes.at("open-docs"), boxes.at("settings-body"));
    assert!(apart(file, docs), "the two links do not cover each other: {file:?} {docs:?}");
    assert!(docs.bottom() <= body.y + 0.5, "over the page, not on it: {docs:?} {body:?}");
}

#[gpui_kit::test]
fn tab_comes_to_the_docs_after_the_way_to_the_file_and_enter_opens_the_guide(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    drawn(cx, handle);
    let mut walked = Vec::new();
    for _ in 0..4 {
        key(cx, handle, "tab");
        walked.push(keyboard_is(cx, &view));
    }
    assert_eq!(walked, ["search", "pages", "open-config", "open-docs"], "the docs are the stop after the file's");
    assert_eq!(cx.opened_url(), None, "a stop opens nothing by itself");
    key(cx, handle, "enter");
    assert!(cx.opened_url().is_some_and(|page| page.ends_with("docs/GUIDE.md")), "Enter opens the guide");
}
