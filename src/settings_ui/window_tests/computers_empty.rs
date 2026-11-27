//! Settings, Computers, where there is no computer but this Mac (Rex Beta's Remote Hosts page has a card of that kind): the card of the list says in a picture, a sentence and a line what a
//! computer is for and shows an address as a real one looks, the one button that takes the person to the field stands under the card, and the block `SSH agent` stands too, so that a person who
//! has no computer yet can see that ssh reaches their keys before the first is added.

use super::*;
use crate::ssh_agent::{Standing, say_in_test};

/// One computer in the list.
fn with_a_computer() -> Config {
    Config { machines: vec![config::MachineConfig { name: "devbox".into(), host: "me@devbox".into(), command: None, ssh_args: Vec::new(), watch: false }], ..Config::default() }
}

#[gpui_kit::test]
fn a_list_with_only_this_mac_says_what_it_is_for_in_its_card_and_has_one_button_under_the_card(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Computers, &Config::default());
    let boxes = drawn(cx, handle);
    for name in ["machine-list", "computers-empty", "computers-add-first"] {
        assert!(boxes.has(name), "{name} is drawn: {:?}", boxes.0.keys().filter(|name| name.starts_with("machine") || name.starts_with("computers")).collect::<Vec<_>>());
    }
    let (card, empty, button) = (boxes.at("machine-list"), boxes.at("computers-empty"), boxes.at("computers-add-first"));
    assert!(empty.y >= card.y && empty.bottom() <= card.bottom() + 1.0 && empty.x >= card.x - 1.0 && empty.right() <= card.right() + 1.0, "the words are in the card: {empty:?} in {card:?}");
    assert!(button.y >= card.bottom() - 1.0, "the button stands under the card: {button:?} under {card:?}");
}

#[gpui_kit::test]
fn a_list_with_a_computer_has_neither_the_words_nor_the_button(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Computers, &with_a_computer());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("machine-list"));
    assert!(!boxes.has("computers-empty") && !boxes.has("computers-add-first"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("computers")).collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_button_puts_the_keyboard_in_the_field_where_ssh_goes_and_picks_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::keyboard_page::touch(cx, handle, &view, "computers-add-first");
    drawn(cx, handle);
    let in_field = cx.update_window(handle, |_, window, cx| view.read(cx).machine_host.read(cx).focus.is_focused(window)).expect("the window is open");
    assert!(in_field, "the keyboard is in the field for the address");
    assert!(picked.borrow().is_empty(), "nothing is written by the button ({:?})", picked.borrow());
}

#[gpui_kit::test]
fn the_block_of_the_ssh_agent_stands_with_no_computer_and_says_how_many_keys_the_agent_holds(cx: &mut TestAppContext) {
    say_in_test(Standing::Keys(3), &[]);
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("ssh-agent-card") && boxes.has("ssh-agent-status"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("ssh")).collect::<Vec<_>>());
    let line = said(cx, &view).lines().find(|line| line.trim_start().starts_with("ssh agent:")).unwrap_or_default().to_string();
    assert!(line.contains("standing Some(Keys(3))"), "{line}");
    // The block stands under the list and the form, and the switch `Only online` is still what waits for the first computer.
    assert!(boxes.at("ssh-agent-card").y > boxes.at("machine-list").bottom(), "the block is under the list");
    assert!(!boxes.has("computers-only-online"));
}

#[test]
fn what_the_agent_answered_is_one_plain_line_for_every_answer_with_no_error_code_in_it() {
    let theme = crate::theme::Theme::from_scheme(crate::theme::schemes::default_for(crate::theme::Appearance::Dark));
    for standing in [Some(Standing::Keys(1)), Some(Standing::Keys(2)), Some(Standing::NoKeys), Some(Standing::NotRunning), None] {
        let (line, _) = super::super::ssh_agent_block::standing_words(standing.as_ref(), &theme);
        assert!(!line.is_empty() && !line.contains('\n') && !line.contains("os error"), "{standing:?}: {line:?}");
    }
    let (one, _) = super::super::ssh_agent_block::standing_words(Some(&Standing::Keys(1)), &theme);
    let (two, _) = super::super::ssh_agent_block::standing_words(Some(&Standing::Keys(2)), &theme);
    assert_eq!((one.as_str(), two.as_str()), ("The agent holds 1 key", "The agent holds 2 keys"), "the count is said as a count, in the singular and the plural");
}
