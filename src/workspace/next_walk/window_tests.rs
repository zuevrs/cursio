//! The key to the next pane that wants a look, pressed again and again in a window and through the real key (`next_walk.rs`): five agents that ask, each since a different time, and a sixth pane that works
//! and has the keyboard. The window is GPUI's test platform and the panes are stand-ins; what the key does is read from the pane that has the keyboard after each press. The time that an agent has asked
//! for is a real one that the test makes up (`Terminal::status_began_ago`): nothing waits for it.

use super::super::agent_door_tests::begins_a_thread;
use super::super::park_window_tests::{asks, at_work, open, parked, press, run};
use super::super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

/// The chord of Next waiting pane in this window.
const NEXT: &str = if cfg!(windows) { "ctrl-shift-j" } else { "cmd-j" };

/// The pane that works and has the keyboard from the start.
const WORK: PaneId = 30;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The agent of `pane` says `status` (none: nothing, as one that was answered) and has said so for `secs` seconds.
fn tell(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, status: Option<PaneStatus>, secs: u64) {
    let terminal = cx.update(|cx| view.read(cx).panes[&pane].terminal.clone());
    terminal.update(cx, |terminal, _| {
        terminal.status = status;
        terminal.status_began_ago(Duration::from_secs(secs));
    });
}

/// What an agent says when its work failed.
fn broke() -> PaneStatus {
    PaneStatus { state: AgentState::Error, message: Some("The build failed".to_string()), ..at_work() }
}

/// A window of six tabs, drawn once: pane 30 works and has the keyboard, and panes 31 to 35 ask, pane 31 since the longest and pane 35 since the shortest.
fn six(cx: &mut TestAppContext) -> Scene {
    let scene = open(cx, &[&[WORK], &[31], &[32], &[33], &[34], &[35]]);
    tell(cx, &scene.2, WORK, Some(at_work()), 30);
    for (n, pane) in (31..=35).enumerate() {
        tell(cx, &scene.2, pane, Some(asks()), 500 - 100 * n as u64);
    }
    scene
}

/// The pane that has the keyboard in the tab in front.
fn keyboard(cx: &mut TestAppContext, view: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = view.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// The key is pressed `times` times, and the pane that has the keyboard after each press is told.
fn walk(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, times: usize) -> Vec<PaneId> {
    (0..times)
        .map(|_| {
            press(cx, handle, NEXT);
            keyboard(cx, view)
        })
        .collect()
}

#[gpui_kit::test]
fn the_key_pressed_again_and_again_reaches_each_of_five_questions_before_it_repeats_one(cx: &mut TestAppContext) {
    let (_guard, handle, view) = six(cx);
    assert_eq!(walk(cx, handle, &view, 11), [31, 32, 33, 34, 35, 31, 32, 33, 34, 35, 31], "the longest wait first, each of the others in turn, and round again");
}

#[gpui_kit::test]
fn with_nothing_asking_one_asking_or_two_the_key_goes_nowhere_to_the_one_or_between_the_two(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[WORK], &[31], &[32]]);
    tell(cx, &view, WORK, Some(at_work()), 30);
    assert_eq!(walk(cx, handle, &view, 2), [WORK, WORK], "nothing asks: the keyboard stays where it was");
    // One asks: the key goes to it and stays, for it is the pane in front and nothing else asks.
    tell(cx, &view, 32, Some(asks()), 100);
    assert_eq!(walk(cx, handle, &view, 3), [32, 32, 32]);
    // Two ask: the key goes between them.
    tell(cx, &view, 31, Some(asks()), 300);
    assert_eq!(walk(cx, handle, &view, 4), [31, 32, 31, 32]);
}

#[gpui_kit::test]
fn what_asks_is_gone_to_before_what_failed_and_a_failure_is_reached_when_the_questions_are_answered(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[WORK], &[31], &[32], &[33]]);
    tell(cx, &view, WORK, Some(at_work()), 30);
    tell(cx, &view, 31, Some(asks()), 200);
    tell(cx, &view, 32, Some(asks()), 100);
    tell(cx, &view, 33, Some(broke()), 900);
    assert_eq!(walk(cx, handle, &view, 5), [31, 32, 31, 32, 31], "the failure waits while there are questions, however long it has waited");
    // Both questions are answered where they were asked: the failure is next.
    tell(cx, &view, 31, None, 0);
    tell(cx, &view, 32, None, 0);
    assert_eq!(walk(cx, handle, &view, 2), [33, 33]);
}

