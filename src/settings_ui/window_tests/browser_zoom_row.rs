//! The row `Default zoom` of the Browser's card on the Tools page (`browser_zoom`): how far a page of the Browser is zoomed when it opens. It stands with the rows of the browser, after
//! `Search engine` and before `Browsers found`, and not at the head of the page; its two buttons go to the next step down and up of the steps that a page's own zoom goes by, and a button that
//! has no step beyond it writes nothing; a search finds the row, and what a script reads says the zoom. What the zoom does to a page is `native_pane::zoom_tests`; nothing here pins a
//! size, a colour or a word.

use super::cursor_rows::into_view;
use super::tools_calm::{press_on, tools_window};
use super::*;

/// What the search lists for `typed`: page, title and the fold the row is in.
fn hits(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, typed: &str) -> Vec<(Page, &'static str, Option<&'static str>)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search(typed, window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    cx.update(|cx| view.read(cx).results_shown.clone())
}

#[gpui_kit::test]
fn the_row_stands_after_the_search_engine_in_the_browsers_card_and_its_buttons_write_the_next_step_of_the_pages_own_zoom(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("  browser zoom: 100\n"), "the file names no zoom, so a page as it is: {}", said(cx, &view));
    // Mended to the new fact (the calm Tools page): the zoom is one of the browser's seldom changed rows, behind `More`, which is shut when the page opens and is pressed open here.
    let rest = drawn(cx, handle);
    assert!(said(cx, &view).contains("more shut") && !rest.has("settings-row-default-zoom"), "{}", said(cx, &view));
    let boxes = press_on(cx, handle, &view, "settings-advanced-tools");
    for name in ["settings-row-default-zoom", "browser-zoom-down", "browser-zoom-up"] {
        assert!(boxes.has(name), "{name} is in the browser's card: {:?}", boxes.0.keys().filter(|name| name.contains("browser") || name.contains("zoom")).collect::<Vec<_>>());
    }
    let (panel, engine, zoom, profile) =
        (boxes.at("settings-row-open-browser-panel"), boxes.at("settings-row-search-engine"), boxes.at("settings-row-default-zoom"), boxes.at("settings-row-browser-profile"));
    assert!(panel.y < engine.y && engine.y < zoom.y && zoom.y < profile.y, "with the rows of the browser, after the engine: {panel:?} {engine:?} {zoom:?} {profile:?}");

    into_view(cx, handle, &view, "browser-zoom-up");
    click(cx, handle, "browser-zoom-up");
    click(cx, handle, "browser-zoom-down");
    assert_eq!(*picked.borrow(), [Pick::BrowserZoom(110), Pick::BrowserZoom(90)], "the step above 100 and the step below it, the ones that a page's own zoom has");
}

#[gpui_kit::test]
fn a_button_with_no_step_beyond_it_writes_nothing_and_a_zoom_between_two_steps_goes_to_the_one_beyond(cx: &mut TestAppContext) {
    // The largest step: there is none above it.
    let config = Config::parse("browser_zoom = 300\n").unwrap();
    let (_guard, handle, view) = tools_window(cx, &config);
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("  browser zoom: 300\n"), "{}", said(cx, &view));
    assert!(said(cx, &view).contains("more shut"), "a zoom that is not a page as it is opens nothing: {}", said(cx, &view));
    press_on(cx, handle, &view, "settings-advanced-tools");
    into_view(cx, handle, &view, "browser-zoom-up");
    click(cx, handle, "browser-zoom-up");
    assert!(picked.borrow().is_empty(), "nothing is above the largest step: {:?}", picked.borrow());
    click(cx, handle, "browser-zoom-down");
    assert_eq!(*picked.borrow(), [Pick::BrowserZoom(250)]);
    drop(_guard);

    // A number that is no step of the list (written by hand): the buttons go to the step beyond it, as a page's own zoom does.
    let between = Config::parse("browser_zoom = 130\n").unwrap();
    let (_guard, handle, view) = tools_window(cx, &between);
    let (picked, _listening) = listen(cx, &view);
    press_on(cx, handle, &view, "settings-advanced-tools");
    into_view(cx, handle, &view, "browser-zoom-up");
    click(cx, handle, "browser-zoom-up");
    click(cx, handle, "browser-zoom-down");
    assert_eq!(*picked.borrow(), [Pick::BrowserZoom(150), Pick::BrowserZoom(125)]);
}

#[gpui_kit::test]
fn a_search_finds_the_row_in_the_browsers_card_by_the_words_a_person_has_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = tools_window(cx, &Config::default());
    for typed in ["default zoom", "page zoom", "zoom", "magnify", "bigger pages"] {
        let found = hits(cx, handle, &view, typed);
        assert!(found.contains(&(Page::Tools, "Default zoom", Some("tools"))), "{typed:?} does not find the row behind More: {found:?}");
    }
    let found = hits(cx, handle, &view, "default zoom");
    let at = found.iter().position(|hit| *hit == (Page::Tools, "Default zoom", Some("tools"))).expect("the row is found");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
    let boxes = drawn(cx, handle);
    assert!(said(cx, &view).contains("more open"), "the result opens More, where the row is: {}", said(cx, &view));
    assert!(boxes.has("settings-row-default-zoom"), "the row is drawn where the search went");
}

#[test]
fn the_reference_names_the_row_of_the_key() {
    let reference = include_str!("../../../docs/REFERENCE.md");
    let row = reference.lines().find(|line| line.starts_with("| `browser_zoom` |")).expect("REFERENCE.md has a row for browser_zoom");
    assert!(row.contains("Default zoom"), "the row of the key says where it is set in Settings: {row}");
}
