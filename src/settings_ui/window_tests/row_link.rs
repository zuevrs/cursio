//! Settings: a link to one setting, from the menu of a search result (b3477, after Rex Beta's `Copy link` in the context menu of a result). A press of the right button on a found row
//! offers the link, a press on the offer copies it, and the link names the page and the row in words that do not change with the language of the window.

use super::*;

/// A press and a let-go of the right button on the middle of what is called `name`.
pub(super) fn right_press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    let (x, y) = (0..4)
        .find_map(|_| {
            crate::probe::centre(name).or_else(|| {
                drawn(cx, handle);
                crate::probe::centre(name)
            })
        })
        .unwrap_or_else(|| panic!("{name} is not drawn"));
    let position = gpui_kit::point(px(x), px(y));
    cx.update_window(handle, |_, window, cx| {
        let down = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Right, position, modifiers: Default::default(), click_count: 1, first_mouse: false };
        let up = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Right, position, modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(down.to_platform_input(), cx);
        window.dispatch_event(up.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// What the clipboard holds.
fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

#[gpui_kit::test]
fn the_right_button_on_a_found_row_offers_its_link_and_a_press_on_the_offer_copies_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("nothing yet".to_string())));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_search("line height", window, cx))).expect("the window is open");
    let at = {
        drawn(cx, handle);
        cx.update(|cx| view.read(cx).results_shown.iter().position(|(page, title, _)| *page == Page::Terminal && *title == "Line height")).expect("the row is found")
    };
    assert!(!drawn(cx, handle).has("settings-result-copy-link"), "no offer before it is asked for");
    right_press(cx, handle, &format!("settings-result-{at}"));
    assert!(drawn(cx, handle).has("settings-result-copy-link"), "the right button on a found row offers the link");
    assert_eq!(clipboard(cx).as_deref(), Some("nothing yet"), "the offer copies nothing by itself");
    click(cx, handle, "settings-result-copy-link");
    assert_eq!(clipboard(cx).as_deref(), Some("cursio://settings/terminal/line-height"));
    assert!(!drawn(cx, handle).has("settings-result-copy-link"), "the offer goes away with the press");
}

/// What the window is lit at: the page and the title of the row that a search or a link took the person to, if one is lit.
fn lit(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Option<(Page, &'static str)> {
    cx.update(|cx| view.read(cx).flash.as_ref().map(|flash| (flash.page, flash.title)))
}

fn show_link(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, link: &str) -> bool {
    let known = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_link(link, window, cx))).expect("the window is open");
    drawn(cx, handle);
    known
}

#[gpui_kit::test]
fn a_link_takes_the_window_to_its_page_and_lights_the_row_it_names(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    assert!(show_link(cx, handle, &view, "cursio://settings/terminal/line-height"));
    assert!(said(cx, &view).contains("page: terminal"), "{}", said(cx, &view));
    assert_eq!(lit(cx, &view), Some((Page::Terminal, "Line height")));
    // A row that no row is called is the page alone, and nothing is lit.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.flash = None)).expect("the window is open");
    assert!(show_link(cx, handle, &view, "cursio://settings/about/no-such-row"));
    assert!(said(cx, &view).contains("page: about"), "{}", said(cx, &view));
    assert_eq!(lit(cx, &view), None);
}

#[gpui_kit::test]
fn what_is_no_link_of_the_settings_leaves_the_window_where_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    for text in ["https://example.com/settings/terminal", "cursio://settings/no-such-page", ""] {
        assert!(!show_link(cx, handle, &view, text), "{text:?}");
    }
    assert!(said(cx, &view).contains("page: about"), "{}", said(cx, &view));
    assert_eq!(lit(cx, &view), None);
}

#[gpui_kit::test]
fn the_row_of_a_link_made_on_every_page_is_found_by_its_name_and_no_two_rows_of_a_page_share_it(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::General, &Config::default());
    let mut shared = Vec::new();
    for page in Page::ALL {
        let titles: Vec<&'static str> = cx.update(|cx| view.read(cx).searchable_of(page).into_iter().map(|(title, ..)| title).collect());
        let mut seen = std::collections::BTreeMap::<String, &'static str>::new();
        for title in titles {
            let name = crate::settings_ui::row_link::anchor(title);
            assert!(!name.is_empty(), "{page:?}: {title:?} has no name in a link");
            if let Some(other) = seen.insert(name.clone(), title)
                && other != title
            {
                shared.push(format!("{page:?}: {other:?} and {title:?} are both {name}"));
            }
        }
    }
    assert!(shared.is_empty(), "a link would take the person to the first of two rows: {shared:#?}");
}
