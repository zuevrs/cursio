//! The rows that the Rex-list pack (`build116`) put on the Terminal page, as a person meets them: the five choices of the Option key in one row,
//! a weight that is a number of the file's own, the speed and the time of the cursor's blink, the switch of the copy flash, the switch of the generated titles,
//! and the switch that holds the text to the theme's sixteen colours (while it is on, the contrast row says it is included).

use super::cursor_rows::{how_clear, into_view};
use super::*;
use crate::config::{CursorBlinkSpeed, FontWeight, OptionKey, TabTitle};

/// A config that says what the text says and nothing else.
fn said(text: &str) -> Config {
    Config::parse(text).expect("a config the tests wrote")
}

#[gpui_kit::test]
fn the_five_choices_of_the_option_key_stand_in_one_row_inside_the_card_and_each_press_picks_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let body = drawn(cx, handle).at("settings-body");
    let names: [&'static str; 5] = ["option-as-meta-alt", "option-as-meta-special", "option-as-meta-left", "option-as-meta-right", "option-as-meta-auto"];
    let first = into_view(cx, handle, &view, names[0]);
    let heights = names.map(|name| first.at(name).y);
    assert!(heights.iter().all(|y| (*y - heights[0]).abs() < 0.5), "the five stand in one row: {heights:?}");
    let ends = [names[0], names[4]].map(|name| first.at(name));
    assert!(ends.iter().all(|end| end.x >= body.x && end.right() <= body.right() + 0.5), "inside the card {body:?}: {ends:?}");
    let keys = [OptionKey::Alt, OptionKey::Special, OptionKey::Left, OptionKey::Right, OptionKey::Auto];
    for (name, key) in names.into_iter().zip(keys) {
        into_view(cx, handle, &view, name);
        click(cx, handle, name);
        assert_eq!(picked.borrow().last(), Some(&Pick::OptionKey(key)), "a press on {name}");
    }
    assert_eq!(picked.borrow().len(), keys.len(), "one pick for each press: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn the_weight_row_has_three_steps_and_a_fourth_only_while_the_file_says_a_number_of_its_own(cx: &mut TestAppContext) {
    let (guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = into_view(cx, handle, &view, "font-weight-light");
    for name in ["font-weight-light", "font-weight-regular", "font-weight-medium"] {
        assert!(boxes.has(name), "{name} is on the Terminal page");
    }
    assert!(!boxes.0.keys().any(|name| name.starts_with("font-weight-custom")), "no Custom step while the file says a word: {:?}", boxes.0.keys().collect::<Vec<_>>());
    click(cx, handle, "font-weight-light");
    assert_eq!(picked.borrow().last(), Some(&Pick::FontWeight(FontWeight::Light)));

    // One window at a time: the guard is the lock of the window tests, and a second window opened while it is held waits for it for ever.
    drop(guard);
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &said("[font]\nweight = 350\n"));
    let (picked, _listening) = listen(cx, &view);
    let boxes = into_view(cx, handle, &view, "font-weight-custom-350");
    assert!(boxes.has("font-weight-custom-350"), "the file's own number is a step: {:?}", boxes.0.keys().filter(|name| name.starts_with("font-weight")).collect::<Vec<_>>());
    for (name, pick) in [("font-weight-medium", FontWeight::Medium), ("font-weight-regular", FontWeight::Regular)] {
        into_view(cx, handle, &view, name);
        click(cx, handle, name);
        assert_eq!(picked.borrow().last(), Some(&Pick::FontWeight(pick)), "a press on {name}");
    }
}

#[gpui_kit::test]
fn the_blink_has_a_speed_row_of_four_and_an_interval_that_moves_from_the_rate_in_force(cx: &mut TestAppContext) {
    let (guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = into_view(cx, handle, &view, "cursor-blink-speed-slow");
    for name in ["cursor-blink-speed-slow", "cursor-blink-speed-normal", "cursor-blink-speed-fast", "cursor-blink-speed-custom", "cursor-blink-interval-down", "cursor-blink-interval-up"] {
        assert!(boxes.has(name), "{name} is on the Terminal page");
    }
    let presses = [
        ("cursor-blink-speed-slow", Pick::CursorBlinkSpeed(CursorBlinkSpeed::Slow)),
        ("cursor-blink-speed-fast", Pick::CursorBlinkSpeed(CursorBlinkSpeed::Fast)),
        ("cursor-blink-speed-custom", Pick::CursorBlinkSpeed(CursorBlinkSpeed::Custom)),
        // The usual blink is 530 ms, and a press moves it by 50 from there.
        ("cursor-blink-interval-up", Pick::CursorBlinkInterval(580)),
        ("cursor-blink-interval-down", Pick::CursorBlinkInterval(480)),
    ];
    for (name, pick) in &presses {
        into_view(cx, handle, &view, name);
        click(cx, handle, name);
        assert_eq!(picked.borrow().last(), Some(pick), "a press on {name}");
    }
    // Slow is 800 ms and the number moves from what blinks now; at the end of the range the button that goes past it does nothing.
    // One window at a time: the guard is the lock of the window tests, and a second window opened while it is held waits for it for ever.
    drop(guard);
    let (guard, handle, view) = settings_window(cx, Page::Terminal, &said("[terminal]\ncursor_blink_speed = \"slow\"\n"));
    let (picked, _listening) = listen(cx, &view);
    for (name, want) in [("cursor-blink-interval-up", 850), ("cursor-blink-interval-down", 750)] {
        into_view(cx, handle, &view, name);
        click(cx, handle, name);
        assert_eq!(picked.borrow().last(), Some(&Pick::CursorBlinkInterval(want)), "slow, a press on {name}");
    }
    // One window at a time: the guard is the lock of the window tests, and a second window opened while it is held waits for it for ever.
    drop(guard);
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &said("[terminal]\ncursor_blink_speed = \"custom\"\ncursor_blink_interval = 2000\n"));
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "cursor-blink-interval-up");
    click(cx, handle, "cursor-blink-interval-up");
    assert!(picked.borrow().is_empty(), "2000 ms is the longest: {:?}", picked.borrow());
    click(cx, handle, "cursor-blink-interval-down");
    assert_eq!(picked.borrow().last(), Some(&Pick::CursorBlinkInterval(1950)));
}

