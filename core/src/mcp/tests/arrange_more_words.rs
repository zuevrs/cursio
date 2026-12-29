//! Tests only: the six tools for the arranging verbs that came after the first seven (`pane_equalize`, `pane_park`, `pane_float`, `tab_move`, `tab_pin`, `tab_unpin`): where they stand
//! among the tools, who is given them, what they refuse before anything is run, and that the two verbs that are a person's own (`pane focus` with a way, `tab reopen`) have no tool. What the
//! command makes of each line is in `control/arrange_verb/more_tests.rs`, and what the session server and the window do with the ask are in `server_arrange_more_tests.rs` and
//! `workspace/arrange_window_tests.rs`.

use super::*;

const NAMES: [&str; 6] = ["pane_equalize", "pane_park", "pane_float", "tab_move", "tab_pin", "tab_unpin"];

fn tool(name: &str) -> Tool {
    all_tools(&Options::parse(&words(&["--all"])).unwrap()).into_iter().find(|tool| tool.name == name).unwrap()
}

#[test]
fn the_tools_are_the_last_pane_tools_they_act_and_a_level_that_only_looks_has_none() {
    let order: Vec<&str> = pane_tools().iter().map(|tool| tool.name).collect();
    assert_eq!(order[order.len() - 6..], NAMES, "a tool is added at the end of the list: {order:?}");
    for name in NAMES {
        let tool = tool(name);
        assert_eq!((tool.group, tool.effect, tool.web), (Group::Panes, Effect::Acts, false), "{name}");
        assert_eq!(tool.level(), "panes", "{name}: a tool that arranges is not at the level that only looks");
        assert!(tool.about.len() <= MOST_ABOUT && tool.about.is_ascii() && tool.about.ends_with('.'), "{name}: {}", tool.about);
        // What moves what is on the screen says so to a client that decides by it: it is not a read and it destroys nothing.
        let listed = tool.listed();
        assert_eq!((listed["annotations"]["readOnlyHint"].clone(), listed["annotations"]["destructiveHint"].clone()), (json!(false), json!(false)), "{name}");
        // Another computer's panes are arranged by that computer's own window, and the command has no such option.
        let args: Vec<&str> = tool.args.iter().map(|arg| arg.name).collect();
        assert!(!args.contains(&"machine") && !args.contains(&"project"), "{name}: {args:?}");
        // Who may be arranged is told in the tool's own words, as the first seven say it.
        assert!(tool.about.contains("only"), "{name}: {}", tool.about);
    }
    use crate::config::ChatTools;
    for (level, given) in [(ChatTools::Read, false), (ChatTools::Panes, true), (ChatTools::All, true)] {
        let options: Vec<String> = level.serve().unwrap().iter().map(|word| word.to_string()).collect();
        let served: Vec<&str> = server(&Options::parse(&options).unwrap(), &Fake::saying("")).tools().iter().map(|tool| tool.name).collect();
        for name in NAMES {
            assert_eq!(served.contains(&name), given, "{level:?}: {name}");
        }
    }
    // A server that was only let look says so, and nothing is run.
    let fake = Fake::saying("ran");
    let looking = server(&Options::parse(&words(&["--read-only"])).unwrap(), &fake);
    for name in NAMES {
        let answer = call_tool(&looking, name, json!({ "toward": "left" }));
        assert!(answer["error"]["message"].as_str().unwrap_or_default().contains("read-only"), "{name}: {answer}");
    }
    assert!(fake.calls().is_empty(), "{:?}", fake.calls());
    // The listing of `cursio actions` has them with what they need: only a tab's move needs more than the pane.
    let listing = listing();
    for name in NAMES {
        let listed = listing.iter().find(|tool| tool.name == name).unwrap_or_else(|| panic!("{name} is listed"));
        assert_eq!((listed.group, listed.level, listed.effect), ("panes", "panes", "acts"), "{name}");
    }
    let moves = listing.iter().find(|tool| tool.name == "tab_move").unwrap();
    assert!(moves.args.contains(&("toward", true)) && moves.args.contains(&("pane", false)), "{:?}", moves.args);
}

