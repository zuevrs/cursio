//! The rows that the Rex-list pack (`build116`) put on the Terminal page, as a person meets them: the five choices of the Option key in one row,
//! the speed and the time of the cursor's blink, the switch of the copy flash, the switch of the generated titles,
//! and the switch that holds the text to the theme's sixteen colours (while it is on, the contrast row is left out: the palette includes it).

use super::cursor_rows::into_view;
use super::select::choose;
use super::*;
use crate::config::{OptionKey, TabTitle};

/// A config that says what the text says and nothing else.
fn said(text: &str) -> Config {
    Config::parse(text).expect("a config the tests wrote")
}

// Mended to the new fact (`build169`, k2): five words are a select, so the Option key is ONE chip inside the card and the five stand in its list, one
// under the other, under the names they had in the track.
#[gpui_kit::test]
fn the_five_choices_of_the_option_key_are_one_select_inside_the_card_and_each_press_picks_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let body = drawn(cx, handle).at("settings-body");
    let names: [&'static str; 5] = ["option-as-meta-alt", "option-as-meta-special", "option-as-meta-left", "option-as-meta-right", "option-as-meta-auto"];
    let first = into_view(cx, handle, &view, "select-option-as-meta");
    let chip = first.at("select-option-as-meta");
    assert!(chip.x >= body.x && chip.right() <= body.right() + 0.5, "inside the card {body:?}: {chip:?}");
    assert!(names.iter().all(|name| !first.has(name)), "the five are in the list, which is shut");
    click(cx, handle, "select-option-as-meta");
    let list = drawn(cx, handle);
    let rows = names.map(|name| list.at(name));
    assert!(rows.iter().all(|row| (row.x - rows[0].x).abs() < 0.5), "the five stand in one column: {rows:?}");
    assert!(rows.windows(2).all(|pair| same(pair[1].y - pair[0].y, controls::MENU_PITCH)), "one under the other: {rows:?}");
    let keys = [OptionKey::Alt, OptionKey::Special, OptionKey::Left, OptionKey::Right, OptionKey::Auto];
    for (ix, (name, key)) in names.into_iter().zip(keys).enumerate() {
        if ix == 0 {
            // The list is open already.
            click(cx, handle, name);
        } else {
            into_view(cx, handle, &view, "select-option-as-meta");
            choose(cx, handle, "select-option-as-meta", name);
        }
        assert_eq!(picked.borrow().last(), Some(&Pick::OptionKey(key)), "a press on {name}");
    }
    assert_eq!(picked.borrow().len(), keys.len(), "one pick for each press: {:?}", picked.borrow());
}

// Taken out (his A1163d, "the same thing twice"): the test of the row `Weight` with its three steps and the fourth of a number of its own. The row stands for the three of weight, thicker text and
// thinner text, and its tests are `font_stroke_weight_row.rs`; a file's own number is still read as it always was (`config/stroke_weight_tests.rs`).

// MENDED to the new fact (his A1163d, "the same thing twice"): the row of four speeds is gone (a chip and a list that said what the time below it said); the blink has ONE row, the time, which moves from the rate in force.
// Mended to the NEW fact (a row that waits on a switch that is off is not drawn, `hung.rs`): the time is there while the cursor blinks, so each window says that it blinks.
#[gpui_kit::test]
fn the_blink_has_one_row_for_its_time_that_moves_from_the_rate_in_force_and_no_row_of_speeds(cx: &mut TestAppContext) {
    let (guard, handle, view) = settings_window(cx, Page::Terminal, &said("[terminal]\ncursor_blink = \"on\"\n"));
    let (picked, _listening) = listen(cx, &view);
    let boxes = into_view(cx, handle, &view, "cursor-blink-interval-up");
    for name in ["cursor-blink-interval-down", "cursor-blink-interval-up"] {
        assert!(boxes.has(name), "{name} is on the Terminal page");
    }
    assert!(!boxes.0.keys().any(|name| name.contains("cursor-blink-speed")), "no row of speeds: {:?}", boxes.0.keys().filter(|name| name.contains("blink")).collect::<Vec<_>>());
    assert!(!boxes.has("cursor-blink-interval-reset"), "the usual time has no Reset");
    let presses = [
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
    let (guard, handle, view) = settings_window(cx, Page::Terminal, &said("[terminal]\ncursor_blink = \"on\"\ncursor_blink_speed = \"slow\"\n"));
    let (picked, _listening) = listen(cx, &view);
    for (name, want) in [("cursor-blink-interval-up", 850), ("cursor-blink-interval-down", 750)] {
        into_view(cx, handle, &view, name);
        click(cx, handle, name);
        assert_eq!(picked.borrow().last(), Some(&Pick::CursorBlinkInterval(want)), "slow, a press on {name}");
    }
    // A word of the older speed that is still in the file is not the usual time: the row has its Reset, which takes both keys out.
    assert!(drawn(cx, handle).has("cursor-blink-interval-reset"), "a file that says slow is not at the usual time");
    // One window at a time: the guard is the lock of the window tests, and a second window opened while it is held waits for it for ever.
    drop(guard);
    // MENDED (his A1163d): the time alone is the fact, so the file says no `custom` beside it.
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &said("[terminal]\ncursor_blink = \"on\"\ncursor_blink_interval = 2000\n"));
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

// Mended to the new fact (a row that waits on a switch that is off is not drawn): while the palette is forced the contrast row said `Included automatically ...` under a dimmed switch; it is not drawn then.
#[gpui_kit::test]
fn the_forced_palette_is_a_switch_that_is_off_and_while_it_is_on_the_contrast_row_is_left_out(cx: &mut TestAppContext) {
    let (guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    assert!(into_view(cx, handle, &view, "force-palette").has("force-palette"), "the switch is on the Terminal page");
    let titles = super::hung_rows::row_titles(cx, handle, &view, Page::Terminal);
    assert!(titles.contains(&"Fix low contrast"), "the contrast's own row is there while the palette is not forced: {titles:?}");
    click(cx, handle, "force-palette");
    assert_eq!(picked.borrow().last(), Some(&Pick::ForcePalette(true)));

    // One window at a time: the guard is the lock of the window tests, and a second window opened while it is held waits for it for ever.
    drop(guard);
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &said("[terminal]\nforce_palette = true\n"));
    let (picked, _listening) = listen(cx, &view);
    let titles = super::hung_rows::row_titles(cx, handle, &view, Page::Terminal);
    assert!(!titles.contains(&"Fix low contrast"), "the floor of contrast is included, so the row is not drawn: {titles:?}");
    // The way back is still on the page: a person who turns the palette off finds the contrast row as they left it.
    into_view(cx, handle, &view, "force-palette");
    click(cx, handle, "force-palette");
    assert_eq!(picked.borrow().last(), Some(&Pick::ForcePalette(false)));
}

// Taken out (his A1163d): `Weight` is `Stroke weight`, which has no state that a family with one weight covers (Thinner says "if the font has one" and Thicker works on any font), so the two tests of that
// state and of the words of its line went with the row, as did `termfont::one_weight_in_test`, which only they used.
