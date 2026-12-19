//! The card that closing a tab or a pane asks while an agent of it is busy (`close_ask.rs`, b3322, his A1065a), in a window: it opens in place of the quiet line, names each program
//! that closing would end with what it is doing (what waits for the person first), answers `Cancel` by its button, by Esc and by a press away, a press on a row by taking the person to
//! that pane, Return by the answer that loses nothing, and `Close` by its button, and a second press of the close that follows the reading pause is still the yes and takes the card with it. A tab
//! that holds no busy agent closes at once, a pinned one keeps the line, and the bulk closes ask by the same card (`others.rs`). The rows, their order and the answers are the logic; where the card hangs and how it looks are not pinned.

use super::close_ask::{Stand, Target};
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, click_at, drawn, spots, window};
use super::*;
use crate::wire::{AgentState};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;
use crate::testkit::small::status;

// A pane that the card asks about ends by itself while the card is up.
mod pane_gone;
// The card for a tab that is not in front: what came since the person looked (b4154).
mod reasons;
// The card names the agents that the closed pane started, which closing ends with it.
mod workers;
// Where the card hangs where the tabs are a list: beside it, never over the row it asks about.
mod place;
// A chip's card of the strip goes when the question of its close opens.
mod card_gone;
// `Close other tabs` asks by the same card as the cross of one tab.
mod others;
// The words of a spoken call that were not sent are asked about before the Thread that they were said to is closed, by every way of closing it.
mod call_words;

// Numbers that no other test gives a pane.
const FIRST: PaneId = 9900;

struct Scene {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<Workspace>,
}

