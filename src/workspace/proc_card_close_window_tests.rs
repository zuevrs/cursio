//! The cards that the head of a pane opens (its programs, its services) and how they are put away, in a window of GPUI's test platform:
//! Esc, a press anywhere beside the card, and the control on the card's own head. Each goes through the real input path, with the keyboard
//! in a pane as a person has it. What the rows of the programs' card are made of is `proc_rows_tests`; what a press on one does is
//! `proc_card_window_tests`.

use super::door_tests::{quiet_workspace, tab_of};
use super::panes::{PaneHudPopover, pane_hud_popover};
use super::popover_kit::{click, click_at, drawn, spots, window};
use super::proc_card_window_tests::SHELL;
use super::proc_rows::DONE_FOR;
use super::proc_rows_tests::thread_with_a_server;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

/// The pane that has the programs (and the services), and the pane beside it.
const A: PaneId = 61;
const B: PaneId = 62;

/// A window with one tab of the two panes side by side, the keyboard in `A`, the programs of `A` given, and the keys bound as the app binds
/// them. With a folder given, `A` is in it, so that its services are what the folder's manifest says.
fn two_panes(cx: &mut TestAppContext, folder: Option<&Path>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let folder = folder.map(Path::to_path_buf);
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[A, B], "two", window, cx);
        if let Some(folder) = &folder {
            ws.panes[&A].terminal.update(cx, |terminal, _| terminal.cwd = Some(folder.clone()));
        }
        ws.focus_current(window, cx);
        ws
    });
    super::panes::set_pane_procs_for_test(A, SHELL, thread_with_a_server());
    (guard, handle, workspace)
}

/// A folder that a manifest of scripts is in, which is what makes services (`dev` and `build`).
fn a_folder_with_services(tag: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("cursio-card-close-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::write(folder.join("package.json"), r#"{"scripts": {"dev": "vite", "build": "vite build"}}"#).expect("a manifest");
    crate::os_fs::canonical(&folder).unwrap_or(folder)
}

fn open_programs(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) {
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.toggle_pane_proc_popover(pane, cx)));
}

fn open_services(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) {
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.toggle_pane_services_popover(pane, cx)));
}

fn programs_card(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) -> bool {
    drawn(cx, handle, "pane-proc-").contains(&format!("pane-proc-popover-{pane}"))
}

fn services_card(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) -> bool {
    drawn(cx, handle, "pane-services-").contains(&format!("pane-services-popover-{pane}"))
}

/// Whether the keyboard is in this pane: in its screen or in the field of its thread.
fn keyboard_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update_window(handle, |_, window, cx| workspace.read(cx).panes[&pane].focus_handle(cx).contains_focused(window, cx)).expect("the window is open")
}

/// Time passes for the window: the clock that rows are timed by, and the timers that look at a program.
fn pass(cx: &mut TestAppContext, by: Duration) {
    let step = Duration::from_millis(100);
    let mut passed = Duration::ZERO;
    while passed < by {
        widgets::advance_clock(step);
        cx.executor().advance_clock(step);
        cx.run_until_parked();
        passed += step;
    }
}

fn escape(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.press("escape", cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The middle of a pane's body, below its head: where a hand puts the cursor in a terminal.
fn body_of(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) -> (f32, f32) {
    let head = format!("pane-head-{pane}");
    let [x, y, w, h] = spots(cx, handle, "pane-head-")[&head];
    (x + w / 2.0, y + h + 60.0)
}

#[gpui_kit::test]
fn esc_puts_the_card_away_and_the_keyboard_stays_in_the_pane(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_panes(cx, None);
    open_programs(cx, &workspace, A);
    assert!(programs_card(cx, handle, A), "the card is open");
    assert!(keyboard_in(cx, handle, &workspace, A), "the keyboard is in the pane that the card is of");
    escape(cx, handle);
    assert!(!programs_card(cx, handle, A), "Esc put it away");
    assert_eq!(pane_hud_popover(), None);
    assert!(keyboard_in(cx, handle, &workspace, A), "and the keyboard is where it was");
}

#[gpui_kit::test]
fn esc_leaves_the_card_to_the_pane_when_the_keyboard_is_somewhere_else(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_panes(cx, None);
    open_programs(cx, &workspace, A);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.focus_pane(B, window, cx))).expect("the window is open");
    assert!(keyboard_in(cx, handle, &workspace, B) && !keyboard_in(cx, handle, &workspace, A));
    escape(cx, handle);
    assert!(programs_card(cx, handle, A), "the keyboard is in the other pane: its Esc is not the card's");
    assert_eq!(pane_hud_popover(), Some(PaneHudPopover::Processes((None, A))));
}

