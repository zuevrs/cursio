//! What the card lets a person do about a question, a failure and a half-written reply, from the card's side: an answer that is pressed is an answer to the question that was drawn and that stood
//! when the pointer went down, and to none that came since, though it be asked in the same words with the same choices; words are the answer to the question that stood when they were begun, and
//! stay in their field while the group of the card is opened or one of its panes asks; a press on the row of a pane in that group ends on the pane it began on; words that the shell did not take
//! come back to their field; `Open Thread` offers the reply to the Thread and sends nothing; and a card that failed offers its Thread and no retry of its own. The window is the card over a state
//! that the test changes, as the shell changes it.

use super::card_words::drawn_card;
use super::scene::{Scene, held, said, scene, show, type_in};
use super::*;
use crate::menu::{Kind as MenuKind, Menu};
use gpui_kit::TestAppContext;
use std::{cell::RefCell, rc::Rc};

type Heard = Rc<RefCell<Vec<RailEvent>>>;

fn fresh() {
    rail::clear_slot_controls();
    replies::forget_all();
    offered::forget_all();
}

/// What the card said, each event in order.
fn listen(cx: &mut TestAppContext, scene: &Scene) -> Heard {
    let heard: Heard = Rc::default();
    cx.update(|cx| {
        let told = heard.clone();
        cx.subscribe(&scene.state, move |_, event: &RailEvent, _| told.borrow_mut().push(event.clone())).detach();
    });
    heard
}

/// The answers that were pressed, by the agent and the place of the answer in its list.
fn answers(heard: &Heard) -> Vec<(Key, usize)> {
    heard
        .borrow()
        .iter()
        .filter_map(|event| match event {
            RailEvent::Answer(key, at) => Some((key.clone(), *at)),
            _ => None,
        })
        .collect()
}

/// The words that were sent, by the agent.
fn replies_sent(heard: &Heard) -> Vec<(Key, String)> {
    heard
        .borrow()
        .iter()
        .filter_map(|event| match event {
            RailEvent::Reply(key, text) => Some((key.clone(), text.clone())),
            _ => None,
        })
        .collect()
}

/// A card of an agent that asks `question` and offers `options`, as a list that is read off the screen or told by the Thread.
fn asking(pane: u32, question: &str, options: &[&str]) -> Card {
    let mut card = plain_card(Agent { message: Some(question.into()), ..agent(pane, Look::Waiting) });
    card.menu = Some(Menu {
        kind: MenuKind::List,
        question: Some(question.into()),
        options: options.iter().map(|option| option.to_string()).collect(),
        cursor: None,
        more: false,
    });
    card
}

/// A card of an agent that asks `question` and takes the person's own words for the answer.
fn wanting_words(pane: u32, question: &str) -> Card {
    let mut card = plain_card(Agent { message: Some(question.into()), ..agent(pane, Look::Waiting) });
    card.menu = Some(Menu { kind: MenuKind::Text, question: Some(question.into()), options: vec!["Back".into()], cursor: None, more: false });
    card
}

/// The queue's names for two asks, which are two: each is the ask of an agent of its own.
fn two_asks() -> (crate::waiting::Id, crate::waiting::Id) {
    use crate::waiting::{Item, Kind as AskKind, Queue, Route, Source};
    let ask = |pane: u32| {
        let key: Key = (None, pane);
        Item::new(key.clone(), Source::Status, AskKind::Question, "Which name?", Route::Keys { pane: key })
    };
    let mut queue = Queue::default();
    let _ = queue.sync(vec![ask(1), ask(2)], std::time::Instant::now());
    let id = |pane: u32| queue.of_pane(&(None, pane)).map(|waiting| waiting.id.clone()).expect("the ask is in the queue");
    (id(1), id(2))
}

/// A card of the agent in `pane` that asks `question` in words only, with no choices to draw, as the queue knows the ask by `ask`.
fn asking_in_words(pane: u32, question: &str, ask: &crate::waiting::Id) -> Card {
    let mut card = plain_card(Agent { message: Some(question.into()), ..agent(pane, Look::Waiting) });
    card.stack.ask = Some(ask.clone());
    card
}