/// A window with one tab for each of `tabs` (the panes it holds), the first in front, nothing busy.
fn open(cx: &mut TestAppContext, tabs: &[&[PaneId]]) -> Scene {
    let tabs: Vec<Vec<PaneId>> = tabs.iter().map(|panes| panes.to_vec()).collect();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for (n, panes) in tabs.iter().enumerate() {
            tab_of(&mut ws, panes, &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1400.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    let scene = Scene { _guard: guard, handle, view };
    settle(cx, &scene);
    scene
}

fn settle(cx: &mut TestAppContext, scene: &Scene) {
    cx.run_until_parked();
    cx.update_window(scene.handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The agent in `pane` stands in `state`; `unseen` says whether its end was looked at (a pane that ended while nobody looked has the flag).
fn set(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, state: AgentState, unseen: bool) {
    cx.update(|cx| {
        scene.view.update(cx, |ws, cx| {
            let terminal = ws.panes[&pane].terminal.clone();
            terminal.update(cx, |terminal, _| terminal.status = Some(status(state)));
            ws.panes.get_mut(&pane).expect("the pane is there").attention = unseen;
            cx.notify();
        })
    });
    settle(cx, scene);
}

fn close_tab(cx: &mut TestAppContext, scene: &Scene, ix: usize, repeated: bool) {
    cx.update_window(scene.handle, |_, window, cx| scene.view.update(cx, |ws, cx| ws.request_close_tab_with(ix, repeated, window, cx))).expect("the window is open");
    settle(cx, scene);
}

fn close_pane(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) {
    cx.update_window(scene.handle, |_, window, cx| scene.view.update(cx, |ws, cx| ws.request_close_pane(pane, false, window, cx))).expect("the window is open");
    settle(cx, scene);
}

fn tabs(cx: &mut TestAppContext, scene: &Scene) -> usize {
    cx.read(|cx| scene.view.read(cx).tabs.len())
}

fn is_open(cx: &mut TestAppContext, scene: &Scene) -> bool {
    cx.read(|cx| scene.view.read(cx).close_ask.is_open())
}

/// The programs the card names, in its order.
fn named(cx: &mut TestAppContext, scene: &Scene) -> Vec<(PaneId, Stand)> {
    cx.read(|cx| scene.view.read(cx).close_ask.named().into_iter().map(|line| (line.pane, line.stand)).collect())
}

fn note(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> Option<String> {
    cx.read(|cx| scene.view.read(cx).panes[&pane].note.as_ref().map(|note| note.text.clone()))
}

fn aged(cx: &mut TestAppContext, scene: &Scene) {
    cx.update(|cx| scene.view.update(cx, |ws, _| ws.closing_pinned.age_for_test(Duration::from_secs(1))));
}

#[gpui_kit::test]
fn a_busy_agent_asks_with_a_card_that_names_it_and_not_with_the_line(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1], &[FIRST + 2]]);
    set(cx, &scene, FIRST + 1, AgentState::Working, false);
    close_tab(cx, &scene, 1, false);
    assert_eq!(tabs(cx, &scene), 3, "nothing is closed by the first press");
    assert!(is_open(cx, &scene), "the card is up");
    assert_eq!(named(cx, &scene), vec![(FIRST + 1, Stand::Working)]);
    assert_eq!(note(cx, &scene, FIRST), None, "no line says it as well");
    assert_eq!(note(cx, &scene, FIRST + 1), None);
    let tab = cx.read(|cx| scene.view.read(cx).tabs[1].id);
    assert_eq!(cx.read(|cx| scene.view.read(cx).close_ask_tab()), Some(tab), "the tab that is asked about is the one that is told");
    let drawn = drawn(cx, scene.handle, "close-ask");
    // Mended to the new fact: where something runs the way to its pane is a press on its row, not a button `Go to pane` (the card keeps that button only for what was not looked at, `reasons.rs`).
    for part in ["close-ask", "close-ask-row-0", "close-ask-cancel", "close-ask-close"] {
        assert!(drawn.iter().any(|name| name == part), "the card has {part}: {drawn:?}");
    }
}

#[gpui_kit::test]
fn the_card_names_every_busy_agent_of_the_tab_what_waits_first_and_one_that_ended_unseen_last(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1, FIRST + 2, FIRST + 3]]);
    set(cx, &scene, FIRST + 1, AgentState::Working, false);
    set(cx, &scene, FIRST + 2, AgentState::Waiting, false);
    set(cx, &scene, FIRST + 3, AgentState::Done, true);
    close_tab(cx, &scene, 1, false);
    assert_eq!(named(cx, &scene), vec![(FIRST + 2, Stand::Waiting), (FIRST + 1, Stand::Working), (FIRST + 3, Stand::Unseen)]);
    assert_eq!(drawn(cx, scene.handle, "close-ask-row-").len(), 3, "a row for each");
}

// Mended to the new fact (b4154): in a tab that is not in front an agent that ended while nobody looked is a reason to ask alone (`close_reasons.rs`); in the tab in front it still closes at once (`reasons.rs`).
#[gpui_kit::test]
fn a_finished_agent_that_was_not_looked_at_asks_alone_in_a_tab_that_is_not_in_front(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1], &[FIRST + 2]]);
    set(cx, &scene, FIRST + 1, AgentState::Done, true);
    close_tab(cx, &scene, 1, false);
    assert_eq!(tabs(cx, &scene), 3, "it asks");
    assert!(is_open(cx, &scene));
    assert_eq!(named(cx, &scene), vec![(FIRST + 1, Stand::Unseen)]);
}

#[gpui_kit::test]
fn cancel_by_its_button_by_escape_and_by_a_press_away_closes_nothing(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1], &[FIRST + 2]]);
    set(cx, &scene, FIRST + 1, AgentState::Working, false);

    close_tab(cx, &scene, 1, false);
    click(cx, scene.handle, "close-ask", "close-ask-cancel");
    assert!(!is_open(cx, &scene), "the button says Cancel");
    assert_eq!(tabs(cx, &scene), 3);

    aged(cx, &scene);
    close_tab(cx, &scene, 1, false);
    assert!(is_open(cx, &scene), "asked again");
    cx.simulate_keystrokes(scene.handle, "escape");
    cx.run_until_parked();
    assert!(!is_open(cx, &scene), "Esc says Cancel");
    assert_eq!(tabs(cx, &scene), 3);

    close_tab(cx, &scene, 1, false);
    assert!(is_open(cx, &scene));
    let at = spots(cx, scene.handle, "close-ask");
    let [x, y, width, height] = *at.get("close-ask").expect("the card is drawn");
    click_at(cx, scene.handle, x + width / 2.0, y + 2.0);
    assert!(is_open(cx, &scene), "a press on the card does not answer it");
    click_at(cx, scene.handle, 4.0, 4.0);
    assert!(!is_open(cx, &scene), "a press away says Cancel");
    assert_eq!(tabs(cx, &scene), 3, "and nothing was closed by any of the three ({height})");
}

