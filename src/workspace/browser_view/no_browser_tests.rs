//! The pane of the Browser where there is no browser to show (build259): what it says by how the browser stands, the buttons that go with each (the
//! ones of the card in Settings, so a person who meets it here has the way out here), nothing to press where the browser cannot run yet, and that
//! it looks again by itself. The windows are GPUI's test platform; nothing starts a browser and the picker is answered by the test.
//!
//! The window tests run on every system: the pane that says there is no browser is drawn in a window of the test platform, and nothing in them is a Unix socket or the system's
//! own browser.
use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit as kit;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::path::PathBuf;

/// A window with a pane of the Browser and no browser to show in it, as `standing` says.
fn without_a_browser(cx: &mut TestAppContext, standing: browser::Standing) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[7600], "page", window, cx);
        ws.browser.conn = Conn::NoBrowser(standing);
        // The pane of the tab in front is the Browser: what it says is said where the pane is.
        ws.make_browser(7600, window, cx);
        ws
    })
}

/// What the browser says about itself, as a script reads it.
fn told(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| {
        let mut out = String::new();
        view.read(cx).browser_describe(&mut out);
        out
    })
}

#[gpui_kit::test]
fn where_none_was_found_the_card_offers_to_install_chrome_and_to_choose_one_and_says_it_looks_again_by_itself(cx: &mut TestAppContext) {
    let (_guard, handle, view) = without_a_browser(cx, browser::Standing::NotFound);
    let names = kit::drawn(cx, handle, "browser-");
    for name in ["browser-install", "browser-choose"] {
        assert!(names.contains(&name.to_string()), "{name} is on the card: {names:?}");
    }
    assert!(!names.contains(&"browser-try-again".to_string()), "the card looks again every two seconds, so there is nothing to try again: {names:?}");
    assert!(told(cx, &view).contains("browser: no browser found: No Chromium browser was found on this computer"), "{}", told(cx, &view));

    kit::click(cx, handle, "browser-", "browser-install");
    assert_eq!(cx.opened_url().as_deref(), Some(browser::CHROME_PAGE), "Install Chrome opens the page of Chrome");
}

#[gpui_kit::test]
fn a_browser_that_was_chosen_and_is_not_there_says_where_it_was_looked_for_and_is_chosen_again_or_given_up(cx: &mut TestAppContext) {
    let (_guard, handle, view) = without_a_browser(cx, browser::Standing::ChosenMissing { path: PathBuf::from("/gone/chrome") });
    let names = kit::drawn(cx, handle, "browser-");
    assert!(names.contains(&"browser-choose".to_string()) && !names.contains(&"browser-install".to_string()), "{names:?}");
    assert!(told(cx, &view).contains("The browser you chose is not there: /gone/chrome"), "{}", told(cx, &view));

    kit::click(cx, handle, "browser-", "browser-choose");
    assert!(cx.did_prompt_for_paths(), "the system's picker was asked for");
    cx.simulate_path_prompt_response(|options| {
        assert!(options.files && !options.directories && !options.multiple, "one program or app: {options:?}");
        None
    });
    cx.run_until_parked();
    assert!(told(cx, &view).contains("no browser found"), "a picker that was cancelled changes nothing");
}

/// His A1013d (`pack_cards_text_walls_1119`): the card of a browser that the settings chose and that is gone had a quiet line under its two buttons that said what the second one does (take
/// the choice out, and Cursio finds one by itself). The button says it, so the line is gone; the card of a browser that `CURSIO_BROWSER` names has no such button, and keeps its line.
#[gpui_kit::test]
fn a_choice_that_is_gone_has_no_line_that_says_what_its_button_says_and_the_variables_card_keeps_its_line(cx: &mut TestAppContext) {
    let gone = || browser::Standing::ChosenMissing { path: PathBuf::from("/gone/chrome") };
    let (_guard, handle, _view) = kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[7600], "page", window, cx);
        ws.config.browser_path = Some("/gone/chrome".to_string());
        ws.browser.conn = Conn::NoBrowser(gone());
        ws.make_browser(7600, window, cx);
        ws
    });
    let names = kit::drawn(cx, handle, "browser-");
    assert!(names.contains(&"browser-use-found".to_string()) && names.contains(&"browser-choose".to_string()), "the two buttons stay: {names:?}");
    let lines = kit::drawn(cx, handle, "state-browser-nobrowser-");
    assert!(lines.contains(&"state-browser-nobrowser-title".to_string()) && lines.contains(&"state-browser-nobrowser-why".to_string()), "{lines:?}");
    assert!(!lines.contains(&"state-browser-nobrowser-hint".to_string()), "no line under the buttons says again what `Use the one Cursio finds` says: {lines:?}");

    drop(_guard);
    let (_guard, handle, _view) = without_a_browser(cx, gone());
    let lines = kit::drawn(cx, handle, "state-browser-nobrowser-");
    assert!(lines.contains(&"state-browser-nobrowser-hint".to_string()), "a browser that the variable names has no button for that, so the card says where to change it: {lines:?}");
}

#[gpui_kit::test]
fn where_the_browser_cannot_run_yet_the_card_is_one_sentence_and_nothing_to_press(cx: &mut TestAppContext) {
    let (_guard, handle, view) = without_a_browser(cx, browser::Standing::NotOnThisSystemYet);
    let names = kit::drawn(cx, handle, "browser-");
    for name in ["browser-install", "browser-choose", "browser-try-again", "browser-use-found"] {
        assert!(!names.contains(&name.to_string()), "{name} is nothing to offer where the browser is not here yet: {names:?}");
    }
    assert!(names.contains(&"state-browser-nobrowser".to_string()) || told(cx, &view).contains("The Browser is not on Windows yet"), "{names:?}");
    assert!(told(cx, &view).contains("The Browser is not on Windows yet: it comes in a later build"), "{}", told(cx, &view));
}

#[test]
fn only_a_card_that_stands_with_no_browser_looks_again_and_only_when_the_standing_is_another() {
    let gone = browser::Standing::ChosenMissing { path: PathBuf::from("/gone/chrome") };
    let card = Conn::NoBrowser(gone.clone());
    assert!(!looks_again(&card, &gone), "the same standing is nothing new: the card is left as it is");
    assert!(looks_again(&card, &browser::Standing::NotFound), "the choice was taken out");
    let there = browser::Standing::Chosen { path: PathBuf::from("/opt/chrome") };
    assert!(looks_again(&Conn::NoBrowser(browser::Standing::NotFound), &there), "a browser was installed or chosen: the card goes and finds it");
    assert!(!looks_again(&Conn::Idle, &there) && !looks_again(&Conn::Starting, &there), "a card that has a browser, or is looking, is left to its own state");
}
