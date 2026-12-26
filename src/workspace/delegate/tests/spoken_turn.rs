//! Work that an agent asks for by its tool after the call it was asked for in has ended (`Workspace::hand_asked`, `ChatLog::spoken_turn`): the turn of the Thread that the tool comes from decides, and a rule that a
//! person made begins what was asked for in writing and never what was asked for in speech, whether the call is on at that moment or not. The call is a stand-in: the door is told by hand whether one is on, as
//! `Shell::hand_asked` tells it, and the words reach the Thread by the road that a conversation hands words to a Thread by (`say_by_voice_as`). No audio, no agent and no account is made.

use super::*;
use crate::session::Attempt;
use crate::voice::turns::{Delivery, Refusal};

fn request(title: &str) -> crate::assistant_hand::Request {
    crate::assistant_hand::Request {
        title: title.to_string(),
        statement: "Say which inputs it cannot read.".to_string(),
        passages: vec![crate::assistant_hand::Passage { source: "the log".to_string(), text: "unexpected token".to_string() }],
        files: vec!["src/parser.rs".to_string()],
        access: "read".to_string(),
        folder: None,
        press: None,
    }
}

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn queued(text: &str) -> Event {
    Event::User { text: text.into(), queued: true, files: Vec::new() }
}

fn working() -> Event {
    Event::Working { doing: Some("reading".into()), secs: 2 }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 3 }
}

/// A window where a person said yes to a request once and asked for it to be kept: a rule stands for requests of the same kind, and the first task is begun.
fn with_a_rule(cx: &mut TestAppContext, tag: &str) -> World {
    let world = world(cx, tag);
    begin_by_press(cx, &world, "Check the parser");
    let keep = cx.update(|cx| world.ws.read(cx).delegation_of(MINE, cx)).keep.clone().expect("the question of a rule stands apart");
    press(cx, &world, DelegateAct::Keep { grant: keep.grant.clone() });
    assert_eq!(world.stores.grants.read().rules().len(), 1, "one rule now");
    assert_eq!(world.wires.begun().len(), 1, "the first task was begun by a press");
    world
}

/// The agent of Mira's Thread asks, by its tool, for `title` to be handed over. `call_on` is what the window's call says of itself at that moment.
fn hand(cx: &mut TestAppContext, world: &World, title: &str, call_on: bool) -> Said {
    let key = crate::testkit::assistants::leave_offer(&request(title)).expect("the request is left");
    let said = with(cx, world.handle, &world.ws, |ws, window, cx| ws.hand_asked(MINE, &key, call_on, window, cx));
    // What a rule begins is begun in the background: it is let finish before anything is counted of what was begun.
    settle(cx, world.handle);
    said
}

/// The person speaks to the Thread of `pane`: the words go by the road that a conversation hands words to a Thread by.
fn say_into_a_call(cx: &mut TestAppContext, world: &World, pane: PaneId, words: &str, delivery: Delivery) -> Result<Attempt, Refusal> {
    let chat = chat_of(cx, world, pane);
    cx.update(|cx| chat.update(cx, |view, cx| view.say_by_voice_as(words, false, delivery, cx)))
}

/// What the agent of a Thread tells, as one batch that ends with the notice that the window of the Thread follows (the pane's pump does as much).
fn tells(cx: &mut TestAppContext, world: &World, pane: PaneId, events: &[Event]) {
    let terminal = cx.update(|cx| world.ws.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(events, cx);
            cx.notify();
        })
    });
    settle(cx, world.handle);
}

fn asked_by_voice(cx: &mut TestAppContext, world: &World, pane: PaneId) -> bool {
    cx.update(|cx| world.ws.read(cx).asked_by_voice(pane, cx))
}

/// The agent of Mira's Thread goes on in the session that the pane has, as it was told when the window was made.
fn hello_of_mira(world: &World) -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: world.root.to_string_lossy().into_owned(), ready: true, session: Some(world.session()) }
}

#[gpui_kit::test]
fn a_request_that_the_agent_makes_after_the_call_has_ended_is_still_the_spoken_ones_and_waits_for_a_press(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let world = with_a_rule(cx, "spoken-end");
    say_into_a_call(cx, &world, MINE, "Ask Codex to check the lexer", Delivery::Turn).expect("the words went");
    tells(cx, &world, MINE, &[user("Ask Codex to check the lexer"), Event::Started]);
    assert!(asked_by_voice(cx, &world, MINE), "the Thread shows the words that were said into a call, and keeps what they were said by");

    // The call is over (the door is told that none is on), and the agent's tool comes: the rule that a person made does not begin it.
    let said = hand(cx, &world, "Check the lexer", false);
    let Said::Offered(op) = said else { panic!("a card waits for a press: {said:?}") };
    settle(cx, world.handle);
    assert_eq!(world.wires.begun().len(), 1, "nothing was begun for the spoken request: the one that a press began is all there is");
    assert!(task_of(&world, &op).child.is_none(), "the task is written down as asked, and no Thread was begun for it");
    assert!(card(cx, &world).expect("its card stands").spoken, "and the card says that only its press hands it over");

    // A tool that comes a little later, when the turn is over, is of the same turn.
    tells(cx, &world, MINE, &[working(), done()]);
    let late = hand(cx, &world, "Check the tokens", false);
    assert!(matches!(late, Said::Offered(_)), "a tool that comes after the turn is over is the spoken turn's still: {late:?}");
    assert_eq!(world.wires.begun().len(), 1, "and nothing was begun");
}