#[gpui_kit::test]
fn a_question_that_comes_while_the_walk_is_on_is_gone_to_first_and_the_walk_goes_on_where_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[WORK], &[31], &[32], &[33], &[34]]);
    tell(cx, &view, WORK, Some(at_work()), 30);
    for (n, pane) in (31..=33).enumerate() {
        tell(cx, &view, pane, Some(broke()), 500 - 100 * n as u64);
    }
    assert_eq!(walk(cx, handle, &view, 2), [31, 32], "three failures are walked through");
    // A question comes, newer than every failure, and is the more pressing.
    tell(cx, &view, 34, Some(asks()), 5);
    assert_eq!(walk(cx, handle, &view, 1), [34]);
    // It is answered: the walk goes on with the failure it had not been to, and then round.
    tell(cx, &view, 34, None, 0);
    assert_eq!(walk(cx, handle, &view, 2), [33, 31]);
}

#[gpui_kit::test]
fn a_question_that_is_answered_meanwhile_is_not_gone_to_and_the_walk_goes_on(cx: &mut TestAppContext) {
    let (_guard, handle, view) = six(cx);
    assert_eq!(walk(cx, handle, &view, 2), [31, 32]);
    // Pane 33 is answered where it was asked and works again; pane 32, which is in front, is answered too.
    tell(cx, &view, 33, Some(at_work()), 1);
    tell(cx, &view, 32, None, 0);
    assert_eq!(walk(cx, handle, &view, 4), [34, 35, 31, 34]);
}

#[gpui_kit::test]
fn a_pane_in_a_split_and_a_parked_pane_are_gone_to_in_their_turn(cx: &mut TestAppContext) {
    // A tab that works; a tab with one pane that asks; a tab of two panes that ask; and a pane that asks and is parked.
    let (_guard, handle, view) = open(cx, &[&[WORK], &[31], &[32, 33], &[34]]);
    tell(cx, &view, WORK, Some(at_work()), 30);
    for (n, pane) in (31..=34).enumerate() {
        tell(cx, &view, pane, Some(asks()), 500 - 100 * n as u64);
    }
    run(cx, handle, &view, |ws, window, cx| assert!(ws.park_pane(34, window, cx)));
    assert_eq!(parked(cx, &view), [34]);
    assert_eq!(walk(cx, handle, &view, 5), [31, 32, 33, 34, 31]);
    assert!(parked(cx, &view).is_empty(), "the card that asked was dealt into the tab in front to be answered");
}

#[gpui_kit::test]
fn a_tab_that_the_person_chooses_by_hand_ends_the_walk_and_the_key_goes_where_it_always_went(cx: &mut TestAppContext) {
    let (_guard, handle, view) = six(cx);
    assert_eq!(walk(cx, handle, &view, 2), [31, 32]);
    run(cx, handle, &view, |ws, window, cx| ws.select_tab_at(4, window, cx));
    assert_eq!(keyboard(cx, &view), 34, "the person is in the tab of pane 34");
    assert_eq!(walk(cx, handle, &view, 2), [31, 32], "the longest wait first, as for a person who has not pressed the key before");
}

#[gpui_kit::test]
fn the_thread_that_had_the_keyboard_is_found_as_it_was_left_with_its_words_and_its_file(cx: &mut TestAppContext) {
    let (_guard, handle, view) = six(cx);
    // The pane in front is a Thread, and its field has words in it and a file with them.
    let home = TestHome::new("next-walk-draft");
    begins_a_thread(&view, WORK, "Claude", &home, cx);
    let chat = cx.update(|cx| view.read(cx).panes[&WORK].chat.clone().expect("the pane shows a Thread"));
    let project = home.project();
    std::fs::create_dir_all(&project).unwrap();
    let file = project.join("notes.txt");
    std::fs::write(&file, "notes").unwrap();
    let written = "half of a sentence";
    cx.update_window(handle, |_, window, cx| {
        chat.update(cx, |chat, cx| {
            chat.attach(&[file.clone()], cx);
            chat.type_text(written, window, cx);
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
    let left = |cx: &mut TestAppContext| cx.update(|cx| (chat.read(cx).draft(cx), chat.read(cx).attached()));
    let before = left(cx);
    assert_eq!(before.0, written);
    assert_eq!(before.1, [file.to_string_lossy().into_owned()], "the file stands with the words");

    // The key goes through every question and round again; the person comes back to the Thread by its tab.
    for _ in 0..7 {
        run(cx, handle, &view, |ws, window, cx| ws.next_attention(window, cx));
    }
    assert_ne!(keyboard(cx, &view), WORK, "the walk has gone away from the Thread");
    run(cx, handle, &view, |ws, window, cx| ws.select_tab_at(0, window, cx));
    assert_eq!(keyboard(cx, &view), WORK);
    assert_eq!(left(cx), before, "the words and the file are as they were left");
}
