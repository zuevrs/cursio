//! Settings, Terminal, `Cursor`: the row `Trail style` after the switch `Cursor trail`: ten looks (the cells and nine named ones), a choice that picks the one key `cursor_trail_style` and nothing
//! else, the sample at the head of the page that plays the look that is chosen (the cursor hops once when a look is picked and goes where a press says), the words under the row, the search,
//! and a line of words for a script that says the look and where the cursor of the sample is.

use super::cursor_rows::into_view;
use super::rows_keyboard::tap;
use super::select::choose;
use super::*;
use crate::config::TrailStyle;

#[gpui_kit::test]
fn the_cursor_group_has_a_trail_style_row_of_ten_looks_and_a_choice_picks_only_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = into_view(cx, handle, &view, "select-cursor-trail-style");
    for name in ["select-cursor-trail-style", "settings-row-trail-style"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("trail")).collect::<Vec<_>>());
    }
    click(cx, handle, "select-cursor-trail-style");
    let list = drawn(cx, handle);
    for style in TrailStyle::ALL {
        let name = format!("cursor-trail-style-{}", style.word());
        assert!(list.has(&name), "{name} is in the list of the looks: {:?}", list.0.keys().filter(|name| name.starts_with("cursor-trail-style")).collect::<Vec<_>>());
    }
    click(cx, handle, "cursor-trail-style-comet");
    assert_eq!(*picked.borrow(), [Pick::CursorTrailStyle(TrailStyle::Comet)], "a press on cursor-trail-style-comet picks the one key");
    for (name, style) in [("cursor-trail-style-blaze-tapered", TrailStyle::BlazeTapered), ("cursor-trail-style-sweep", TrailStyle::Sweep), ("cursor-trail-style-cells", TrailStyle::Cells)] {
        into_view(cx, handle, &view, "select-cursor-trail-style");
        choose(cx, handle, "select-cursor-trail-style", name);
        assert_eq!(picked.borrow().last(), Some(&Pick::CursorTrailStyle(style)), "a press on {name}");
    }
    // The list shows eight rows at the most, and fewer where the page leaves less room, and scrolls for the rest: the looks at its end are taken with the keys. They start on the look
    // that is chosen (the cells, the first), and Up comes round from the first to the last.
    for (ups, style) in [(1, TrailStyle::Frozen), (2, TrailStyle::Gradient), (3, TrailStyle::Rainbow), (4, TrailStyle::BlazeNoTrail)] {
        into_view(cx, handle, &view, "select-cursor-trail-style");
        click(cx, handle, "select-cursor-trail-style");
        for _ in 0..ups {
            tap(cx, handle, "up");
        }
        tap(cx, handle, "enter");
        assert_eq!(picked.borrow().last(), Some(&Pick::CursorTrailStyle(style)), "Up {ups} time(s) from the cells and Return");
    }
    assert_eq!(picked.borrow().len(), 8, "one pick for each choice: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn the_row_stands_right_after_the_trail_switch_and_the_sample_is_at_the_head_of_the_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| flat_items(view.items(Page::Terminal, window, cx)))).expect("the window is open");
    let at = |title: &str| items.iter().position(|item| match item {
        Item::Row(row) => row.title == title,
        Item::Block { label, .. } | Item::Card { label, .. } => *label == title,
        _ => false,
    });
    let trail = at("Cursor trail").expect("the switch is a row of the page");
    assert_eq!(at("Trail style"), Some(trail + 1), "the look is the next row after the switch it is a look of");
    assert_eq!(at("Cursor glow"), Some(trail + 2), "the glow stands where it stood, after them");
    // MENDED to the new fact: the row `Smooth cursor movement` stands after the glow, so it is the last row of the group and the sample is under it.
    assert_eq!(at("Smooth cursor movement"), Some(trail + 3), "the glide stands after the glow");
    // MENDED to the new fact: the sample of the cursor is not a block under the group any more; the one sample of the page stands under its tabs, before every group, and is the same on each tab.
    assert_eq!(at("Terminal sample"), Some(1), "the sample is the item after the strip of the tabs, which is the first");
    assert_eq!(at("Cursor preview"), None, "and there is no second sample under the cursor rows");
}

#[gpui_kit::test]
fn the_sample_plays_the_look_that_is_chosen_hops_when_one_is_picked_and_goes_where_a_press_says(cx: &mut TestAppContext) {
    let config = Config::parse("[terminal]\ncursor_trail_style = \"comet\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &config);
    let (picked, _listening) = listen(cx, &view);
    let boxes = into_view(cx, handle, &view, "cursor-preview");
    let told = said(cx, &view);
    // MENDED to the new fact: the cursor of the sample begins at the end of the prompt, which is the last line of the sample (it was the end of the first of six commands).
    assert!(told.contains("style comet, preview 5:15 idle"), "the cursor of the sample begins at the end of the prompt, and nothing runs: {told}");
    // A press at the foot and the right of the sample is the last row and the last column that it has, a jump from where the cursor was.
    let sample = boxes.at("cursor-preview");
    press(cx, handle, sample.right() - 2.0, sample.bottom() - 2.0);
    let told = said(cx, &view);
    assert!(told.contains("preview 5:") && told.contains("running"), "a press moves the cursor to the last row and a trail runs: {told}");
    assert!(picked.borrow().is_empty(), "and the press picks nothing: the sample is not a setting: {:?}", picked.borrow());
    // The jump is over after its life and the cursor stays where it went.
    cx.executor().advance_clock(std::time::Duration::from_millis(1000));
    drawn(cx, handle);
    let told = said(cx, &view);
    assert!(told.contains("preview 5:") && told.contains("idle"), "{told}");
    // A look that is picked hops the cursor to its other spot, so that it is seen at work at once.
    into_view(cx, handle, &view, "select-cursor-trail-style");
    choose(cx, handle, "select-cursor-trail-style", "cursor-trail-style-blaze");
    let told = said(cx, &view);
    assert!(told.contains("preview 5:15") && told.contains("running"), "the cursor hopped to the end of the prompt and a trail runs: {told}");
}

#[gpui_kit::test]
fn the_page_says_the_look_in_words_for_a_script_after_the_glow(cx: &mut TestAppContext) {
    let (guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let line = said(cx, &view);
    assert!(line.contains("trail off, glow off, style cells"), "the look is said after the glow, the cells to begin with: {line}");
    drop(guard);
    let turned = Config::parse("[terminal]\ncursor_trail_style = \"rainbow\"\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Terminal, &turned);
    assert!(said(cx, &view).contains("glow off, style rainbow"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_search_for_the_look_finds_its_row_on_the_terminal_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["trail style", "cursor shader", "comet", "rainbow", "blaze"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, found, ..)| *page == Page::Terminal && *found == "Trail style"), "searching for {query:?} finds `Trail style` on Terminal: {hits:?}");
    }
}
