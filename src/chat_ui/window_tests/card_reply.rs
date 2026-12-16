//! A reply that was begun in a card of the rail comes into the field of the Thread it was written for when the card's `Open in Thread` is pressed (`chat_ui::card_reply`). It is a draft here, as
//! if it had been typed here: nothing is sent, the files that were attached stay, and what the field held before stays. Where the field has words of its own the person is asked, in a card over
//! it, whether to add the reply after them or to leave it in the card. A reply for another Thread of the pane, or one that is taken a second time, goes nowhere.

use super::composer_axis::{drawn_in, his_thread};
use super::menus_and_slash::slash_window;
use super::mentions_and_drafts::click_on;
use super::message_time::settle;
use super::*;
use crate::chat_ui::card_reply::Taken;
use crate::rail::draft::Reply;
use crate::rail::{self, Agent, Look};
use crate::rail_ui::{offered, replies};

/// What the rail knows of the agent in the pane of this Thread: a pane of this computer, in the Thread whose session is `session`.
fn agent_of(terminal: &Entity<Terminal>, session: Option<&str>, cx: &mut TestAppContext) -> Agent {
    let pane = cx.update(|cx| terminal.read(cx).pane_id());
    let key = (None, pane);
    rail::reset_slot(&key);
    rail::set_thread(&key, session);
    Agent {
        key,
        name: "omp".to_string(),
        seat: None,
        place: None,
        look: Look::Done,
        message: None,
        task: None,
        activity: None,
        for_secs: 0,
        guessed: false,
        silence: None,
        subagents: Vec::new(),
        mark: crate::mark::Mark::default(),
        outside: None,
        how: None,
        plan: None,
        gone: None,
    }
}

/// The card of `agent` offers `words` with the caret at `caret`, and the shell takes the offer: what the Thread is handed.
fn offered_words(agent: &Agent, words: &str, caret: usize) -> (crate::rail::hand_over::transfer::Handoff, String) {
    assert!(offered::offer(agent, Reply::new(words, caret)), "there is a reply to offer");
    let (handoff, reply) = offered::take_offer(&agent.key).expect("what was offered is there to take");
    (handoff, reply.text().to_string())
}

fn hand_over(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, handoff: crate::rail::hand_over::transfer::Handoff, said: &str) -> Taken {
    cx.update_window(handle, |_, window, cx| view.update(cx, |chat, cx| chat.take_card_reply(handoff, said, window, cx))).unwrap()
}

/// A clean sheet: what the store and the handoffs kept on this thread by an earlier test is not this test's.
fn fresh() {
    replies::forget_all();
    offered::forget_all();
}

fn write(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |chat, cx| chat.composer.update(cx, |input, cx| input.set_value(words.to_string(), window, cx)));
    })
    .unwrap();
}

fn carets(cx: &mut TestAppContext, view: &Entity<ChatView>) -> usize {
    cx.update(|cx| view.read(cx).composer.read(cx).cursor())
}

#[gpui_kit::test]
fn a_reply_comes_into_an_empty_field_with_its_caret_and_nothing_is_sent(cx: &mut TestAppContext) {
    fresh();
    crate::chat_ui::ChatView::forget_told();
    let (_guard, handle, terminal, view) = slash_window(cx, his_thread());
    let agent = agent_of(&terminal, Some("s1"), cx);
    let (handoff, said) = offered_words(&agent, "check the logs please", 5);
    assert_eq!(hand_over(cx, handle, &view, handoff, &said), Taken::In);
    cx.update(|cx| assert_eq!(view.read(cx).draft(cx), "check the logs please"));
    assert_eq!(carets(cx, &view), 5, "the caret is where the person left it in the card");
    assert!(crate::chat_ui::ChatView::said_so().is_empty(), "nothing was told to the agent: {:?}", crate::chat_ui::ChatView::said_so());
    assert_eq!(replies::kept_for(&agent), None, "the reply is let go of in the card's store once the Thread has it");
}

#[gpui_kit::test]
fn files_that_are_attached_stay_where_they_are_when_the_reply_fills_the_field(cx: &mut TestAppContext) {
    fresh();
    let (_guard, handle, terminal, view) = slash_window(cx, his_thread());
    view.update(cx, |chat, _| chat.files.push(Attached { path: "/tmp/notes.md".into(), size: 12, lines: Some(1), pill: None }));
    let agent = agent_of(&terminal, Some("s1"), cx);
    let (handoff, said) = offered_words(&agent, "and this one", 12);
    assert_eq!(hand_over(cx, handle, &view, handoff, &said), Taken::In);
    cx.update(|cx| {
        assert_eq!(view.read(cx).draft(cx), "and this one");
        assert_eq!(view.read(cx).attached(), ["/tmp/notes.md"], "a file that was there is there");
    });
}

#[gpui_kit::test]
fn a_field_that_has_words_of_its_own_asks_and_changes_nothing_until_the_person_says(cx: &mut TestAppContext) {
    fresh();
    let (_guard, handle, terminal, view) = slash_window(cx, his_thread());
    write(cx, handle, &view, "also run fmt");
    let agent = agent_of(&terminal, Some("s1"), cx);
    let (handoff, said) = offered_words(&agent, "check the logs", 14);
    assert_eq!(hand_over(cx, handle, &view, handoff, &said), Taken::Asking);
    let drawn = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    assert!(drawn.contains_key("chat-card-reply-add") && drawn.contains_key("chat-card-reply-keep"), "the two ways are on the card: {drawn:?}");
    cx.update(|cx| assert_eq!(view.read(cx).draft(cx), "also run fmt", "the person's own words are as they were"));
    assert!(replies::kept_for(&agent).is_some(), "the reply is in the card until it is taken here");
    assert!(crate::chat_ui::ChatView::said_so().is_empty());
}

