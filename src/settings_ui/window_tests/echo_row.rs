//! The row of the echo at once on the Terminal page: its switch, a press that picks its key (on until the file or a press says not), the
//! sentence under its title in the words of the page, and a search that finds it.

use super::cursor_rows::into_view;
use super::*;

#[gpui_kit::test]
fn the_terminal_page_has_a_row_for_the_echo_at_once_and_a_press_turns_it_off_and_on(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("echo at once on remote panes: on"), "it is on until it is turned off: {line}");
    let boxes = drawn(cx, handle);
    for name in ["remote-echo", "settings-row-echo-at-once-on-remote-panes"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("echo")).collect::<Vec<_>>());
    }
    into_view(cx, handle, &view, "remote-echo");
    click(cx, handle, "remote-echo");
    assert_eq!(*picked.borrow(), [Pick::RemoteEcho(false)], "a press on the switch of a row that is on turns it off");
    // One window at a time: the lock of the first is let go before the second is opened.
    drop(_guard);
    let off = Config::parse("[terminal]\nremote_echo = false\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &off);
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("echo at once on remote panes: off"));
    into_view(cx, handle, &view, "remote-echo");
    click(cx, handle, "remote-echo");
    assert_eq!(*picked.borrow(), [Pick::RemoteEcho(true)]);
}

#[gpui_kit::test]
fn the_sentence_of_the_echo_row_is_one_short_line_in_the_words_of_the_page(cx: &mut TestAppContext) {
    use super::super::terminal_page::REMOTE_ECHO;
    let _ = cx;
    assert_eq!(REMOTE_ECHO.0, "Shows what you type at once when a computer is slow to answer");
    assert!(REMOTE_ECHO.0.chars().count() <= 72, "a sentence that does not wrap in the page: {:?}", REMOTE_ECHO.0);
    assert!(!REMOTE_ECHO.0.ends_with('.'), "the page's sentences have no full stop");
    // The words of the Cursio window: a Computer, and no word of another product's for what is shown.
    assert!(REMOTE_ECHO.0.contains("computer"), "{:?}", REMOTE_ECHO.0);
}

#[gpui_kit::test]
fn a_search_for_the_echo_finds_its_row_on_the_terminal_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["echo at once", "ssh lag", "slow link", "predictive"] {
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
            hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == "Echo at once on remote panes"),
            "searching for {query:?} finds the row on Terminal: {hits:?}"
        );
    }
}