#[gpui_kit::test]
fn a_fresh_typed_turn_is_begun_by_the_rule_as_ever_and_a_call_that_is_on_still_makes_a_request_spoken(cx: &mut TestAppContext) {
    let world = with_a_rule(cx, "spoken-typed");
    assert!(!asked_by_voice(cx, &world, MINE), "nothing was said into a call");
    tells(cx, &world, MINE, &[user("Ask Codex to check the lexer"), Event::Started]);
    let typed = hand(cx, &world, "Check the lexer", false);
    assert!(matches!(typed, Said::Begun(_)), "a rule that a person made covers what was written: {typed:?}");
    assert_eq!(world.wires.begun().len(), 2, "begun, once");
    assert!(card(cx, &world).is_none(), "no card stands for work that a rule covers");

    // The call that is on at the moment of the tool is the other witness, and it stands as it did: what the Thread shows of its turn is not asked.
    let on = hand(cx, &world, "Check the tokens", true);
    assert!(matches!(on, Said::Offered(_)), "{on:?}");
    assert_eq!(world.wires.begun().len(), 2, "nothing was begun for it");
    assert!(card(cx, &world).expect("its card stands").spoken);
}

#[gpui_kit::test]
fn what_was_said_into_a_call_in_one_thread_is_not_the_spoken_turn_of_another_thread_or_of_the_same_thread_after_a_switch(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let world = with_a_rule(cx, "spoken-twins");
    // A twin: another Thread of the same agent in the same folder, with words said into a call that Mira's Thread has no part in.
    say_into_a_call(cx, &world, OTHER, "Ask Codex to check the lexer", Delivery::Turn).expect("the words went");
    tells(cx, &world, OTHER, &[user("Ask Codex to check the lexer"), Event::Started]);
    assert!(asked_by_voice(cx, &world, OTHER), "the twin was asked in speech");
    assert!(!asked_by_voice(cx, &world, MINE), "and Mira's Thread was not");
    tells(cx, &world, MINE, &[user("a typed question"), Event::Started]);
    let typed = hand(cx, &world, "Check the lexer", false);
    assert!(matches!(typed, Said::Begun(_)), "the rule begins what Mira's Thread was asked in writing, whatever its twin was asked: {typed:?}");

    // Mira's Thread is asked in speech, and then the agent is switched: the Thread of the other agent is nothing that was said into a call here.
    tells(cx, &world, MINE, &[done()]);
    say_into_a_call(cx, &world, MINE, "Ask Codex to check the tokens", Delivery::Turn).expect("the words went");
    tells(cx, &world, MINE, &[user("Ask Codex to check the tokens"), Event::Started]);
    assert!(asked_by_voice(cx, &world, MINE));
    assert!(asked_by_voice(cx, &world, OTHER), "the twin is as it was");
    let other = Event::Hello { who: "Codex".into(), cwd: world.root.to_string_lossy().into_owned(), ready: true, session: Some("switched-thread".into()) };
    tells(cx, &world, MINE, &[Event::Reset, other, user("a first message of the other agent's Thread"), Event::Started]);
    assert!(!asked_by_voice(cx, &world, MINE), "the Thread of the other agent has no words that were said into a call");
    assert!(asked_by_voice(cx, &world, OTHER), "and the twin is still as it was");
}

#[gpui_kit::test]
fn words_kept_for_a_place_behind_a_typed_turn_are_the_spoken_turn_only_from_the_moment_the_agent_takes_them_up(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let world = with_a_rule(cx, "spoken-queued");
    tells(cx, &world, MINE, &[user("a typed question"), Event::Started, working()]);
    say_into_a_call(cx, &world, MINE, "Also ask Codex to check the lexer", Delivery::Queue).expect("the words went behind the turn");
    tells(cx, &world, MINE, &[queued("Also ask Codex to check the lexer")]);
    assert!(!asked_by_voice(cx, &world, MINE), "the turn at work is the typed one's: the words wait");
    let typed = hand(cx, &world, "Check the tokens", false);
    assert!(matches!(typed, Said::Begun(_)), "what the turn that was asked in writing asks is begun by the rule, whatever waits behind it: {typed:?}");
    assert_eq!(world.wires.begun().len(), 2);

    tells(cx, &world, MINE, &[done(), Event::Started]);
    assert!(asked_by_voice(cx, &world, MINE), "the agent took the words up: its turn is the spoken one");
    let spoken = hand(cx, &world, "Check the lexer", false);
    assert!(matches!(spoken, Said::Offered(_)), "and what it asks waits for a press: {spoken:?}");
    assert_eq!(world.wires.begun().len(), 2, "nothing was begun for it");
}

