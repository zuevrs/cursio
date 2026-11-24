//! The rows that the Rex-list pack (`build116`) put on the Terminal page, as a person meets them: the five choices of the Option key in one row,
//! a weight that is a number of the file's own, the speed and the time of the cursor's blink, the switch of the copy flash, the switch of the generated titles,
//! and the switch that holds the text to the theme's sixteen colours (while it is on, the contrast row says it is included).

use super::cursor_rows::{how_clear, into_view};
use super::select::choose;
use super::*;
use crate::config::{CursorBlinkSpeed, FontWeight, OptionKey, TabTitle};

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
    // Mended to the new fact (`build169`, k2): the fourth step makes the row four words, which are a select, so it is the chip `select-font-weight` while the
    // file says a number of its own and the four stand in its list (the three words alone are a track, above).
    let boxes = into_view(cx, handle, &view, "select-font-weight");
    assert!(boxes.has("select-font-weight") && !boxes.has("font-weight-light"), "four steps are one chip: {:?}", boxes.0.keys().filter(|name| name.contains("font-weight")).collect::<Vec<_>>());
    click(cx, handle, "select-font-weight");
    let list = drawn(cx, handle);
    assert!(list.has("font-weight-custom-350"), "the file's own number is a step: {:?}", list.0.keys().filter(|name| name.starts_with("font-weight")).collect::<Vec<_>>());
    click(cx, handle, "font-weight-medium");
    assert_eq!(picked.borrow().last(), Some(&Pick::FontWeight(FontWeight::Medium)), "a press on font-weight-medium");
    into_view(cx, handle, &view, "select-font-weight");
    choose(cx, handle, "select-font-weight", "font-weight-regular");
    assert_eq!(picked.borrow().last(), Some(&Pick::FontWeight(FontWeight::Regular)), "a press on font-weight-regular");
}

// Mended to the new fact (`build169`, k2): the four speeds are a select, so the page draws the chip `select-cursor-blink-speed` and the four stand in its list.
#[gpui_kit::test]
fn the_blink_has_a_speed_row_of_four_and_an_interval_that_moves_from_the_rate_in_force(cx: &mut TestAppContext) {
    let (guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = into_view(cx, handle, &view, "select-cursor-blink-speed");
    for name in ["select-cursor-blink-speed", "cursor-blink-interval-down", "cursor-blink-interval-up"] {
        assert!(boxes.has(name), "{name} is on the Terminal page");
    }
    click(cx, handle, "select-cursor-blink-speed");
    let list = drawn(cx, handle);
    for name in ["cursor-blink-speed-slow", "cursor-blink-speed-normal", "cursor-blink-speed-fast", "cursor-blink-speed-custom"] {
        assert!(list.has(name), "{name} is in the list of the speed");
    }
    click(cx, handle, "cursor-blink-speed-slow");
    assert_eq!(picked.borrow().last(), Some(&Pick::CursorBlinkSpeed(CursorBlinkSpeed::Slow)), "a press on cursor-blink-speed-slow");
    for (name, speed) in [("cursor-blink-speed-fast", CursorBlinkSpeed::Fast), ("cursor-blink-speed-custom", CursorBlinkSpeed::Custom)] {
        into_view(cx, handle, &view, "select-cursor-blink-speed");
        choose(cx, handle, "select-cursor-blink-speed", name);
        assert_eq!(picked.borrow().last(), Some(&Pick::CursorBlinkSpeed(speed)), "a press on {name}");
    }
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

/// What the Weight row says under its title, as the page builds it now.
fn weight_line(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> String {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.items(Page::Terminal, window, cx)
                .into_iter()
                .find_map(|item| match item {
                    Item::Row(row) if row.title == "Weight" => row.detail.map(|(text, _)| text.to_string()),
                    _ => None,
                })
                .unwrap_or_default()
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn a_family_that_has_one_weight_turns_the_weight_row_off_with_a_line_and_one_that_has_more_leaves_it_on(cx: &mut TestAppContext) {
    // The text system of a window test has no fonts to ask: the test says which family has one weight (`termfont::one_weight_in_test`).
    let _one = crate::termfont::one_weight_in_test(&["Monaco"]);
    let (guard, handle, view) = settings_window(cx, Page::Terminal, &said("[font]\nfamily = \"Monaco\"\n"));
    let (picked, _listening) = listen(cx, &view);
    let boxes = into_view(cx, handle, &view, "font-weight-light");
    assert!(boxes.has("font-weight-fixed"), "the row is covered, which is how it is off: {:?}", boxes.0.keys().filter(|name| name.contains("font-weight")).collect::<Vec<_>>());
    assert_eq!(weight_line(cx, handle, &view), terminal_page::weight_words(true), "the line says the font fixes it");
    click(cx, handle, "font-weight-light");
    assert!(picked.borrow().is_empty(), "a press on a step of the row that is off picks nothing: {:?}", picked.borrow());
    // A key that reaches the row is no more heard than the mouse: the pick itself is refused.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.pick(Pick::FontWeight(FontWeight::Medium), cx))).expect("the window is open");
    assert!(picked.borrow().is_empty(), "a pick that is made for a family of one weight is not made: {:?}", picked.borrow());

    // One window at a time: the guard is the lock of the window tests.
    drop(guard);
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &said("[font]\nfamily = \"Menlo\"\n"));
    let (picked, _listening) = listen(cx, &view);
    let boxes = into_view(cx, handle, &view, "font-weight-light");
    assert!(!boxes.has("font-weight-fixed"), "a family with more than one weight has the row on");
    assert_ne!(weight_line(cx, handle, &view), terminal_page::weight_words(true), "and the line it had");
    click(cx, handle, "font-weight-light");
    assert_eq!(picked.borrow().last(), Some(&Pick::FontWeight(FontWeight::Light)), "a press picks");
}

/// A person looks for the Weight row by a word of the line it says under its title, and the line is one of two (`weight_words`): the one for a family that has one weight is not the one for a family that
/// has more. The table of the search is made with no text system to ask which family the panes are drawn in has, so it holds the words of both lines, and a word of either finds the row.
#[gpui_kit::test]
fn the_weight_row_is_found_by_a_word_of_the_line_it_says_in_either_of_its_states(cx: &mut TestAppContext) {
    let _one = crate::termfont::one_weight_in_test(&["Monaco"]);
    for (family, fixed) in [("Monaco", true), ("Menlo", false)] {
        let (guard, handle, view) = settings_window(cx, Page::Terminal, &said(&format!("[font]\nfamily = \"{family}\"\n")));
        assert_eq!(weight_line(cx, handle, &view), terminal_page::weight_words(fixed), "{family}: the page says the line of its state");
        for word in terminal_page::weight_words(fixed).split_whitespace().filter(|word| word.chars().count() > 4) {
            let found = cx.update(|cx| view.read(cx).found_rows(word));
            assert!(
                found.iter().any(|hit| hit.page == Page::Terminal && hit.title == "Weight"),
                "{family}: `{word}` is a word of what the row says ({:?}) and the search does not find the row by it: {:?}",
                terminal_page::weight_words(fixed),
                found.iter().map(|hit| hit.title).collect::<Vec<_>>()
            );
        }
        // One window at a time: the guard is the lock of the window tests.
        drop(guard);
    }
}
