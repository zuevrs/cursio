//! The row under `Also the screen` on the Tools page (`build7_screen_polish`): what macOS has not let Cursio do yet, said in one sentence,
//! and the one button that asks. It is drawn only while the level is `Also the screen` and something is missing, so the page at rest is
//! the page it was. macOS is never asked here: `screen::pretend_access` says what it has allowed and the press of the button is counted.

use super::tools_calm::{page_names, tools_window, without_the_browsers_card};
use super::welcome_settings::narrow;
use super::*;
use crate::screen::{Access, Need};

const NONE: Access = Access { recording: false, accessibility: false };
const SCREEN_ONLY: Access = Access { recording: true, accessibility: false };
const MOUSE_ONLY: Access = Access { recording: false, accessibility: true };

/// A config with this level chosen.
fn at(set: config::ToolsSet) -> Config {
    Config { tools: config::ToolsConfig { set }, ..Config::default() }
}

/// The page with macOS saying `access`, opened on the level `set`, after the card has risen: it rises for 120 ms of the wall clock when the
/// page opens, and a box read in the middle of that is a fraction of a point off, which `probe::all` prints rounded to a whole point, so
/// two rows that touch overlapped by one from run to run (the gate of r53 failed the order test 24 runs of 25, alone: `panes` 188 + 127
/// against `look` 314; settled, 40 runs of 40 pass).
fn page(cx: &mut TestAppContext, set: config::ToolsSet, access: Access) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    crate::testkit::screen::pretend_access(Some(access));
    let opened = tools_window(cx, &at(set));
    drawn(cx, opened.1);
    crate::widgets::advance_clock(std::time::Duration::from_millis(500));
    opened
}

