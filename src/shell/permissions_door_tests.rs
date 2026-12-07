//! The line of the first card that says what macOS may ask for later (`WelcomeEvent::OpenPermissions`): the window opens the settings on the page that tells it and THE CARD STAYS, with Continue
//! still to be pressed. The other ways into the settings put the card away (`open_the_settings`), and the card is marked as read when it goes, so a line that took one of them would end the
//! first run by a press on a sentence. GPUI's test platform over a session that is closed; nothing is started, written or asked.

use super::settings_window_tests::{Opened, ask, in_front, open_view, opened, settle, the_window};
use crate::welcome_ui::WelcomeEvent;
use crate::workspace::WorkspaceEvent;
use gpui_kit::TestAppContext;

fn card_is_open(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.shell.read_with(cx, |shell, _| shell.welcome.is_some())
}

/// The open card says what it says when the line is pressed.
fn press_the_line(cx: &mut TestAppContext, o: &Opened) {
    let card = o.shell.read_with(cx, |shell, _| shell.welcome.clone()).expect("the card is open to press the line on");
    o.handle.update(cx, |_, _, cx| card.update(cx, |_, cx| cx.emit(WelcomeEvent::OpenPermissions))).expect("the window is open");
    settle(cx, o);
}

#[gpui_kit::test]
fn a_press_on_the_line_opens_the_settings_on_the_page_of_what_macos_may_ask_for_and_the_card_stays(cx: &mut TestAppContext) {
    let o = opened(cx);
    ask(cx, &o, |shell, window, cx| shell.open_welcome(window, cx));
    assert!(card_is_open(cx, &o), "the card is open to start with");
    press_the_line(cx, &o);
    let window = the_window(cx).expect("the settings have a window of their own");
    assert!(card_is_open(cx, &o), "the card is still there: nothing was continued, skipped or marked as read");
    let view = open_view(cx, &o).expect("the settings are open");
    assert!(cx.update(|cx| view.read(cx).shows_permissions()), "on the page of what macOS may ask for");
    assert_eq!(in_front(cx), Some(window), "in front, with the keyboard");
}

#[gpui_kit::test]
fn with_the_settings_open_already_the_line_takes_them_to_the_page_and_makes_no_second_window(cx: &mut TestAppContext) {
    let o = opened(cx);
    ask(cx, &o, |shell, window, cx| shell.open_settings(window, cx));
    let first = open_view(cx, &o).expect("the settings are open").entity_id();
    ask(cx, &o, |shell, window, cx| shell.open_welcome(window, cx));
    assert!(card_is_open(cx, &o), "the card is open beside the settings");
    press_the_line(cx, &o);
    assert_eq!(open_view(cx, &o).map(|view| view.entity_id()), Some(first), "the same settings: they were not made again");
    let view = open_view(cx, &o).expect("the settings are open");
    assert!(cx.update(|cx| view.read(cx).shows_permissions()), "taken to the page");
    assert!(card_is_open(cx, &o), "and the card stays");
}

/// What the palette's row asks of the shell: the window of the shell says `OpenPermissions`, which is all that running the row does (`workspace/actions.rs`).
fn run_the_row(cx: &mut TestAppContext, o: &Opened) {
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    o.handle.update(cx, |_, _, cx| local.update(cx, |_, cx| cx.emit(WorkspaceEvent::OpenPermissions))).expect("the window is open");
    settle(cx, o);
}

#[gpui_kit::test]
fn the_palette_row_opens_the_settings_on_the_same_page_and_leaves_the_first_card_alone(cx: &mut TestAppContext) {
    let o = opened(cx);
    ask(cx, &o, |shell, window, cx| shell.open_welcome(window, cx));
    assert!(card_is_open(cx, &o), "the card is open to start with");
    run_the_row(cx, &o);
    let window = the_window(cx).expect("the row opens the settings in a window of their own");
    let view = open_view(cx, &o).expect("the settings are open");
    assert!(cx.update(|cx| view.read(cx).shows_permissions()), "on the page of what macOS may ask for");
    assert_eq!(in_front(cx), Some(window), "in front, with the keyboard");
    assert!(card_is_open(cx, &o), "the card is still there: nothing was continued, skipped or marked as read");
}

#[gpui_kit::test]
fn the_palette_row_takes_settings_that_are_open_to_the_page_and_makes_no_second_window(cx: &mut TestAppContext) {
    let o = opened(cx);
    ask(cx, &o, |shell, window, cx| shell.open_settings(window, cx));
    let first = open_view(cx, &o).expect("the settings are open").entity_id();
    run_the_row(cx, &o);
    assert_eq!(open_view(cx, &o).map(|view| view.entity_id()), Some(first), "the same settings: they were not made again");
    let view = open_view(cx, &o).expect("the settings are open");
    assert!(cx.update(|cx| view.read(cx).shows_permissions()), "taken to the page");
}