// Mended to the new fact: where something runs, a press on a row is the way to its pane (the button `Go to pane` stays for what was not looked at only, `reasons.rs`), and Return is the answer
// that loses nothing: it keeps what runs where the server can keep it, and says `Cancel` where it cannot (here nothing can be kept, `closed_tab_keep_secs` is none).
#[gpui_kit::test]
fn a_press_on_a_row_takes_the_person_to_the_pane_that_waits_and_return_closes_nothing(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1, FIRST + 2]]);
    cx.update(|cx| scene.view.update(cx, |ws, _| ws.config.closed_tab_keep_secs = 0));
    set(cx, &scene, FIRST + 1, AgentState::Working, false);
    set(cx, &scene, FIRST + 2, AgentState::Waiting, false);

    close_tab(cx, &scene, 1, false);
    click(cx, scene.handle, "close-ask", "close-ask-row-0");
    let (active, focused) = cx.read(|cx| (scene.view.read(cx).active, scene.view.read(cx).tabs[1].focused));
    assert_eq!((active, focused, tabs(cx, &scene)), (1, FIRST + 2, 2), "the tab is in front and the pane that waits, which is the first row, has the keyboard");
    assert!(!is_open(cx, &scene));

    cx.update_window(scene.handle, |_, window, cx| scene.view.update(cx, |ws, cx| ws.select_tab_at(0, window, cx))).expect("the window is open");
    aged(cx, &scene);
    close_tab(cx, &scene, 1, false);
    assert!(is_open(cx, &scene));
    cx.simulate_keystrokes(scene.handle, "enter");
    cx.run_until_parked();
    let active = cx.read(|cx| scene.view.read(cx).active);
    assert_eq!((active, tabs(cx, &scene)), (0, 2), "Return where nothing can be kept is Cancel: the card goes, nothing is closed and the person stays where they were");
    assert!(!is_open(cx, &scene));
}

#[gpui_kit::test]
fn close_by_its_button_closes_the_tab(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1], &[FIRST + 2]]);
    set(cx, &scene, FIRST + 1, AgentState::Waiting, false);
    close_tab(cx, &scene, 1, false);
    click(cx, scene.handle, "close-ask", "close-ask-close");
    assert_eq!(tabs(cx, &scene), 2, "the tab is closed");
    assert!(!is_open(cx, &scene), "and the card is gone");
}

#[gpui_kit::test]
fn the_close_pressed_again_after_the_reading_pause_is_still_the_yes_and_takes_the_card_with_it(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1], &[FIRST + 2]]);
    set(cx, &scene, FIRST + 1, AgentState::Working, false);
    // The three presses come one after the other with no frame drawn between them: a frame of a window under test takes longer than the question needs to be read (`confirm::READ_FOR`),
    // and what is tried here is the press that comes at once, as the second click of a double click does and a hand's quick second press.
    cx.update_window(scene.handle, |_, window, cx| {
        scene.view.update(cx, |ws, cx| {
            ws.request_close_tab_with(1, false, window, cx);
            assert!(ws.close_ask.is_open(), "the first press asks");
            ws.request_close_tab_with(1, true, window, cx);
            assert_eq!((ws.tabs.len(), ws.close_ask.is_open()), (3, true), "a second click of a double click is not the answer and does not take the card away");
            ws.request_close_tab_with(1, false, window, cx);
            assert_eq!((ws.tabs.len(), ws.close_ask.is_open()), (3, true), "nor is a press that comes before the question could be read");
        })
    })
    .expect("the window is open");
    settle(cx, &scene);
    aged(cx, &scene);
    close_tab(cx, &scene, 1, false);
    assert_eq!(tabs(cx, &scene), 2, "after the pause it is the yes");
    assert!(!is_open(cx, &scene), "and the card is not left over a tab that is gone");
}

