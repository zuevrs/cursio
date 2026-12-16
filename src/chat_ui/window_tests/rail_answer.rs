//! What a card of the rail draws of a question that this Thread asks, and a press on it (`ChatView::rail_offers`, `answer_from_rail`): the
//! rows are the rows of the Thread's own card and nothing made up, and a press answers as a press on that row of the Thread's card does,
//! only for THAT ask, that row at that place in those words, once, and never over an answer that the person has begun in the Thread. The
//! Thread is a real one over a session of this process; no agent runs, and what the Thread tells the agent is read from `said_so`.

use super::ask_attach::question;
use super::*;
use crate::chat_ui::RailOffers;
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

/// What the agent asked, with the shape that `shape` says over what `question` has.
fn asking(offers: &[&str], what: AskKind, shape: chat::Shape) -> Event {
    Event::Ask { id: ASK, what, title: "Which screenshot?".into(), details: Vec::new(), offers: offers.iter().map(|offer| offer.to_string()).collect(), shape }
}

/// What the card of the rail would draw for the Thread of a window that asks `ask`, and nothing else of it.
fn drawn_for(cx: &mut TestAppContext, ask: Event) -> Option<RailOffers> {
    let o = opened(cx, true, vec![ask]);
    offers(cx, &o, ASK)
}

fn offers(cx: &mut TestAppContext, (_, handle, _, view): &Opened, number: u64) -> Option<RailOffers> {
    cx.update_window(*handle, |_, _, cx| view.read(cx).rail_offers(number, cx)).unwrap()
}

/// A press on the row at `at` of that card, which said `label` when it was drawn.
fn press(cx: &mut TestAppContext, (_, handle, _, view): &Opened, number: u64, at: usize, label: &str) -> Result<usize, Declined> {
    cx.update_window(*handle, |_, _, cx| view.update(cx, |view, cx| view.answer_from_rail(number, at, label, cx))).unwrap()
}

/// What the Thread said to the agent as the answer to its ask: the offers that were picked.
fn answers() -> Vec<Option<usize>> {
    said_so()
        .into_iter()
        .filter_map(|said| match said {
            chat::Input::Answer { ask: ASK, choice } => Some(choice),
            _ => None,
        })
        .collect()
}

fn sent(cx: &mut TestAppContext, (_, handle, _, view): &Opened) -> bool {
    cx.update_window(*handle, |_, _, cx| view.read(cx).ask.draft.sent).unwrap()
}

#[gpui_kit::test]
fn a_question_with_choices_is_drawn_with_the_rows_of_its_own_card_and_nothing_made_up(cx: &mut TestAppContext) {
    let o = opened(cx, true, vec![question(false, false, None)]);
    let said = RailOffers { question: "Which screenshot?".into(), rows: vec!["Left".into(), "Right".into()], words: false };
    assert_eq!(offers(cx, &o, ASK), Some(said), "the question and its two rows, as the agent offered them");
    assert_eq!(offers(cx, &o, ASK + 1), None, "another ask is not this one's rows");
}

#[gpui_kit::test]
fn a_question_that_also_takes_words_says_so_and_its_row_for_words_is_not_a_row_of_the_card(cx: &mut TestAppContext) {
    let o = opened(cx, true, vec![question(false, true, None)]);
    let drawn = offers(cx, &o, ASK).expect("two rows to press");
    assert_eq!(drawn.rows, ["Left", "Right"], "the row for the person's own words is the card's field");
    assert!(drawn.words, "the card says that words are an answer as well");
}

#[gpui_kit::test]
fn what_a_press_cannot_answer_alone_has_no_rows_on_the_card(cx: &mut TestAppContext) {
    let shaped = |shape: chat::Shape| asking(&["Left", "Right"], AskKind::Question, shape);
    assert_eq!(drawn_for(cx, shaped(chat::Shape { multi: true, ..chat::Shape::default() })), None, "several picks are sent together, in the Thread");
    assert_eq!(drawn_for(cx, shaped(chat::Shape { step: Some((0, 2)), ..chat::Shape::default() })), None, "a question of a set is paged through, in the Thread");
    assert_eq!(drawn_for(cx, shaped(chat::Shape { sign_in: true, ..chat::Shape::default() })), None, "a sign-in has its way of its own");
    assert_eq!(drawn_for(cx, shaped(chat::Shape { secret: true, free: Some("Other".into()), ..chat::Shape::default() })), None, "a secret is written, never pressed");
    assert_eq!(drawn_for(cx, asking(&[], AskKind::Question, chat::Shape { free: Some("Other".into()), ..chat::Shape::default() })), None, "nothing is offered: nothing is made up");
    assert_eq!(drawn_for(cx, asking(&["Yes", "No"], AskKind::Plan, chat::Shape::default())), None, "a plan has its buttons");
    // The select of an extension is a permission whose offers are its choices: it keeps its explicit flow.
    assert_eq!(drawn_for(cx, asking(&["Left", "Right"], AskKind::Permission, chat::Shape { head: Some("Pick one".into()), ..chat::Shape::default() })), None);
    let ten: Vec<String> = (1..=10).map(|n| format!("Row {n}")).collect();
    let ten: Vec<&str> = ten.iter().map(String::as_str).collect();
    assert_eq!(drawn_for(cx, asking(&ten, AskKind::Question, chat::Shape::default())), None, "more rows than the keys of a card reach are answered in the Thread");
}

