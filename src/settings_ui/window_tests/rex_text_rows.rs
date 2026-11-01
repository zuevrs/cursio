//! The rows that the Rex-list pack (`build116`) put on the Terminal page, as a person meets them: the five choices of the Option key in one row.

use super::cursor_rows::into_view;
use super::*;
use crate::config::OptionKey;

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