#[gpui_kit::test]
fn one_pane_of_two_asks_about_itself_alone_and_close_ends_that_pane_only(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1, FIRST + 2]]);
    set(cx, &scene, FIRST + 1, AgentState::Working, false);
    set(cx, &scene, FIRST + 2, AgentState::Waiting, false);
    close_pane(cx, &scene, FIRST + 1);
    assert_eq!(named(cx, &scene), vec![(FIRST + 1, Stand::Working)], "only the pane that is asked about is named");
    assert_eq!(cx.read(|cx| scene.view.read(cx).close_ask.target()), Some(Target::Pane(FIRST + 1)));
    click(cx, scene.handle, "close-ask", "close-ask-close");
    assert_eq!(tabs(cx, &scene), 2, "the tab stays");
    assert_eq!(cx.read(|cx| scene.view.read(cx).tabs[1].root.leaves()), vec![FIRST + 2], "and the other pane stays in it");
}

#[gpui_kit::test]
fn the_only_pane_of_a_tab_asks_about_the_tab(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1]]);
    set(cx, &scene, FIRST + 1, AgentState::Working, false);
    close_pane(cx, &scene, FIRST + 1);
    let tab = cx.read(|cx| scene.view.read(cx).tabs[1].id);
    assert_eq!(cx.read(|cx| scene.view.read(cx).close_ask.target()), Some(Target::Tab(tab)));
    aged(cx, &scene);
    close_pane(cx, &scene, FIRST + 1);
    assert_eq!(tabs(cx, &scene), 1, "the same close again, after the pause, closes the tab as it did");
    assert!(!is_open(cx, &scene));
}

// Mended to the new fact: the bulk closes ask by the card of the cross (`others.rs`) where they asked by a line; a pinned tab with nothing busy in it still asks with its line.
#[gpui_kit::test]
fn a_pinned_tab_keeps_the_line_and_the_bulk_closes_ask_with_the_card(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1], &[FIRST + 2]]);
    cx.update(|cx| scene.view.update(cx, |ws, _| ws.tabs[1].pinned = true));
    close_tab(cx, &scene, 1, false);
    assert_eq!(tabs(cx, &scene), 3);
    assert!(!is_open(cx, &scene), "a pinned tab with nothing busy in it asks with its line");
    assert!(note(cx, &scene, FIRST).is_some(), "which is said in the pane in front");

    set(cx, &scene, FIRST + 2, AgentState::Working, false);
    let keep = cx.read(|cx| scene.view.read(cx).tabs[0].id);
    cx.update_window(scene.handle, |_, window, cx| scene.view.update(cx, |ws, cx| ws.close_tabs_but(keep, false, window, cx))).expect("the window is open");
    settle(cx, &scene);
    assert_eq!(tabs(cx, &scene), 3, "closing the other tabs asks first");
    assert!(is_open(cx, &scene), "with the card that the cross has, for what runs in them");
}

#[gpui_kit::test]
fn the_card_goes_when_its_tab_goes_another_way(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1], &[FIRST + 2]]);
    set(cx, &scene, FIRST + 1, AgentState::Working, false);
    close_tab(cx, &scene, 1, false);
    assert!(is_open(cx, &scene));
    cx.update_window(scene.handle, |_, window, cx| scene.view.update(cx, |ws, cx| ws.close_tab_at(1, window, cx))).expect("the window is open");
    settle(cx, &scene);
    assert!(!is_open(cx, &scene), "the question is about a tab that is not there");
    assert!(drawn(cx, scene.handle, "close-ask").is_empty(), "and nothing of it is drawn");
}
