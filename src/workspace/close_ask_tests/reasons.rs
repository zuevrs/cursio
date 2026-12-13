//! The card that closing asks (`close_ask.rs`) for a tab that is not the one in front, in a window (`close_reasons.rs`, b4154): it opens where no agent is busy but something came since the person
//! looked, names each reason in a line of its own (an answer that was not seen, a mark by hand, new output of a shell), is answered as the card always was, and is not asked at all for the tab
//! in front. The reasons themselves, case by case, are `close_reasons_tests.rs`; where the card hangs and how it looks are not pinned.

use super::*;

/// The pane rang, or a program of it ended, while nobody looked: a shell that no agent is in.
fn ring(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) {
    cx.update(|cx| {
        scene.view.update(cx, |ws, cx| {
            ws.panes.get_mut(&pane).expect("the pane is there").attention = true;
            cx.notify();
        })
    });
    settle(cx, scene);
}

/// What the card calls each program it names, and how it stands.
fn told(cx: &mut TestAppContext, scene: &Scene) -> Vec<(String, Stand)> {
    cx.read(|cx| scene.view.read(cx).close_ask.named().into_iter().map(|line| (line.who, line.stand)).collect())
}

/// The person marked the pane as unread.
fn put_mark(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) {
    cx.update(|cx| scene.view.update(cx, |ws, cx| ws.mark_pane_unread(pane, cx)));
    settle(cx, scene);
}

#[gpui_kit::test]
fn a_tab_that_is_not_in_front_asks_for_what_came_since_the_person_looked_and_the_card_names_each_reason_in_a_line(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1, FIRST + 2, FIRST + 3]]);
    set(cx, &scene, FIRST + 1, AgentState::Done, true);
    put_mark(cx, &scene, FIRST + 2);
    ring(cx, &scene, FIRST + 3);
    close_tab(cx, &scene, 1, false);
    assert_eq!(tabs(cx, &scene), 2, "nothing is closed by the first press");
    assert!(is_open(cx, &scene), "the card is up, though no agent is busy");
    assert_eq!(
        named(cx, &scene),
        vec![(FIRST + 1, Stand::Unseen), (FIRST + 2, Stand::Marked), (FIRST + 3, Stand::Output)],
        "an answer that was not seen, the person's mark, and new output of a shell"
    );
    assert_eq!(note(cx, &scene, FIRST), None, "no line says it as well");
    let rows = drawn(cx, scene.handle, "close-ask-row-");
    assert_eq!(rows.len(), 3, "a line for each reason: {rows:?}");
    let parts = drawn(cx, scene.handle, "close-ask");
    for part in ["close-ask", "close-ask-cancel", "close-ask-go", "close-ask-close"] {
        assert!(parts.iter().any(|name| name == part), "the card has {part}: {parts:?}");
    }
}

#[gpui_kit::test]
fn each_of_the_three_new_reasons_is_enough_to_ask_alone(cx: &mut TestAppContext) {
    for (why, stand) in [("an answer that was not seen", Stand::Unseen), ("a mark by hand", Stand::Marked), ("new output of a shell", Stand::Output)] {
        let scene = open(cx, &[&[FIRST], &[FIRST + 1], &[FIRST + 2]]);
        match stand {
            Stand::Unseen => set(cx, &scene, FIRST + 1, AgentState::Done, true),
            Stand::Marked => put_mark(cx, &scene, FIRST + 1),
            _ => ring(cx, &scene, FIRST + 1),
        }
        close_tab(cx, &scene, 1, false);
        assert_eq!(tabs(cx, &scene), 3, "{why}: the first press closes nothing");
        assert_eq!(named(cx, &scene), vec![(FIRST + 1, stand)], "{why}: the card names it");
    }
}

