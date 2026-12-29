//! The walk through the four steps of `Set up this PC` (`pc_setup_page/walk.rs`): the first step that is not right is the one to do and stands open with what to do, a step that turned right
//! stays done while the page points on to the next, a look that finds an earlier step spoilt points back at it, and what the page offers is to look again: it runs nothing of its own. What the
//! look found is told by the test (`pc_setup_found`), as the page's own look does.

use super::pc_setup_page::{RIGHT, found, stopped_and_keyless, the_page};
use super::*;

/// The line that the page says of how its steps stand.
fn standing(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    said(cx, view).lines().find(|line| line.starts_with("  pc-setup: ")).unwrap_or_default().to_string()
}

fn lines_of(cx: &mut TestAppContext, view: &Entity<SettingsView>, start: &str) -> Vec<String> {
    said(cx, view).lines().filter(|line| line.starts_with(start)).map(str::to_string).collect()
}

/// The same PC with the service right and the file of keys not there.
fn only_the_key_is_missing() -> String {
    RIGHT.replace("key=readable\nkey_count=1\n", "key=missing\n")
}

#[gpui_kit::test]
fn the_first_step_that_is_not_right_is_the_one_that_is_open_and_the_one_that_has_its_check_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx);
    found(cx, handle, &view, &stopped_and_keyless());
    assert_eq!(standing(cx, &view), "  pc-setup: cursio ready; openssh todo; key todo; mac waits", "{}", said(cx, &view));
    assert_eq!(lines_of(cx, &view, "  pc-setup next: "), ["  pc-setup next: openssh"], "of the two steps to do, the first is the one the page points to");
    let page = drawn(cx, handle);
    assert!(page.has("pc-step-openssh-detail") && !page.has("pc-step-key-detail"), "it is the one that is open: {:?}", page.0.keys().collect::<Vec<_>>());
    // Mended to the new fact: the card has one `Check again`, in the line of this PC at its head. The one that stood under the open step did what that one does (the same look, in the same words), so it
    // is gone; the open step says how often the page looks by itself, and no step has a press of its own for it.
    assert!(page.has("pc-setup-check-again"), "the page has the button that looks again");
    assert!(!page.has("pc-step-openssh-check-again") && !page.has("pc-step-key-check-again"), "and no step has one of its own: {:?}", page.0.keys().filter(|name| name.contains("check-again")).collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_step_that_turns_right_is_kept_and_the_page_points_on_to_the_next_one_that_is_not(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx);
    found(cx, handle, &view, &stopped_and_keyless());
    // The service is started: the second step is confirmed by the next look, and the third is the one to do.
    found(cx, handle, &view, &only_the_key_is_missing());
    assert_eq!(standing(cx, &view), "  pc-setup: cursio ready; openssh ready; key todo; mac waits", "{}", said(cx, &view));
    assert_eq!(lines_of(cx, &view, "  pc-setup news: "), ["  pc-setup news: openssh done"]);
    assert_eq!(lines_of(cx, &view, "  pc-setup next: "), ["  pc-setup next: key"]);
    let page = drawn(cx, handle);
    assert!(page.has("pc-step-key-detail") && !page.has("pc-step-openssh-detail"), "the step that was done is shut and the next one is open: {:?}", page.0.keys().collect::<Vec<_>>());
    // A look that finds nothing new takes nothing away: what was confirmed is still told.
    found(cx, handle, &view, &only_the_key_is_missing());
    assert_eq!(lines_of(cx, &view, "  pc-setup news: "), ["  pc-setup news: openssh done"]);
    // The last step is confirmed: nothing is left to point to.
    found(cx, handle, &view, RIGHT);
    assert_eq!(standing(cx, &view), "  pc-setup: cursio ready; openssh ready; key ready; mac ready", "{}", said(cx, &view));
    assert!(lines_of(cx, &view, "  pc-setup next: ").is_empty(), "every step is right, and there is no step to point to");
    assert_eq!(lines_of(cx, &view, "  pc-setup news: "), ["  pc-setup news: key done"], "the step of the Mac is not one that this PC can confirm: it is judged by the Mac");
}

#[gpui_kit::test]
fn an_earlier_step_that_stops_being_right_is_pointed_at_again_and_told_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx);
    found(cx, handle, &view, RIGHT);
    // The person has opened the step of the key to read what it found.
    click(cx, handle, "pc-step-key");
    assert!(drawn(cx, handle).has("pc-step-key-detail"));
    // Now the service is found stopped, and the key is as it was, so that two steps are not right: the earlier one is the one that is told, and is open.
    found(cx, handle, &view, &RIGHT.replace("sshd=4\nsshd_start=2\nport=ssh:SSH-2.0-OpenSSH_for_Windows_9.5\n", "sshd=1\n"));
    assert_eq!(lines_of(cx, &view, "  pc-setup news: "), ["  pc-setup news: openssh undone, now todo"], "{}", said(cx, &view));
    assert_eq!(lines_of(cx, &view, "  pc-setup next: "), ["  pc-setup next: openssh"]);
    let page = drawn(cx, handle);
    // Mended to the new fact: the one `Check again` is the page's (see the first test of this file), and the step that is open has none of its own.
    assert!(page.has("pc-step-openssh-detail") && page.has("pc-setup-check-again") && !page.has("pc-step-openssh-check-again"), "the step that was right and is not is open, with what to do: {:?}", page.0.keys().collect::<Vec<_>>());
    assert!(!page.has("pc-step-key-detail"), "and what was open before does not hold the place of what is to be done");
}

#[gpui_kit::test]
fn a_page_that_is_left_forgets_the_news_and_the_first_look_judges_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = the_page(cx);
    found(cx, handle, &view, &stopped_and_keyless());
    assert!(lines_of(cx, &view, "  pc-setup news: ").is_empty(), "the first look is not a change of anything: the page was not showing a state before it");
    found(cx, handle, &view, &only_the_key_is_missing());
    assert_eq!(lines_of(cx, &view, "  pc-setup news: ").len(), 1);
    // Another page and back: what was news is not news any more.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::General, window, cx))).expect("the window is open");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::PcSetup, window, cx))).expect("the window is open");
    assert!(lines_of(cx, &view, "  pc-setup news: ").is_empty(), "{}", said(cx, &view));
}

#[test]
fn the_page_that_walks_through_the_steps_runs_nothing_and_changes_nothing_of_this_pc() {
    for (name, text) in [("pc_setup_page.rs", crate::testkit::tree::read("src/settings_ui/pc_setup_page.rs")), ("walk.rs", include_str!("../pc_setup_page/walk.rs"))] {
        for line in text.lines().filter(|line| !line.trim_start().starts_with("//")) {
            assert!(!line.contains("Command::new") && !line.contains("std::process") && !line.contains("Stdio"), "{name}: the page runs no program: {line}");
        }
    }
}
