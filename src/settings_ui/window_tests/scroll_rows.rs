//! The Scrolling section of the Terminal page: a row each for Smooth scrolling, Overscroll and Scroll speed with a sentence under each, a press
//! that picks the row's key, the overscroll's row left out while smooth scrolling is off (`hung.rs`), and a search that finds them.

use super::cursor_rows::into_view;
use super::*;
use crate::config::SCROLL_SPEED_STEPS;

// Mended to the new fact (`build169`, k2): the five speeds are a select, so the page draws the chip `select-scroll-speed` and the five stand in its list, one under
// the other, under the names they had in the track.
#[gpui_kit::test]
fn the_terminal_page_has_a_scrolling_section_with_three_rows_and_a_press_picks_each_key(cx: &mut TestAppContext) {
    // Mended to the new fact (a row that waits on a switch that is off is not drawn): the overscroll's row stands while the scrolling is smooth, so the page is opened with it smooth, and a press on the
    // switch of the smooth scrolling is the one that turns it off.
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::parse("[terminal]\nsmooth_scroll = true\n").unwrap());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    for name in ["smooth-scroll", "overscroll", "select-scroll-speed", "settings-row-smooth-scrolling", "settings-row-overscroll", "settings-row-scroll-speed"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("scroll")).collect::<Vec<_>>());
    }
    assert!(!boxes.has("scroll-speed-normal"), "the five steps are in the list, which is shut");
    // The chip of the speed stands inside the card, and the five steps are one column when the list is open.
    let body = boxes.at("settings-body");
    let steps = into_view(cx, handle, &view, "select-scroll-speed");
    let chip = steps.at("select-scroll-speed");
    assert!(chip.x >= body.x && chip.right() <= body.right() + 0.5, "inside the card {body:?}: {chip:?}");
    click(cx, handle, "select-scroll-speed");
    let list = drawn(cx, handle);
    let words = ["slowest", "slow", "normal", "fast", "fastest"].map(|name| list.at(&format!("scroll-speed-{name}")));
    assert!(words.iter().all(|word| (word.x - words[0].x).abs() < 0.5), "the five stand in one column: {words:?}");
    assert!(words.windows(2).all(|pair| same(pair[1].y - pair[0].y, controls::MENU_PITCH)), "one under the other: {words:?}");
    // The list is open already, so the first press is on one of its rows; the others open it again, and the switches are pressed in between.
    let presses = [
        ("scroll-speed-slowest", Pick::ScrollSpeed(0.25)),
        ("smooth-scroll", Pick::SmoothScroll(false)),
        ("overscroll", Pick::Overscroll(true)),
        ("scroll-speed-slow", Pick::ScrollSpeed(0.5)),
        ("scroll-speed-fast", Pick::ScrollSpeed(2.0)),
        ("scroll-speed-fastest", Pick::ScrollSpeed(4.0)),
    ];
    for (ix, (name, pick)) in presses.iter().enumerate() {
        if name.starts_with("scroll-speed-") {
            if ix > 0 {
                into_view(cx, handle, &view, "select-scroll-speed");
                click(cx, handle, "select-scroll-speed");
            }
        } else {
            into_view(cx, handle, &view, name);
        }
        click(cx, handle, name);
        assert_eq!(picked.borrow().last(), Some(pick), "a press on {name}");
    }
    assert_eq!(picked.borrow().len(), presses.len(), "one pick for each press: {:?}", picked.borrow());
    assert_eq!(SCROLL_SPEED_STEPS.len(), 5);
}