#[gpui_kit::test]
fn words_that_the_line_refused_or_that_were_taken_back_leave_nothing_spoken_behind(cx: &mut TestAppContext) {
    let world = with_a_rule(cx, "spoken-refused");
    // The line is down: the words are refused and nothing of them is in the Thread, so the turn that a typed message begins is typed.
    assert!(say_into_a_call(cx, &world, MINE, "Ask Codex to check the lexer", Delivery::Turn).is_err(), "the line refuses the words");
    tells(cx, &world, MINE, &[user("a typed question"), Event::Started]);
    assert!(!asked_by_voice(cx, &world, MINE));
    let first = hand(cx, &world, "Check the lexer", false);
    assert!(matches!(first, Said::Begun(_)), "{first:?}");

    // The words go behind a turn and are taken back before it ends: the typed message that stands where they stood is its own.
    let _link = crate::terminal::pretend_link_up();
    tells(cx, &world, MINE, &[working()]);
    say_into_a_call(cx, &world, MINE, "Also ask Codex to check the tokens", Delivery::Queue).expect("the words went behind the turn");
    tells(cx, &world, MINE, &[queued("Also ask Codex to check the tokens")]);
    tells(cx, &world, MINE, &[Event::Unqueued { at: 0 }, done()]);
    tells(cx, &world, MINE, &[user("typed in its place"), Event::Started]);
    assert!(!asked_by_voice(cx, &world, MINE), "a name is of a row, and the row of the words that were taken back is gone");
    let second = hand(cx, &world, "Check the tokens", false);
    assert!(matches!(second, Said::Begun(_)), "{second:?}");
    assert_eq!(world.wires.begun().len(), 3, "both were begun by the rule, as typed requests are");
}

#[gpui_kit::test]
fn a_turn_that_the_person_stopped_is_still_the_spoken_ones_for_a_tool_that_comes_after_it(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let world = with_a_rule(cx, "spoken-stopped");
    say_into_a_call(cx, &world, MINE, "Ask Codex to check the lexer", Delivery::Turn).expect("the words went");
    tells(cx, &world, MINE, &[user("Ask Codex to check the lexer"), Event::Started, working()]);
    tells(cx, &world, MINE, &[Event::Done { how: How::Stopped, words: "stopped".into(), secs: 2 }]);
    let late = hand(cx, &world, "Check the lexer", false);
    assert!(matches!(late, Said::Offered(_)), "a tool that the agent asks for after the turn was stopped is of that turn: {late:?}");
    assert_eq!(world.wires.begun().len(), 1);
    // What the person types after it is a turn of its own.
    tells(cx, &world, MINE, &[user("a typed question"), Event::Started]);
    let typed = hand(cx, &world, "Check the tokens", false);
    assert!(matches!(typed, Said::Begun(_)), "{typed:?}");
}

#[gpui_kit::test]
fn a_session_that_is_told_again_neither_invents_a_spoken_turn_nor_loses_the_one_that_goes_on(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let world = with_a_rule(cx, "spoken-replay");
    // A history that the agent tells from its beginning holds nothing that was said into a call here.
    let history = [Event::Reset, hello_of_mira(&world), user("Ask Codex to check the lexer"), Event::Said { text: "on it".into(), fresh: true }, done(), Event::Resumed { loaded: true, told: 3 }];
    tells(cx, &world, MINE, &history);
    assert!(!asked_by_voice(cx, &world, MINE));
    let typed = hand(cx, &world, "Check the lexer", false);
    assert!(matches!(typed, Said::Begun(_)), "the rule begins what no call asked for: {typed:?}");

    // Words are said into a call, and the session is told again while the turn that they began goes on.
    say_into_a_call(cx, &world, MINE, "Ask Codex to check the tokens", Delivery::Turn).expect("the words went");
    tells(cx, &world, MINE, &[user("Ask Codex to check the tokens"), Event::Started]);
    assert!(asked_by_voice(cx, &world, MINE));
    let again = [
        Event::Reset,
        hello_of_mira(&world),
        user("Ask Codex to check the lexer"),
        Event::Said { text: "on it".into(), fresh: true },
        user("Ask Codex to check the tokens"),
        Event::Said { text: "reading".into(), fresh: true },
        Event::Resumed { loaded: true, told: 5 },
    ];
    tells(cx, &world, MINE, &again);
    assert!(asked_by_voice(cx, &world, MINE), "the same messages are told in the same order: the turn that goes on is the spoken one still");
    let spoken = hand(cx, &world, "Check the tokens", false);
    assert!(matches!(spoken, Said::Offered(_)), "{spoken:?}");
    assert_eq!(world.wires.begun().len(), 2, "nothing was begun for the spoken one");
}
