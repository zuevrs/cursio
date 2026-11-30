//! Settings, Appearance, `Words on tabs` (`tab_words`, b3318): a switch in the card `Tab behaviour` (the Rail page's until his A1163d), after the one for the hop of the icon. It is off in a window that a script drives until the file says on (a person's own window has it on, b3914), a press picks its own key
//! and nothing else, the readout says how it stands, and the search finds the row by what a person who wants the tabs to say what their agents ask would type.

use super::agent_list::{found, scrolled_to};
use super::rex_rail::card_holding;
use super::*;

#[gpui_kit::test]
fn the_switch_is_off_to_begin_with_stands_after_the_hop_and_a_press_picks_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = scrolled_to(cx, handle, &view, "tab-words");
    let (bounce, words, card) = (boxes.at("tab-bounce"), boxes.at("tab-words"), card_holding(&boxes, "tab-words"));
    assert!(bounce.bottom() <= words.y, "the switch is under the hop's: {bounce:?} {words:?}");
    assert!(words.y >= card.y && words.bottom() <= card.bottom() + 1.0, "in the same card: {words:?} {card:?}");
    assert!(said(cx, &view).contains("tab words: off"), "{}", said(cx, &view));
    click(cx, handle, "tab-words");
    assert_eq!(*picked.borrow(), [Pick::TabWords(true)], "a press says only its own key");
    let on = Config { tab_words: Some(true), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&on, ThemeChoice::Auto, cx))).unwrap();
    drawn(cx, handle);
    assert!(said(cx, &view).contains("tab words: on"), "{}", said(cx, &view));
    assert!(said(cx, &view).contains("tab bounce: off"), "the hop's switch is not touched: {}", said(cx, &view));
    scrolled_to(cx, handle, &view, "tab-words");
    click(cx, handle, "tab-words");
    assert_eq!(*picked.borrow(), [Pick::TabWords(true), Pick::TabWords(false)]);
}

#[gpui_kit::test]
fn a_search_for_the_words_of_the_switch_finds_its_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for typed in ["words on tabs", "tab announce", "agent asks"] {
        let rows = found(cx, handle, &view, typed);
        assert!(rows.contains(&"appearance/Words on tabs".to_string()), "{typed:?} finds the row: {rows:?}");
    }
}
