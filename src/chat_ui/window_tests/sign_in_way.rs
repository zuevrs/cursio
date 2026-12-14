//! Where a sign-in goes when the page that the agent opens ends in a code (the owner's words of 2026-11-21: «если бы я через туи был - норм. но в треде то где я вставлю»): the card of
//! a sign-in says that the agent's own screen opens, where the code from the browser is pasted and where the person is back (`sign_in_way`), under the one button where its way is that, and under
//! each row that is such a way where there are several, and under no row that is a key; while another agent signs itself in, the pill over the field says so and offers the terminal of the pane
//! for a page that asks for a code; and while the line runs at the terminal the pane is the sign-in's and the Thread sends nothing into it. No agent runs: the window is told by hand what the
//! engine puts up.

use super::edit_and_revert::Boxes;
use super::*;
use crate::chat::AskKind;
use crate::chat_ui::Detail;

/// What the window is told of an agent that is not up yet, before the card of its sign-in.
fn not_up(who: &str) -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: who.into(), cwd: "/w".into(), ready: false, session: None }]
}

/// The card that the engine puts up for an agent that is not signed in, with the ways it lists (a name and what the agent says of it) and the ones of them that the card runs at the terminal
/// of the pane, which it says as it does (`Shape::ways`: a word for each way where any goes there, and none where none does).
fn asks_to_sign_in(id: u64, who: &str, ways: &[(&str, &str)], at_terminal: &[usize]) -> Event {
    let words = if at_terminal.is_empty() {
        Vec::new()
    } else {
        (0..ways.len()).map(|way| (if at_terminal.contains(&way) { chat::WAY_AT_TERMINAL } else { chat::WAY_AUTHENTICATE }).to_string()).collect()
    };
    Event::Ask {
        id,
        what: AskKind::Question,
        title: format!("{who} is not signed in"),
        details: vec![Detail::Output("Authentication required".to_string())],
        offers: ways.iter().map(|(name, _)| (*name).to_string()).collect(),
        shape: chat::Shape { notes: ways.iter().map(|(_, about)| (*about).to_string()).collect(), ways: words, sign_in: true, ..chat::Shape::default() },
    }
}

