//! The tools that a program in a pane can call, read for what a hostile caller gets (`fix102_security_inbound`, s2): what each tool says it is
//! to a client that decides by it, that each level of tools gives what its card says and no more, and that nothing an agent says is put where
//! the command it becomes could take it for an option.

use super::*;
use crate::config::ChatTools;

/// Every tool there is.
fn every_tool() -> Vec<Tool> {
    all_tools(&Options::default())
}

fn tool_named(tools: &[Tool], name: &str) -> usize {
    tools.iter().position(|tool| tool.name == name).unwrap_or_else(|| panic!("{name} is not a tool any more"))
}

#[test]
fn every_tool_that_can_start_a_program_or_type_into_one_says_it_does_and_does_not_only_act() {
    // `pane_spawn` runs `run` in a shell and `tab_open` runs each of its `commands`, as `agent_start` runs its command: a client that lets what is not
    // marked destructive through unasked would run code for words that an agent only read in a page.
    let tools = every_tool();
    for name in [
        "pane_spawn", "tab_open", "agent_start", "worktree_new", "browser_eval", "pane_send", "pane_keys", "agent_prompt", "agent_answer",
    ] {
        let tool = &tools[tool_named(&tools, name)];
        assert_eq!(tool.effect, Effect::Does, "{name} can run code or type into a program");
        let listed = tool.listed();
        assert_eq!(listed["annotations"]["destructiveHint"], true, "{name}");
        assert_eq!(listed["annotations"]["readOnlyHint"], false, "{name}");
    }
}

/// What `cursio mcp` is given at a level of `chat_tools`: the tools that its words make.
fn given_at(level: ChatTools) -> Vec<Tool> {
    let words: Vec<String> = level.serve().expect("a level that gives tools").iter().map(|word| word.to_string()).collect();
    let options = Options::parse(&words).expect("the words of a level are options");
    let server = Server::new(&options, Box::new(NoRunner));
    let names: Vec<&str> = server.tools().iter().map(|tool| tool.name).collect();
    every_tool().into_iter().filter(|tool| names.contains(&tool.name)).collect()
}

#[test]
fn each_level_of_chat_tools_gives_the_tools_its_card_says_and_no_more() {
    let (read, panes, all) = (given_at(ChatTools::Read), given_at(ChatTools::Panes), given_at(ChatTools::All));
    let names = |tools: &[Tool]| -> Vec<&'static str> { tools.iter().map(|tool| tool.name).collect() };
    // `read` looks and touches nothing, in any group that the usual tools have, and has neither the screen nor what publishes.
    assert!(read.iter().all(|tool| tool.effect == Effect::Reads), "a tool at `read` that acts: {:?}", names(&read));
    assert!(read.iter().all(|tool| tool.group.usual()), "the screen or the publishing at `read`");
    for name in ["pane_list", "pane_read", "project_read", "git_diff", "browser_text"] {
        assert!(names(&read).contains(&name), "{name} is a look");
    }
    for name in ["pane_send", "pane_spawn", "agent_start", "tab_open", "browser_open", "browser_eval", "worktree_new", "worktree_archive"] {
        assert!(!names(&read).contains(&name), "{name} is not a look");
    }
    // `panes` is the panes, the browser, the project and the plugins, with the acts: and still not the screen and not what publishes.
    assert!(panes.iter().all(|tool| tool.group.usual()), "the screen or the publishing at `panes`: {:?}", names(&panes));
    for name in ["pane_send", "pane_spawn", "agent_start", "tab_open", "browser_open", "worktree_new"] {
        assert!(names(&panes).contains(&name), "{name} is among the panes' tools");
    }
    for name in ["git_commit", "git_push", "pr_create", "screen_click", "screen_type", "screen_key", "screen_press"] {
        assert!(!names(&panes).contains(&name), "{name} is only given at `all`");
        assert!(names(&all).contains(&name), "{name} is given at `all`");
    }
    // The level that a tool says it first has is the one where it is.
    for tool in every_tool() {
        let (in_read, in_panes, in_all) =
            (names(&read).contains(&tool.name), names(&panes).contains(&tool.name), names(&all).contains(&tool.name));
        let first = if in_read { "read" } else if in_panes { "panes" } else if in_all { "all" } else { "none" };
        assert_eq!(tool.level(), first, "{}", tool.name);
    }
}

/// What a tool is given when nothing hostile is in it: enough for every tool to make its command.
fn benign(arg: &Arg) -> Value {
    match arg.kind {
        Kind::Text => json!("ok"),
        Kind::Whole | Kind::Number => json!(1),
        Kind::Yes => json!(false),
        Kind::List => json!(["ok"]),
        Kind::Pick(options) => json!(options[0]),
        Kind::Records(fields) => json!([{ fields[0]: "ok" }]),
    }
}

