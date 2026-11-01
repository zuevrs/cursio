//! The rows that the Rex-list pack (`build116`) put on the Terminal page, as a person meets them: the five choices of the Option key in one row,
//! and a weight that is a number of the file's own.

use super::cursor_rows::into_view;
use super::*;
use crate::config::{FontWeight, OptionKey};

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
