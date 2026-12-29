//! The Board's step from question to question (`N` and `P`) and the keys that come after it, when what the keys stand on changes under them, in windows of GPUI's test platform: a question that
//! another window answers while the keys are on it, a card that was answered by its own button, a permission that the agent asks after a question of the same card, a session that closes, and a
//! view that hides questions, or every card, while a project is gone. A step moves the keys and answers nothing, and a permission is let only by its own Tab and Return in its Thread. The agents
//! are Threads over a program that a test tells what to say, with no session behind them; none of them is a real one. Each test has panes of its own, since what a Thread has written is kept by the
//! whole test process under its pane.

use super::*;
use crate::chat::{AskKind, Detail, Input};
use crate::workspace::popover_kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{KeyBinding, NoAction};

const SIZE: (f32, f32) = (1440.0, 900.0);

/// The agent of the Thread in `pane` tells `events`, as it does between two key presses on the Board.
fn tells(cx: &mut TestAppContext, (_, _, workspace): &Opened, pane: PaneId, events: Vec<Event>) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&events, cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
}

/// The agent took the answer to ask `number`, which was given somewhere else.
fn answered(number: u64) -> Event {
    Event::Answered { id: number, label: Some("Allow once".to_string()), ok: true }
}

/// The agent asks which of two ways to go, as ask `number`: a question with rows, and no permission.
fn asks_which(number: u64) -> Event {
    Event::Ask {
        id: number,
        what: AskKind::Question,
        title: "Which parser?".into(),
        details: Vec::new(),
        offers: vec!["Hand-written".into(), "nom".into()],
        shape: crate::chat::Shape::default(),
    }
}