#[gpui_kit::test]
fn esc_with_no_card_open_touches_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_panes(cx, None);
    escape(cx, handle);
    assert_eq!(pane_hud_popover(), None);
    assert!(keyboard_in(cx, handle, &workspace, A));
}

#[gpui_kit::test]
fn a_press_on_the_pane_beside_the_card_puts_it_away_and_still_reaches_the_pane(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_panes(cx, None);
    open_programs(cx, &workspace, A);
    assert!(programs_card(cx, handle, A));
    let (x, y) = body_of(cx, handle, B);
    click_at(cx, handle, x, y);
    assert!(!programs_card(cx, handle, A), "the press beside the card put it away");
    assert!(keyboard_in(cx, handle, &workspace, B), "and went on to the pane under it: the keyboard follows the press");
}

#[gpui_kit::test]
fn a_press_on_a_control_beside_the_card_puts_it_away_and_the_control_does_its_work(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_panes(cx, None);
    open_programs(cx, &workspace, A);
    let panes = cx.update(|cx| workspace.read(cx).panes.len());
    click(cx, handle, "pane-split-right-", &format!("pane-split-right-{B}"));
    assert!(!programs_card(cx, handle, A), "the press put the card away");
    assert_eq!(cx.update(|cx| workspace.read(cx).panes.len()), panes + 1, "and the pane was split, as the button does");
}

#[gpui_kit::test]
fn a_press_on_the_card_itself_leaves_it_open(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_panes(cx, None);
    open_programs(cx, &workspace, A);
    let [x, y, _, _] = spots(cx, handle, "pane-proc-popover-")[&format!("pane-proc-popover-{A}")];
    // On the title, which is not a control: the card is where the press is, so it is not beside it.
    click_at(cx, handle, x + 20.0, y + 16.0);
    assert!(programs_card(cx, handle, A), "a press on the card is not one beside it");
}

#[gpui_kit::test]
fn the_close_control_puts_the_card_away_and_is_as_big_as_a_hand_needs(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_panes(cx, None);
    open_programs(cx, &workspace, A);
    let name = format!("pane-proc-close-{A}");
    let [_, _, w, h] = spots(cx, handle, "pane-proc-close-")[&name];
    assert!(w >= controls::HIT && h >= controls::HIT, "the control is {w} by {h} points, a hand needs {} at least", controls::HIT);
    click(cx, handle, "pane-proc-close-", &name);
    assert!(!programs_card(cx, handle, A), "its press put the card away");
    assert!(keyboard_in(cx, handle, &workspace, A), "the keyboard did not go anywhere");
    assert!(!drawn(cx, handle, "pane-proc-close-").contains(&name), "and its name goes with it");
}

#[gpui_kit::test]
fn the_word_in_the_head_shuts_the_open_card_and_a_second_press_opens_it_again(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = two_panes(cx, None);
    // The programs are given, so the head has its word.
    drawn(cx, handle, "pane-proc-");
    let word = format!("pane-proc-{A}");
    click(cx, handle, "pane-proc-", &word);
    assert!(programs_card(cx, handle, A), "the first press opens the card");
    click(cx, handle, "pane-proc-", &word);
    assert!(!programs_card(cx, handle, A), "the second only shuts it: the press beside the card must not open it again at once");
    click(cx, handle, "pane-proc-", &word);
    assert!(programs_card(cx, handle, A), "the third opens it");
}