#[gpui_kit::test]
fn a_permission_has_no_rows_on_the_card_and_is_answered_as_it_was(cx: &mut TestAppContext) {
    let o = opened(cx, true, permission(ASK, "cargo test", "execute", vec![Detail::Output("$ cargo test".into())]));
    assert_eq!(offers(cx, &o, ASK), None, "no yes is made of a row");
    assert_eq!(press(cx, &o, ASK, 0, "Allow once"), Err(Declined::Changed), "and a press that says it was one is not given");
    assert!(answers().is_empty(), "nothing was told to the agent");
}

#[gpui_kit::test]
fn a_press_tells_the_agent_the_offer_of_that_row_once_and_a_second_press_is_not_sent(cx: &mut TestAppContext) {
    let o = opened(cx, true, vec![question(false, false, None)]);
    assert_eq!(press(cx, &o, ASK, 1, "Right"), Ok(1), "the offer that the row stands for");
    assert_eq!(answers(), vec![Some(1)]);
    assert!(sent(cx, &o), "the card is shut to presses until the agent says it took it");
    assert_eq!(press(cx, &o, ASK, 1, "Right"), Err(Declined::Answered));
    assert_eq!(press(cx, &o, ASK, 0, "Left"), Err(Declined::Answered), "nor another row after it");
    assert_eq!(answers(), vec![Some(1)], "one answer, the first");
}

#[gpui_kit::test]
fn a_press_for_other_words_another_place_or_another_ask_is_not_given_and_the_card_is_left_open(cx: &mut TestAppContext) {
    let o = opened(cx, true, vec![question(false, false, None)]);
    assert_eq!(press(cx, &o, ASK, 1, "Left"), Err(Declined::Changed), "the row at that place says other words now");
    assert_eq!(press(cx, &o, ASK, 5, "Right"), Err(Declined::Changed), "there is no row at that place");
    assert_eq!(press(cx, &o, ASK + 1, 1, "Right"), Err(Declined::Gone), "the Thread asks another ask");
    assert!(answers().is_empty(), "nothing was told to the agent");
    assert!(!sent(cx, &o), "and the card was not shut");
    assert_eq!(press(cx, &o, ASK, 0, "Left"), Ok(0), "the press that is the card's is still given");
    assert_eq!(answers(), vec![Some(0)]);
}

#[gpui_kit::test]
fn a_press_for_an_ask_that_the_agent_let_go_of_answers_nothing(cx: &mut TestAppContext) {
    let o = opened(cx, true, vec![question(false, false, None)]);
    cx.update_window(o.1, |_, window, cx| {
        o.2.update(cx, |terminal, cx| terminal.hears(&[Event::Answered { id: ASK, label: None, ok: false }], cx));
        o.3.update(cx, |view, cx| view.ask_sync(window, cx));
    })
    .unwrap();
    assert_eq!(offers(cx, &o, ASK), None, "it is not asked any more");
    assert_eq!(press(cx, &o, ASK, 0, "Left"), Err(Declined::Gone));
    assert!(answers().is_empty());
}

#[gpui_kit::test]
fn an_answer_that_is_begun_in_the_thread_is_not_answered_over_and_its_words_are_kept(cx: &mut TestAppContext) {
    let o = opened(cx, true, vec![question(false, true, None)]);
    cx.update_window(o.1, |_, window, cx| o.3.update(cx, |view, cx| view.ask.field.update(cx, |field, cx| field.type_text("fast enough", window, cx)))).unwrap();
    assert_eq!(press(cx, &o, ASK, 0, "Left"), Err(Declined::Begun));
    assert!(answers().is_empty(), "nothing was told to the agent");
    assert_eq!(cx.update_window(o.1, |_, _, cx| o.3.read(cx).ask.field.read(cx).text().to_string()).unwrap(), "fast enough", "the words are where they were written");
    // The row for words was picked and nothing is written yet: the person is in the middle of the answer as well.
    cx.update_window(o.1, |_, window, cx| o.3.update(cx, |view, cx| view.ask.field.update(cx, |field, cx| field.fill("", window, cx)))).unwrap();
    cx.update_window(o.1, |_, _, cx| o.3.update(cx, |view, _| view.ask.draft.other = true)).unwrap();
    assert_eq!(press(cx, &o, ASK, 1, "Right"), Err(Declined::Begun));
    assert!(answers().is_empty());
}

#[gpui_kit::test]
fn a_press_while_the_computer_is_being_reached_again_is_not_waited_for_and_says_why(cx: &mut TestAppContext) {
    let o = opened(cx, false, vec![question(false, false, None)]);
    assert!(matches!(press(cx, &o, ASK, 0, "Left"), Err(Declined::NotSent(_))), "the line did not take it");
    assert!(!sent(cx, &o), "an answer that did not go is not waited for");
    assert!(offers(cx, &o, ASK).is_some(), "it is still asked, so a press that comes when the link is back can be given");
}

#[gpui_kit::test]
fn an_ask_of_the_same_number_that_was_told_again_with_other_rows_is_not_answered_by_a_press_for_the_rows_before(cx: &mut TestAppContext) {
    let o = opened(cx, true, vec![question(false, false, None)]);
    // The run began again and counts from the start: the same number asks something else.
    cx.update_window(o.1, |_, window, cx| {
        o.2.update(cx, |terminal, cx| terminal.hears(&[asking(&["Top", "Bottom"], AskKind::Question, chat::Shape::default())], cx));
        o.3.update(cx, |view, cx| view.ask_sync(window, cx));
    })
    .unwrap();
    assert_eq!(press(cx, &o, ASK, 1, "Right"), Err(Declined::Changed));
    assert!(answers().is_empty());
    assert_eq!(press(cx, &o, ASK, 1, "Bottom"), Ok(1));
}
