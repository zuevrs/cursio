//! The About page's row `Config file` (`build132_rex_small_parity` t2, b649): a button that puts the path of the config file on the clipboard
//! (the line that the palette's `Copy config file path` copies) and then says `Copied` until the page is opened again; nothing is copied while the
//! page is only drawn; and the row is found by the one search.

use super::*;
use gpui_kit::ClipboardItem;

fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

#[gpui_kit::test]
fn the_button_puts_the_path_of_the_settings_file_on_the_clipboard_and_the_page_says_copied(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("what I copied".to_string())));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-copy-settings-path"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // MENDED to the new fact: the switch of the look moved to General, and the line that points there stands where the rows of the updates began.
    assert!(boxes.at("link-updates-on-general").bottom() <= boxes.at("about-copy-settings-path").y, "the row is under the line that points to General: nothing above it moves");
    assert!(boxes.at("about-copy-settings-path").bottom() <= boxes.at("settings-body").bottom(), "and it is on the first screen of the page");
    assert_eq!(clipboard(cx).as_deref(), Some("what I copied"), "a page that is only drawn copies nothing");
    assert!(!cx.update(|cx| view.read(cx).about.path_copied));
    click(cx, handle, "about-copy-settings-path");
    drawn(cx, handle);
    let path = clipboard(cx).expect("the path was copied");
    assert_eq!(path, crate::config::config_path_text(), "the one line that the palette copies too");
    assert!(!path.is_empty() && !path.contains('\n'), "one line: {path:?}");
    assert!(cx.update(|cx| view.read(cx).about.path_copied), "and the button says so");
    // Another press copies the same line again and changes nothing else.
    cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("another".to_string())));
    click(cx, handle, "about-copy-settings-path");
    assert_eq!(clipboard(cx), Some(path));
}

#[gpui_kit::test]
fn the_page_says_copy_path_again_when_it_is_opened_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    click(cx, handle, "about-copy-settings-path");
    assert!(cx.update(|cx| view.read(cx).about.path_copied));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Tools, window, cx))).expect("the window is open");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::About, window, cx))).expect("the window is open");
    drawn(cx, handle);
    assert!(!cx.update(|cx| view.read(cx).about.path_copied), "a page that is opened again offers the copy again");
}

#[gpui_kit::test]
fn the_row_is_found_by_the_search_by_the_words_a_person_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["settings file", "config path", "copy path", "toml", "where is the config"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                // The field keeps what was typed before: each query is typed into an empty one.
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().any(|(page, title, ..)| *page == Page::About && *title == tr!("Config file")), "{query:?}: {found:?}");
    }
}