#[gpui_kit::test]
fn the_services_card_goes_away_the_same_three_ways(cx: &mut TestAppContext) {
    let folder = a_folder_with_services("three");
    let (_guard, handle, workspace) = two_panes(cx, Some(&folder));
    let rows = |cx: &mut TestAppContext| drawn(cx, handle, "pane-service-run-").len();

    open_services(cx, &workspace, A);
    assert!(services_card(cx, handle, A), "the card is open");
    assert_eq!(rows(cx), 2, "with a row for `dev` and one for `build`");
    escape(cx, handle);
    assert!(!services_card(cx, handle, A), "Esc put it away");
    assert!(keyboard_in(cx, handle, &workspace, A));

    open_services(cx, &workspace, A);
    let (x, y) = body_of(cx, handle, B);
    click_at(cx, handle, x, y);
    assert!(!services_card(cx, handle, A), "a press beside it put it away");
    assert!(keyboard_in(cx, handle, &workspace, B), "and reached the pane");

    open_services(cx, &workspace, A);
    let name = format!("pane-services-close-{A}");
    let [_, _, w, h] = spots(cx, handle, "pane-services-close-")[&name];
    assert!(w >= controls::HIT && h >= controls::HIT, "the control is {w} by {h} points");
    click(cx, handle, "pane-services-close-", &name);
    assert!(!services_card(cx, handle, A), "its control put it away");
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui_kit::test]
fn opening_one_card_of_a_pane_puts_the_other_away(cx: &mut TestAppContext) {
    let folder = a_folder_with_services("other");
    let (_guard, handle, workspace) = two_panes(cx, Some(&folder));
    open_services(cx, &workspace, A);
    assert!(services_card(cx, handle, A) && !programs_card(cx, handle, A));
    open_programs(cx, &workspace, A);
    assert!(programs_card(cx, handle, A) && !services_card(cx, handle, A), "the programs' card took its place");
    open_services(cx, &workspace, A);
    assert!(services_card(cx, handle, A) && !programs_card(cx, handle, A), "and the other way");
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui_kit::test]
fn a_card_with_no_rows_is_put_away_and_is_not_kept_open_for_the_next_program(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_panes(cx, None);
    open_programs(cx, &workspace, A);
    assert!(programs_card(cx, handle, A), "it is open while something runs");
    // Everything in the pane ends by itself, and the window looks again: the rows say Done for a few seconds, and the card is there for them.
    super::panes::set_pane_procs_for_test(A, SHELL, Vec::new());
    assert!(programs_card(cx, handle, A), "the programs that ended say Done in it for a few seconds");
    pass(cx, DONE_FOR + Duration::from_secs(1));
    assert!(!programs_card(cx, handle, A), "nothing is left: the card has nothing to say and goes");
    assert_eq!(pane_hud_popover(), None, "and it is not left open, empty, for what runs next");
    assert_eq!(cx.update(|cx| workspace.read(cx).pane_running(A, 800.0, false, cx)), None, "the word in the head is gone with it");
    let line = cx.update(|cx| workspace.read(cx).header_menu_rows(A, cx).iter().any(|(_, key, _, _)| key == "processes"));
    assert!(!line, "and so is the line of the menu");
    super::panes::set_pane_procs_for_test(A, SHELL, thread_with_a_server());
    assert!(!programs_card(cx, handle, A), "a program that starts later does not find the card open");
}

#[gpui_kit::test]
fn the_card_has_a_head_with_its_close_control_at_the_right_end(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_panes(cx, None);
    open_programs(cx, &workspace, A);
    let boxes = spots(cx, handle, "pane-proc-");
    let [hx, hy, hw, hh] = boxes[&format!("pane-proc-head-{A}")];
    let [cx0, cy0, cw, ch] = boxes[&format!("pane-proc-close-{A}")];
    assert!(cx0 >= hx && cx0 + cw <= hx + hw + 0.5 && cy0 >= hy && cy0 + ch <= hy + hh + 0.5, "the control is in the head: {boxes:?}");
    assert!(cx0 + cw > hx + hw - controls::HIT, "and at its right end: {boxes:?}");
    let first_row = boxes.iter().filter(|(name, _)| name.starts_with(&format!("pane-proc-row-{A}-"))).map(|(_, spot)| spot[1]).fold(f32::MAX, f32::min);
    assert!(hy + hh <= first_row + 0.5, "the head is above the rows, which scroll under it: head {hy}+{hh}, rows from {first_row}");
}

#[gpui_kit::test]
fn the_services_card_has_a_head_too(cx: &mut TestAppContext) {
    let folder = a_folder_with_services("head");
    let (_guard, handle, workspace) = two_panes(cx, Some(&folder));
    open_services(cx, &workspace, A);
    let boxes = spots(cx, handle, "pane-services-");
    assert!(boxes.contains_key(&format!("pane-services-head-{A}")), "a head: {boxes:?}");
    assert!(boxes.contains_key(&format!("pane-services-close-{A}")), "with the control that puts the card away: {boxes:?}");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_head_says_what_the_card_is_and_what_stop_does_in_plain_words() {
    for thread in [false, true] {
        let (title, line) = super::proc_card::head_words(thread);
        // MENDED to the new fact (build157, item 3): one word for what runs in a pane, `Processes`; the card says `Processes in this pane`.
        assert_eq!(title, "Processes in this pane");
        assert!(line.starts_with(|first: char| first.is_uppercase()) && line.ends_with('.'), "a sentence: {line}");
        assert!(line.contains("Stop"), "it says what the word on each row does: {line}");
        assert!(line.chars().count() <= 48, "short enough for a card at its narrowest to say it in two lines: {line}");
    }
    // MENDED to the new fact (b2647): the card of a Thread lists what the agent LEFT running (its engine's list, the tray's), and it said "Started by the agent", which is true of
    // a program that the agent started and waited for, too, and that is no row. The pin says the new words and not only that the agent is named.
    assert!(super::proc_card::head_words(true).1.starts_with("Left running by the agent"), "a Thread's programs are the ones the agent left running");
    assert!(super::proc_card::head_words(false).1.contains("pane"), "a Terminal's are the pane's");
}