/// A card of the agent in `pane` that asks `question` and offers `options`, as the queue knows the ask by `ask`: the same words and the same choices can be asked twice, and the queue's name is
/// what tells the two asks apart.
fn asking_as(pane: u32, question: &str, options: &[&str], ask: &crate::waiting::Id) -> Card {
    let mut card = asking(pane, question, options);
    card.stack.ask = Some(ask.clone());
    card
}

/// `card` of an agent of a computer that is not open, as that computer's last answer says that the agent had spoken `times` times (`rail::Stack::said`).
fn counted(mut card: Card, times: u64) -> Card {
    card.stack.said = Some(times);
    card
}

/// The panes whose cards were asked for by a press on a row, in order.
fn picks(heard: &Heard) -> Vec<Key> {
    heard
        .borrow()
        .iter()
        .filter_map(|event| match event {
            RailEvent::Pick(key) => Some(key.clone()),
            _ => None,
        })
        .collect()
}

/// The agent in pane 1 and the panes that it began (pane 2 and on, one for each look given), and a window with the card of the first, over a state that holds all of them. The group under the
/// first is folded, and the rail knows who began whom as the shell tells it at every look.
fn begun_by_one(cx: &mut TestAppContext, kids: &[Look]) -> (Scene, Vec<Agent>) {
    let mut agents = vec![agent(1, Look::Done)];
    for (at, look) in kids.iter().enumerate() {
        agents.push(agent(2 + at as u32, *look));
    }
    let scene = scene(cx, &agents[0], agents.clone());
    for kid in &agents[1..] {
        rail::set_parent(&kid.key, Some(agents[0].key.clone()));
    }
    rail::set_family(&agents);
    (scene, agents)
}

/// The agents are told to the card again, as the shell tells them when one has changed how it stands.
fn told_again(cx: &mut TestAppContext, scene: &Scene, agents: &[Agent]) {
    cx.update(|cx| scene.state.update(cx, |state, _| state.agents = agents.to_vec()));
    rail::set_family(agents);
}

/// The pointer goes down (`down`) or comes up on the middle of what was drawn under `name`, with no movement and no frame before it.
fn pointer_at(window: &mut Window, cx: &mut App, name: &str, down: bool) {
    use gpui_kit::InputEvent as _;
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} was not drawn"));
    let position = gpui_kit::point(px(x), px(y));
    let event = if down {
        gpui_kit::MouseDownEvent { button: MouseButton::Left, position, modifiers: Default::default(), click_count: 1, first_mouse: false }.to_platform_input()
    } else {
        gpui_kit::MouseUpEvent { button: MouseButton::Left, position, modifiers: Default::default(), click_count: 1 }.to_platform_input()
    };
    window.dispatch_event(event, cx);
}

/// A press on the middle of what was drawn under `name`, with no pointer movement and no frame before it: what a click is that comes before the card has been drawn again.
fn press_at(window: &mut Window, cx: &mut App, name: &str) {
    pointer_at(window, cx, name, true);
    pointer_at(window, cx, name, false);
}

/// The send of the card, as the key and the arrow of its field do it.
fn send(cx: &mut TestAppContext, scene: &Scene) {
    cx.update_window(scene.handle, |_, window, cx| scene.card.update(cx, |card, cx| card.send(window, cx))).unwrap();
}

#[test]
fn an_answer_is_for_the_question_that_was_seen_and_for_the_same_answers_in_the_same_order() {
    let menu = |question: &str, options: &[&str]| Menu {
        kind: MenuKind::List,
        question: Some(question.into()),
        options: options.iter().map(|option| option.to_string()).collect(),
        cursor: None,
        more: false,
    };
    let asked = menu("Allow it?", &["Yes", "No"]);
    assert!(same_ask(&asked, Some(&asked)));
    assert!(same_ask(&asked, Some(&Menu { cursor: Some(1), ..asked.clone() })), "where the cursor stands is no part of the question");
    assert!(!same_ask(&asked, Some(&menu("Delete it?", &["Yes", "No"]))), "another question");
    assert!(!same_ask(&asked, Some(&menu("Allow it?", &["No", "Yes"]))), "the same answers in another order");
    assert!(!same_ask(&asked, Some(&menu("Allow it?", &["Yes", "No", "Always"]))), "more answers");
    assert!(!same_ask(&asked, None), "no question at all");
    // A list that ticks things is the same list whichever boxes are ticked.
    let ticking = |first: &str| menu("Which parts?", &[first, "[ ] Docs"]);
    assert!(same_ask(&ticking("[ ] Tests"), Some(&ticking("[x] Tests"))));
    // None is the same as none, and a question that has come where none stood is another.
    assert!(same_question(None, None) && !same_question(None, Some(&asked)));
    assert!(same_question(Some(&asked), Some(&asked)) && !same_question(Some(&asked), None));
}

