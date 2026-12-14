//! A call of one agent to another through Cursio's own server (`agent_start`, `agent_prompt`, `agent_stop`, `agent_list`) is said as the deed that it is, and says which agent it is for. The words of the four
//! are the data here (the verb in its three ends, in either agent's way of wording a tool of a server); the code that words the row (`deed_words`, which the row of the Thread and the live line both
//! ask) and the code that reads the agent out of what the call was given (`deed_of`, `given_for`) are held to it. A call that failed says that the deed was attempted (`Attempted to start a worker`),
//! and a tool of another server that has the same name and a tool of Cursio's server that is none of the four have no deed, and keep the row of a tool of a server.

use super::*;

fn call(title: &str, args: Option<&str>, printed: &[&str]) -> Tool {
    Tool {
        id: "1-call".into(),
        title: title.into(),
        kind: "other".into(),
        state: ToolState::Done,
        details: printed.iter().map(|line| Detail::Output((*line).to_string())).collect(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: args.map(str::to_string),
        purpose: None,
    }
}

/// The four tools, and what each is said as while it goes, when it was done and when it was stopped before it was.
const DEEDS: &[(&str, [&str; 3])] = &[
    ("agent_start", ["Starting a worker", "Started a worker", "Start a worker"]),
    ("agent_prompt", ["Telling a worker", "Told a worker", "Tell a worker"]),
    ("agent_stop", ["Stopping a worker", "Stopped a worker", "Stop a worker"]),
    ("agent_list", ["Checking workers", "Checked workers", "Check workers"]),
];

const ENDS: [ToolState; 3] = [ToolState::Running, ToolState::Done, ToolState::Stopped];

/// How the agents word a tool of a server (`mcp__server__tool` of Claude Code and omp, `Tool: server/tool` of Codex), and a name that has its case and its underscores changed.
fn wordings(tool: &str) -> [String; 3] {
    [format!("mcp__cursio__{tool}"), format!("Tool: cursio/{tool}"), format!("mcp__cursio__{}", tool.replace('_', "").to_uppercase())]
}

#[test]
fn the_four_tools_that_deal_with_agents_are_said_as_the_deed_while_it_goes_when_it_was_done_and_when_it_was_stopped() {
    for (tool, said_as) in DEEDS {
        for title in wordings(tool) {
            for (state, words) in ENDS.into_iter().zip(said_as) {
                let (verb, object) = deed_words(&title, state).unwrap_or_else(|| panic!("{title} ({state:?}) has no deed"));
                assert_eq!(format!("{verb} {object}"), *words, "{title} ({state:?})");
                assert!(!verb.is_empty() && !object.is_empty(), "{title} ({state:?}): a verb and what it was done to");
                assert!(!verb.contains(*tool) && !object.contains(*tool), "{title} ({state:?}): the name of the tool is not said");
            }
        }
    }
}

/// What each of the four says when the call did not come to anything: that it was attempted, and what was tried.
const ATTEMPTED: &[(&str, &str)] = &[
    ("agent_start", "Attempted to start a worker"),
    ("agent_prompt", "Attempted to tell a worker"),
    ("agent_stop", "Attempted to stop a worker"),
    ("agent_list", "Attempted to check workers"),
];

// MENDED to the new fact: a call that failed was left to the row of a tool of a server (`Run attempted agent_start in cursio`), the names of a tool and a server that a person has no word for; it says
// the deed that was attempted now, and the row keeps the agent and the work (`rich::deed_el`).
#[test]
fn a_call_that_failed_says_that_the_deed_was_attempted_and_does_not_say_that_it_was_done() {
    for (tool, said) in ATTEMPTED {
        for title in wordings(tool) {
            let (verb, object) = deed_words(&title, ToolState::Failed).unwrap_or_else(|| panic!("{title} (failed) has no words"));
            assert_eq!(format!("{verb} {object}"), *said, "{title}");
            assert!(!verb.is_empty() && !object.is_empty() && !format!("{verb} {object}").contains(*tool), "{title}: a verb, what was tried, and no name of a tool");
            for state in [ToolState::Running, ToolState::Done, ToolState::Stopped] {
                assert_ne!(deed_words(&title, state).map(|(verb, _)| verb), Some(verb), "{title} ({state:?}): the attempt is not the deed");
            }
        }
    }
}

#[test]
fn a_tool_of_another_server_and_another_tool_of_cursios_have_no_deed() {
    for (tool, _) in DEEDS {
        // The same name on another server is that server's, and a name with no server is the one of the device (`named_call`).
        for title in [format!("mcp__github__{tool}"), format!("Tool: github/{tool}"), tool.to_string()] {
            for state in [ToolState::Running, ToolState::Done, ToolState::Failed, ToolState::Stopped] {
                assert_eq!(deed_words(&title, state), None, "{title} ({state:?})");
            }
        }
    }
    for title in ["mcp__cursio__pane_list", "mcp__cursio__ask_user_question", "mcp__cursio__screen_screenshot", "Tool: cursio/browser_open", "mcp__cursio__", "mcp__cursio_agent_start"] {
        assert_eq!(deed_words(title, ToolState::Done), None, "{title}");
    }
}

#[test]
fn the_live_line_says_the_deed_as_the_row_does_and_a_call_that_is_over_has_none() {
    for (tool, said_as) in DEEDS {
        for title in wordings(tool) {
            let running = Tool { state: ToolState::Running, ..call(&title, None, &[]) };
            assert_eq!(step_words(&running).as_deref(), Some(said_as[0]), "{title}");
            for state in [ToolState::Done, ToolState::Failed, ToolState::Stopped] {
                assert_eq!(step_words(&Tool { state, ..call(&title, None, &[]) }), None, "{title} ({state:?})");
            }
        }
    }
}

fn deed(who: Option<&str>, pane: Option<u32>, work: Option<&str>) -> Deed {
    Deed { who: who.map(str::to_string), pane, work: work.map(str::to_string) }
}

#[test]
fn a_call_says_which_agent_it_is_for_by_the_name_it_was_started_with_or_the_pane_it_was_told_or_stopped_by() {
    let (started, told, stopped, listed) = ("mcp__cursio__agent_start", "mcp__cursio__agent_prompt", "Tool: cursio/agent_stop", "mcp__cursio__agent_list");
    let cases: Vec<(&str, Option<&str>, Vec<&str>, Deed)> = vec![
        // A start: the name it was given, the pane that it printed and the work that it was given.
        (started, Some("command: omp, name: Ada, prompt: Fix the parser"), vec!["12"], deed(Some("Ada"), Some(12), Some("Fix the parser"))),
        // With no name, the program that its command runs; what the call printed after the pane is no part of the pane.
        (started, Some("command: omp --model fast, prompt: Fix the parser"), vec!["12", "More work for it: agent_prompt"], deed(Some("omp"), Some(12), Some("Fix the parser"))),
        // A start that printed no number (it did not start, or it said something else) has no pane to open; the others are as they were.
        (started, Some("name: Ada"), vec!["could not start"], deed(Some("Ada"), None, None)),
        (started, Some("name: Ada"), vec![], deed(Some("Ada"), None, None)),
        (started, None, vec!["12"], deed(None, Some(12), None)),
        // A tell and a stop name the agent by its pane: a number opens it, a name says it.
        (told, Some("pane: 7, prompt: Run the tests"), vec![], deed(Some("7"), Some(7), Some("Run the tests"))),
        (told, Some("pane: Ada, prompt: Run the tests, +1 more"), vec![], deed(Some("Ada"), None, Some("Run the tests"))),
        (stopped, Some("pane: 7"), vec![], deed(Some("7"), Some(7), None)),
        (stopped, Some("pane: Ada, interrupt: true"), vec![], deed(Some("Ada"), None, None)),
        // A list is for no agent in particular.
        (listed, Some("machine: here"), vec!["12 ada working"], Deed::default()),
        // Another tool of Cursio's, and the same name on another server, say nothing of an agent.
        ("mcp__cursio__pane_list", Some("pane: 7"), vec![], Deed::default()),
        ("mcp__github__agent_start", Some("name: Ada, prompt: x"), vec!["12"], Deed::default()),
    ];
    for (title, args, printed, expected) in &cases {
        assert_eq!(&deed_of(&call(title, *args, printed)), expected, "{title} {args:?} {printed:?}");
    }
}

#[test]
fn what_a_call_was_given_is_read_by_the_name_of_its_key_and_stops_at_the_next_key() {
    let cases: &[(&str, &str, Option<&str>)] = &[
        ("name: Ada, prompt: Fix the parser", "name", Some("Ada")),
        ("name: Ada, prompt: Fix the parser", "prompt", Some("Fix the parser")),
        // A comma or a colon inside a value is the value's own.
        ("prompt: Fix a, then b, name: Ada", "prompt", Some("Fix a, then b")),
        ("prompt: Fix: now, name: Ada", "prompt", Some("Fix: now")),
        // The count of the keys that the line left out is no key and no part of the last value; the same words in a value are the value's.
        ("name: Ada, prompt: Fix the parser, +2 more", "prompt", Some("Fix the parser")),
        ("name: Ada, +2 more", "name", Some("Ada")),
        ("prompt: add 3, +4 more things", "prompt", Some("add 3, +4 more things")),
        // A key that is not there, a key with nothing after it, a word of a value that looks like a key but follows no comma, and no words at all.
        ("name: Ada", "prompt", None),
        ("name: , prompt: x", "name", None),
        ("prompt: tell name: Ada", "name", None),
        ("", "name", None),
        // Words that are not ASCII are cut where a character ends.
        ("prompt: Исправь разбор, name: Ада", "prompt", Some("Исправь разбор")),
        ("prompt: Исправь разбор, name: Ада", "name", Some("Ада")),
        // A key is the whole word: `pane_id` is no `pane`.
        ("pane_id: 4, pane: 7", "pane", Some("7")),
        ("pane_id: 4", "pane", None),
    ];
    for (args, key, expected) in cases {
        assert_eq!(given_for(args, key).as_deref(), *expected, "{key} in {args}");
    }
}
