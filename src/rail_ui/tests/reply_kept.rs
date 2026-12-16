//! A reply that a person has begun in a card and not sent is not lost when the card changes under them: the card goes to another agent's (a tile picked, a key, the pointer on a
//! tile), is shut and opened again, is drawn again for an answer that was refreshed, or is let go of without a word. What was typed for an agent is its own, whatever the agents are
//! called, and the caret is where it was left. An answer of the user's own to a question is another thing from a reply: it is never kept as one and a reply is never shown as it.
//! Nothing is sent here: the window is the card over a state that the test changes, as the shell changes it.

use super::scene::{Scene, held, said, scene, show, type_in};
use super::*;
use crate::menu::{Kind as MenuKind, Menu};
use gpui_kit::TestAppContext;

/// What is kept for the agent, as the store tells it.
fn kept(agent: &Agent) -> Option<String> {
    replies::kept_for(agent).map(|reply| reply.text().to_string())
}

/// A question that wants the user's own words, as omp's `Other (type your own)` opens one.
fn own_answer(agent: Agent) -> Card {
    let mut card = plain_card(Agent { message: Some("Which name?".into()), ..agent });
    card.menu = Some(Menu { kind: MenuKind::Text, question: Some("Which name?".into()), options: vec!["Back".into()], cursor: None, more: false });
    card
}

fn fresh() {
    rail::clear_slot_controls();
    replies::forget_all();
}

#[gpui_kit::test]
fn a_reply_that_was_begun_is_back_when_the_card_goes_to_another_agent_and_returns(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let (first, second) = (agent(1, Look::Done), agent(2, Look::Working));
    let scene = scene(cx, &first, vec![first.clone(), second.clone()]);
    type_in(cx, &scene, "half a thought for the first");
    assert_eq!(said(cx, &scene), "half a thought for the first");

    // The other agent's card has an empty field: what was typed is not for it.
    show(cx, &scene, Some(plain_card(second.clone())));
    assert_eq!(said(cx, &scene), "", "the words of the first agent are not shown on the second's card");
    type_in(cx, &scene, "and something else for the second");

    show(cx, &scene, Some(plain_card(first.clone())));
    assert_eq!(said(cx, &scene), "half a thought for the first");
    show(cx, &scene, Some(plain_card(second)));
    assert_eq!(said(cx, &scene), "and something else for the second");
}

#[gpui_kit::test]
fn the_caret_is_where_it_was_left_when_the_reply_comes_back(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let (first, second) = (agent(1, Look::Done), agent(2, Look::Done));
    let scene = scene(cx, &first, vec![first.clone(), second.clone()]);
    // The caret stands after `привет`, between the words, as a person leaves it to fix the first one.
    cx.update_window(scene.handle, |_, window, cx| {
        scene.card.update(cx, |card, cx| card.field.update(cx, |field, cx| field.restore("привет мир", "привет".len(), window, cx)))
    })
    .unwrap();
    assert_eq!(held(cx, &scene), ("привет мир".to_string(), "привет".len()));

    show(cx, &scene, Some(plain_card(second)));
    show(cx, &scene, Some(plain_card(first)));
    assert_eq!(held(cx, &scene), ("привет мир".to_string(), "привет".len()), "the words and the place of the caret");
}

#[gpui_kit::test]
fn a_card_that_is_shut_and_opened_again_has_the_reply_it_had(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let first = agent(1, Look::Done);
    let scene = scene(cx, &first, vec![first.clone()]);
    type_in(cx, &scene, "not sent yet");

    show(cx, &scene, None);
    assert_eq!(said(cx, &scene), "", "a card that is shut shows no words");
    assert_eq!(kept(&first).as_deref(), Some("not sent yet"), "they are kept for the agent while it is shut");

    show(cx, &scene, Some(plain_card(first)));
    assert_eq!(said(cx, &scene), "not sent yet");
}

#[gpui_kit::test]
fn a_card_that_is_drawn_again_for_a_new_answer_or_a_named_thread_keeps_the_field_as_it_is(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let first = agent(1, Look::Working);
    let scene = scene(cx, &first, vec![first.clone()]);
    cx.update_window(scene.handle, |_, window, cx| {
        scene.card.update(cx, |card, cx| card.field.update(cx, |field, cx| field.restore("and then", 3, window, cx)))
    })
    .unwrap();

    // The agent says something new and is done, and the roster learns the Thread that the pane is in: the card is the same agent's.
    let mut again = plain_card(Agent { look: Look::Done, message: Some("It is done.".into()), ..first.clone() });
    again.agent.task = Some("A new task".into());
    rail::set_thread(&first.key, Some("thread-a"));
    show(cx, &scene, Some(again.clone()));
    assert_eq!(held(cx, &scene), ("and then".to_string(), 3), "nothing was cleared, and the caret did not move");
    show(cx, &scene, Some(again));
    assert_eq!(held(cx, &scene), ("and then".to_string(), 3));
    assert_eq!(kept(&first).as_deref(), Some("and then"));
}