#[test]
fn the_field_is_for_a_reply_or_for_an_own_answer_and_is_for_nothing_while_the_agent_asks_to_choose() {
    assert_eq!(field_for(&plain_card(agent(1, Look::Done))), FieldFor::Reply);
    assert_eq!(field_for(&asking(1, "Allow it?", &["Yes", "No"])), FieldFor::Choice);
    assert_eq!(field_for(&wanting_words(1, "Which name?")), FieldFor::Own);
    // A list with nothing in it asks nothing of the person: the field is for a reply, as it is where no list stands.
    assert_eq!(field_for(&asking(1, "Allow it?", &[])), FieldFor::Reply);
}

#[gpui_kit::test]
fn a_press_on_an_answer_of_a_question_that_has_since_changed_is_let_go_of(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let (first, second) = (asking(1, "Allow it?", &["Yes", "No"]), asking(1, "Delete it?", &["Yes", "No"]));
    let scene = scene(cx, &first.agent, vec![first.agent.clone()]);
    let heard = listen(cx, &scene);
    show(cx, &scene, Some(first));
    // The agent goes on to its next question, and the press comes before the card has been drawn for it: it is an answer to what was seen, which is not asked any more.
    cx.update(|cx| scene.state.update(cx, |state, _| state.card = Some(second.clone())));
    cx.update_window(scene.handle, |_, window, cx| press_at(window, cx, "rail-ask-1")).unwrap();
    assert!(answers(&heard).is_empty(), "an answer to the question before was given to this one: {:?}", heard.borrow());

    // Drawn for the question that is asked now, a press on its first answer is that answer, for that agent.
    show(cx, &scene, Some(second));
    cx.update_window(scene.handle, |_, window, cx| press_at(window, cx, "rail-ask-1")).unwrap();
    assert_eq!(answers(&heard), vec![((None, 1), 0)]);
}

#[gpui_kit::test]
fn a_press_on_an_answer_of_a_question_that_was_asked_again_in_the_same_words_is_let_go_of(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let (before, after) = two_asks();
    // The same question with the same answers, asked twice by one agent: the queue's name for the ask is all that tells the one from the other.
    let (first, second) = (asking_as(1, "Allow it?", &["Yes", "No"], &before), asking_as(1, "Allow it?", &["Yes", "No"], &after));
    assert!(same_ask(first.menu.as_ref().unwrap(), second.menu.as_ref()), "the words and the answers are the same");
    let scene = scene(cx, &first.agent, vec![first.agent.clone()]);
    let heard = listen(cx, &scene);
    show(cx, &scene, Some(first));
    // The agent asks again, in the same words, before the card has been drawn for it: the press is an answer to the question that was seen, which is not asked any more.
    cx.update(|cx| scene.state.update(cx, |state, _| state.card = Some(second.clone())));
    cx.update_window(scene.handle, |_, window, cx| press_at(window, cx, "rail-ask-1")).unwrap();
    assert!(answers(&heard).is_empty(), "an answer to the question before was given to the one asked in its words: {:?}", heard.borrow());

    // Drawn for the question that is asked now, a press on its first answer is that answer.
    show(cx, &scene, Some(second));
    cx.update_window(scene.handle, |_, window, cx| press_at(window, cx, "rail-ask-1")).unwrap();
    assert_eq!(answers(&heard), vec![((None, 1), 0)]);
}