#[gpui_kit::test]
fn a_tab_where_nothing_came_closes_at_once_as_it_did(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1], &[FIRST + 2]]);
    set(cx, &scene, FIRST + 1, AgentState::Done, false);
    close_tab(cx, &scene, 1, false);
    assert_eq!(tabs(cx, &scene), 2, "an agent that ended and was looked at is no reason");
    assert!(!is_open(cx, &scene));
    close_tab(cx, &scene, 1, false);
    assert_eq!(tabs(cx, &scene), 1, "and a shell that did not ring is none");
}

#[gpui_kit::test]
fn the_tab_in_front_closes_on_one_press_whatever_came_in_it_and_asks_for_what_it_always_asked(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST, FIRST + 1], &[FIRST + 2]]);
    // Said in the same step as the close, so that no frame looks at the panes first.
    cx.update_window(scene.handle, |_, window, cx| {
        scene.view.update(cx, |ws, cx| {
            ws.panes.get_mut(&(FIRST + 1)).expect("the pane is there").attention = true;
            ws.mark_pane_unread(FIRST + 1, cx);
            ws.request_close_tab_with(0, false, window, cx);
            assert!(!ws.close_ask.is_open(), "no card is asked for what the person is looking at");
            assert_eq!(ws.tabs.len(), 1, "the tab in front is closed on one press");
        })
    })
    .expect("the window is open");
    drop(scene);

    let scene = open(cx, &[&[FIRST], &[FIRST + 1]]);
    set(cx, &scene, FIRST, AgentState::Working, false);
    close_tab(cx, &scene, 0, false);
    assert_eq!(tabs(cx, &scene), 2, "an agent at work in the tab in front still asks");
    assert_eq!(named(cx, &scene), vec![(FIRST, Stand::Working)]);
}

// What `a_finished_agent_that_was_not_looked_at_asks_alone_in_a_tab_that_is_not_in_front` (`close_ask_tests.rs`) still says of the tab in front: it closes at once.
#[gpui_kit::test]
fn a_finished_agent_that_was_not_looked_at_in_the_tab_in_front_closes_at_once(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1]]);
    cx.update_window(scene.handle, |_, window, cx| {
        scene.view.update(cx, |ws, cx| {
            let terminal = ws.panes[&FIRST].terminal.clone();
            terminal.update(cx, |terminal, _| terminal.status = Some(status(AgentState::Done)));
            ws.panes.get_mut(&FIRST).expect("the pane is there").attention = true;
            ws.request_close_tab_with(0, false, window, cx);
            assert_eq!(ws.tabs.len(), 1, "in the tab in front it closes at once");
            assert!(!ws.close_ask.is_open());
        })
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn the_answers_of_the_card_are_the_same_for_the_new_reasons(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1, FIRST + 2]]);
    put_mark(cx, &scene, FIRST + 1);
    ring(cx, &scene, FIRST + 2);

    close_tab(cx, &scene, 1, false);
    click(cx, scene.handle, "close-ask", "close-ask-cancel");
    assert_eq!((tabs(cx, &scene), is_open(cx, &scene)), (2, false), "Cancel closes nothing");

    aged(cx, &scene);
    close_tab(cx, &scene, 1, false);
    click(cx, scene.handle, "close-ask", "close-ask-go");
    let (active, focused) = cx.read(|cx| (scene.view.read(cx).active, scene.view.read(cx).tabs[1].focused));
    assert_eq!((active, focused, tabs(cx, &scene)), (1, FIRST + 1, 2), "Go to pane takes the person to the first pane that is named");
    cx.update_window(scene.handle, |_, window, cx| scene.view.update(cx, |ws, cx| ws.select_tab_at(0, window, cx))).expect("the window is open");

    aged(cx, &scene);
    close_tab(cx, &scene, 1, false);
    assert!(is_open(cx, &scene));
    click(cx, scene.handle, "close-ask", "close-ask-close");
    assert_eq!(tabs(cx, &scene), 1, "Close closes the tab");
    assert!(!is_open(cx, &scene), "and the card is gone");
}