#[gpui_kit::test]
fn the_copy_flash_is_a_switch_that_is_on_and_a_press_turns_it_off(cx: &mut TestAppContext) {
    let (guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    assert!(into_view(cx, handle, &view, "copy-flash").has("copy-flash"), "the switch is on the Terminal page");
    click(cx, handle, "copy-flash");
    assert_eq!(picked.borrow().last(), Some(&Pick::CopyFlash(false)));
    // One window at a time: the guard is the lock of the window tests, and a second window opened while it is held waits for it for ever.
    drop(guard);
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &said("[terminal]\ncopy_flash = false\n"));
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "copy-flash");
    click(cx, handle, "copy-flash");
    assert_eq!(picked.borrow().last(), Some(&Pick::CopyFlash(true)), "off in the file: a press turns it on");
}

#[gpui_kit::test]
fn the_generated_titles_are_a_switch_that_is_off_and_a_press_picks_generated(cx: &mut TestAppContext) {
    let (guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    assert!(into_view(cx, handle, &view, "tab-title-generated").has("tab-title-generated"), "the switch is on the Terminal page");
    click(cx, handle, "tab-title-generated");
    assert_eq!(picked.borrow().last(), Some(&Pick::TabTitle(TabTitle::Generated)));
    // One window at a time: the guard is the lock of the window tests, and a second window opened while it is held waits for it for ever.
    drop(guard);
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &said("[terminal]\ntab_title = \"generated\"\n"));
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "tab-title-generated");
    click(cx, handle, "tab-title-generated");
    assert_eq!(picked.borrow().last(), Some(&Pick::TabTitle(TabTitle::Shell)), "generated in the file: a press goes back to the shell's titles");
}

#[gpui_kit::test]
fn the_forced_palette_is_a_switch_that_is_off_and_while_it_is_on_the_contrast_row_says_it_is_included(cx: &mut TestAppContext) {
    let (guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    assert!(into_view(cx, handle, &view, "force-palette").has("force-palette"), "the switch is on the Terminal page");
    let usual = cx.update(|cx| view.read(cx).min_contrast_words());
    assert_eq!(usual, "Lifts text that blends into its background", "the contrast's own words while the palette is not forced");
    let clear_off = how_clear(cx, handle, &view, "terminal-min-contrast");
    click(cx, handle, "force-palette");
    assert_eq!(picked.borrow().last(), Some(&Pick::ForcePalette(true)));

    // One window at a time: the guard is the lock of the window tests, and a second window opened while it is held waits for it for ever.
    drop(guard);
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &said("[terminal]\nforce_palette = true\n"));
    let (picked, _listening) = listen(cx, &view);
    let included = cx.update(|cx| view.read(cx).min_contrast_words());
    assert_eq!(included, "Included automatically while Force theme palette for text is on");
    let clear_on = how_clear(cx, handle, &view, "terminal-min-contrast");
    assert!(clear_on < clear_off, "the contrast's switch is dim while the palette is forced (it is included): {clear_on} against {clear_off}");
    // It still turns: a person who turns the palette off again finds the contrast as they left it.
    click(cx, handle, "terminal-min-contrast");
    assert_eq!(picked.borrow().last(), Some(&Pick::TerminalMinContrast(false)));
    into_view(cx, handle, &view, "force-palette");
    click(cx, handle, "force-palette");
    assert_eq!(picked.borrow().last(), Some(&Pick::ForcePalette(false)));
}