#[gpui_kit::test]
fn a_press_that_began_on_a_question_is_no_answer_to_the_one_asked_in_its_words_before_the_pointer_came_up(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let (before, after) = two_asks();
    let (first, second) = (asking_as(1, "Allow it?", &["Yes", "No"], &before), asking_as(1, "Allow it?", &["Yes", "No"], &after));
    let scene = scene(cx, &first.agent, vec![first.agent.clone()]);
    let heard = listen(cx, &scene);
    show(cx, &scene, Some(first));
    // The pointer goes down on the first answer of the question that the person has read, the agent asks it again in the same words, the card is drawn for the new ask, and then the pointer comes
    // up on what is drawn there: the press began on the one question and does not end on the other.
    cx.update_window(scene.handle, |_, window, cx| pointer_at(window, cx, "rail-ask-1", true)).unwrap();
    show(cx, &scene, Some(second));
    cx.update_window(scene.handle, |_, window, cx| pointer_at(window, cx, "rail-ask-1", false)).unwrap();
    assert!(answers(&heard).is_empty(), "a press that began on the question before answered the next: {:?}", heard.borrow());

    // The next press is the person's, who has seen the question that is asked now.
    cx.update_window(scene.handle, |_, window, cx| press_at(window, cx, "rail-ask-1")).unwrap();
    assert_eq!(answers(&heard), vec![((None, 1), 0)]);
}

#[gpui_kit::test]
fn words_written_for_one_question_are_not_sent_as_the_answer_to_the_next(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let (first, second) = (wanting_words(1, "Which name?"), wanting_words(1, "Which colour?"));
    let scene = scene(cx, &first.agent, vec![first.agent.clone()]);
    let heard = listen(cx, &scene);
    show(cx, &scene, Some(first));
    type_in(cx, &scene, "Ada");

    // The agent asks the next question while the words are being written: the first press is let go of, the words stay, and the card shows what is asked now.
    show(cx, &scene, Some(second));
    send(cx, &scene);
    assert!(replies_sent(&heard).is_empty(), "the words were for the question before: {:?}", heard.borrow());
    assert_eq!(said(cx, &scene), "Ada", "and they are still in the field");

    // The next press is the person's, who has seen the question that is asked now.
    send(cx, &scene);
    assert_eq!(replies_sent(&heard), vec![((None, 1), "Ada".to_string())]);
    assert_eq!(said(cx, &scene), "", "the field is emptied as it sends");
}

#[gpui_kit::test]
fn words_for_the_question_that_still_stands_are_sent_by_the_first_press(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let asked = wanting_words(1, "Which name?");
    let scene = scene(cx, &asked.agent, vec![asked.agent.clone()]);
    let heard = listen(cx, &scene);
    show(cx, &scene, Some(asked.clone()));
    type_in(cx, &scene, "Ada");
    // The card is drawn again for the same question (the answer was refreshed, the cursor moved): nothing has changed that the words depend on.
    show(cx, &scene, Some(asked));
    send(cx, &scene);
    assert_eq!(replies_sent(&heard), vec![((None, 1), "Ada".to_string())]);
}

#[gpui_kit::test]
fn words_written_for_a_question_that_takes_words_only_are_not_sent_to_the_one_asked_in_its_place(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let (before, after) = two_asks();
    // Asked in the same words, with no choices on either: the card has nothing to tell the one from the other but the queue's name for the ask.
    let (first, second) = (asking_in_words(1, "Which name?", &before), asking_in_words(1, "Which name?", &after));
    let scene = scene(cx, &first.agent, vec![first.agent.clone()]);
    let heard = listen(cx, &scene);
    show(cx, &scene, Some(first));
    type_in(cx, &scene, "Ada");

    // The agent asks again, in the same words, while they are being written: the first press is let go of, and the words stay in the field.
    show(cx, &scene, Some(second));
    send(cx, &scene);
    assert!(replies_sent(&heard).is_empty(), "the words were for the question before: {:?}", heard.borrow());
    assert_eq!(said(cx, &scene), "Ada", "and they are still in the field");

    // The next press is the person's, who has seen the question that is asked now.
    send(cx, &scene);
    assert_eq!(replies_sent(&heard), vec![((None, 1), "Ada".to_string())]);
    assert_eq!(said(cx, &scene), "", "the field is emptied as it sends");
}