#[gpui_kit::test]
fn the_close_pressed_again_after_the_reading_pause_is_the_yes_for_the_new_reasons_too(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1], &[FIRST + 2]]);
    ring(cx, &scene, FIRST + 1);
    close_tab(cx, &scene, 1, false);
    assert!(is_open(cx, &scene));
    aged(cx, &scene);
    close_tab(cx, &scene, 1, false);
    assert_eq!(tabs(cx, &scene), 2, "after the pause it is the yes");
    assert!(!is_open(cx, &scene), "and the card is not left over a tab that is gone");
}

#[gpui_kit::test]
fn a_mark_that_was_put_out_is_no_reason_any_more(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1], &[FIRST + 2]]);
    put_mark(cx, &scene, FIRST + 1);
    close_tab(cx, &scene, 1, false);
    assert!(is_open(cx, &scene), "a marked pane asks");
    click(cx, scene.handle, "close-ask", "close-ask-cancel");
    cx.update(|cx| scene.view.update(cx, |ws, cx| ws.mark_pane_read(FIRST + 1, cx)));
    settle(cx, &scene);
    close_tab(cx, &scene, 1, false);
    assert_eq!(tabs(cx, &scene), 2, "Mark as read takes the reason away: the tab closes at once");
}

#[gpui_kit::test]
fn a_pane_asks_for_itself_alone_where_its_tab_is_not_in_front_and_not_at_all_where_it_is(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST, FIRST + 1], &[FIRST + 2, FIRST + 3]]);
    ring(cx, &scene, FIRST + 2);
    close_pane(cx, &scene, FIRST + 2);
    assert_eq!(named(cx, &scene), vec![(FIRST + 2, Stand::Output)], "only the pane that is asked about is named");
    assert_eq!(cx.read(|cx| scene.view.read(cx).close_ask.target()), Some(Target::Pane(FIRST + 2)));
    click(cx, scene.handle, "close-ask", "close-ask-close");
    assert_eq!(cx.read(|cx| scene.view.read(cx).tabs[1].root.leaves()), vec![FIRST + 3], "that pane is closed and the other stays");

    // The pane beside the one that has the keyboard, in the tab in front, rang: the person is looking at it, and it closes on one press.
    ring(cx, &scene, FIRST + 1);
    close_pane(cx, &scene, FIRST + 1);
    assert!(!is_open(cx, &scene), "no card is asked for a pane in the tab in front");
    assert_eq!(cx.read(|cx| scene.view.read(cx).tabs[0].root.leaves()), vec![FIRST], "it is closed");
}

#[gpui_kit::test]
fn an_agent_that_stopped_with_an_error_while_nobody_looked_is_named_as_failed(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1], &[FIRST + 2]]);
    set(cx, &scene, FIRST + 1, AgentState::Error, true);
    close_tab(cx, &scene, 1, false);
    assert_eq!(tabs(cx, &scene), 3, "the first press closes nothing");
    assert_eq!(named(cx, &scene), vec![(FIRST + 1, Stand::Failed)], "the card of the Board says it failed, so the question does not say it finished");
}

#[gpui_kit::test]
fn the_card_calls_each_pane_by_the_name_it_has_and_not_by_the_kind_of_its_agent(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1, FIRST + 2]]);
    cx.update(|cx| {
        scene.view.update(cx, |ws, _| {
            ws.panes.get_mut(&(FIRST + 1)).expect("the pane is there").given_name = Some("builder".to_string());
            ws.panes.get_mut(&(FIRST + 2)).expect("the pane is there").given_name = Some("reviewer".to_string());
        })
    });
    set(cx, &scene, FIRST + 1, AgentState::Working, false);
    set(cx, &scene, FIRST + 2, AgentState::Waiting, false);
    close_tab(cx, &scene, 1, false);
    assert_eq!(
        told(cx, &scene),
        vec![("reviewer".to_string(), Stand::Waiting), ("builder".to_string(), Stand::Working)],
        "two agents of one kind are two lines that can be told apart, by the names the strip and the Board give them"
    );
}