#[test]
fn a_call_is_the_command_that_a_person_would_type_and_nothing_else_is_asked_of_the_server() {
    // The server's own door decides who is arranged (`server_arrange.rs`): through the tool a call goes the way a command in the pane's own shell goes, with the pane named after the two dashes.
    let fake = Fake::saying("pane 4: park done");
    let server = server(&Options::default(), &fake);
    let answer = call_tool(&server, "pane_park", json!({ "pane": 4 }));
    assert_eq!(text_of(&answer), "pane 4: park done", "{answer}");
    let seen = fake.calls();
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert_eq!(seen[0].argv, ["pane", "park", "--", "4"], "{:?}", seen[0].argv);
    assert!(seen[0].limit <= Duration::from_secs(30), "an arranging verb is answered at once: {:?}", seen[0].limit);
    // A name that looks like an option is a name.
    assert_eq!(argv("pane_float", json!({ "pane": "--on" })), ["pane", "float", "--", "--on"]);
    assert_eq!(argv("tab_pin", json!({ "pane": "-x" })), ["tab", "pin", "--pane", "-x"]);
}

#[test]
fn a_way_is_needed_for_a_tab_to_move_and_a_word_that_is_not_one_is_refused_before_a_command_is_run() {
    for (given, why) in [
        (json!({}), "toward is needed"),
        (json!({ "pane": 4 }), "toward is needed"),
        (json!({ "toward": "sideways" }), "toward should be one of: left, right, up, down"),
        (json!({ "toward": 3 }), "toward should be one of: left, right, up, down"),
        (json!({ "toward": "left", "pane": ["a"] }), "pane should be text"),
    ] {
        let refused = comes_to("tab_move", given.clone(), &Options::default()).expect_err("refused");
        assert!(refused.starts_with(why), "{given}: {refused}");
    }
    for (given, why) in [(json!({ "to": "maybe" }), "to should be one of: on, off"), (json!({ "to": true }), "to should be one of: on, off")] {
        let refused = comes_to("pane_float", given.clone(), &Options::default()).expect_err("refused");
        assert!(refused.starts_with(why), "{given}: {refused}");
    }
    // The others take no way and no mode: one that is given is told to be ignored (these tools are not strict, as the first seven are not), and the command is what it would have been.
    let fake = Fake::saying("ok");
    let server = server(&Options::default(), &fake);
    let answer = call_tool(&server, "tab_pin", json!({ "toward": "left" }));
    assert!(text_of(&answer).contains("Ignored `toward`: tab_pin takes pane."), "{answer}");
    assert_eq!(fake.calls()[0].argv, ["tab", "pin"]);
}

#[test]
fn the_two_verbs_that_are_a_persons_own_have_no_tool_and_the_focus_tool_takes_no_way() {
    let names: Vec<&str> = {
        let tools = all_tools(&Options::parse(&words(&["--all"])).unwrap());
        tools.iter().map(|tool| tool.name).collect()
    };
    for name in &names {
        assert!(!name.contains("reopen") && !name.contains("toward") && !name.contains("direction"), "a tool for a person's own verb: {name}");
    }
    // `pane focus` with a way moves the person's keyboard, and the server refuses it to an agent; the tool for the pane's focus names the pane and nothing else.
    let args: Vec<&str> = tool("pane_focus").args.iter().map(|arg| arg.name).collect();
    assert_eq!(args, ["pane"]);
    assert_eq!(argv("pane_focus", json!({ "pane": 3 })), ["pane", "focus", "--", "3"]);
    // And the tools that arrange a tab have no way of naming one that was closed.
    for name in ["tab_move", "tab_pin", "tab_unpin"] {
        let args: Vec<&str> = tool(name).args.iter().map(|arg| arg.name).collect();
        assert!(args.iter().all(|arg| ["pane", "toward"].contains(arg)), "{name}: {args:?}");
    }
}