#[gpui_kit::test]
fn words_written_for_a_question_are_not_sent_to_the_same_ask_once_its_agent_has_said_more(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let (ask, _) = two_asks();
    // The queue has one name for the ask: the agent was answered at its keyboard and asked the very same words before any look at its computer saw it go on, so the name, the words and the
    // choices (none) are all as they were. Only how many times the agent has spoken is another.
    let (first, second) = (counted(asking_in_words(1, "Which name?", &ask), 41), counted(asking_in_words(1, "Which name?", &ask), 42));
    let scene = scene(cx, &first.agent, vec![first.agent.clone()]);
    let heard = listen(cx, &scene);
    show(cx, &scene, Some(first));
    type_in(cx, &scene, "Ada");

    // The card is drawn again for the count that its computer says now: the first press is let go of, and the words stay in the field for the person to read what is asked beside them.
    show(cx, &scene, Some(second));
    send(cx, &scene);
    assert!(replies_sent(&heard).is_empty(), "the words were for the question before: {:?}", heard.borrow());
    assert_eq!(said(cx, &scene), "Ada", "and they are still in the field");

    // The next press is the person's, who has seen what is asked now.
    send(cx, &scene);
    assert_eq!(replies_sent(&heard), vec![((None, 1), "Ada".to_string())]);
    assert_eq!(said(cx, &scene), "", "the field is emptied as it sends");
}

#[gpui_kit::test]
fn words_for_a_question_whose_agent_has_said_no_more_are_sent_by_the_first_press_even_after_the_card_went_away_and_came_back(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let (one, two) = two_asks();
    let first = |times: u64| counted(asking_in_words(1, "Which name?", &one), times);
    let other = asking_in_words(2, "Which colour?", &two);
    let scene = scene(cx, &first(41).agent, vec![first(41).agent.clone(), other.agent.clone()]);
    let heard = listen(cx, &scene);

    // Words are begun at the count 41, the card goes to another agent's and comes back with the agent at the same count: nothing that they depend on has changed.
    show(cx, &scene, Some(first(41)));
    type_in(cx, &scene, "Ada");
    show(cx, &scene, Some(other.clone()));
    show(cx, &scene, Some(first(41)));
    assert_eq!(said(cx, &scene), "Ada", "the words came back with the card");
    send(cx, &scene);
    assert_eq!(replies_sent(&heard), vec![((None, 1), "Ada".to_string())], "sent by the first press");

    // Begun again at 41 and left; the agent says more and asks the very same words while the card is elsewhere: the words that come back with it were written for the question before.
    show(cx, &scene, Some(first(41)));
    type_in(cx, &scene, "blue");
    show(cx, &scene, Some(other));
    show(cx, &scene, Some(first(42)));
    assert_eq!(said(cx, &scene), "blue", "the words came back with the card");
    send(cx, &scene);
    assert_eq!(replies_sent(&heard).len(), 1, "the first press after they came back was let go of: {:?}", heard.borrow());
    assert_eq!(said(cx, &scene), "blue", "and they are still in the field");
    send(cx, &scene);
    assert_eq!(replies_sent(&heard).last(), Some(&((None, 1), "blue".to_string())), "the next press is the person's, who has seen what is asked now");
}

#[gpui_kit::test]
fn words_for_the_same_ask_drawn_again_in_other_words_are_sent_by_the_first_press(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let (ask, _) = two_asks();
    let (asked, again) = (asking_in_words(1, "Which name?", &ask), asking_in_words(1, "Which name, please?", &ask));
    let scene = scene(cx, &asked.agent, vec![asked.agent.clone()]);
    let heard = listen(cx, &scene);
    show(cx, &scene, Some(asked));
    type_in(cx, &scene, "Ada");
    // The ask is the queue's one still: what the agent said of it was reworded, and the person has no other question to answer.
    show(cx, &scene, Some(again));
    send(cx, &scene);
    assert_eq!(replies_sent(&heard), vec![((None, 1), "Ada".to_string())]);
}

#[gpui_kit::test]
fn words_begun_where_nothing_was_asked_are_not_sent_as_the_answer_to_a_question_that_comes(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let (ask, _) = two_asks();
    let quiet = plain_card(agent(1, Look::Done));
    let scene = scene(cx, &quiet.agent, vec![quiet.agent.clone()]);
    let heard = listen(cx, &scene);
    show(cx, &scene, Some(quiet));
    type_in(cx, &scene, "use the small model");

    // The agent asks something in words before they are sent: they were not written for it, and are not its answer until the person has seen it beside them.
    show(cx, &scene, Some(asking_in_words(1, "Which name?", &ask)));
    send(cx, &scene);
    assert!(replies_sent(&heard).is_empty(), "words that were begun for nothing were sent as the answer: {:?}", heard.borrow());
    assert_eq!(said(cx, &scene), "use the small model");
    send(cx, &scene);
    assert_eq!(replies_sent(&heard), vec![((None, 1), "use the small model".to_string())]);
}

