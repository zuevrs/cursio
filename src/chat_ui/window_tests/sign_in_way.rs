//! Where a sign-in goes when the page that the agent opens ends in a code (the owner's words of 2026-11-21: «если бы я через туи был - норм. но в треде то где я вставлю»): the card of
//! a sign-in says under `Sign in` that the agent's own screen opens, where the code from the browser is pasted and where the person is back (`sign_in_way`); while another agent signs itself
//! in, the pill over the field says so and offers the terminal of the pane for a page that asks for a code; and while the line runs at the terminal the pane is the sign-in's and the Thread
//! sends nothing into it. No agent runs: the window is told by hand what the engine puts up.

use super::edit_and_revert::Boxes;
use super::*;
use crate::chat::AskKind;
use crate::chat_ui::Detail;

/// What the window is told of an agent that is not up yet, before the card of its sign-in.
fn not_up(who: &str) -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: who.into(), cwd: "/w".into(), ready: false, session: None }]
}

/// The card that the engine puts up for an agent that is not signed in, with the ways it lists.
fn asks_to_sign_in(id: u64, who: &str, ways: &[&str]) -> Event {
    Event::Ask {
        id,
        what: AskKind::Question,
        title: format!("{who} is not signed in"),
        details: vec![Detail::Output("Authentication required".to_string())],
        offers: ways.iter().map(|name| (*name).to_string()).collect(),
        shape: chat::Shape { notes: vec![String::new(); ways.len()], sign_in: true, ..chat::Shape::default() },
    }
}

/// What the card of the sign-in of `who` says under `Sign in`, and the boxes of the card drawn at 700 points.
fn card_of(cx: &mut TestAppContext, who: &str, ways: &[&str]) -> (Option<String>, Boxes) {
    let mut said = not_up(who);
    said.push(asks_to_sign_in(51, who, ways));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let line = view.read(cx).sign_in_card_line(cx);
            (line, drawn_at(window, cx, 700.0))
        })
        .unwrap()
}

/// The line is drawn, under the button of the one way, in the width of the card, and with nothing of the card's other boxes over it.
fn stands_under_sign_in(boxes: &Boxes, who: &str) {
    let names: Vec<&String> = boxes.keys().filter(|name| name.starts_with("chat-ask-51-")).collect();
    let (button, line) = (boxes.get("chat-ask-51-0"), boxes.get("chat-ask-51-opens"));
    let (Some(button), Some(line)) = (button, line) else { panic!("{who}: Sign in and the line under it are drawn: {names:?}") };
    assert!(line.1 >= button.1 + button.3 - 0.5, "{who}: the line is under the button, not beside it or over it: {line:?} {button:?}");
    assert!(line.2 > 0.0 && line.3 > 0.0, "{who}: it has its room: {line:?}");
    let card = boxes["chat-ask-51"];
    assert!(line.0 >= card.0 - 0.5 && line.0 + line.2 <= card.0 + card.2 + 0.5, "{who}: it stays in the card: {line:?} {card:?}");
}

#[gpui_kit::test]
fn the_card_of_grok_says_under_sign_in_that_its_own_screen_opens_and_where_the_code_goes(cx: &mut TestAppContext) {
    let (line, boxes) = card_of(cx, "Grok", &["Grok"]);
    assert_eq!(line.as_deref(), Some("Opens Grok\u{2019}s own screen: sign in there, paste the code from the browser if it asks, and you are back here."));
    stands_under_sign_in(&boxes, "Grok");
}

#[gpui_kit::test]
fn the_card_of_devin_says_where_a_one_time_code_goes_in_the_words_of_its_own_screen(cx: &mut TestAppContext) {
    let (line, boxes) = card_of(cx, "Devin", &["Log in with browser"]);
    assert_eq!(
        line.as_deref(),
        Some("Opens Devin\u{2019}s own screen: choose \"Paste a token manually\" if the browser shows a code, paste it there, and you are back here.")
    );
    stands_under_sign_in(&boxes, "Devin");
}

#[gpui_kit::test]
fn the_card_of_an_agent_whose_first_screen_asks_says_that_it_is_quit_to_come_back_and_keeps_its_ways(cx: &mut TestAppContext) {
    // Antigravity lists two ways: its rows stay as they are, and the line stands under them.
    let (line, boxes) = card_of(cx, "Antigravity", &["Google OAuth", "Google Workspace"]);
    assert_eq!(
        line.as_deref(),
        Some("Opens Antigravity\u{2019}s own screen: sign in there, paste the code from the browser if it asks, quit it, and you are back here.")
    );
    let names: Vec<&String> = boxes.keys().filter(|name| name.starts_with("chat-ask-51-")).collect();
    let (last, line) = (boxes.get("chat-ask-51-1"), boxes.get("chat-ask-51-opens"));
    let (Some(last), Some(line)) = (last, line) else { panic!("both rows and the line are drawn: {names:?}") };
    assert!(boxes.contains_key("chat-ask-51-0"), "{names:?}");
    assert!(line.1 >= last.1 + last.3 - 0.5, "the line is under the rows: {line:?} {last:?}");
}

#[gpui_kit::test]
fn the_card_of_an_agent_that_signs_itself_in_has_no_such_line_and_nor_has_one_that_no_card_knows(cx: &mut TestAppContext) {
    for (who, way) in [("Codex", "Log in with ChatGPT"), ("Droid", "Login"), ("Claude", "Log in with browser"), ("Some other agent", "Sign in")] {
        let (line, boxes) = card_of(cx, who, &[way]);
        assert_eq!(line, None, "{who} signs in as it did");
        assert!(!boxes.contains_key("chat-ask-51-opens"), "{who}: nothing is drawn under Sign in: {:?}", boxes.keys().collect::<Vec<_>>());
        assert!(boxes.contains_key("chat-ask-51-0"), "{who}: and Sign in is still there: {:?}", boxes.keys().collect::<Vec<_>>());
    }
}

