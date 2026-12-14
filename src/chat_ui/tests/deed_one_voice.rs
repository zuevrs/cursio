//! A call of one agent to another through Cursio's own server (`agent_start`, `agent_prompt`, `agent_stop`, `agent_list`) is said by every place that tells what an agent does, or what it
//! asks leave for, from ONE table of words (`deed_voice::Which::words`), and never in a wording of the place's own: the row of the Thread and its live line, the rail, the cards of the
//! Board and the hover of a tab (all three are `activity::View`), the card that asks and the line of the banner that carries its question, and the queue that the notices and the
//! lane of the Board are told from. The agent that makes the call is either kind: a Thread's (its items) or a Terminal's (its hooks). What is asked of the table here is what the places
//! say, never a word of English: a place whose words drifted from the table would no longer equal it.

use crate::activity::{CHIP, Doing, LINE, Now, Tracker, View, of_items};
use crate::chat::{Ask, AskKind, Item, Shape, Tool, ToolState};
use crate::chat_tools::{deed_words, step_words};
use crate::chat_ui::ask_card::{deed_title, in_the_voice, line_question, permission_head};
use crate::chat_ui::rich::{ServerRow, server_row};
use crate::deed_voice::{Call, Which, who_words};
use crate::wire::AgentState;
use crate::workspace::notify_actions::{Permission, allows_line};
use serde_json::{Value, json};
use std::time::Duration;

/// A call, as an agent in a Thread gives it (`args`, the line of what it was given) and as an agent in a Terminal reports it (`input`, what its hook was told).
struct Case {
    tool: &'static str,
    args: &'static str,
    input: Value,
    /// Who it is for, as the call gave it: a name, the number of a pane, or no one.
    who: Option<&'static str>,
}

fn cases() -> Vec<Case> {
    vec![
        Case { tool: "agent_start", args: "command: omp, name: Ada, prompt: Fix the parser", input: json!({"command": "omp", "name": "Ada", "prompt": "Fix the parser"}), who: Some("Ada") },
        Case { tool: "agent_start", args: "command: omp --model fast, prompt: x", input: json!({"command": "omp --model fast", "prompt": "x"}), who: Some("omp") },
        Case { tool: "agent_prompt", args: "pane: 12, prompt: Run the tests", input: json!({"pane": 12, "prompt": "Run the tests"}), who: Some("12") },
        // A name given in the place of a number names the agent.
        Case { tool: "agent_prompt", args: "pane: Ada, prompt: Run the tests", input: json!({"pane": "Ada", "prompt": "Run the tests"}), who: Some("Ada") },
        Case { tool: "agent_stop", args: "pane: 7", input: json!({"pane": 7}), who: Some("7") },
        Case { tool: "agent_stop", args: "pane: Bea", input: json!({"pane": "Bea"}), who: Some("Bea") },
        Case { tool: "agent_list", args: "machine: here", input: json!({"machine": "here"}), who: None },
    ]
}

fn title_of(case: &Case) -> String {
    format!("mcp__cursio__{}", case.tool)
}

fn which(case: &Case) -> Which {
    Which::of_title(&title_of(case)).expect("a tool of the server that deals with agents")
}

fn tool_of(case: &Case, state: ToolState) -> Tool {
    Tool {
        id: "call-1".into(),
        title: title_of(case),
        kind: "other".into(),
        state,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: Some(case.args.to_string()),
        purpose: None,
    }
}

/// The permission that the agent asked for the call, paired with it as the agent's protocol pairs them.
fn permission_for(case: &Case) -> Ask {
    Ask {
        id: 9,
        what: AskKind::Permission,
        title: title_of(case),
        details: Vec::new(),
        offers: vec!["Allow once".into(), "Reject".into()],
        shape: Shape { call: Some("call-1".into()), ..Shape::default() },
        answer: None,
    }
}

/// What the table says of the call in a state, and who it is for after it: what every place must say.
fn said(case: &Case, state: ToolState) -> String {
    let words = which(case).words(state);
    match case.who {
        Some(who) => format!("{words} {}", who_words(who)),
        None => words.to_string(),
    }
}

/// What a Terminal agent's hook is told of the call, at the event that says it begins or that it asks leave.
fn doing_by_hooks(case: &Case, state: AgentState, event: &str) -> Doing {
    let report = json!({"hook_event_name": event, "tool_name": title_of(case), "tool_input": case.input});
    let mut tracker = Tracker::default();
    tracker.hear(Some(state), None, false, crate::hooks::note_of(&report));
    tracker.doing()
}

fn view(state: AgentState, doing: &Doing) -> View<'_> {
    View { state: Some(state), doing: Some(doing), message: None, quiet: Duration::ZERO }
}

/// No place says the name of a tool or of its server where it says a call of one agent to another.
fn assert_no_names(words: &str) {
    for name in ["agent_", "cursio", "mcp__"] {
        assert!(!words.contains(name), "{words:?} says a name of a tool or a server");
    }
}

