//! The row `Tab list` on the Appearance page (his A980b, 2026-11-17, the form answer `tab_rows` = C after A979g: «не понял что делают настройки сайдбар свайп и авто хайд таб лист»): ONE
//! row with three choices, `Always`, `On hover` and `Hidden` (MENDED, his A1039f: the first two were `Always shown` and `Hidden at the edge`, and now hide the strip along the top or the bottom too; MENDED again, his A1046b, rule 8: the third word `Hidden`
//! is new, and the row was a choice of two before it), in the place of the two rows `Sidebar swipe` and `Auto-hide the tab list`. The choice writes the key `tabs_hide` and
//! nothing else; a list that is hidden at the edge is also brought by the swipe whatever `sidebar_swipe` says (`workspace::sidebar_swipe_tests` pins that half, which needs a
//! workspace and not this window), so the page has no setting of the gesture. The row is read in a person's own window over a config that says nothing, as a person meets it.

use super::cursor_rows::into_view;
use super::*;
use crate::config::TabsHide;
use crate::testkit::config::OwnWindow;

#[gpui_kit::test]
fn in_a_persons_own_window_the_page_has_one_row_for_the_tab_list_with_three_choices_and_none_for_the_swipe_or_the_auto_hide(cx: &mut TestAppContext) {
    let _own = OwnWindow::now();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::parse("").unwrap());
    let (picked, _listening) = listen(cx, &view);

    // The row is there with its three choices and no fourth (MENDED to the new fact, his A1046b: it was two and no third), and the two rows it replaces are not drawn at all.
    let boxes = into_view(cx, handle, &view, "tabs-hide-on-hover");
    for name in ["settings-row-tab-list", "tabs-hide-always", "tabs-hide-on-hover", "tabs-hide-hidden"] {
        assert!(boxes.has(name), "{name} is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("tab")).collect::<Vec<_>>());
    }
    let choices: Vec<&String> = boxes.0.keys().filter(|name| name.starts_with("tabs-hide-")).collect();
    assert_eq!(choices.len(), 3, "three choices and no fourth: {choices:?}");
    for gone in ["settings-row-sidebar-swipe", "sidebar-swipe-off", "sidebar-swipe-option", "sidebar-swipe-always", "settings-row-auto-hide-the-tab-list", "hide-tab-list"] {
        assert!(!boxes.has(gone), "{gone} went with the two rows: {:?}", boxes.0.keys().filter(|name| name.contains("swipe") || name.contains("hide")).collect::<Vec<_>>());
    }
    let titles: Vec<&str> = cx.update(|cx| view.read(cx).searchable_of(Page::Appearance)).into_iter().map(|(title, ..)| title).collect();
    assert_eq!(titles.iter().filter(|title| **title == "Tab list").count(), 1, "one row of the page is named for the list: {titles:?}");
    for old in ["Sidebar swipe", "Auto-hide the tab list"] {
        assert!(!titles.contains(&old), "no row of the page is named {old}: {titles:?}");
    }

    // The file says nothing, so the list is shown; a press on the other choice writes the one word of the key and nothing of the gesture.
    assert!(said(cx, &view).contains("tabs hide: never\n"), "{}", said(cx, &view));
    click(cx, handle, "tabs-hide-on-hover");
    assert_eq!(*picked.borrow(), [Pick::TabsHide(TabsHide::Auto)], "a press on On hover writes tabs_hide and nothing else");
    let written = crate::config_edit::apply("", &picked.borrow()[0].changes()).unwrap();
    assert!(written.contains("tabs_hide = \"auto\""), "{written}");
    assert!(!written.contains("sidebar_swipe"), "the swipe has no key of its own to write from this page: {written}");

    // A person who looks for the swipe finds the row that holds it.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search("swipe", window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    let hits = cx.update(|cx| view.read(cx).results_shown.clone());
    assert!(hits.iter().any(|(page, found, _)| *page == Page::Appearance && *found == "Tab list"), "searching for swipe finds the row Tab list on Appearance: {hits:?}");
    assert!(!hits.iter().any(|(_, found, _)| *found == "Sidebar swipe"), "and no row is called Sidebar swipe: {hits:?}");
}
