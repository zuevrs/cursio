//! A press of a card of the Board on what a Thread asks (`ChatView::answer_from_board`): the Thread says the answer itself, as for a press of its own button, but
//! only for the ask that the card was drawn for, in the words and at the place it was drawn with, once, and never over an answer that the person has begun in the
//! Thread. What is declined tells the agent nothing and leaves the card as it was. The Thread is a real one over a session of this process; no agent runs, and what
//! the Thread tells the agent is read from `said_so`.

use super::ask_attach::question;
use super::mentions_and_drafts::permission;
use super::*;
use crate::chat_ui::BoardAnswer;
use crate::waiting::Risk;
use crate::workspace::notify_actions::Declined;

/// The number of the ask of `question`.
const ASK: u64 = 31;

type Opened = (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>);

/// A window whose Thread has been told `asks` after a first message, over a session that is up (`up`) or let go of.
fn opened(cx: &mut TestAppContext, up: bool, asks: Vec<Event>) -> Opened {
    let mut said = vec![Event::User { text: "choose".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }];
    said.extend(asks);
    let (guard, handle, terminal, view) = chat_window(cx, up, said);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.ask_sync(window, cx))).unwrap();
    forget_told();
    (guard, handle, terminal, view)
}

/// A permission to run a command, as `permission` asks it: the buttons are `Allow once`, `Allow always` and `Reject`.
fn run(number: u64, command: &str) -> Vec<Event> {
    permission(number, command, "execute", vec![Detail::Output(format!("$ {command}"))])
}

/// The press of the card of the Board on the offer at `option`, which said `label` and cost `risk` when it was drawn for ask `number`.
fn press(cx: &mut TestAppContext, (_, handle, _, view): &Opened, number: u64, option: usize, risk: Risk, label: &str) -> BoardAnswer {
    cx.update_window(*handle, |_, window, cx| view.update(cx, |view, cx| view.answer_from_board(number, option, risk, label, window, cx))).unwrap()
}

/// What the Thread told the agent as answers: the number of the ask and the offer that was picked.
fn told() -> Vec<(u64, Option<usize>)> {
    said_so()
        .into_iter()
        .filter_map(|said| match said {
            chat::Input::Answer { ask, choice } => Some((ask, choice)),
            _ => None,
        })
        .collect()
}

