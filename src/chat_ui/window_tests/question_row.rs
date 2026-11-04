//! The row above the card of a question that Cursio's own tool puts (`fix193` t3, b799). It read `Calling cursio ask_user_question questions: [1]`: the
//! names of a server and a tool and a count that a person has no use for, over a card that is the question itself. Now it says `Asking you` while the card
//! stands and `Asked you` after it, and the names are the first line of what the row opens to. Only Cursio's own tool says so: a tool of the same name on
//! another server, and any other tool of Cursio's, say their names as every tool of a server does. The words are `rich::server_row` and are pinned in
//! `tests/question_row.rs`; here is what the window draws for each of the calls, by the pieces that the row names (`chat-line-asked-N` where the row
//! says who is asked, `chat-line-server-N`, `-name-` and `-args-` where it says the names).

use super::*;

/// How Codex words the call of the question tool that its Thread gives it (the door's server is `cursio`).
const CODEX: &str = "Tool: cursio/ask_user_question";
/// How Claude Code and omp word the same call.
const CLAUDE: &str = "mcp__cursio__ask_user_question";

/// A call at work, or one that is over and printed `printed`.
fn call(id: &str, title: &str, args: &str, over: Option<Vec<Detail>>) -> Vec<Event> {
    let mut said = vec![Event::ToolBegan { id: id.into(), title: title.into(), kind: "other".into(), parent: None, agent: None, args: Some(args.into()) }];
    if let Some(details) = over {
        said.push(Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details, stopped: false });
    }
    said
}

fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

#[gpui_kit::test]
fn the_row_of_cursios_question_says_who_is_asked_in_either_agents_words_and_every_other_call_of_a_server_says_its_names(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    // Item 0 is the message. 1: Cursio's question in Codex's words, 3: in Claude Code's, and it printed an answer, 5: a tool of the same name on another
    // server, 7: another tool of Cursio's own. A line of what the agent said stands between the calls so that each is a row and none is in a fold; the turn
    // is open (a turn that is over shuts its work under one fold line, and its rows are not drawn).
    let mut told = vec![Event::User { text: "ask me one thing".into(), queued: false, files: Vec::new() }];
    told.extend(call("a", CODEX, "questions: [1]", Some(Vec::new())));
    told.push(said("One."));
    told.extend(call("b", CLAUDE, "questions: [1]", Some(vec![Detail::Output("Pizza".into())])));
    told.push(said("Two."));
    told.extend(call("c", "Tool: github/ask_user_question", "questions: [1]", Some(Vec::new())));
    told.push(said("Three."));
    told.extend(call("d", "Tool: cursio/pane_list", "limit: 3", Some(Vec::new())));
    told.push(said("Four."));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        let has = |name: String| boxes.contains_key(&name);
        for item in [1, 3] {
            assert!(has(format!("chat-line-asked-{item}")), "the row of Cursio's question says who is asked (item {item}): {:?}", names_with(&boxes, "chat-line-"));
            for piece in ["server", "name", "args"] {
                assert!(!has(format!("chat-line-{piece}-{item}")), "and not the {piece} of the call (item {item}): {:?}", names_with(&boxes, "chat-line-"));
            }
        }
        for item in [5, 7] {
            assert!(!has(format!("chat-line-asked-{item}")), "a row that is not Cursio's question does not say who is asked (item {item})");
            for piece in ["server", "name", "args"] {
                assert!(has(format!("chat-line-{piece}-{item}")), "it says its {piece} as every call of a server does (item {item}): {:?}", names_with(&boxes, "chat-line-"));
            }
        }
        // The names are one press away: the row of the question opens, to a line of them, though the call printed nothing; a row of the others that
        // printed nothing has nothing to open to.
        view.update(cx, |view, cx| {
            for item in [1, 3, 5, 7] {
                view.toggle(&format!("tool-{item}"), item, cx);
            }
            cx.notify();
        });
        let open = drawn_again(window, cx);
        assert!(open.contains_key("chat-tool-body-1"), "the row of the question opens to its names: {:?}", names_with(&open, "chat-tool-"));
        assert!(open.contains_key("chat-tool-body-3"), "the one that printed an answer opens too");
        assert!(!open.contains_key("chat-tool-body-5") && !open.contains_key("chat-tool-body-7"), "a call that printed nothing and says its names has nothing behind them");
        // The answer is under the names and is not lost to them: the body that holds both is taller than the one that holds the names alone.
        let (names, both) = (open["chat-tool-body-1"].3, open["chat-tool-body-3"].3);
        assert!(both > names + 10.0, "a line of the answer stands under the line of names: {both} against {names}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_row_stands_the_same_while_the_card_of_the_question_does_and_opens_before_the_call_has_printed_a_word(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    // The call is at work and the turn is open: this is the row over the docked card.
    let mut told = vec![Event::User { text: "ask me one thing".into(), queued: false, files: Vec::new() }];
    told.extend(call("a", CODEX, "questions: [1]", None));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 900.0);
        assert!(boxes.contains_key("chat-line-asked-1"), "the row says who is asked while the call is at work: {:?}", names_with(&boxes, "chat-line-"));
        assert!(!boxes.contains_key("chat-line-server-1") && !boxes.contains_key("chat-line-args-1"), "and not its names");
        view.update(cx, |view, cx| {
            view.toggle("tool-1", 1, cx);
            cx.notify();
        });
        let open = drawn_again(window, cx);
        assert!(open.contains_key("chat-tool-body-1"), "it opens to the names at once: {:?}", names_with(&open, "chat-tool-"));
    })
    .unwrap();
}
