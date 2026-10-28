//! The Scrolling section of the Terminal page: a row each for Smooth scrolling, Overscroll and Scroll speed with a sentence under each, a press
//! that picks the row's key, the overscroll's switch dim while smooth scrolling is off (and still turning), and a search that finds them.

use super::cursor_rows::{how_clear, into_view};
use super::*;
use crate::config::SCROLL_SPEED_STEPS;

#[gpui_kit::test]
fn the_terminal_page_has_a_scrolling_section_with_three_rows_and_a_press_picks_each_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    for name in [
        "smooth-scroll",
        "overscroll",
        "scroll-speed-slowest",
        "scroll-speed-slow",
        "scroll-speed-normal",
        "scroll-speed-fast",
        "scroll-speed-fastest",
        "settings-row-smooth-scrolling",
        "settings-row-overscroll",
        "settings-row-scroll-speed",
    ] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("scroll")).collect::<Vec<_>>());
    }
    // The five steps of the speed stand in one row, inside the card.
    let body = boxes.at("settings-body");
    let steps = into_view(cx, handle, &view, "scroll-speed-normal");
    let same_row = ["slowest", "slow", "normal", "fast", "fastest"].map(|name| steps.at(&format!("scroll-speed-{name}")).y);
    assert!(same_row.iter().all(|y| (*y - same_row[0]).abs() < 0.5), "the five stand in one row: {same_row:?}");
    let ends = ["scroll-speed-slowest", "scroll-speed-fastest"].map(|name| steps.at(name));
    assert!(ends.iter().all(|end| end.x >= body.x && end.right() <= body.right() + 0.5), "inside the card {body:?}: {ends:?}");
    let presses = [
        ("smooth-scroll", Pick::SmoothScroll(true)),
        ("overscroll", Pick::Overscroll(true)),
        ("scroll-speed-slowest", Pick::ScrollSpeed(0.25)),
        ("scroll-speed-slow", Pick::ScrollSpeed(0.5)),
        ("scroll-speed-fast", Pick::ScrollSpeed(2.0)),
        ("scroll-speed-fastest", Pick::ScrollSpeed(4.0)),
    ];
    for (name, pick) in &presses {
        into_view(cx, handle, &view, name);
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
    let (guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let line = said(cx, &view);
    assert!(line.contains("scrolling: smooth off, overscroll off (dimmed: smooth scrolling is off), speed Normal (1)"), "{line}");
    // Under each title, one sentence, in the words of the page: what it does, and for the speed what the key does; the overscroll's says
    // that it does nothing while the smooth scrolling is off.
    use super::super::terminal_page::{OVERSCROLL, SCROLL_SPEED, SMOOTH_SCROLL};
    let words = |cx: &mut TestAppContext, view: &Entity<SettingsView>| cx.update(|cx| view.read(cx).overscroll_words());
    assert_eq!(SMOOTH_SCROLL.0, "Moves the text by the pixel and glides the steps of a wheel");
    assert_eq!(SCROLL_SPEED.0, "Multiplies wheel and trackpad; Option on a wheel is five times faster");
    assert_eq!(OVERSCROLL.0, "Gives a little at the ends of the history and springs back");
    assert_eq!(words(cx, &view), "Does nothing while Smooth scrolling is off");
    drop(guard);
    let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::parse("[terminal]\nsmooth_scroll = true\n").unwrap());
    assert_eq!(words(cx, &view), OVERSCROLL.0);
    for sentence in [SMOOTH_SCROLL.0, OVERSCROLL.0, SCROLL_SPEED.0] {
        assert!(sentence.chars().count() <= 72, "a sentence that does not wrap in the page: {sentence:?}");
        assert!(!sentence.ends_with('.'), "the page's sentences have no full stop: {sentence:?}");
    }
}

#[gpui_kit::test]
fn the_overscroll_switch_is_dim_while_smooth_scrolling_is_off_and_whole_when_it_is_on_and_it_still_turns(cx: &mut TestAppContext) {
    let mut clear = Vec::new();
    for smooth in [false, true] {
        let config = Config::parse(&format!("[terminal]\nsmooth_scroll = {smooth}\noverscroll = true\n")).unwrap();
        let (_guard, handle, view) = settings_window(cx, Page::Terminal, &config);
        let (picked, _listening) = listen(cx, &view);
        let line = said(cx, &view);
        assert!(line.contains(&format!("smooth {}, overscroll on", if smooth { "on" } else { "off" })), "{line}");
        assert_eq!(line.contains("(dimmed: smooth scrolling is off)"), !smooth, "{line}");
        clear.push((smooth, how_clear(cx, handle, &view, "overscroll")));
        // A dim switch is a switch that does nothing yet, and it still turns: the choice can be made before the smooth scrolling is.
        click(cx, handle, "overscroll");
        assert_eq!(*picked.borrow(), [Pick::Overscroll(false)], "smooth {smooth}");
    }
    let (off, on) = (clear[0].1, clear[1].1);
    assert!(on > 0.99, "the switch is whole while the pane moves by the pixel: {clear:?}");
    assert!(off > 0.0 && off < 0.6, "and has the look of what cannot be used while it does not (`controls::DISABLED`): {clear:?}");
}

#[gpui_kit::test]
fn a_search_for_scrolling_finds_the_three_rows_on_the_terminal_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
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
