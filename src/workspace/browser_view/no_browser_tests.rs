//! The browser's card where there is no browser to show (build259): what it says by how the browser stands, the buttons that go with each (the
//! ones of the card in Settings, so a person who meets it here has the way out here), nothing to press where the browser cannot run yet, and that
//! it looks again by itself. The windows are GPUI's test platform; nothing starts a browser and the picker is answered by the test.
//!
//! The window tests are Unix only. The last test is plain logic over a `Conn` and a `Standing`, so the two imports it needs (`super::*` and `PathBuf`) are
//! built everywhere: with them gated it was the one test of this file that a Windows build of the tests could not compile.
use super::*;
#[cfg(unix)]
use crate::workspace::door_tests::{quiet_workspace, tab_of};
#[cfg(unix)]
use crate::workspace::popover_kit as kit;
#[cfg(unix)]
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::path::PathBuf;

/// A window with the browser card open and no browser to show it with, as `standing` says.
#[cfg(unix)]
fn without_a_browser(cx: &mut TestAppContext, standing: browser::Standing) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[7600], "page", window, cx);
        let tab = ws.tabs[ws.active].id;
        ws.browser.conn = Conn::NoBrowser(standing);
        ws.browser.used = true;
        ws.browser.window_open = true;
        ws.browser.open_tabs.insert(tab);
        ws.browser.active_tab = Some(tab);
        ws
    })
}

/// What the panel says about itself, as a script reads it.
#[cfg(unix)]
fn told(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| {
        let mut out = String::new();
        view.read(cx).browser_describe(&mut out);
        out
    })
}

#[cfg(unix)]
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

#[cfg(unix)]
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

#[cfg(unix)]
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