#[gpui_kit::test]
fn the_speed_row_lights_the_step_nearest_to_the_file_and_the_sentences_say_what_each_row_does(cx: &mut TestAppContext) {
    for (written, lit) in [(0.25f32, "Slowest"), (0.5, "Slow"), (1.0, "Normal"), (1.4, "Normal"), (2.0, "Fast"), (4.0, "Fastest"), (5.0, "Fastest")] {
        let config = Config::parse(&format!("[terminal]\nscroll_speed = {written:?}\n")).unwrap();
        let (guard, _handle, view) = settings_window(cx, Page::Terminal, &config);
        let line = said(cx, &view);
        assert!(line.contains(&format!("speed {lit} ({written})")), "{written} lights {lit}: {line}");
        drop(guard);
    }
    let (guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let line = said(cx, &view);
    assert!(line.contains("scrolling: smooth off, overscroll off, speed Normal (1)"), "{line}");
    // Under each title, one sentence, in the words of the page: what it does, and for the speed what the key does; the overscroll's row is drawn only while the scrolling is smooth.
    use super::super::terminal_page::{OVERSCROLL, SMOOTH_SCROLL, scroll_speed_words};
    let speed_words = scroll_speed_words();
    assert_eq!(SMOOTH_SCROLL.0, "Moves the text by the pixel and glides the steps of a wheel");
    assert_eq!(speed_words.0, "Multiplies wheel and trackpad; Option on a wheel is five times faster", "a Mac's words in a window of a test; a PC's say Alt (`os_words`)");
    assert_eq!(OVERSCROLL.0, "Gives a little at the ends of the history and springs back");
    assert_eq!(super::hung_rows::row_detail(cx, handle, &view, Page::Terminal, "Overscroll"), None, "no row, so no sentence, while the scrolling is not smooth");
    drop(guard);
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::parse("[terminal]\nsmooth_scroll = true\n").unwrap());
    assert_eq!(super::hung_rows::row_detail(cx, handle, &view, Page::Terminal, "Overscroll").as_deref(), Some(OVERSCROLL.0));
    for sentence in [SMOOTH_SCROLL.0, OVERSCROLL.0, speed_words.0, crate::os_words::system_words_as(true, speed_words.0)] {
        assert!(sentence.chars().count() <= 72, "a sentence that does not wrap in the page: {sentence:?}");
        assert!(!sentence.ends_with('.'), "the page's sentences have no full stop: {sentence:?}");
    }
}

// Mended to the new fact (a row that waits on a switch that is off is not drawn): the switch of the overscroll was dim while the scrolling was not smooth, and the reading said `(dimmed: ...)`; the row is
// not drawn then, what the file says about it stays in the reading, and the row turns when it is drawn.
#[gpui_kit::test]
fn the_overscroll_row_is_left_out_while_smooth_scrolling_is_off_and_is_there_and_turns_when_it_is_on(cx: &mut TestAppContext) {
    for smooth in [false, true] {
        let config = Config::parse(&format!("[terminal]\nsmooth_scroll = {smooth}\noverscroll = true\n")).unwrap();
        let (_guard, handle, view) = settings_window(cx, Page::Terminal, &config);
        let (picked, _listening) = listen(cx, &view);
        let line = said(cx, &view);
        assert!(line.contains(&format!("smooth {}, overscroll on", if smooth { "on" } else { "off" })), "{line}");
        assert!(!line.contains("dimmed"), "nothing is said to be dimmed any more: {line}");
        let titles = super::hung_rows::row_titles(cx, handle, &view, Page::Terminal);
        assert_eq!(titles.contains(&"Overscroll"), smooth, "smooth {smooth}: the row is there while the pane moves by the pixel and not while it does not: {titles:?}");
        assert!(titles.contains(&"Smooth scrolling"), "smooth {smooth}: the row that the overscroll hangs on is always there");
        if smooth {
            into_view(cx, handle, &view, "overscroll");
            click(cx, handle, "overscroll");
            assert_eq!(*picked.borrow(), [Pick::Overscroll(false)], "smooth {smooth}");
        }
    }
}

#[gpui_kit::test]
fn a_search_for_scrolling_finds_the_three_rows_on_the_terminal_page(cx: &mut TestAppContext) {
    // Mended to the new fact: the overscroll's row is found while the scrolling is smooth (`hung_rows.rs` says that it is not found while it is not).
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::parse("[terminal]\nsmooth_scroll = true\n").unwrap());
    for (query, title) in [
        ("smooth scrolling", "Smooth scrolling"),
        ("trackpad", "Smooth scrolling"),
        ("overscroll", "Overscroll"),
        ("rubber band", "Overscroll"),
        ("scroll speed", "Scroll speed"),
        ("wheel faster", "Scroll speed"),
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
        assert!(hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == title), "searching for {query:?} finds {title:?} on Terminal: {hits:?}");
    }
}
