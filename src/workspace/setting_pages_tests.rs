//! The six rows of Settings that gained a page of their values in the palette: `Change option key behavior` and `Change quick terminal display` (the first took Settings to its row, the second went round its
//! three choices with each press, and neither said which one was in use), and `Change cursor trail style...`, `Change animation style...`, `Change scrollbar...` and `Change display language...`, which had no
//! command at all. Each opens the list of the values of its row with the one in use ticked, a press of the command picks nothing by itself, and a pick hands on what the control of that row writes
//! (`WorkspaceEvent::Setting`). Nothing here pins a word of the window: the rows are found by the command's own title and the values are told apart by the pick each makes.

use super::palette_scene_tests::{Opened, find_command, list_is_open, open, palette_says, press, type_words};
use super::setting_lists::values_of;
use super::*;
use crate::config::{AnimationStyle, Language, OptionKey, QuickDisplay, ScrollbarSetting, TrailStyle};
use crate::palette::Command;
use gpui_kit::TestAppContext;

/// The six commands, how many values each page has (the number of variants of its enum), a word that finds one of them, and the pick of that one.
fn pages() -> Vec<(Command, usize, &'static str, Pick)> {
    vec![
        (Command::ChangeOptionKeyBehavior, 5, "left only", Pick::OptionKey(OptionKey::Left)),
        (Command::ChangeQuickTerminalDisplay, 3, "menu", Pick::QuickDisplay(QuickDisplay::MenuBar)),
        (Command::ChangeCursorTrailStyle, 10, "rainbow", Pick::CursorTrailStyle(TrailStyle::Rainbow)),
        (Command::ChangeAnimationStyle, 3, "natural", Pick::AnimationStyle(AnimationStyle::Natural)),
        (Command::ChangeScrollbar, 3, "never", Pick::TerminalScrollbar(ScrollbarSetting::Never)),
        (Command::ChangeLanguage, 3, "russian", Pick::Language(Language::Ru)),
    ]
}

/// The number of a value of one of these settings, from a `match` with no wildcard: a value that is added to an enum fails to compile here until it is given its number, and each page is held to the
/// numbers (every one, once), so that no page can be short of a value of its setting.
fn number(pick: &Pick) -> usize {
    match pick {
        Pick::OptionKey(key) => match key {
            OptionKey::Alt => 0,
            OptionKey::Special => 1,
            OptionKey::Left => 2,
            OptionKey::Right => 3,
            OptionKey::Auto => 4,
        },
        Pick::QuickDisplay(display) => match display {
            QuickDisplay::Mouse => 0,
            QuickDisplay::Window => 1,
            QuickDisplay::MenuBar => 2,
        },
        Pick::CursorTrailStyle(style) => match style {
            TrailStyle::Cells => 0,
            TrailStyle::Warp => 1,
            TrailStyle::Sweep => 2,
            TrailStyle::Comet => 3,
            TrailStyle::Blaze => 4,
            TrailStyle::BlazeTapered => 5,
            TrailStyle::BlazeNoTrail => 6,
            TrailStyle::Rainbow => 7,
            TrailStyle::Gradient => 8,
            TrailStyle::Frozen => 9,
        },
        Pick::AnimationStyle(style) => match style {
            AnimationStyle::Snappy => 0,
            AnimationStyle::Natural => 1,
            AnimationStyle::Off => 2,
        },
        Pick::TerminalScrollbar(bar) => match bar {
            ScrollbarSetting::Automatic => 0,
            ScrollbarSetting::Always => 1,
            ScrollbarSetting::Never => 2,
        },
        Pick::Language(language) => match language {
            Language::En => 0,
            Language::Ru => 1,
            Language::Auto => 2,
        },
        other => panic!("not a pick of these pages: {other:?}"),
    }
}

/// The row that the keys are on, as the script reads it.
fn lit(said: &str) -> String {
    said.lines().find(|line| line.starts_with("  > ")).unwrap_or_else(|| panic!("a row is lit: {said}")).to_string()
}

/// Escape until the search is over: a page opened from the list of commands goes back to that list, and a key that opens the palette would close it.
fn leave(cx: &mut TestAppContext, o: &Opened) {
    for _ in 0..3 {
        if !list_is_open(cx, o) {
            return;
        }
        press(cx, o, "escape");
    }
    assert!(!list_is_open(cx, o), "Escape ends the search");
}

#[test]
fn each_page_lists_every_value_of_its_setting_once_with_one_in_use_and_no_key_of_its_own() {
    for (command, count, _, _) in pages() {
        let values = values_of(command, &Config::default()).unwrap_or_else(|| panic!("{command:?} opens a list"));
        let mut numbers: Vec<usize> = values.iter().map(|value| number(&value.pick)).collect();
        numbers.sort_unstable();
        assert_eq!(numbers, (0..count).collect::<Vec<_>>(), "{command:?}: one row for each value of its setting, none twice");
        assert_eq!(values.iter().filter(|value| value.on).count(), 1, "{command:?}: one value is in use");
        let mut labels: Vec<&str> = values.iter().map(|value| value.label.as_str()).collect();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), count, "{command:?}: no two rows say the same word");
        assert!(command.opens_a_list(), "{command:?}: its row ends in a chevron");
        assert!(command.values_page().is_some(), "{command:?}: it has its page");
        assert_eq!(command.shortcut(), None, "{command:?} has no key of its own");
        assert_eq!(command.key_id(), None, "{command:?} has no row of the Keyboard page of its own");
        assert_eq!(Command::ALL.iter().filter(|each| **each == command).count(), 1, "{command:?} is listed once");
    }
}