#[gpui_kit::test]
fn adding_puts_the_reply_after_the_words_as_a_paragraph_of_its_own_and_keeps_the_files(cx: &mut TestAppContext) {
    fresh();
    let (_guard, handle, terminal, view) = slash_window(cx, his_thread());
    view.update(cx, |chat, _| chat.files.push(Attached { path: "/tmp/log.txt".into(), size: 3, lines: Some(1), pill: None }));
    write(cx, handle, &view, "also run fmt");
    let agent = agent_of(&terminal, Some("s1"), cx);
    let (handoff, said) = offered_words(&agent, "check the logs", 5);
    assert_eq!(hand_over(cx, handle, &view, handoff, &said), Taken::Asking);
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0);
        click_on(window, cx, "chat-card-reply-add");
    })
    .unwrap();
    settle(cx, handle);
    cx.update(|cx| {
        assert_eq!(view.read(cx).draft(cx), "also run fmt\n\ncheck the logs");
        assert_eq!(view.read(cx).attached(), ["/tmp/log.txt"]);
    });
    assert_eq!(carets(cx, &view), "also run fmt\n\n".len() + 5, "the caret is in the reply where it was");
    assert_eq!(replies::kept_for(&agent), None, "the reply is no longer kept in the card");
    let drawn = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    assert!(!drawn.contains_key("chat-card-reply-add"), "the question is gone once it is answered");
    assert!(crate::chat_ui::ChatView::said_so().is_empty());
}

#[gpui_kit::test]
fn keeping_it_in_the_card_leaves_the_field_and_the_reply_where_they_were(cx: &mut TestAppContext) {
    fresh();
    let (_guard, handle, terminal, view) = slash_window(cx, his_thread());
    write(cx, handle, &view, "also run fmt");
    let agent = agent_of(&terminal, Some("s1"), cx);
    let (handoff, said) = offered_words(&agent, "check the logs", 14);
    assert_eq!(hand_over(cx, handle, &view, handoff, &said), Taken::Asking);
    cx.update_window(handle, |_, window, cx| {
        drawn_in(window, cx, 900.0);
        click_on(window, cx, "chat-card-reply-keep");
    })
    .unwrap();
    settle(cx, handle);
    cx.update(|cx| assert_eq!(view.read(cx).draft(cx), "also run fmt"));
    assert_eq!(replies::kept_for(&agent).map(|reply| reply.text().to_string()).as_deref(), Some("check the logs"), "the card has it for the next time");
    let drawn = cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    assert!(!drawn.contains_key("chat-card-reply-keep"), "the question is gone once it is answered");
}

#[gpui_kit::test]
fn a_reply_for_another_thread_of_the_pane_is_not_put_in_and_stays_in_the_card(cx: &mut TestAppContext) {
    fresh();
    let (_guard, handle, terminal, view) = slash_window(cx, his_thread());
    // The card knows the pane in a Thread that is not the one the field is for (the pane began another).
    let agent = agent_of(&terminal, Some("another-thread"), cx);
    let (handoff, said) = offered_words(&agent, "for the other one", 3);
    assert_eq!(hand_over(cx, handle, &view, handoff, &said), Taken::No);
    cx.update(|cx| assert_eq!(view.read(cx).draft(cx), "", "nothing came in"));
    assert!(replies::kept_for(&agent).is_some(), "the reply is in the card as it was");
}

#[gpui_kit::test]
fn a_reply_that_is_handed_over_twice_goes_in_once(cx: &mut TestAppContext) {
    fresh();
    let (_guard, handle, terminal, view) = slash_window(cx, his_thread());
    let agent = agent_of(&terminal, Some("s1"), cx);
    let (handoff, said) = offered_words(&agent, "once", 4);
    assert_eq!(hand_over(cx, handle, &view, handoff, &said), Taken::In);
    assert_eq!(hand_over(cx, handle, &view, handoff, &said), Taken::No, "the same ticket is turned away");
    cx.update(|cx| assert_eq!(view.read(cx).draft(cx), "once"));
}

#[gpui_kit::test]
fn a_second_offer_makes_the_first_void_so_that_a_double_press_is_one_handoff(cx: &mut TestAppContext) {
    fresh();
    let (_guard, handle, terminal, view) = slash_window(cx, his_thread());
    let agent = agent_of(&terminal, Some("s1"), cx);
    assert!(offered::offer(&agent, Reply::new("first", 5)));
    let (earlier, _) = {
        // The shell took the first before the second press was made.
        let (handoff, reply) = offered::take_offer(&agent.key).expect("the first");
        (handoff, reply)
    };
    let (later, said) = offered_words(&agent, "first and more", 14);
    assert_eq!(hand_over(cx, handle, &view, earlier, "first"), Taken::No, "the earlier ticket was overtaken");
    cx.update(|cx| assert_eq!(view.read(cx).draft(cx), ""));
    assert_eq!(hand_over(cx, handle, &view, later, &said), Taken::In);
    cx.update(|cx| assert_eq!(view.read(cx).draft(cx), "first and more"));
}