#[test]
fn a_call_that_goes_on_is_said_in_the_words_of_the_table_by_the_thread_the_rail_the_board_and_the_tab_for_either_kind_of_agent() {
    for case in cases() {
        let running = said(&case, ToolState::Running);
        assert!(running.chars().count() <= LINE, "{running:?} must fit a line of a list for this test to say whole words");
        let title = title_of(&case);
        // The row of the Thread says the deed in the table's words (what it says is a verb and an object), and so does the line that it has while the call goes on.
        let (verb, object) = deed_words(&title, ToolState::Running).expect("the deed of a call of the server's");
        assert_eq!(format!("{verb} {object}"), which(&case).words(ToolState::Running));
        assert_eq!(server_row(&title, Some(case.args), ToolState::Running), ServerRow::Deed { verb, object }, "{title}");
        assert_eq!(step_words(&tool_of(&case, ToolState::Running)).as_deref(), Some(running.as_str()), "{title}");
        // The agent in a Thread, from its items, and the agent in a Terminal, from its hooks, come to the same thing that is done now.
        let in_a_thread = of_items(&[Item::Tool(tool_of(&case, ToolState::Running))], true);
        let in_a_terminal = doing_by_hooks(&case, AgentState::Working, "PreToolUse");
        assert_eq!(in_a_thread, in_a_terminal, "{title} {:?}", case.args);
        // And the places that say it (the rail, the Board's cards, a tab's hover, the list of Sessions: all of them are this view) say the table's words, whole.
        for doing in [&in_a_thread, &in_a_terminal] {
            let view = view(AgentState::Working, doing);
            assert_eq!(view.line(), running, "{title}");
            assert_eq!(view.card().head, running, "{title}");
            assert_eq!(view.sentence(), running, "{title}");
            assert_eq!(view.telling().as_deref(), Some(running.as_str()), "{title}");
            // The chip, which has the least room, says the whole deed where it fits and its verb where it does not, and not a thing more.
            let chip = view.chip();
            assert!(!chip.is_empty() && chip.chars().count() <= CHIP && which(&case).words(ToolState::Running).starts_with(&chip), "{chip:?}");
            for place in [view.line(), view.card().text(), view.sentence(), chip] {
                assert_no_names(&place);
            }
        }
    }
}

#[test]
fn a_call_that_waits_for_a_yes_is_asked_in_the_words_of_the_table_by_the_rail_the_board_the_tab_the_card_the_banner_and_the_queue() {
    let frame = tr!("Needs approval");
    for case in cases() {
        let asks = said(&case, ToolState::Stopped);
        let title = title_of(&case);
        let tool = tool_of(&case, ToolState::Running);
        let ask = permission_for(&case);
        // The agent in a Thread (its call, and the permission that is asked for it) and the agent in a Terminal (its hook of a permission) ask the same thing.
        let items = vec![Item::Tool(tool.clone()), Item::Ask(Box::new(ask.clone()))];
        let in_a_thread = of_items(&items, true);
        let in_a_terminal = doing_by_hooks(&case, AgentState::Waiting, "PermissionRequest");
        assert_eq!(in_a_thread, in_a_terminal, "{title} {:?}", case.args);
        assert!(matches!(in_a_thread.now, Some(Now::Approval(_))), "{title}");
        // The rail, the Board's cards and a tab's hover: what is asked follows the word that says that it is asked.
        for doing in [&in_a_thread, &in_a_terminal] {
            let view = view(AgentState::Waiting, doing);
            let line = format!("{frame}: {asks}");
            assert!(line.chars().count() <= LINE, "{line:?} must fit a line of a list for this test to say whole words");
            assert_eq!(view.line(), line, "{title}");
            let card = view.card();
            assert_eq!((card.head.as_str(), card.more.as_deref()), (line.as_str(), None), "{title}");
            assert_eq!(view.sentence(), line, "{title}");
            for place in [view.line(), view.card().text(), view.chip()] {
                assert_no_names(&place);
            }
        }
        // The queue that the notices, the lane of the Board and the dot of a tab are told from carries the title of the ask: the call, and who it is for, where the Thread has it.
        assert_eq!(Call::of_ask(&items, &ask).map(|call| call.asks()).as_deref(), Some(asks.as_str()), "{title}");
        // The card that asks, the line that is left of it when it is answered, and the banner that carries its question.
        assert_eq!(deed_title(&ask, Some(&tool)).as_deref(), Some(asks.as_str()), "{title}");
        let voiced = in_the_voice(&ask, Some(&tool));
        assert_eq!(voiced.title, asks);
        let question = line_question(&voiced, "other");
        assert_eq!(question, format!("{asks}?"), "{title}");
        assert_eq!(permission_head("other", &voiced.title, &[]), question, "{title}");
        let banner = allows_line(&Permission { question: &question, details: &[], pictures: 0, buttons: true });
        assert_eq!(banner.as_deref(), Some(asks.as_str()), "{title}");
    }
}

#[test]
fn a_permission_that_names_the_call_in_the_wording_of_any_agent_asks_the_same_words_and_one_that_is_no_such_call_keeps_its_own() {
    for case in cases() {
        // Cursor Agent asks before it calls a tool of a server, in a title of its own that names no one the call is for; Codex and Claude Code name the tool.
        let words = which(&case).words(ToolState::Stopped);
        for ask_title in [format!("mcp__cursio__{}", case.tool), format!("Tool: cursio/{}", case.tool), format!("cursio: {}", case.tool)] {
            let ask = Ask { title: ask_title.clone(), ..permission_for(&case) };
            assert_eq!(deed_title(&ask, None).as_deref(), Some(words), "{ask_title}");
            assert_eq!(line_question(&in_the_voice(&ask, None), "other"), format!("{words}?"), "{ask_title}");
        }
    }
    // The same tool of another server, a command, a question, and the select of an extension (which has a heading of its own) say what they said before.
    let own = permission_for(&cases()[0]);
    for ask in [
        Ask { title: "mcp__github__agent_start".into(), ..own.clone() },
        Ask { title: "Run cargo test".into(), ..own.clone() },
        Ask { what: AskKind::Question, ..own.clone() },
        Ask { shape: Shape { head: Some("Pick".into()), ..own.shape.clone() }, ..own.clone() },
    ] {
        assert_eq!(deed_title(&ask, None), None, "{:?}", ask.title);
        assert_eq!(in_the_voice(&ask, None).title, ask.title);
    }
}