#[test]
fn a_page_ticks_the_value_that_the_file_has_and_the_one_a_file_with_nothing_in_it_has_otherwise() {
    // A value that is not the one that a file with nothing says, for each of the six: the page lights that one, whatever the setting started on.
    let file = "animation_style = \"off\"\nlanguage = \"ru\"\n[terminal]\noption_as_meta = \"right\"\nscrollbar = \"never\"\ncursor_trail_style = \"comet\"\n[quick_terminal]\ndisplay = \"menubar\"\n";
    let said = Config::parse(file).expect("a config");
    let blank = Config::parse("").expect("a config");
    let ticked = [
        (Command::ChangeOptionKeyBehavior, Pick::OptionKey(OptionKey::Right), Pick::OptionKey(OptionKey::Auto)),
        (Command::ChangeQuickTerminalDisplay, Pick::QuickDisplay(QuickDisplay::MenuBar), Pick::QuickDisplay(QuickDisplay::Mouse)),
        (Command::ChangeCursorTrailStyle, Pick::CursorTrailStyle(TrailStyle::Comet), Pick::CursorTrailStyle(TrailStyle::Cells)),
        (Command::ChangeAnimationStyle, Pick::AnimationStyle(AnimationStyle::Off), Pick::AnimationStyle(AnimationStyle::Snappy)),
        (Command::ChangeScrollbar, Pick::TerminalScrollbar(ScrollbarSetting::Never), Pick::TerminalScrollbar(ScrollbarSetting::Automatic)),
        (Command::ChangeLanguage, Pick::Language(Language::Ru), Pick::Language(Language::En)),
    ];
    for (command, from_the_file, from_nothing) in ticked {
        for (config, want) in [(&said, &from_the_file), (&blank, &from_nothing)] {
            let values = values_of(command, config).unwrap();
            let on: Vec<&Pick> = values.iter().filter(|value| value.on).map(|value| &value.pick).collect();
            assert_eq!(on, [want], "{command:?}");
        }
    }
}

#[gpui_kit::test]
fn the_page_opens_with_the_value_in_use_lit_and_leaving_it_picks_nothing(cx: &mut TestAppContext) {
    let o = open(cx, "animation_style = \"off\"\nlanguage = \"ru\"\n[terminal]\noption_as_meta = \"right\"\nscrollbar = \"never\"\ncursor_trail_style = \"comet\"\n[quick_terminal]\ndisplay = \"menubar\"\n");
    let in_use = [
        (Command::ChangeOptionKeyBehavior, Pick::OptionKey(OptionKey::Right)),
        (Command::ChangeQuickTerminalDisplay, Pick::QuickDisplay(QuickDisplay::MenuBar)),
        (Command::ChangeCursorTrailStyle, Pick::CursorTrailStyle(TrailStyle::Comet)),
        (Command::ChangeAnimationStyle, Pick::AnimationStyle(AnimationStyle::Off)),
        (Command::ChangeScrollbar, Pick::TerminalScrollbar(ScrollbarSetting::Never)),
        (Command::ChangeLanguage, Pick::Language(Language::Ru)),
    ];
    for (command, pick) in in_use {
        find_command(cx, &o, command);
        press(cx, &o, "enter");
        let said = palette_says(cx, &o);
        assert!(said.starts_with("palette: values"), "{command:?} opens the page of its values: {said}");
        assert!(lit(&said).contains(&format!("{pick:?}, in use")), "{command:?}: the value in use is the one that is lit when the page opens: {said}");
        leave(cx, &o);
        assert!(o.heard.borrow().is_empty(), "{command:?}: leaving the page picks nothing: {:?}", o.heard.borrow());
    }
}

#[gpui_kit::test]
fn a_press_of_the_command_opens_its_page_and_picks_nothing_and_a_word_finds_a_value(cx: &mut TestAppContext) {
    let o = open(cx, "");
    for (command, count, word, pick) in pages() {
        find_command(cx, &o, command);
        press(cx, &o, "enter");
        let said = palette_says(cx, &o);
        assert!(said.starts_with("palette: values"), "{command:?} opens the page of its values: {said}");
        assert!(said.contains(&format!("{count} results")), "{command:?}: {said}");
        assert!(o.heard.borrow().is_empty(), "{command:?}: opening the page picks nothing: {:?}", o.heard.borrow());
        type_words(cx, &o, word);
        let said = palette_says(cx, &o);
        assert!(lit(&said).contains(&format!("{pick:?}")), "{command:?}: `{word}` finds {pick:?}: {said}");
        press(cx, &o, "enter");
        assert!(!list_is_open(cx, &o), "{command:?}: the page is gone");
        assert_eq!(*o.heard.borrow(), std::slice::from_ref(&pick), "{command:?}: the pick hands on the value that was found");
        o.heard.borrow_mut().clear();
    }
}