/// The boxes of the window at `width`, for a Thread that is told `said` and has its pill drawn.
fn pill_at(cx: &mut TestAppContext, said: Vec<Event>, widths: &[f32]) -> Vec<Boxes> {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    handle.update(cx, |_, window, cx| widths.iter().map(|width| drawn_at(window, cx, *width)).collect()).unwrap()
}

#[gpui_kit::test]
fn while_an_agent_signs_itself_in_the_pill_says_so_and_offers_the_terminal_for_a_page_that_asks_for_a_code(cx: &mut TestAppContext) {
    let mut said = not_up("Codex");
    said.push(Event::SignInByAgent { on: true, escape: true });
    for (width, boxes) in [410.0, 700.0].into_iter().zip(pill_at(cx, said, &[410.0, 700.0])) {
        let names: Vec<&String> = boxes.keys().collect();
        for wanted in ["chat-edge", "chat-signing-in", "chat-signing-in-code", "chat-sign-in-at-terminal"] {
            assert!(boxes.contains_key(wanted), "at {width}: {wanted} is drawn: {names:?}");
        }
        // It is one pill: the words, the question and the button stand in a row inside it, in that order, and the button is whole where the words are cut.
        let (pill, words, ask, button) = (boxes["chat-edge"], boxes["chat-signing-in"], boxes["chat-signing-in-code"], boxes["chat-sign-in-at-terminal"]);
        assert!(words.0 + words.2 <= ask.0 + 0.5 && ask.0 + ask.2 <= button.0 + 0.5, "at {width}: in a row, in order: {words:?} {ask:?} {button:?}");
        assert!(button.0 >= pill.0 - 0.5 && button.0 + button.2 <= pill.0 + pill.2 + 0.5, "at {width}: the button is inside the pill, whole: {button:?} {pill:?}");
        assert!(button.2 > 40.0, "at {width}: the button has its width: {button:?}");
    }
}

#[gpui_kit::test]
fn the_button_of_the_pill_asks_the_engine_to_sign_in_at_the_terminal(cx: &mut TestAppContext) {
    let mut said = not_up("Codex");
    said.push(Event::SignInByAgent { on: true, escape: true });
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    let told = handle
        .update(cx, |_, window, cx| {
            let _ = drawn_at(window, cx, 700.0);
            forget_told();
            click_named(window, cx, "chat-sign-in-at-terminal");
            let told = said_so();
            forget_told();
            told
        })
        .unwrap();
    assert_eq!(told, [chat::Input::SignInAtTerminal], "the one press says it once");
}

#[gpui_kit::test]
fn an_agent_with_no_line_of_its_own_to_sign_in_by_has_the_pill_without_the_question_and_the_button(cx: &mut TestAppContext) {
    let mut said = not_up("Some other agent");
    said.push(Event::SignInByAgent { on: true, escape: false });
    let boxes = pill_at(cx, said, &[700.0]).remove(0);
    assert!(boxes.contains_key("chat-signing-in"), "it still says that it signs in: {:?}", boxes.keys().collect::<Vec<_>>());
    for unwanted in ["chat-signing-in-code", "chat-sign-in-at-terminal"] {
        assert!(!boxes.contains_key(unwanted), "{unwanted} is not drawn: {:?}", boxes.keys().collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn the_pill_goes_when_the_agent_is_done_and_when_the_line_takes_its_place_at_the_terminal(cx: &mut TestAppContext) {
    let mut said = not_up("Codex");
    said.push(Event::SignInByAgent { on: true, escape: true });
    let (_guard, handle, terminal, _view) = chat_window(cx, true, said);
    handle
        .update(cx, |_, window, cx| {
            assert!(drawn_at(window, cx, 700.0).contains_key("chat-signing-in"));
            // The engine gave the agent's attempt up and runs the card's line: it tells that the agent does not sign in, and then that the pane's screen is the person's.
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::SignInByAgent { on: false, escape: false }, Event::Login { on: true }], cx));
            let boxes = drawn_at(window, cx, 700.0);
            for unwanted in ["chat-signing-in", "chat-signing-in-code", "chat-sign-in-at-terminal"] {
                assert!(!boxes.contains_key(unwanted), "{unwanted} is gone: {:?}", boxes.keys().collect::<Vec<_>>());
            }
        })
        .unwrap();
}

#[gpui_kit::test]
fn while_the_line_runs_at_the_terminal_the_pane_is_the_sign_ins_and_the_thread_sends_nothing_into_it(cx: &mut TestAppContext) {
    let mut said = not_up("Grok");
    said.push(asks_to_sign_in(51, "Grok", &["Grok"]));
    let (_guard, handle, terminal, _view) = chat_window(cx, true, said);
    handle
        .update(cx, |_, _, cx| {
            assert!(!terminal.read(cx).signing_in(), "before the line runs the Thread is the pane's screen");
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Login { on: true }], cx));
            assert!(terminal.read(cx).signing_in(), "while it runs the screen is the sign-in's: the keys are typed into it");
            // What reads the keys is the sign-in, so nothing is sent to the agent through the pane's link: not a message, not the press of the pill.
            assert!(!terminal.read(cx).send_chat(&chat::Input::SignInAtTerminal));
            assert!(!terminal.read(cx).send_chat(&chat::Input::Say { text: "hello".into(), files: Vec::new() }));
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Login { on: false }], cx));
            assert!(!terminal.read(cx).signing_in(), "when the line ends the Thread has the pane again");
        })
        .unwrap();
}