#[test]
fn nothing_an_agent_says_is_put_where_the_command_could_take_it_for_an_option() {
    const HOSTILE: &str = "--hostile";
    let mut looked_at = 0;
    for tool in every_tool() {
        for hostile in tool.args.iter().filter(|arg| matches!(arg.kind, Kind::Text | Kind::List)) {
            let mut given = Map::new();
            for arg in &tool.args {
                let value = match (arg.name == hostile.name, arg.kind) {
                    (true, Kind::List) => json!([HOSTILE]),
                    (true, _) => json!(HOSTILE),
                    (false, _) => benign(arg),
                };
                given.insert(arg.name.to_string(), value);
            }
            // A tool that refuses the words has made no command, which is as safe as it gets.
            let Ok(params) = tool.take(&Value::Object(given)) else { continue };
            let Ok(call) = (tool.plan)(&params) else { continue };
            // The place of a picture is a file that the plan makes, and no command is run here to take it away.
            if let Some(picture) = &call.picture {
                crate::testkit::scratch::remove_at_exit(picture.clone());
            }
            for (at, word) in call.argv.iter().enumerate() {
                if word != HOSTILE {
                    continue;
                }
                looked_at += 1;
                let after_two_dashes = call.argv[..at].iter().any(|before| before == "--");
                let value_of_an_option = at > 0 && call.argv[at - 1].starts_with("--") && call.argv[at - 1].len() > 2;
                assert!(
                    after_two_dashes || value_of_an_option,
                    "{}: what {} says reaches the command where it may be taken for an option: {:?}",
                    tool.name,
                    hostile.name,
                    call.argv
                );
            }
        }
    }
    assert!(looked_at >= 30, "only {looked_at} places were looked at: the test is not looking at the tools");
}

#[test]
fn a_path_that_goes_up_or_holds_a_control_character_or_is_long_is_refused_before_a_command_is_made() {
    let tools = every_tool();
    let long = "x".repeat(1001);
    for name in ["project_read", "project_files", "git_diff"] {
        let tool = &tools[tool_named(&tools, name)];
        let plan = |path: &str| tool.take(&json!({ "path": path })).and_then(|params| (tool.plan)(&params));
        for path in ["..", "../x", "a/../b", "a/b/../../../c", "a\nb", "a\u{0}b", "a\u{1b}[31mb", long.as_str()] {
            assert!(plan(path).is_err(), "{name} took {path:?}");
        }
        // What is a path goes through, and a name that begins with a dash goes after the two dashes.
        let call = plan("src/main.rs").unwrap_or_else(|why| panic!("{name} refused a path: {why}"));
        assert_eq!(call.argv.last().map(String::as_str), Some("src/main.rs"));
        let dash = plan("-dash").unwrap_or_else(|why| panic!("{name} refused a name with a dash: {why}"));
        assert_eq!(dash.argv[dash.argv.len() - 2..], ["--", "-dash"], "{name}");
    }
}

#[test]
fn a_name_or_a_branch_that_would_pass_for_an_option_or_holds_a_line_break_is_refused_or_fenced() {
    let tools = every_tool();
    let new = &tools[tool_named(&tools, "worktree_new")];
    let plan = |given: Value| new.take(&given).and_then(|params| (new.plan)(&params));
    assert!(plan(json!({ "name": "ok", "base": "-evil" })).is_err(), "a base that is an option");
    assert!(plan(json!({ "name": "ok", "base": "a b" })).is_err(), "a base with a space");
    assert!(plan(json!({ "name": "a\nb" })).is_err(), "a name with a line break");
    assert!(plan(json!({ "name": "ok", "agent": "claude\nrm" })).is_err(), "an agent with a line break");
    let fenced = plan(json!({ "name": "--force" })).expect("a name is the task's, and is fenced");
    assert_eq!(fenced.argv[fenced.argv.len() - 2..], ["--", "--force"]);
    let archive = &tools[tool_named(&tools, "worktree_archive")];
    let fenced = archive.take(&json!({ "name": "--force" })).and_then(|params| (archive.plan)(&params)).expect("fenced");
    assert_eq!(fenced.argv[fenced.argv.len() - 2..], ["--", "--force"]);
    // And the words that name a profile or an app are never an option either.
    assert!(Options::parse(&["--profile".to_string(), "-x".to_string()]).is_err());
    assert!(Options::parse(&["--screen-only".to_string(), "-x".to_string()]).is_err());
}