#[gpui_kit::test]
fn words_that_come_back_with_a_card_are_held_to_what_that_card_asks_and_not_to_the_card_that_left(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let (one, two) = two_asks();
    let (first, second) = (asking_in_words(1, "Which name?", &one), asking_in_words(2, "Which colour?", &two));
    let scene = scene(cx, &first.agent, vec![first.agent.clone(), second.agent.clone()]);
    let heard = listen(cx, &scene);

    // A reply is begun for the second agent and left, another for the first, and the card goes back to the second, whose words are in the field in place of the first's.
    show(cx, &scene, Some(second.clone()));
    type_in(cx, &scene, "blue");
    show(cx, &scene, Some(first));
    type_in(cx, &scene, "Ada");
    show(cx, &scene, Some(second));
    assert_eq!(said(cx, &scene), "blue");

    // They are the reply to what the card asks as they come back, which the person sees beside them: the question of the card that left is none of theirs.
    send(cx, &scene);
    assert_eq!(replies_sent(&heard), vec![((None, 2), "blue".to_string())]);
}

#[gpui_kit::test]
fn words_that_were_not_taken_come_back_to_the_field_of_their_agent_or_wait_for_its_card(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let (first, second) = (agent(1, Look::Done), agent(2, Look::Done));
    let scene = scene(cx, &first, vec![first.clone(), second.clone()]);
    let put_back = |cx: &mut TestAppContext, key: &Key, words: &str| {
        cx.update_window(scene.handle, |_, window, cx| scene.card.update(cx, |card, cx| card.put_back(key, words, window, cx))).unwrap();
    };

    // On the card of the agent they were written for: back in the field with the caret at their end, and what was written since stays after them.
    type_in(cx, &scene, "and since then");
    put_back(cx, &first.key, "my words");
    assert_eq!(held(cx, &scene), ("my words and since then".to_string(), "my words".len()));

    // Where the card has gone on to another agent they are for the first one still: they wait for its card, and the other's field has none of them.
    show(cx, &scene, Some(plain_card(second.clone())));
    assert_eq!(said(cx, &scene), "");
    put_back(cx, &first.key, "lost words");
    assert_eq!(said(cx, &scene), "", "the card of the other agent is not the place for them");
    show(cx, &scene, Some(plain_card(first)));
    assert_eq!(held(cx, &scene), ("lost words my words and since then".to_string(), "lost words".len()));
}

#[gpui_kit::test]
fn open_thread_offers_the_reply_to_the_thread_and_empties_and_sends_nothing(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let thread = Agent { how: Some("omp".into()), ..agent(1, Look::Done) };
    let scene = scene(cx, &thread, vec![thread.clone()]);
    let heard = listen(cx, &scene);
    show(cx, &scene, Some(plain_card(thread.clone())));
    type_in(cx, &scene, "half a thought");
    cx.update_window(scene.handle, |_, window, cx| click(window, cx, "rail-open")).unwrap();

    // The pane is asked for and nothing is sent: no reply, no answer.
    assert_eq!(heard.borrow().as_slice(), &[RailEvent::Reveal(thread.key.clone())]);
    // What was written is on offer to that Thread, as a draft, and is still in the field: the Thread says when it has it.
    let (_handoff, offer) = offered::take_offer(&thread.key).expect("the reply is on offer");
    assert_eq!(offer.text(), "half a thought");
    assert_eq!(said(cx, &scene), "half a thought");
}

#[gpui_kit::test]
fn open_terminal_offers_nothing_and_keeps_what_was_written_in_the_card(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let terminal = agent(1, Look::Done);
    let scene = scene(cx, &terminal, vec![terminal.clone()]);
    let heard = listen(cx, &scene);
    show(cx, &scene, Some(plain_card(terminal.clone())));
    type_in(cx, &scene, "half a thought");
    cx.update_window(scene.handle, |_, window, cx| click(window, cx, "rail-open")).unwrap();
    assert_eq!(heard.borrow().as_slice(), &[RailEvent::Reveal(terminal.key.clone())]);
    assert!(offered::take_offer(&terminal.key).is_none(), "a Terminal has no composer to take a draft");
    assert_eq!(said(cx, &scene), "half a thought");
}