#[gpui_kit::test]
fn agents_that_are_called_alike_have_a_reply_each(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    // Two Claude Code panes in two projects of one window: one name, two agents.
    let (first, second) = (agent(1, Look::Done), agent(2, Look::Done));
    assert_eq!(first.title(), second.title());
    let scene = scene(cx, &first, vec![first.clone(), second.clone()]);
    type_in(cx, &scene, "for pane one");
    show(cx, &scene, Some(plain_card(second.clone())));
    assert_eq!(said(cx, &scene), "");
    type_in(cx, &scene, "for pane two");
    assert_eq!((kept(&first).as_deref(), kept(&second).as_deref()), (Some("for pane one"), Some("for pane two")));
    show(cx, &scene, Some(plain_card(first)));
    assert_eq!(said(cx, &scene), "for pane one");

    // The same pane number on another computer is another agent.
    let far = Agent { key: (Some("devbox".to_string()), 1), ..agent(1, Look::Done) };
    show(cx, &scene, Some(plain_card(far)));
    assert_eq!(said(cx, &scene), "", "pane 1 of another computer is not pane 1 of this one");
}

#[gpui_kit::test]
fn a_reply_is_not_offered_to_the_pane_when_another_thread_is_in_it(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let first = agent(1, Look::Done);
    rail::set_thread(&first.key, Some("thread-a"));
    let scene = scene(cx, &first, vec![first.clone()]);
    type_in(cx, &scene, "for the first Thread");

    // The pane goes on with a Thread of another session.
    rail::set_thread(&first.key, Some("thread-b"));
    show(cx, &scene, Some(plain_card(first.clone())));
    assert_eq!(said(cx, &scene), "", "the words were written for the Thread that was there");

    // And comes back to the first one.
    rail::set_thread(&first.key, Some("thread-a"));
    show(cx, &scene, Some(plain_card(first)));
    assert_eq!(said(cx, &scene), "for the first Thread");
}

#[gpui_kit::test]
fn an_own_answer_is_never_kept_as_a_reply_and_a_reply_is_never_shown_as_an_own_answer(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let first = agent(1, Look::Waiting);
    let scene = scene(cx, &first, vec![first.clone()]);
    type_in(cx, &scene, "a reply that was begun");

    // The agent asks for words of the user's own: the field is for them, and it is empty.
    show(cx, &scene, Some(own_answer(first.clone())));
    assert_eq!(said(cx, &scene), "", "the reply is not shown as the answer to a question");
    assert_eq!(kept(&first).as_deref(), Some("a reply that was begun"), "and it is kept for after");
    type_in(cx, &scene, "Ada");
    assert_eq!(kept(&first).as_deref(), Some("a reply that was begun"), "what is typed as the answer is not the reply");

    // The question is gone: the reply is back, and the answer that was begun is not.
    show(cx, &scene, Some(plain_card(first.clone())));
    assert_eq!(said(cx, &scene), "a reply that was begun");

    // An own answer that was begun for one agent is not the answer to another's question.
    let second = agent(2, Look::Waiting);
    show(cx, &scene, Some(own_answer(first)));
    type_in(cx, &scene, "Ada");
    show(cx, &scene, Some(own_answer(second)));
    assert_eq!(said(cx, &scene), "");
}

#[gpui_kit::test]
fn a_card_that_is_let_go_of_without_a_word_has_lost_no_word(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let first = agent(1, Look::Done);
    let scene = scene(cx, &first, vec![first.clone()]);
    type_in(cx, &scene, "typed a moment ago");
    // The window goes (a card that is let go of asks nothing of its field): what was typed was kept as it was typed.
    let Scene { handle, state, card } = scene;
    cx.update_window(handle, |_, window, _| window.remove_window()).unwrap();
    drop((state, card));
    cx.run_until_parked();
    assert_eq!(kept(&first).as_deref(), Some("typed a moment ago"));

    let again = self::scene(cx, &first, vec![first.clone()]);
    assert_eq!(said(cx, &again), "typed a moment ago", "a new card of the same agent has what was typed");
}

#[gpui_kit::test]
fn a_reply_that_was_sent_is_no_longer_kept(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let first = agent(1, Look::Done);
    let scene = scene(cx, &first, vec![first.clone()]);
    type_in(cx, &scene, "on its way");
    cx.update_window(scene.handle, |_, window, cx| scene.card.update(cx, |card, cx| card.send(window, cx))).unwrap();
    assert_eq!(said(cx, &scene), "");
    assert_eq!(kept(&first), None, "what was sent is not kept to be sent again");
}
