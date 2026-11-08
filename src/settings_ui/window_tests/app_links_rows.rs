//! The rows of the Terminal page that are about links which open another program (build186, l1): the setting `Links that open apps` (three words that
//! write the key `app_links` and nothing else), and the list `Trusted links` (a row and a Remove for each kind that was answered `Always open this
//! kind`, `No trusted links` when there is none, and a window told when a kind goes so that the layout file is written).

use super::*;
use crate::config::AppLinks;
use crate::links::apps;

#[gpui_kit::test]
fn the_terminal_page_has_a_row_for_the_links_that_open_apps_and_a_press_picks_a_word(cx: &mut TestAppContext) {
    apps::reset();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("links: open apps ask, trusted none"), "it asks until it is told not to: {line}");
    super::cursor_rows::into_view(cx, handle, &view, "terminal-app-links-ask-first");
    let boxes = drawn(cx, handle);
    for name in ["terminal-app-links-ask-first", "terminal-app-links-always", "terminal-app-links-never", "settings-row-links-that-open-apps"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("link")).collect::<Vec<_>>());
    }
    click(cx, handle, "terminal-app-links-always");
    click(cx, handle, "terminal-app-links-never");
    click(cx, handle, "terminal-app-links-ask-first");
    assert_eq!(
        *picked.borrow(),
        [Pick::AppLinks(AppLinks::Always), Pick::AppLinks(AppLinks::Never), Pick::AppLinks(AppLinks::Ask)],
        "a press on a word writes that word's key, and nothing else"
    );
    drop(_guard);
    let never = Config::parse("[terminal]\napp_links = \"never\"\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &never);
    assert!(said(cx, &view).contains("links: open apps never"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn the_list_of_trusted_links_says_none_and_a_remove_forgets_a_kind_and_tells_the_window(cx: &mut TestAppContext) {
    apps::reset();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    super::cursor_rows::into_view(cx, handle, &view, "trusted-links");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("trusted-links"), "the list is on the page: {:?}", boxes.0.keys().filter(|name| name.contains("trusted")).collect::<Vec<_>>());
    assert!(boxes.has("state-trusted-links-empty"), "and it says `No trusted links` while there is none: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.0.keys().any(|name| name.starts_with("trusted-link-remove-")), "no Remove with no row");
    drop(_guard);

    assert!(apps::trust("vscode") && apps::trust("slack"));
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let told = Rc::new(RefCell::new(0usize));
    let heard = told.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::TrustedLinksChanged) {
                *heard.borrow_mut() += 1;
            }
        })
    });
    assert!(said(cx, &view).contains("links: open apps ask, trusted vscode, slack"), "{}", said(cx, &view));
    super::cursor_rows::into_view(cx, handle, &view, "trusted-links");
    let boxes = drawn(cx, handle);
    for name in ["trusted-kind-vscode", "trusted-kind-slack", "trusted-link-remove-vscode", "trusted-link-remove-slack"] {
        assert!(boxes.has(name), "{name} is a row of the list; what is: {:?}", boxes.0.keys().filter(|name| name.contains("trusted")).collect::<Vec<_>>());
    }
    assert!(!boxes.has("state-trusted-links-empty"), "the empty card is gone when there is a row");
    // The order is the order they were trusted in, and a Remove is on the line of its own kind.
    assert!(boxes.at("trusted-kind-vscode").y < boxes.at("trusted-kind-slack").y);
    assert!(same(boxes.at("trusted-kind-vscode").middle(), boxes.at("trusted-link-remove-vscode").middle()), "a Remove stands at the end of its own line");

    click(cx, handle, "trusted-link-remove-vscode");
    assert_eq!(apps::trusted(), ["slack"], "the kind is forgotten and the other stays");
    assert_eq!(*told.borrow(), 1, "the window is told once, to write the layout file");
    assert!(said(cx, &view).contains("trusted slack"), "{}", said(cx, &view));
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("trusted-kind-vscode") && boxes.has("trusted-kind-slack"));

    click(cx, handle, "trusted-link-remove-slack");
    assert!(apps::trusted().is_empty());
    assert_eq!(*told.borrow(), 2);
    assert!(drawn(cx, handle).has("state-trusted-links-empty"), "the last one gone: the card says there is none");
    apps::reset();
}

#[gpui_kit::test]
fn a_search_for_a_link_that_opens_an_app_finds_both_rows_on_the_terminal_page(cx: &mut TestAppContext) {
    apps::reset();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for (query, title) in [
        ("links that open apps", "Links that open apps"),
        ("vscode", "Links that open apps"),
        ("slack", "Links that open apps"),
        ("always open this kind", "Trusted links"),
        ("trusted links", "Trusted links"),
        ("stop trusting", "Trusted links"),
    ] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(
            hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == title),
            "searching for {query:?} finds {title:?} on Terminal: {hits:?}"
        );
    }
}

#[gpui_kit::test]
fn the_sentence_of_the_row_is_one_short_line_in_the_words_of_the_page(cx: &mut TestAppContext) {
    use super::super::trusted_links::{APP_LINKS, HOW_TO_TRUST, NO_TRUSTED_LINKS};
    let _ = cx;
    for sentence in [APP_LINKS.0, HOW_TO_TRUST] {
        assert!(!sentence.ends_with('.') || sentence == HOW_TO_TRUST, "the page's sentences under a title have no full stop: {sentence:?}");
    }
    assert!(APP_LINKS.0.chars().count() <= 72, "a sentence that does not wrap in the page: {:?}", APP_LINKS.0);
    assert_eq!(NO_TRUSTED_LINKS, "No trusted links", "the words of the empty card, as the task says them");
}