/// The agent tells `events` and the Thread learns of them, as it does between two frames of the Board.
fn hears(cx: &mut TestAppContext, (_, handle, terminal, view): &Opened, events: Vec<Event>) {
    cx.update_window(*handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
        view.update(cx, |view, cx| view.ask_sync(window, cx));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_tells_the_agent_what_the_threads_own_button_tells_it_for_the_ask_the_card_was_drawn_for(cx: &mut TestAppContext) {
    let o = opened(cx, true, run(1, "cargo test"));
    assert_eq!(press(cx, &o, 1, 2, Risk::Deny, "Reject"), BoardAnswer::Told);
    assert_eq!(told(), vec![(1, Some(2))], "the offer that its own Reject tells, for that ask");
}

#[gpui_kit::test]
fn a_card_that_is_a_frame_old_does_not_let_the_call_that_the_agent_asked_after_it(cx: &mut TestAppContext) {
    let o = opened(cx, true, run(1, "cargo test"));
    // The first ask was answered somewhere else, and the agent asks leave for another call with the same three buttons.
    let mut next = vec![Event::Answered { id: 1, label: Some("Allow once".into()), ok: true }];
    next.extend(run(2, "rm -rf target"));
    hears(cx, &o, next);
    assert_eq!(press(cx, &o, 1, 0, Risk::Allow, "Allow once"), BoardAnswer::Declined(Declined::Gone), "the card was drawn for the first ask");
    assert!(told().is_empty(), "nothing was told: the new call was not let");
    assert_eq!(press(cx, &o, 2, 0, Risk::Allow, "Allow once"), BoardAnswer::Told, "a card that was drawn for the new ask is given");
    assert_eq!(told(), vec![(2, Some(0))]);
}

#[gpui_kit::test]
fn a_press_for_other_words_a_dearer_cost_or_a_place_that_is_not_there_is_not_given(cx: &mut TestAppContext) {
    let o = opened(cx, true, run(1, "cargo test"));
    assert_eq!(press(cx, &o, 1, 0, Risk::Allow, "Yes"), BoardAnswer::Declined(Declined::Changed), "the offer at that place says other words");
    assert_eq!(press(cx, &o, 1, 0, Risk::Always, "Allow once"), BoardAnswer::Declined(Declined::Changed), "and it does not cost what the card said");
    assert_eq!(press(cx, &o, 1, 9, Risk::Allow, "Allow once"), BoardAnswer::Declined(Declined::Changed), "there is no offer at that place");
    assert!(told().is_empty(), "nothing was told to the agent");
    assert_eq!(press(cx, &o, 1, 0, Risk::Allow, "Allow once"), BoardAnswer::Told, "the press that is the card's is still given");
    assert_eq!(told(), vec![(1, Some(0))]);
}

#[gpui_kit::test]
fn a_second_press_while_the_first_is_on_its_way_is_not_sent(cx: &mut TestAppContext) {
    let o = opened(cx, true, run(1, "cargo test"));
    assert_eq!(press(cx, &o, 1, 0, Risk::Allow, "Allow once"), BoardAnswer::Told);
    assert_eq!(press(cx, &o, 1, 0, Risk::Allow, "Allow once"), BoardAnswer::Declined(Declined::Answered), "the same key pressed again");
    assert_eq!(press(cx, &o, 1, 2, Risk::Deny, "Reject"), BoardAnswer::Declined(Declined::Answered), "nor another button of it");
    assert_eq!(told(), vec![(1, Some(0))], "one answer, the first");
}

#[gpui_kit::test]
fn an_ask_that_the_agent_let_go_of_is_gone_for_the_card(cx: &mut TestAppContext) {
    let o = opened(cx, true, vec![question(false, false, None)]);
    hears(cx, &o, vec![Event::Answered { id: ASK, label: None, ok: false }]);
    assert_eq!(press(cx, &o, ASK, 0, Risk::Neutral, "Left"), BoardAnswer::Declined(Declined::Gone));
    assert!(told().is_empty());
}

#[gpui_kit::test]
fn an_answer_that_is_begun_in_the_thread_is_not_answered_over_and_its_words_are_kept(cx: &mut TestAppContext) {
    let o = opened(cx, true, vec![question(false, true, None)]);
    cx.update_window(o.1, |_, window, cx| o.3.update(cx, |view, cx| view.ask.field.update(cx, |field, cx| field.type_text("fast enough", window, cx)))).unwrap();
    assert_eq!(press(cx, &o, ASK, 0, Risk::Neutral, "Left"), BoardAnswer::Declined(Declined::Begun));
    assert!(told().is_empty(), "nothing was told to the agent");
    assert_eq!(cx.update_window(o.1, |_, _, cx| o.3.read(cx).ask.field.read(cx).text().to_string()).unwrap(), "fast enough", "the words are where they were written");
}

#[gpui_kit::test]
fn a_message_half_written_in_the_threads_field_is_there_after_the_card_of_the_board_answers(cx: &mut TestAppContext) {
    let o = opened(cx, true, run(1, "cargo test"));
    cx.update_window(o.1, |_, window, cx| o.3.update(cx, |view, cx| view.type_text("half a message", window, cx))).unwrap();
    assert_eq!(press(cx, &o, 1, 0, Risk::Allow, "Allow once"), BoardAnswer::Told);
    assert_eq!(cx.update_window(o.1, |_, _, cx| o.3.read(cx).draft(cx)).unwrap(), "half a message", "the person's own draft was not sent, not cleared and not answered with");
    assert_eq!(told(), vec![(1, Some(0))], "only the answer went");
}

#[gpui_kit::test]
fn a_question_that_a_press_cannot_answer_alone_is_the_threads_to_answer(cx: &mut TestAppContext) {
    let several = Event::Ask {
        id: ASK,
        what: AskKind::Question,
        title: "Which screenshots?".into(),
        details: Vec::new(),
        offers: vec!["Left".into(), "Right".into()],
        shape: chat::Shape { multi: true, ..chat::Shape::default() },
    };
    let o = opened(cx, true, vec![several]);
    assert_eq!(press(cx, &o, ASK, 0, Risk::Neutral, "Left"), BoardAnswer::NotHere, "several picks are sent together, in the Thread");
    assert!(told().is_empty());
}

#[gpui_kit::test]
fn a_press_while_the_computer_is_being_reached_again_says_why_and_the_ask_stays(cx: &mut TestAppContext) {
    let o = opened(cx, false, vec![question(false, false, None)]);
    assert!(matches!(press(cx, &o, ASK, 0, Risk::Neutral, "Left"), BoardAnswer::Declined(Declined::NotSent(_))), "the line did not take it");
    assert!(!cx.update_window(o.1, |_, _, cx| o.3.read(cx).ask.draft.sent).unwrap(), "an answer that did not go is not waited for");
}