/// What the card of the sign-in of `who` says under `Sign in` (where its one way is a button), the note of each row (where there are several ways), and the boxes of the card drawn at 700 points.
fn card_of(cx: &mut TestAppContext, who: &str, ways: &[(&str, &str)], at_terminal: &[usize]) -> (Option<String>, Vec<Option<String>>, Boxes) {
    let mut said = not_up(who);
    said.push(asks_to_sign_in(51, who, ways, at_terminal));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            // The card as the dock fills it: the spec of the ask, and then the line where a way goes to the terminal.
            let (ask, ix) = view.read(cx).ask_now(cx).expect("the card of the sign-in is up");
            let mut spec = view.read(cx).ask_spec(&ask, ix, cx);
            view.read(cx).sign_in_opens(&ask, &mut spec, cx);
            (spec.sign_opens.clone(), spec.rows.iter().map(|row| row.note.clone()).collect(), drawn_at(window, cx, 700.0))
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

/// The line under a Grok sign-in: the card's own words, which say its name (Grok Build since the agent was renamed) and what is done at its terminal. Mended to the new fact: the words are taken from the card and not
/// copied here (`grok login` of 1.0.106 is a device flow, so they no longer say to paste a code; `firstrun`'s tests say what they are), and this test says that the card of the Thread shows them.
fn grok_line() -> String {
    crate::firstrun::thread_sign_in_words(crate::vendors::VendorId::Grok.spec()).expect("the card of Grok sends its sign-in to a terminal")
}

#[gpui_kit::test]
fn the_card_of_grok_with_its_one_way_says_under_sign_in_that_its_own_screen_opens_and_where_the_code_goes(cx: &mut TestAppContext) {
    // The older shape of its handshake, one way: one button, and the line under it.
    let (line, rows, boxes) = card_of(cx, "Grok", &[("Grok", "")], &[0]);
    assert_eq!((line.as_deref(), rows.len()), (Some(grok_line().as_str()), 0));
    stands_under_sign_in(&boxes, "Grok");
}

#[gpui_kit::test]
fn the_card_of_the_real_grok_says_it_under_the_row_of_its_page_and_not_under_the_key(cx: &mut TestAppContext) {
    // The real `initialize` of 1.0.89 lists the key first and `Grok` second, each with what the agent says of it. Only the second goes to the terminal.
    let ways = [("xai.api_key", "XAI_API_KEY or api_key/env_key in config.toml"), ("Grok", "Sign in with Grok")];
    let (line, rows, boxes) = card_of(cx, "Grok", &ways, &[1]);
    assert_eq!(line, None, "no line under a button: there are two rows");
    assert_eq!(rows, [Some("XAI_API_KEY or api_key/env_key in config.toml".to_string()), Some(format!("Sign in with Grok\n{}", grok_line()))], "the line is the second line of the row of the page, and the key row says what the agent says of it and no more");
    let names: Vec<&String> = boxes.keys().filter(|name| name.starts_with("chat-ask-51-")).collect();
    assert!(boxes.contains_key("chat-ask-51-0") && boxes.contains_key("chat-ask-51-1"), "both rows are drawn: {names:?}");
    assert!(!boxes.contains_key("chat-ask-51-opens"), "no line under the rows: {names:?}");
}

#[gpui_kit::test]
fn the_card_of_devin_says_where_a_one_time_code_goes_in_the_words_of_its_own_screen(cx: &mut TestAppContext) {
    let (line, _, boxes) = card_of(cx, "Devin", &[("Log in with browser", "")], &[0]);
    assert_eq!(
        line.as_deref(),
        Some("Opens Devin\u{2019}s own screen: choose \"Paste a token manually\" if the browser shows a code, paste it there, and you are back here.")
    );
    stands_under_sign_in(&boxes, "Devin");
}

#[gpui_kit::test]
fn the_card_of_an_agent_whose_first_screen_asks_says_that_it_is_quit_to_come_back_and_only_under_its_google_row(cx: &mut TestAppContext) {
    // Gemini lists four ways: its rows stay as they are, and the line is under the one of Google, after what the agent says of it. The key, Vertex AI and the gateway have no page.
    let ways = [
        ("Log in with Google", "Log in with your Google account"),
        ("Gemini API key", "Use an API key with Gemini Developer API"),
        ("Vertex AI", "Use an API key with Vertex AI GenAI API"),
        ("AI API Gateway", "Use a custom AI API Gateway"),
    ];
    let (line, rows, boxes) = card_of(cx, "Gemini CLI", &ways, &[0]);
    assert_eq!(line, None);
    // Mended to the new fact (b4746): what the line says to do on the screen is the card's own (`firstrun::code_words`: Gemini CLI's first screen asks the folder first), so the pin is that the line is the words of the three
    // places that offer the sign-in with the agent's name (`thread_sign_in_words`), under what the agent says of the way.
    let words = crate::firstrun::thread_sign_in_words(crate::welcome::Agent::Gemini.spec()).expect("the card sends its sign-in to a terminal");
    // MENDED to a new fact (his A1273, 2026-12-06): Google refuses a personal account on Gemini CLI's own screen, so the row of Google carries one more line, before the person goes there, that says so and that a
    // company's or Cloud account may still pass (`thread_sign_in_warning`); the way stays.
    let warning = crate::firstrun::thread_sign_in_warning(crate::welcome::Agent::Gemini.spec()).expect("the row of Google warns");
    assert_eq!(rows[0].as_deref(), Some(format!("Log in with your Google account\n{words}\n{warning}").as_str()));
    assert!(words.ends_with(", quit it, and you are back here."), "a first screen goes on after the sign-in, so it is quit: {words}");
    for (way, row) in rows.iter().enumerate().skip(1) {
        assert_eq!(row.as_deref(), Some(ways[way].1), "{}: no line under a way that has no page", ways[way].0);
    }
    let names: Vec<&String> = boxes.keys().filter(|name| name.starts_with("chat-ask-51-")).collect();
    assert!((0..4).all(|way| boxes.contains_key(&format!("chat-ask-51-{way}"))), "the four rows are drawn: {names:?}");
    assert!(!boxes.contains_key("chat-ask-51-opens"), "{names:?}");
    // The row that says it is taller by the line, and the rows are not on one another.
    let heights: Vec<f32> = (0..4).map(|way| boxes[&format!("chat-ask-51-{way}")].3).collect();
    assert!(heights[0] > heights[1] + 5.0, "the row of Google holds the second line: {heights:?}");
    for way in 1..4 {
        let (above, below) = (boxes[&format!("chat-ask-51-{}", way - 1)], boxes[&format!("chat-ask-51-{way}")]);
        assert!(below.1 >= above.1 + above.3 - 0.5, "row {way} is under row {}: {above:?} {below:?}", way - 1);
    }
}

#[gpui_kit::test]
fn the_card_of_an_agent_that_signs_itself_in_has_no_such_line_and_nor_has_one_that_no_card_knows(cx: &mut TestAppContext) {
    for (who, way) in [("Codex", "Log in with ChatGPT"), ("Droid", "Login"), ("Claude", "Log in with browser"), ("Some other agent", "Sign in")] {
        let (line, rows, boxes) = card_of(cx, who, &[(way, "")], &[]);
        assert_eq!((line, rows.len()), (None, 0), "{who} signs in as it did");
        assert!(!boxes.contains_key("chat-ask-51-opens"), "{who}: nothing is drawn under Sign in: {:?}", boxes.keys().collect::<Vec<_>>());
        assert!(boxes.contains_key("chat-ask-51-0"), "{who}: and Sign in is still there: {:?}", boxes.keys().collect::<Vec<_>>());
    }
    // A card of the engine that says no way goes to the terminal says nothing under any row, whatever the agent: the words are for the ways that go there.
    let (line, rows, _) = card_of(cx, "Gemini CLI", &[("Log in with Google", ""), ("Gemini API key", "")], &[]);
    assert_eq!((line, rows), (None, vec![None, None]));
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
fn the_pill_of_a_sign_in_in_the_browser_has_a_way_out_from_the_rung_of_the_ladder_and_its_press_stops_the_start(cx: &mut TestAppContext) {
    use crate::wait_ladder::WAYS_AT;
    let _clock = crate::widgets::step_clock_in_test();
    let mut said = not_up("Codex");
    said.push(Event::SignInByAgent { on: true, escape: true });
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    let told = handle
        .update(cx, |_, window, cx| {
            assert!(!drawn_at(window, cx, 700.0).contains_key("chat-sign-in-stop"), "no way out in the first frame");
            crate::widgets::advance_clock(WAYS_AT - std::time::Duration::from_millis(1));
            assert!(!drawn_at(window, cx, 700.0).contains_key("chat-sign-in-stop"), "nor a moment before the rung");
            crate::widgets::advance_clock(std::time::Duration::from_millis(1));
            let boxes = drawn_at(window, cx, 700.0);
            assert!(boxes.contains_key("chat-sign-in-stop"), "the way out stands from the rung: {:?}", boxes.keys().collect::<Vec<_>>());
            assert!(boxes.contains_key("chat-sign-in-at-terminal"), "beside the terminal's: {:?}", boxes.keys().collect::<Vec<_>>());
            forget_told();
            click_named(window, cx, "chat-sign-in-stop");
            let told = said_so();
            forget_told();
            told
        })
        .unwrap();
    assert_eq!(told, [chat::Input::Cancel], "the one press says it once, as the stop of a start");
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
    said.push(asks_to_sign_in(51, "Grok", &[("Grok", "")], &[0]));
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