/// The window comes back to the front: the system says it was not and then was.
fn comes_back(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let mut away = gpui_kit::VisualTestContext::from_window(handle, cx);
    away.deactivate_window();
    cx.update_window(handle, |_, window, _| window.activate_window()).expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_row_is_drawn_only_while_the_level_is_the_screen_and_macos_has_not_let_cursio_do_both(cx: &mut TestAppContext) {
    for set in [config::ToolsSet::Panes, config::ToolsSet::Look, config::ToolsSet::Screen] {
        for access in [NONE, SCREEN_ONLY, MOUSE_ONLY, Access::ALL] {
            let (_guard, handle, view) = page(cx, set, access);
            let boxes = drawn(cx, handle);
            let there = set == config::ToolsSet::Screen && access != Access::ALL;
            let told = said(cx, &view);
            let context = format!("{set:?} with {access:?}: {:?}", page_names(&boxes));
            assert_eq!(boxes.has("tools-screen-access-note"), there, "the sentence {context}");
            assert_eq!(boxes.has("tools-screen-access-allow"), there, "the button {context}");
            assert_eq!(told.contains("tools screen access:"), there, "the page says it {context}: {told}");
        }
    }
    crate::testkit::screen::pretend_access(None);
}

#[gpui_kit::test]
fn the_page_at_rest_has_the_controls_it_had_whatever_macos_has_allowed(cx: &mut TestAppContext) {
    // Before and after the row: the default level, the three levels and the Threads' switch and row, six rows with six chevrons, three
    // steps, the note and the line of `More`. Nothing was added, with everything missing as with everything allowed.
    for access in [Access::ALL, NONE] {
        let (_guard, handle, view) = page(cx, config::ToolsSet::Panes, access);
        // Mended to the new fact (b3783): the browser's rows are a card of their own on the page at rest (they were behind `More`), and the browsers found make their number depend on the
        // machine, so the count is of the rest of the page, as `tools_calm` counts it.
        let names = without_the_browsers_card(page_names(&drawn(cx, handle)));
        // Mended again to the new fact (the Tools page folds the agents that are not installed under one line): that line has its one `Show`, the last of the controls counted here.
        assert_eq!(names.len(), 3 + 2 + 6 + 6 + 3 + 1 + 1 + 1, "with {access:?}: {names:?}");
        assert!(!names.iter().any(|name| name.starts_with("tools-screen-")), "with {access:?}: {names:?}");
        assert!(!said(cx, &view).contains("tools screen access"), "the page says what it always said: {}", said(cx, &view));
    }
    crate::testkit::screen::pretend_access(None);
}

#[gpui_kit::test]
fn each_state_says_its_one_sentence_under_the_screen_level_with_the_button_under_it(cx: &mut TestAppContext) {
    for access in [NONE, SCREEN_ONLY, MOUSE_ONLY] {
        let (_guard, handle, view) = page(cx, config::ToolsSet::Screen, access);
        let boxes = drawn(cx, handle);
        let (level, note, button) = (boxes.at("tools-set-also-the-screen"), boxes.at("tools-screen-access-note"), boxes.at("tools-screen-access-allow"));
        let context = format!("with {access:?}: level {level:?}, note {note:?}, button {button:?}");
        // The sentence stands under the row of the level, inside the card of the three levels, and the button under the sentence.
        assert!(note.y >= level.bottom() - 0.5, "the sentence is under the row {context}");
        assert!(button.y >= note.bottom() - 0.5, "the button is under the sentence {context}");
        assert!(note.x >= level.x + 24.0 && note.right() <= level.right() + 0.5, "the words stand in the card, under the words of the level {context}");
        assert!(button.x >= level.x && button.right() <= level.right() + 0.5, "the button is in the card {context}");
        assert!(button.h >= 24.0 && button.w >= 24.0, "the button is a hand wide {context}");
        // It is the words of the sentence for what is missing, and the page says them to a script.
        let said_so = access.sentence().expect("something is missing");
        assert!(said(cx, &view).contains(&format!("  tools screen access: {said_so}\n")), "{}", said(cx, &view));
        // The three levels are still the three levels: the other two rows are over this one, in order.
        let (panes, look) = (boxes.at("tools-set-panes-and-browser"), boxes.at("tools-set-look-only"));
        assert!(panes.bottom() <= look.y + 0.5 && look.bottom() <= level.y + 0.5, "{context}, panes {panes:?}, look {look:?}");
        // And the list of agents is under all of it.
        assert!(boxes.at("tools-row-threads").y >= button.bottom(), "the list of who has the tools begins after the row {context}");
    }
    crate::testkit::screen::pretend_access(None);
}

#[gpui_kit::test]
fn the_button_asks_macos_for_the_first_thing_missing_and_the_page_waits_for_what_macos_says(cx: &mut TestAppContext) {
    for (access, pane) in [(NONE, Need::Recording), (MOUSE_ONLY, Need::Recording), (SCREEN_ONLY, Need::Accessibility)] {
        let (_guard, handle, view) = page(cx, config::ToolsSet::Screen, access);
        let before = crate::testkit::screen::asked().len();
        click(cx, handle, "tools-screen-access-allow");
        let asked = crate::testkit::screen::asked();
        assert_eq!(asked[before..], [pane], "a press asked once, for the first thing missing with {access:?}");
        // macOS has not said yes: the row stays as it was until the window is read again.
        let boxes = drawn(cx, handle);
        assert!(boxes.has("tools-screen-access-note") && boxes.has("tools-screen-access-allow"), "{:?}", page_names(&boxes));
        assert!(said(cx, &view).contains(access.sentence().unwrap()), "{}", said(cx, &view));
    }
    crate::testkit::screen::pretend_access(None);
}

#[gpui_kit::test]
fn the_page_reads_macos_when_it_opens_when_the_level_changes_and_when_the_window_comes_back_to_the_front(cx: &mut TestAppContext) {
    // Opened on another level, with nothing allowed: nothing is said. Choosing the screen says it, as the file's change reaches the page.
    let (_guard, handle, view) = page(cx, config::ToolsSet::Panes, NONE);
    assert!(!drawn(cx, handle).has("tools-screen-access-note"));
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&at(config::ToolsSet::Screen), ThemeChoice::Auto, cx))).expect("the window is open");
    assert!(said(cx, &view).contains(NONE.sentence().unwrap()), "{}", said(cx, &view));
    assert!(drawn(cx, handle).has("tools-screen-access-note"));

    // The person switches the screen on in System Settings. Until they come back the page says what it said.
    crate::testkit::screen::pretend_access(Some(SCREEN_ONLY));
    assert!(said(cx, &view).contains(NONE.sentence().unwrap()), "nothing asked macOS again: {}", said(cx, &view));
    // Back at the front, it asks again, and what is left to allow is the one thing.
    comes_back(cx, handle);
    let told = said(cx, &view);
    assert!(told.contains(&format!("tools screen access: {}\n", SCREEN_ONLY.sentence().unwrap())), "what is left is one thing: {told}");
    assert!(drawn(cx, handle).has("tools-screen-access-note"));

    // The person allows the mouse and the keyboard too and comes back: the row is gone.
    crate::testkit::screen::pretend_access(Some(Access::ALL));
    comes_back(cx, handle);
    let boxes = drawn(cx, handle);
    assert!(!said(cx, &view).contains("tools screen access"), "{}", said(cx, &view));
    assert!(!boxes.has("tools-screen-access-note") && !boxes.has("tools-screen-access-allow"), "the row is gone when both are allowed: {:?}", page_names(&boxes));

    // On another page the window coming back draws nothing of it; the Tools page asks again when it is opened.
    crate::testkit::screen::pretend_access(Some(SCREEN_ONLY));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Terminal, window, cx))).expect("the window is open");
    comes_back(cx, handle);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Tools, window, cx))).expect("the window is open");
    let told = said(cx, &view);
    assert!(told.contains(&format!("tools screen access: {}\n", SCREEN_ONLY.sentence().unwrap())), "{told}");
    crate::testkit::screen::pretend_access(None);
}

#[gpui_kit::test]
fn in_the_narrowest_window_the_sentence_and_the_button_are_whole_and_a_hand_wide(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = page(cx, config::ToolsSet::Screen, NONE);
    let boxes = narrow(cx, handle, 560.0, 900.0);
    let body = boxes.at("settings-body");
    assert!(body.w < 560.0 && body.w > 300.0, "the page is drawn in the narrow window: {body:?}");
    for name in ["tools-screen-access-note", "tools-screen-access-allow"] {
        let spot = boxes.at(name);
        assert!(spot.x >= body.x - 0.5 && spot.right() <= body.right() + 0.5, "{name} {spot:?} is not whole in {body:?}");
        assert!(spot.w >= 24.0 && spot.h >= 17.0, "{name} is squeezed to {spot:?}");
    }
    let (note, button) = (boxes.at("tools-screen-access-note"), boxes.at("tools-screen-access-allow"));
    assert!(button.h >= 24.0, "the button is a hand tall: {button:?}");
    assert!(button.y >= note.bottom() - 0.5, "the button is under the sentence, not beside it: {note:?} {button:?}");
    let misses = crate::controls::under_hit(super::agents::NOT_PRESSED);
    assert!(misses.is_empty(), "controls of the Tools page that are under {} points a side:\n{}", crate::controls::HIT, misses.join("\n"));
    crate::testkit::screen::pretend_access(None);
}
