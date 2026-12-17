//! The card of what happened while the window was away is a list of rows and no more: it has no field to type an answer in and no answers of its own, `enter` opens its first row, `Mark all
//! read` is offered only where something can be read, and a reply that was begun for an agent is not lost by a visit to it. Nothing is sent here: the window is the card over a state that the
//! test changes, as the shell changes it. How the card looks is not asked: the same card draws the runs of the automations, and its pictures are the native script's.

use super::scene::{said, scene, show, type_in};
use super::*;
use crate::while_away::{self, AWAY, Ask, Options, Project};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

/// A Thread as the window reads it: it finished, or it asks leave to run a command.
fn thread(pane: u32, look: Look, ask: Option<Ask>) -> while_away::Input {
    while_away::Input {
        key: (None, pane),
        server: Some(1),
        thread: Some(format!("while-away-card-{pane}")),
        agent: "Claude Code".into(),
        name: None,
        project: Some(Project { label: "app".into(), root: "/w/app".into() }),
        look,
        unseen: true,
        in_view: false,
        ask,
        said: "All the tests pass.".into(),
        news: 0,
        secs: 30,
        muted: false,
    }
}

/// The card of a list of two Threads: the first asks, the second finished.
fn list_card() -> Card {
    let asks = Ask { id: "m:1#1".into(), kind: "Permission".into(), title: "cargo".into(), order: 0 };
    let away = while_away::list(&[thread(11, Look::Waiting, Some(asks)), thread(12, Look::Done, None)], &Options { home: None, hide_private: false });
    let agent = while_away::entry(&away).expect("a list that has rows has its entry");
    Card { agent, menu: None, tail: Vec::new(), pending: None, runs: away.rows(), stack: Default::default() }
}

fn fresh() {
    rail::clear_slot_controls();
    replies::forget_all();
}

fn frames(cx: &mut TestAppContext, scene: &super::scene::Scene) {
    for _ in 0..3 {
        cx.update_window(scene.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    }
}

#[test]
fn the_list_has_no_field_to_write_in_takes_no_drop_and_marks_read_only_what_can_be_read() {
    let mut card = list_card();
    assert_eq!(card.agent.key, (None, AWAY));
    assert_eq!(card.runs.len(), 2);
    assert!(!card_can_reply(&card), "there is no Thread on the list to write to: a row brings the card of its agent for that");
    assert!(replies::target_of(&card.agent).is_none(), "and no reply is kept for the list");
    assert!(!rail::takes_a_drop(&card.agent), "a file let go on it has nowhere to go");
    assert!(card_enter_reveals(&card.agent.key, true), "`enter` opens the first row, whatever stands in the field");
    assert!(card_can_clear(&card), "a Thread that finished can be read away");
    card.runs.retain(|row| !row.can_be_read());
    assert!(!card_can_clear(&card), "a list of questions only has nothing to mark as read");
}

#[gpui_kit::test]
fn the_list_is_drawn_as_a_row_for_each_thread_with_a_button_that_opens_it_and_one_that_reads_only_what_can_be_read(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let first = agent(1, Look::Done);
    let scene = scene(cx, &first, vec![first.clone()]);
    crate::probe::forget();
    show(cx, &scene, Some(list_card()));
    frames(cx, &scene);
    for name in ["inbox-run-1", "inbox-run-2", "inbox-open-1", "inbox-open-2", "inbox-read-2", "inbox-read-all"] {
        assert!(crate::probe::drawn_of(name).is_some(), "{name} was not drawn");
    }
    assert!(crate::probe::drawn_of("inbox-read-1").is_none(), "the row of a question has no button that reads it away");
    assert!(crate::probe::drawn_of("inbox-run-3").is_none(), "and there is no row for what is not on the list");
}

#[gpui_kit::test]
fn a_reply_begun_for_an_agent_is_back_after_a_visit_to_the_list_and_is_not_carried_into_it(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let first = agent(1, Look::Done);
    let scene = scene(cx, &first, vec![first.clone()]);
    type_in(cx, &scene, "half a reply to the first");
    assert_eq!(said(cx, &scene), "half a reply to the first");

    show(cx, &scene, Some(list_card()));
    frames(cx, &scene);
    assert_eq!(said(cx, &scene), "", "the words of an agent are not shown on the list");
    assert_eq!(replies::kept_for(&first).map(|reply| reply.text().to_string()), Some("half a reply to the first".to_string()), "and are kept for the agent while the list is shown");

    show(cx, &scene, Some(plain_card(first)));
    assert_eq!(said(cx, &scene), "half a reply to the first", "they are back where they were left");
}