/// The agent asks leave to run `command`, as ask `number`, with the three buttons of a permission.
fn asks_leave(number: u64, command: &str) -> Vec<Event> {
    vec![
        Event::ToolBegan { id: format!("call-{number}"), title: command.into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::Ask {
            id: number,
            what: AskKind::Permission,
            title: command.into(),
            details: vec![Detail::Output(format!("$ {command}"))],
            offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
            shape: crate::chat::Shape::default(),
        },
    ]
}

/// A key, as the window hears it: the Board's while the Board has the keyboard, and then the keyboard's place in the Thread of the tab that came to the front. The frame after it is drawn.
fn key(cx: &mut TestAppContext, (_, handle, _): &Opened, key: &str) {
    cx.update_window(*handle, |_, window, cx| {
        window.press(key, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The tab in front, and whether the Board is open.
fn front(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> (usize, bool) {
    workspace.read_with(cx, |ws, _| (ws.active, ws.overview.is_some()))
}

/// What the Threads have told their agents as answers: the conversation of the Thread that told it, the number of the ask and the offer that was picked.
fn answers() -> Vec<(Option<String>, u64, Option<usize>)> {
    ChatView::said_by_threads()
        .into_iter()
        .filter_map(|(thread, said)| match said {
            Input::Answer { ask, choice } => Some((thread, ask, choice)),
            _ => None,
        })
        .collect()
}

/// The conversation of the Thread in `pane`, as the program of a test says it (`answer_tests::told`).
fn session_of(pane: PaneId) -> Option<String> {
    Some(format!("answer-test-{pane}"))
}

/// What the app binds after the library's keys (`app.rs`): a Thread with a permission waiting keeps Tab for itself.
fn the_app_keeps_tab_for_the_card(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys([KeyBinding::new("tab", NoAction, Some("Permit")), KeyBinding::new("shift-tab", NoAction, Some("Permit"))]));
}

/// Where the keyboard is in the Thread of `pane`, after a frame: on its card, the card's keys in use, in its field.
fn keyboard_in(cx: &mut TestAppContext, (_, handle, workspace): &Opened, pane: PaneId) -> (bool, bool, bool) {
    cx.update_window(*handle, |_, window, cx| {
        window.render_frame(cx);
        let chat = workspace.read(cx).panes[&pane].chat.clone().expect("the pane shows a Thread");
        chat.read(cx).keyboard_place(window)
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn a_question_under_the_keys_that_another_window_answers_is_no_stop_and_the_one_left_is_reached_by_both_keys(cx: &mut TestAppContext) {
    // Two questions wait at once, and one agent works. The keys go to the second with N, and then the second is answered where the Board is not looking.
    let opened = board(cx, 2410, SIZE, 2, 1);
    let (_, asking) = walk(cx, &opened);
    assert_eq!(asking.len(), 2, "two questions wait");
    put_cursor(cx, &opened, asking[0]);
    ChatView::forget_told();
    press(cx, &opened, "n");
    assert_eq!(cursor(cx, &opened), asking[1], "the keys are on the second question");
    let second = pane_of(cx, &opened, asking[1]);
    answered_elsewhere(cx, &opened, second);
    boxes(cx, &opened);
    let (_, left) = walk(cx, &opened);
    assert_eq!(left, [asking[0]], "one question is left, and it is not the card that the keys are on");

    // Neither key steps on to the card that was answered: both come to the one question that is left.
    press(cx, &opened, "n");
    assert_eq!(cursor(cx, &opened), asking[0], "N from the answered card goes to the question that is left");
    put_cursor(cx, &opened, asking[1]);
    press(cx, &opened, "p");
    assert_eq!(cursor(cx, &opened), asking[0], "P from the answered card goes to it too");

    // The only question that is left has no other beyond it, either way: the card says so, and the keys stay.
    let asked = said_by_the_card(cx, &opened, asking[0]);
    press(cx, &opened, "n");
    press(cx, &opened, "p");
    assert_eq!(cursor(cx, &opened), asking[0], "the keys stay on the question that is left");
    assert_ne!(said_by_the_card(cx, &opened, asking[0]), asked, "and its card says that there are no more");
    assert!(ChatView::said_so().is_empty(), "no step told an agent anything");
    assert!(board_is_open(cx, &opened), "the Board is open where it was");
}

#[gpui_kit::test]
fn every_step_from_a_card_that_was_answered_elsewhere_comes_to_a_question_that_is_left_and_never_to_the_card_answered(cx: &mut TestAppContext) {
    // Three questions, the middle one answered elsewhere while the keys are on it; the way it was reached does not matter.
    let opened = questions(cx, 2415, SIZE);
    let (_, asking) = walk(cx, &opened);
    assert_eq!(asking.len(), 3, "three questions wait");
    put_cursor(cx, &opened, asking[1]);
    let second = pane_of(cx, &opened, asking[1]);
    answered_elsewhere(cx, &opened, second);
    boxes(cx, &opened);
    let (_, left) = walk(cx, &opened);
    assert_eq!(left, [asking[0], asking[2]], "two questions are left");
    ChatView::forget_told();
    for step in ["n", "p"] {
        put_cursor(cx, &opened, asking[1]);
        press(cx, &opened, step);
        let at = cursor(cx, &opened);
        assert!(left.contains(&at), "{step} comes to a question that is left, and not to the card that was answered: card {at}");
    }
    // A step from a question that is left goes on to the other one, and does not come back to the one that was answered.
    put_cursor(cx, &opened, asking[0]);
    press(cx, &opened, "n");
    assert_eq!(cursor(cx, &opened), asking[2], "from the first question that is left the next is the second");
    press(cx, &opened, "p");
    assert_eq!(cursor(cx, &opened), asking[0], "and P comes back past the card that was answered");
    assert!(ChatView::said_so().is_empty(), "no step told an agent anything");
}

#[gpui_kit::test]
fn the_keys_go_on_to_the_next_question_when_a_card_of_the_board_answers_the_one_they_are_on(cx: &mut TestAppContext) {
    let opened = board(cx, 2420, SIZE, 3, 0);
    let (_, asking) = walk(cx, &opened);
    put_cursor(cx, &opened, asking[0]);
    ChatView::forget_told();
    popover_kit::click(cx, opened.1, "board-answer-", &format!("board-answer-{}", asking[0]));
    assert!(ChatView::said_so().is_empty(), "opening the choices sends nothing");
    // The first card's own button lets its command, once: the Board stays up with the keys where they were, and the card still asks until its agent has taken the answer.
    popover_kit::click(cx, opened.1, "board-choose-", &format!("board-choose-{}-0", asking[0]));
    boxes(cx, &opened);
    let thread = pane_of(cx, &opened, asking[0]);
    assert_eq!(answers(), [(session_of(thread), 1, Some(0))], "the button told the agent of that card, and no other, what its own Allow once tells it");
    assert!(board_is_open(cx, &opened) && cursor(cx, &opened) == asking[0], "the Board stays, with the keys on the card that was answered");
    press(cx, &opened, "n");
    assert_eq!(cursor(cx, &opened), asking[1], "N goes on to the next question");
    // Its agent takes the answer; the keys come back to that card, which asks no more, and the step still reaches the next question that is not answered.
    answered_elsewhere(cx, &opened, thread);
    boxes(cx, &opened);
    put_cursor(cx, &opened, asking[0]);
    press(cx, &opened, "n");
    assert_eq!(cursor(cx, &opened), asking[1], "from the card that was answered N goes to a question that is not");
    assert_eq!(answers().len(), 1, "and nothing more was told to any agent");
}

#[gpui_kit::test]
fn a_step_to_a_permission_lets_nothing_and_only_its_own_tab_and_return_in_its_thread_does(cx: &mut TestAppContext) {
    the_app_keeps_tab_for_the_card(cx);
    let opened = board(cx, 2430, SIZE, 2, 1);
    let (order, asking) = walk(cx, &opened);
    let working = order.iter().copied().find(|ix| !asking.contains(ix)).expect("a card that works");
    put_cursor(cx, &opened, working);
    ChatView::forget_told();
    key(cx, &opened, "n");
    assert_eq!(cursor(cx, &opened), asking[0], "the first step comes to the first permission");
    assert!(answers().is_empty(), "the step let nothing");

    // Return on the Board takes the card: its Thread comes to the front, as it does for any card, and nothing is let by it.
    key(cx, &opened, "enter");
    assert_eq!(front(cx, &opened), (asking[0], false), "the Thread is in front and the Board is over");
    assert!(answers().is_empty(), "taking the card let nothing");
    let thread = pane_of(cx, &opened, asking[0]);
    assert_eq!(keyboard_in(cx, &opened, thread), (false, false, true), "the keyboard is in the field of the Thread, not on the card");

    // A Return of the field is the field's: the command is not let by it, whoever pressed the one before it.
    key(cx, &opened, "enter");
    assert!(answers().is_empty(), "a Return in the field answers nothing");

    // This Thread was told its permission in the batch that made it, and nothing after: Tab is still its own key for the card, and brings the keyboard there with its keys in use. The Tab
    // lets nothing; the Return after it is the person's own for the command that the card asks, and lets it once.
    key(cx, &opened, "tab");
    assert_eq!(keyboard_in(cx, &opened, thread), (true, true, false), "Tab put the keyboard on the card, its keys in use");
    assert!(answers().is_empty(), "Tab let nothing");
    key(cx, &opened, "enter");
    assert_eq!(answers(), [(session_of(thread), 1, Some(0))], "the command was let once, by the Return that came after the Tab");
}

#[gpui_kit::test]
fn a_return_meant_for_the_permission_a_card_handed_the_keyboard_to_does_not_let_the_one_that_came_in_its_place(cx: &mut TestAppContext) {
    the_app_keeps_tab_for_the_card(cx);
    let opened = board(cx, 2460, SIZE, 2, 1);
    let (_, asking) = walk(cx, &opened);
    let card = asking[0];
    let thread = pane_of(cx, &opened, card);
    put_cursor(cx, &opened, card);
    ChatView::forget_told();
    // `Answer` on the card brings its Thread up with the keyboard on the card, where a Return lets the command that it asks: the person pressed for that command.
    in_window(cx, &opened, |ws, window, cx| {
        ws.board_do(Act::Answer, card, window, cx);
    });
    assert_eq!(front(cx, &opened), (card, false), "the Thread of the card is in front");
    assert_eq!(keyboard_in(cx, &opened, thread), (true, true, false), "the keyboard is on the card, its keys in use");
    // Before the Return, the agent has that question answered somewhere else and asks leave to run another command: a card of a new ask starts from nothing.
    tells(cx, &opened, thread, [vec![answered(1)], asks_leave(2, "rm -rf target")].concat());
    assert!(!keyboard_in(cx, &opened, thread).1, "the keys of the card are not in use for a command that nobody has read");
    key(cx, &opened, "enter");
    assert!(answers().is_empty(), "the Return that was meant for the command before it lets nothing");
    // The person's own Tab and Return, after reading it, let the command that is asked now.
    key(cx, &opened, "tab");
    key(cx, &opened, "enter");
    assert_eq!(answers(), [(session_of(thread), 2, Some(0))], "the command that is asked now is let once, by the second Return");
}

#[gpui_kit::test]
fn a_permission_asked_after_a_question_of_the_same_card_keeps_the_keys_on_it_and_is_let_only_by_its_own_confirmation(cx: &mut TestAppContext) {
    the_app_keeps_tab_for_the_card(cx);
    let opened = board(cx, 2440, SIZE, 2, 1);
    let (order, asking) = walk(cx, &opened);
    let (card, other) = (asking[0], asking[1]);
    let thread = pane_of(cx, &opened, card);
    // The Thread of `card` asks a question of its own, with rows, after the permission that it asked was answered somewhere else.
    tells(cx, &opened, thread, vec![answered(1), asks_which(2)]);
    boxes(cx, &opened);
    let sorted = |mut cards: Vec<usize>| {
        cards.sort_unstable();
        cards
    };
    let (_, still) = walk(cx, &opened);
    assert_eq!(sorted(still), sorted(asking.clone()), "both cards ask: one a question and one a permission");
    // The keys come to the card of the question with N, from a card that works.
    let working = order.iter().copied().find(|ix| !asking.contains(ix)).expect("a card that works");
    put_cursor(cx, &opened, working);
    ChatView::forget_told();
    for _ in 0..2 {
        if cursor(cx, &opened) != card {
            key(cx, &opened, "n");
        }
    }
    assert_eq!(cursor(cx, &opened), card, "the keys are on the card of the question");

    // The agent has the question answered and asks leave to run a command in its place: the same card under the same keys, with another ask.
    tells(cx, &opened, thread, [vec![Event::Answered { id: 2, label: Some("nom".to_string()), ok: true }], asks_leave(3, "rm -rf target")].concat());
    boxes(cx, &opened);
    assert_eq!(cursor(cx, &opened), card, "the keys stay on the same card: it is the target, whatever it asks");
    let (_, now) = walk(cx, &opened);
    assert_eq!(sorted(now.clone()), sorted(asking), "the card asks still, and no other card took its place among the questions");
    // Whichever way the lane puts the other question, one key goes to it and the other comes back to the card of the permission.
    let at = |ix: usize| now.iter().position(|&card| card == ix);
    let (to_other, back) = if at(card) < at(other) { ("n", "p") } else { ("p", "n") };
    key(cx, &opened, to_other);
    assert_eq!(cursor(cx, &opened), other, "a step goes to the other question");
    key(cx, &opened, back);
    assert_eq!(cursor(cx, &opened), card, "and the step back comes to the card that asks the permission now");
    assert!(answers().is_empty(), "no step told an agent anything");

    // Return on the Board opens that card's Thread. A Return there, and a Tab, let nothing; the Return after the Tab lets the command that is asked now, and never the question before it.
    key(cx, &opened, "enter");
    assert_eq!(front(cx, &opened), (card, false), "the Thread of the card is in front");
    key(cx, &opened, "enter");
    assert!(answers().is_empty(), "a Return in the field let nothing");
    key(cx, &opened, "tab");
    assert!(answers().is_empty(), "Tab let nothing");
    key(cx, &opened, "enter");
    assert_eq!(answers(), [(session_of(thread), 3, Some(0))], "the permission that is asked now was let once, and the question that was asked before it was told nothing");
}

#[gpui_kit::test]
fn a_view_that_hides_questions_and_a_project_that_is_gone_leave_the_steps_to_the_questions_the_board_shows(cx: &mut TestAppContext) {
    // Three questions, in the app, the docs and the site; two agents work, in the app and the docs.
    let opened = questions(cx, 2450, SIZE);
    let (_, asking) = walk(cx, &opened);
    let docs = asking.iter().copied().find(|&ix| project_of(cx, &opened, ix) == "/w/docs").expect("a question of the docs");
    ChatView::forget_told();

    // The docs are chosen, and the keys are on a card that the choice hides: a step comes to the one question that is shown, and no other.
    choose(cx, &opened, Facet::Project, "/w/docs");
    let hidden = asking.iter().copied().find(|&ix| ix != docs).expect("a question that is hidden");
    put_cursor(cx, &opened, hidden);
    press(cx, &opened, "n");
    assert_eq!(cursor(cx, &opened), docs, "N comes to the question that the view shows");
    put_cursor(cx, &opened, hidden);
    press(cx, &opened, "p");
    assert_eq!(cursor(cx, &opened), docs, "and P does too");
    press(cx, &opened, "p");
    assert_eq!(cursor(cx, &opened), docs, "no step goes to a question that the view hides");

    // The folder of the docs is gone, and its Threads are in another one now: the choice is of what is not on the Board, hides nothing, and every question is a stop again.
    keep_with(cx, &opened, &["/w/app", "/w/other", "/w/site", "/w/app", "/w/other"]);
    boxes(cx, &opened);
    let (shown, seen) = under(cx, &opened, None);
    assert!(shown.len() == 5 && seen.hidden == Hidden::default(), "a choice of a project that is gone hides no card: {seen:?}");
    let (_, all) = walk(cx, &opened);
    assert_eq!(all.len(), 3, "the three questions are on the Board");
    put_cursor(cx, &opened, all[0]);
    let mut visited = Vec::new();
    for _ in 0..2 {
        press(cx, &opened, "n");
        visited.push(cursor(cx, &opened));
    }
    assert_eq!(visited, [all[1], all[2]], "N goes through the questions that were hidden, from the one that the keys are on");
    assert!(ChatView::said_so().is_empty(), "no step told an agent anything");
}

#[gpui_kit::test]
fn a_session_that_closes_under_the_keys_asks_no_more_and_the_steps_and_a_return_tell_it_nothing(cx: &mut TestAppContext) {
    let opened = board(cx, 2470, SIZE, 2, 0);
    let (_, asking) = walk(cx, &opened);
    assert_eq!(asking.len(), 2, "two questions wait");
    put_cursor(cx, &opened, asking[0]);
    ChatView::forget_told();
    // The program of the first card's agent ends: nobody is left to hear its question, and no card asks it.
    let closing = pane_of(cx, &opened, asking[0]);
    tells(cx, &opened, closing, vec![Event::Over]);
    boxes(cx, &opened);
    let (_, left) = walk(cx, &opened);
    assert_eq!(left, [asking[1]], "the card of the session that closed asks no more");
    press(cx, &opened, "n");
    assert_eq!(cursor(cx, &opened), asking[1], "N comes to the question that is left");
    put_cursor(cx, &opened, asking[0]);
    press(cx, &opened, "p");
    assert_eq!(cursor(cx, &opened), asking[1], "and P does too");
    // Return on the card of the session that closed takes it, as it takes any card, and tells it nothing.
    put_cursor(cx, &opened, asking[0]);
    key(cx, &opened, "enter");
    assert_eq!(front(cx, &opened), (asking[0], false), "the Thread of that card is in front");
    assert!(ChatView::said_so().is_empty(), "nothing was told to any agent");
}

#[gpui_kit::test]
fn n_and_p_on_a_board_that_the_view_has_emptied_move_nothing_and_the_board_says_what_the_view_hides(cx: &mut TestAppContext) {
    // One card asks and two work; the choice of what is done takes all three off, the question among them.
    let opened = board(cx, 2480, SIZE, 1, 2);
    let (_, asking) = walk(cx, &opened);
    let card = asking[0];
    let before = said_by_the_card(cx, &opened, card);
    ChatView::forget_told();
    choose(cx, &opened, Facet::Lane, "done");
    let (shown, seen) = under(cx, &opened, None);
    assert!(shown.is_empty() && seen.all_hidden(), "the choice has taken every card off");
    assert_eq!(seen.hidden.asking, 1, "and the question is one of them");
    assert!(board_has_the_keyboard(cx, &opened), "the keys are the Board's, so a step is heard");
    let on = cursor(cx, &opened);
    for step in ["n", "p", "n"] {
        press(cx, &opened, step);
        assert_eq!(cursor(cx, &opened), on, "{step}: no card is shown to take the keys");
    }
    assert!(board_is_open(cx, &opened), "the Board is open where it was");
    assert!(ChatView::said_so().is_empty(), "no step told an agent anything");

    // The Board is not left saying nothing: each lane tells what the view took off it from what had nothing, and the header counts what is hidden and how much of it asks.
    boxes(cx, &opened);
    let said = described(cx, &opened);
    let lanes: Vec<String> = (0..trays::LANES).map(|slot| folded_line_of(trays::lane_column(slot), seen.hidden.by_lane[slot])).collect();
    assert!(said.contains(&format!("overview empty: {}", lanes.join(" | "))), "the lanes say what the view emptied: {said}");
    assert!(said.contains(&format!("hidden {} (asking {}) of {}", seen.hidden.cards, seen.hidden.asking, seen.cards)), "the header counts what is hidden: {said}");

    // The steps left no note on a card that was hidden: when the cards come back, the one that asks says what it said before.
    in_window(cx, &opened, |ws, _, cx| ws.view_clear(cx));
    boxes(cx, &opened);
    assert_eq!(said_by_the_card(cx, &opened, card), before, "no note of a step waits on the card that asks");
}