#[gpui_kit::test]
fn a_card_that_failed_offers_its_thread_and_the_mark_that_it_was_seen_and_no_retry_or_stop_of_its_own(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let failed = Agent { message: Some("the model is overloaded (try later)".into()), how: Some("omp".into()), ..agent(1, Look::Error) };
    // What a failed card has is the way to its Thread, the mark that it was seen, and the field; the work is not begun again from here.
    assert_eq!(rail::tools_of(&failed), [rail::Tool::Open, rail::Tool::Seen, rail::Tool::Send]);
    assert!(!rail::details::acts_of(&failed).contains(&rail::details::Act::Stop), "nothing on a failed card stops the work");
    // MENDED to the new fact (the one-line head): the way to its Thread is the head's press and the mark that it was seen is a row of the overflow, which is open here; the ink of the
    // way on (the text's, not the accent's) was the look of a button of the foot and is not pinned any more.
    rail::toggle_details(&failed.key);
    let seen = drawn_card(cx, &plain_card(failed), &["rail-card", "rail-open", "rail-seen"]);
    assert!(seen.has("rail-open") && seen.has("rail-seen"), "{:?}", seen.0.keys().collect::<Vec<_>>());
    assert!(!seen.has("rail-retry") && !seen.has("rail-stop"), "nothing on a failed card runs the work again: {:?}", seen.0.keys().collect::<Vec<_>>());
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn words_begun_on_a_card_stay_in_its_field_while_its_group_is_opened_and_a_pane_in_it_asks(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    let (scene, mut agents) = begun_by_one(cx, &[Look::Working, Look::Working]);
    let heard = listen(cx, &scene);
    show(cx, &scene, Some(plain_card(agents[0].clone())));
    type_in(cx, &scene, "keep the old schema");
    let begun = held(cx, &scene);

    // The group is opened: the card is drawn again with a row for each pane, and the words and the caret are where they were.
    rail::toggle_expanded(&agents[0].key);
    show(cx, &scene, Some(plain_card(agents[0].clone())));
    assert_eq!(held(cx, &scene), begun, "opening the group moved what was written");

    // A pane in the group asks something that nobody asked for and the card is drawn again with it: the words are the reply of the agent whose card this is, and go to it as they were.
    agents[2].look = Look::Waiting;
    told_again(cx, &scene, &agents);
    show(cx, &scene, Some(plain_card(agents[0].clone())));
    assert_eq!(held(cx, &scene), begun, "a question in the group moved what was written");
    send(cx, &scene);
    assert_eq!(replies_sent(&heard), vec![((None, 1), "keep the old schema".to_string())], "the question of a pane in the group is not the question that these words were written beside");
}

#[gpui_kit::test]
fn a_press_that_began_on_the_row_of_one_pane_does_not_end_on_the_row_of_another_that_took_its_place(cx: &mut TestAppContext) {
    let _turn = one_at_a_time();
    fresh();
    // Six panes were begun by the agent and its open group lists five: a pane that begins to ask is listed in place of the last of those that are at work.
    let (scene, mut agents) = begun_by_one(cx, &[Look::Working; 6]);
    let heard = listen(cx, &scene);
    rail::toggle_expanded(&agents[0].key);
    show(cx, &scene, Some(plain_card(agents[0].clone())));

    // The pointer goes down on the fifth row, which is the row of pane 6, and while it is down pane 7 begins to ask: it is listed there, and the card is drawn again for it.
    cx.update_window(scene.handle, |_, window, cx| pointer_at(window, cx, "rail-kid-5", true)).unwrap();
    agents[6].look = Look::Waiting;
    told_again(cx, &scene, &agents);
    show(cx, &scene, Some(plain_card(agents[0].clone())));
    cx.update_window(scene.handle, |_, window, cx| pointer_at(window, cx, "rail-kid-5", false)).unwrap();
    assert!(picks(&heard).is_empty(), "a press that began on the row of one pane opened the card of another: {:?}", heard.borrow());

    // A press on what is drawn there now is on the pane that asks.
    cx.update_window(scene.handle, |_, window, cx| press_at(window, cx, "rail-kid-5")).unwrap();
    assert_eq!(picks(&heard), vec![agents[6].key.clone()]);
}
