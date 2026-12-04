//! Tests only: the tools of the project and of publishing (`project_tools`, `publish_tools`): which level of tools has each,
//! what command each is, what each refuses before anything is run, how much each gives back, and what an agent that gives
//! them odd arguments is told. The writing ones are never run for real here: `Fake` is the runner, and what is run for
//! real is in the tests of `project`, `gitops` and `worktree`, and in the script `tools_more_gui.sh`.

use super::*;

// `thread_read` (build58_at_past_thread) is the last of the project's tools that only look; the pins below that count them are mended to it.
const READS: [&str; 6] = ["worktree_list", "git_status", "git_diff", "project_files", "project_read", "thread_read"];
const TASKS: [&str; 2] = ["worktree_new", "worktree_archive"];
const PUBLISH: [&str; 4] = ["git_commit", "git_push", "pr_create", "checks"];

fn all() -> Options {
    Options::parse(&words(&["--all"])).unwrap()
}

fn names(options: &Options) -> Vec<&'static str> {
    server(options, &Fake::saying("")).tools().iter().map(|tool| tool.name).collect()
}

/// What each level of tools (`cursio acp --tools`, `chat_tools`) starts `cursio mcp` as gives.
fn level(level: crate::config::ChatTools) -> Vec<&'static str> {
    let words: Vec<String> = level.serve().unwrap().iter().map(|word| word.to_string()).collect();
    names(&Options::parse(&words).unwrap())
}

fn ask_for(server: &Server, tool: &str, arguments: Value) -> Value {
    ask(server, json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": arguments } })).unwrap()
}

/// The arguments of a call that has one argument.
fn with(key: &str, value: Value) -> Value {
    let mut given = Map::new();
    given.insert(key.to_string(), value);
    Value::Object(given)
}

fn call_of(name: &str, arguments: Value) -> Result<Call, String> {
    comes_to(name, arguments, &all())
}

#[test]
fn each_level_has_what_it_should_and_the_writing_tools_are_not_in_the_lower_ones() {
    use crate::config::ChatTools;
    let (read, panes, every) = (level(ChatTools::Read), level(ChatTools::Panes), level(ChatTools::All));
    assert!(read.iter().all(|tool| panes.contains(tool)) && panes.iter().all(|tool| every.contains(tool)));
    // What looks at the project is there from the first level that has tools at all.
    for tool in READS {
        assert!(read.contains(&tool) && panes.contains(&tool) && every.contains(&tool), "{tool}");
    }
    // What makes and takes away tasks is for the panes' level, and not for a chat that was only let look.
    for tool in TASKS {
        assert!(!read.contains(&tool) && panes.contains(&tool) && every.contains(&tool), "{tool}");
    }
    // What commits, pushes and opens pull requests (and reads the checks, which goes to the remote) is for all of it.
    for tool in PUBLISH {
        assert!(!read.contains(&tool) && !panes.contains(&tool) && every.contains(&tool), "{tool}");
    }
    // Mended in build145 (t7) to the new fact: `machines` only looks, so the first level has it as well, and the panes' that only look are one more (13).
    assert_eq!(read.len(), 13 + READS.len(), "the panes' and the browser's that only look, and the project's: {read:?}");
    // The listing of `cursio mcp tools` says which level has each.
    for tool in all_tools(&all()) {
        let first = if read.contains(&tool.name) {
            "read"
        } else if panes.contains(&tool.name) {
            "panes"
        } else {
            "all"
        };
        assert_eq!(tool.level(), first, "{}", tool.name);
    }
    // Every writing tool of the project says that it does, and the one that only reads from the remote says it goes there.
    let tools = all_tools(&all());
    let tool = |name: &str| tools.iter().find(|tool| tool.name == name).unwrap();
    for name in TASKS.into_iter().chain(["git_commit", "git_push", "pr_create"]) {
        assert_eq!(tool(name).effect, Effect::Does, "{name}");
    }
    for name in READS.into_iter().chain(["checks"]) {
        assert_eq!(tool(name).effect, Effect::Reads, "{name}");
    }
    for name in ["git_push", "pr_create", "checks"] {
        assert!(tool(name).web, "{name} goes to the remote");
    }
    assert!(!tool("git_commit").web && !tool("project_read").web);
}

#[test]
fn a_tool_of_a_higher_level_is_refused_in_a_sentence_and_nothing_is_run() {
    let fake = Fake::saying("ran");
    let given = json!({ "name": "x", "message": "m", "paths": ["a"], "title": "t" });
    let usual = server(&Options::default(), &fake);
    for tool in PUBLISH {
        let refused = ask_for(&usual, tool, given.clone());
        assert_eq!(refused["error"]["code"], -32602, "{tool}");
        let said = refused["error"]["message"].as_str().unwrap();
        assert!(said.starts_with(&format!("{tool} is not one of this server's tools")) && said.contains("`all` level"), "{said}");
    }
    let looking = server(&Options::parse(&words(&["--read-only"])).unwrap(), &fake);
    for tool in TASKS {
        let refused = ask_for(&looking, tool, given.clone());
        let said = refused["error"]["message"].as_str().unwrap();
        assert!(said.contains("read-only") && said.contains(tool), "{said}");
    }
    // Everything and read only: what only looks at the remote is there, and what puts anything on it is not.
    let watching = server(&Options::parse(&words(&["--all", "--read-only"])).unwrap(), &fake);
    assert!(watching.tools().iter().any(|tool| tool.name == "checks"));
    for tool in ["git_commit", "git_push", "pr_create", "worktree_new"] {
        let refused = ask_for(&watching, tool, given.clone());
        assert!(refused["error"]["message"].as_str().unwrap().contains("read-only"), "{tool}: {refused}");
    }
    assert!(fake.calls().is_empty(), "{:?}", fake.calls());
    // A name that is no tool's is only not there.
    assert_eq!(ask_for(&usual, "git_nothing", json!({}))["error"]["message"], "no tool git_nothing");
}

#[test]
fn the_project_tools_take_what_they_list_and_nothing_else() {
    for tool in all_tools(&all()).iter().filter(|tool| matches!(tool.group, Group::Project | Group::Publish)) {
        assert!(tool.strict, "{}", tool.name);
        let listed = tool.listed();
        assert_eq!(listed["inputSchema"]["additionalProperties"], false, "{}", tool.name);
        let properties = listed["inputSchema"]["properties"].as_object().unwrap();
        // Mended to the new fact (build58_at_past_thread): `thread_read` is about the project of the pane that runs it and nothing else, so it
        // has neither a `project` nor a `machine` for an agent to name (the server puts the pane in); every other tool has both.
        let own = tool.name == "thread_read";
        assert_eq!(properties.contains_key("project") || properties.contains_key("machine"), !own, "{}", tool.name);
        assert!(own || properties.contains_key("project") && properties.contains_key("machine"), "{}", tool.name);
        // No tool is given a folder of its own to be about, or a way round what it keeps from.
        for never in ["root", "cwd", "folder", "dir", "repo", "force", "no_verify", "amend", "yes", "args", "flags"] {
            assert!(!properties.contains_key(never), "{} takes {never}", tool.name);
        }
        let wrong = tool.take(&json!({ "bogus": 1 })).err().expect("an argument that is not listed is refused");
        // `checks` lists `wait` and `timeout` between the two (build63, `cursio git checks --wait`: a deliberate change of this pin, mended to the
        // new fact at the round r104 and not loosened); `thread_read` names `session` and `tail` and no project (build58_at_past_thread); every
        // other tool names just `project` and `machine`.
        let takes = if own {
            "session, tail"
        } else if tool.name == "checks" {
            "project, wait, timeout, machine"
        } else {
            "project, machine"
        };
        assert!(wrong.contains("is not an argument of this tool") && wrong.contains(takes), "{}: {wrong}", tool.name);
        // And what it needs is needed.
        for needed in listed["inputSchema"]["required"].as_array().into_iter().flatten() {
            let missing = tool.take(&json!({})).err().expect("a needed argument is needed");
            assert!(missing.contains("is needed"), "{}: {missing} ({needed})", tool.name);
        }
    }
    // The tools from before let a word that is not theirs be, as they did.
    let old = all_tools(&all());
    let pane_list = old.iter().find(|tool| tool.name == "pane_list").unwrap();
    assert!(!pane_list.strict && pane_list.take(&json!({ "bogus": 1 })).is_ok());
    assert!(pane_list.listed()["inputSchema"].get("additionalProperties").is_none());
}

#[test]
fn a_tool_of_the_project_is_the_command_that_it_stands_for() {
    let table: Vec<(&str, Value, Vec<&str>)> = vec![
        ("worktree_list", json!({}), vec!["worktree", "list", "--json"]),
        ("worktree_list", json!({ "project": 3, "machine": "devbox" }), vec!["worktree", "list", "--json", "--machine", "devbox", "--pane", "3"]),
        ("worktree_new", json!({ "name": "fix login" }), vec!["worktree", "new", "--json", "--no-setup", "--", "fix login"]),
        (
            "worktree_new",
            json!({ "name": "fix login", "base": "main", "agent": "claude", "setup": true }),
            vec!["worktree", "new", "--json", "--base", "main", "--agent", "claude", "--setup", "--", "fix login"],
        ),
        (
            "worktree_new",
            json!({ "name": "fix login", "agent": "claude", "prompt": "fix the bug", "wait": true, "timeout": 45 }),
            vec![
                "worktree", "new", "--json", "--agent", "claude", "--wait", "--prompt", "fix the bug", "--timeout", "45",
                "--no-setup", "--", "fix login",
            ],
        ),
        // Without an agent there is nothing to give a prompt to or wait for.
        (
            "worktree_new",
            json!({ "name": "fix login", "prompt": "fix the bug", "wait": true }),
            vec!["worktree", "new", "--json", "--no-setup", "--", "fix login"],
        ),
        ("worktree_new", json!({ "name": "-x", "setup": "no" }), vec!["worktree", "new", "--json", "--no-setup", "--", "-x"]),
        ("worktree_archive", json!({ "name": "fix-login" }), vec!["worktree", "archive", "--json", "--", "fix-login"]),
        ("git_status", json!({}), vec!["git", "status"]),
        ("git_status", json!({ "project": "api" }), vec!["git", "status", "--pane", "api"]),
        ("git_diff", json!({}), vec!["git", "diff", "--max", "60000"]),
        ("git_diff", json!({ "staged": true, "path": "src/a.rs" }), vec!["git", "diff", "--max", "60000", "--staged", "--", "src/a.rs"]),
        ("project_files", json!({}), vec!["project", "files"]),
        ("project_files", json!({ "path": "src", "limit": 99999 }), vec!["project", "files", "--limit", "1000", "--", "src"]),
        ("project_files", json!({ "find": "mcp", "limit": "5" }), vec!["project", "files", "--find", "mcp", "--limit", "5"]),
        ("project_read", json!({ "path": "src/main.rs" }), vec!["project", "read", "--", "src/main.rs"]),
        (
            "project_read",
            json!({ "path": "src/main.rs", "from": 10, "to": "20", "machine": "m" }),
            vec!["project", "read", "--machine", "m", "--from", "10", "--to", "20", "--", "src/main.rs"],
        ),
        ("git_commit", json!({ "message": "fix", "paths": ["a.rs", "b/c.rs"] }), vec!["git", "commit", "-F", "-", "--", "a.rs", "b/c.rs"]),
        ("git_commit", json!({ "message": "fix", "paths": "a.rs" }), vec!["git", "commit", "-F", "-", "--", "a.rs"]),
        ("git_push", json!({}), vec!["git", "push"]),
        ("git_push", json!({ "set_upstream": true }), vec!["git", "push", "--set-upstream"]),
        ("pr_create", json!({ "title": "T" }), vec!["git", "pr", "create", "--title", "T"]),
        (
            "pr_create",
            json!({ "title": "T", "base": "main", "draft": true, "body": "B" }),
            vec!["git", "pr", "create", "--title", "T", "--base", "main", "--draft", "--body-file", "-"],
        ),
        ("checks", json!({ "project": 2 }), vec!["git", "checks", "--pane", "2"]),
    ];
    for (tool, given, wanted) in table {
        let call = call_of(tool, given.clone()).unwrap_or_else(|why| panic!("{tool} {given}: {why}"));
        assert_eq!(call.argv, wanted, "{tool} {given}");
    }
    // What is long goes in on standard input, whatever it looks like, and never as an argument.
    let commit = call_of("git_commit", json!({ "message": "--no-verify\n\nand more", "paths": ["a"] })).unwrap();
    assert_eq!(commit.stdin.as_deref(), Some("--no-verify\n\nand more"));
    assert!(!commit.argv.iter().any(|word| word.contains("no-verify")), "{:?}", commit.argv);
    let pr = call_of("pr_create", json!({ "title": "-x", "body": "# Body" })).unwrap();
    assert_eq!((pr.stdin.as_deref(), pr.argv[4].as_str()), (Some("# Body"), "-x"));
    assert_eq!(call_of("pr_create", json!({ "title": "T" })).unwrap().stdin, None);
    // How long each is let take, and how much of it an agent is given.
    let limit = |tool: &str, given: Value| call_of(tool, given).unwrap().limit.as_secs();
    assert_eq!(limit("worktree_new", json!({ "name": "x" })), 150);
    assert_eq!(limit("worktree_new", json!({ "name": "x", "setup": true })), 660);
    assert_eq!(limit("git_commit", json!({ "message": "m", "paths": ["a"] })), 330);
    let read = call_of("project_read", json!({ "path": "a" })).unwrap();
    assert!(read.verbatim && read.most == READ_SHOWN, "a file is given as it is, up to its own bound");
    let diff = call_of("git_diff", json!({})).unwrap();
    assert!(diff.verbatim && diff.most == DIFF_SHOWN);
    assert!(!call_of("git_status", json!({})).unwrap().verbatim);
    // Nothing a tool is asked can have it skip a hook, force a push or throw work away: none of those words is anywhere.
    // A tool that must be given an argument needs it here: `thread_read` wants a session id (mended to the new tool).
    let anything = json!({ "name": "x", "message": "m", "paths": ["a"], "title": "t", "path": "a", "staged": true, "set_upstream": true, "draft": true, "session": "abc-1" });
    for tool in all_tools(&all()).iter().filter(|tool| matches!(tool.group, Group::Project | Group::Publish)) {
        let given: Value = tool.args.iter().filter_map(|arg| anything.get(arg.name).map(|value| (arg.name.to_string(), value.clone()))).collect::<Map<_, _>>().into();
        let call = call_of(tool.name, given).unwrap();
        for word in ["--no-verify", "-n", "--force", "--force-with-lease", "-f", "--amend", "--yes", "--hard", "--tools", "acp"] {
            assert!(!call.argv.iter().any(|argv| argv == word), "{}: {word} in {:?}", tool.name, call.argv);
        }
    }
    let tools = all_tools(&all());
    let worktree_new = tools.iter().find(|t| t.name == "worktree_new").unwrap();
    // build44_helpers_apart mended the three pins below to the NEW fact: `agent_start` gives a worker that may write a Worktree of its own, so
    // the words say that (and `same_folder` takes it back) and no longer tell the Manager to make one with worktree_new.
    assert!(
        worktree_new.about.contains("`agent_start` already gives a worker that may write a Worktree of its own")
            && worktree_new.about.contains("this makes a Task that you name"),
        "{}",
        worktree_new.about
    );
    let agent_start = tools.iter().find(|t| t.name == "agent_start").unwrap();
    let cwd_arg = agent_start.args.iter().find(|a| a.name == "cwd").unwrap();
    assert!(
        cwd_arg.about.contains("Worktree of its own") && cwd_arg.about.contains("unless `same_folder` is true"),
        "{}",
        cwd_arg.about
    );
    let inst = server(&all(), &Fake::saying("")).instructions();
    // MENDED to the new fact (`pack_agents_one_briefing_1128`): where a helper that may write works is told ONCE, by the briefing that the instructions begin with (the fact `Act`);
    // the paragraph under it keeps what is about the tool (the Task and its branch), and no longer says the same in other words.
    let act = crate::briefing::fact_words(crate::briefing::Fact::Act, crate::briefing::Surface::Either);
    assert_eq!(inst.matches(&act).count(), 1, "{inst}");
    assert!(inst.contains("a Task on the Board") && inst.contains("on a branch cursio/NAME"), "{inst}");
    assert!(!inst.contains("when agent_start starts it"), "the paragraph says it a second time: {inst}");
}

#[test]
fn what_a_tool_is_given_that_is_wrong_is_refused_before_anything_is_run() {
    let fake = Fake::saying("ran");
    let server = server(&all(), &fake);
    // A path that goes up, or has what no path has, or is too long.
    let long = "x".repeat(1001);
    for bad in ["../x", "a/../../b", "src/..", "..", "a/b/../../../c", "a\0b", "a\nb", "a\u{1b}[0m", long.as_str()] {
        for tool in ["project_read", "project_files", "git_diff"] {
            let answer = call_tool(&server, tool, with("path", json!(bad)));
            assert_eq!(answer["result"]["isError"], true, "{tool} {bad:?}");
        }
        let committed = call_tool(&server, "git_commit", json!({ "message": "m", "paths": ["ok.rs", bad] }));
        assert_eq!(committed["result"]["isError"], true, "{bad:?}");
    }
    let said = text_of(&call_tool(&server, "project_read", json!({ "path": "../secret" })));
    assert!(said.starts_with("project_read: path goes up with `..`"), "{said}");
    // The numbers are line numbers and counts: from 1, and in order.
    for given in [json!({ "path": "a", "from": 0 }), json!({ "path": "a", "from": -3 }), json!({ "path": "a", "from": 5, "to": 4 }), json!({ "path": "a", "to": 0 })] {
        assert_eq!(call_tool(&server, "project_read", given.clone())["result"]["isError"], true, "{given}");
    }
    assert_eq!(call_tool(&server, "project_files", json!({ "limit": 0 }))["result"]["isError"], true);
    assert_eq!(call_tool(&server, "project_files", json!({ "path": "a", "find": "b" }))["result"]["isError"], true);
    // A commit names what it commits, says what it is, and is of a size that makes sense.
    let paths: Vec<String> = (0..201).map(|n| format!("f{n}")).collect();
    for given in [
        json!({ "message": "m" }),
        json!({ "message": "m", "paths": [] }),
        json!({ "message": "m", "paths": paths }),
        json!({ "message": "  \n ", "paths": ["a"] }),
        json!({ "message": "m\0", "paths": ["a"] }),
        json!({ "message": "x".repeat(20_001), "paths": ["a"] }),
        json!({ "message": "m", "paths": [""] }),
    ] {
        assert_eq!(call_tool(&server, "git_commit", given.clone())["result"]["isError"], true, "{given}");
    }
    // A pull request has a one-line title, and a base that is a branch and not an option.
    for given in [json!({}), json!({ "title": "a\nb" }), json!({ "title": "t", "base": "--help" }), json!({ "title": "t", "base": "a b" }), json!({ "title": "t", "body": "a\0" })] {
        assert_eq!(call_tool(&server, "pr_create", given.clone())["result"]["isError"], true, "{given}");
    }
    // A task has a name, a base that is a branch, and an agent that is a word.
    for given in [json!({}), json!({ "name": "a\nb" }), json!({ "name": "x", "base": "-D" }), json!({ "name": "x", "agent": "a\nb" }), json!({ "name": "x".repeat(101) })] {
        assert_eq!(call_tool(&server, "worktree_new", given.clone())["result"]["isError"], true, "{given}");
    }
    assert_eq!(call_tool(&server, "worktree_archive", json!({}))["result"]["isError"], true);
    // Nothing was run for any of that.
    assert!(fake.calls().is_empty(), "{:?}", fake.calls());
    // A blank path is no path: the root is what is meant.
    assert_eq!(call_tool(&server, "project_files", json!({ "path": "  " }))["result"]["isError"], false);
    assert_eq!(fake.calls().last().unwrap().argv, ["project", "files"]);
}

#[test]
fn a_project_tool_is_about_the_project_of_the_pane_it_runs_in_unless_it_is_told_another() {
    let fake = Fake::saying("ok");
    let in_seven = Server::new(&all(), Box::new(Arc::clone(&fake))).in_pane(Some(7));
    for given in [json!({}), json!({ "project": "9" }), json!({ "project": "  " }), json!({ "machine": "devbox" })] {
        assert_eq!(call_tool(&in_seven, "git_status", given.clone())["result"]["isError"], false, "{given}");
    }
    assert_eq!(call_tool(&server(&all(), &fake), "git_status", json!({}))["result"]["isError"], false);
    let calls = fake.calls();
    assert_eq!(calls[0].argv, ["git", "status", "--pane", "7"]);
    assert_eq!(calls[1].argv, ["git", "status", "--pane", "9"]);
    assert_eq!(calls[2].argv, ["git", "status", "--pane", "7"]);
    // A pane of another computer is numbered by that computer: its project is the one that computer says.
    assert_eq!(calls[3].argv, ["git", "status", "--machine", "devbox"]);
    // And a server that runs in no pane is about the folder that it was started in.
    assert_eq!(calls[4].argv, ["git", "status"]);
    // Every tool has the same (`thread_read` takes no `project` of an agent's: the pane is put in by the server, and its own test, in
    // `thread_read.rs`, says so: mended to the new fact, build58_at_past_thread).
    for tool in all_tools(&all()).iter().filter(|tool| matches!(tool.group, Group::Project | Group::Publish) && tool.name != "thread_read") {
        let given: Value = [("name", json!("x")), ("message", json!("m")), ("paths", json!(["a"])), ("title", json!("t")), ("path", json!("a"))]
            .into_iter()
            .filter(|(key, _)| tool.args.iter().any(|arg| arg.name == *key))
            .map(|(key, value)| (key.to_string(), value))
            .collect::<Map<_, _>>()
            .into();
        let before = fake.calls().len();
        let _ = call_tool(&in_seven, tool.name, given);
        let argv = fake.calls()[before..].iter().find(|call| call.argv[0] != "ps").unwrap().argv.clone();
        assert!(argv.windows(2).any(|pair| pair == ["--pane", "7"]), "{}: {argv:?}", tool.name);
    }
}

#[test]
fn the_task_an_agent_runs_in_is_not_archived_by_it() {
    let listing = json!({ "ok": true, "worktrees": [
        { "kind": "project", "name": "app", "branch": "main", "folder": "/w/app", "panes": [{ "pane": 1 }] },
        { "kind": "task", "name": "fix-login", "branch": "cursio/fix-login", "folder": "/w/app-fix-login", "panes": [{ "pane": 7 }, { "pane": 8 }] },
        { "kind": "task", "name": "other", "branch": "cursio/other", "folder": "/w/app-other", "panes": [] },
    ] })
    .to_string();
    let fake = Fake::giving(move |call| {
        if call.argv.get(1).map(String::as_str) == Some("list") { outcome(0, &listing, "") } else { outcome(0, "{\"ok\":true}", "") }
    });
    let in_seven = Server::new(&all(), Box::new(Arc::clone(&fake))).in_pane(Some(7));
    for name in ["fix-login", "cursio/fix-login", "/w/app-fix-login"] {
        let refused = call_tool(&in_seven, "worktree_archive", json!({ "name": name }));
        assert_eq!(refused["result"]["isError"], true, "{name}");
        let said = text_of(&refused);
        assert!(said.starts_with("worktree_archive: ") && said.contains("the task that you run in") && said.contains("pane 7"), "{said}");
    }
    assert!(fake.calls().iter().all(|call| call.argv[..2] == ["worktree", "list"]), "only the list was asked: {:?}", fake.calls());
    // Another task is archived (the command itself says whether it may be), and so is one named by a project that is not its own.
    let other = call_tool(&in_seven, "worktree_archive", json!({ "name": "other" }));
    assert_eq!(other["result"]["isError"], false);
    assert_eq!(fake.calls().last().unwrap().argv, ["worktree", "archive", "--json", "--pane", "7", "--", "other"]);
    // On another computer the pane's number is that computer's, and a server in no pane has none to keep from.
    let there = call_tool(&in_seven, "worktree_archive", json!({ "name": "fix-login", "machine": "devbox" }));
    assert_eq!(there["result"]["isError"], false, "{}", text_of(&there));
    let nowhere = server(&all(), &fake);
    assert_eq!(call_tool(&nowhere, "worktree_archive", json!({ "name": "fix-login" }))["result"]["isError"], false);
    // Where the tasks cannot be listed, the command is left to say what it makes of it.
    let blind = Fake::giving(|call| if call.argv[1] == "list" { outcome(1, "", "no session server") } else { outcome(0, "{\"ok\":true}", "") });
    let in_seven = Server::new(&all(), Box::new(Arc::clone(&blind))).in_pane(Some(7));
    assert_eq!(call_tool(&in_seven, "worktree_archive", json!({ "name": "fix-login" }))["result"]["isError"], false);
}

#[test]
fn a_file_is_given_as_it_is_up_to_its_own_bound_and_a_diff_up_to_its_own() {
    let text = "  indented first line\ncursio: the file's own words, not an error\n{\"ok\":false,\"message\":\"the file's\"}\n\n";
    let answer = call_tool(&server(&all(), &Fake::saying(text)), "project_read", json!({ "path": "a.txt" }));
    assert_eq!((text_of(&answer), answer["result"]["isError"].clone()), (text.to_string(), json!(false)), "nothing is trimmed or taken for an error");
    // More than the usual bound is given whole, up to the file's own.
    let big = "x".repeat(210_000);
    assert_eq!(text_of(&call_tool(&server(&all(), &Fake::saying(&big)), "project_read", json!({ "path": "big" }))).len(), 210_000);
    let huge = "y".repeat(READ_SHOWN + 50);
    let cut = text_of(&call_tool(&server(&all(), &Fake::saying(&huge)), "project_read", json!({ "path": "huge" })));
    assert!(cut.ends_with("50 more characters; ask for less)") && cut.starts_with("yyy"), "{}", &cut[cut.len() - 60..]);
    // A diff is given up to its own, which has room for the line that says the command cut it.
    let diff = format!("{}\n[cut here: the whole diff is 99999 bytes. Ask for one path to see the rest.]\n", "z".repeat(DIFF_BYTES - 1));
    let whole = text_of(&call_tool(&server(&all(), &Fake::saying(&diff)), "git_diff", json!({})));
    assert_eq!(whole, diff);
    const { assert!(DIFF_SHOWN > DIFF_BYTES && DIFF_SHOWN < MOST_TEXT + 10_000) };
    // What is not read as it is keeps the usual bound.
    let long = "w".repeat(MOST_TEXT + 5);
    let cut = text_of(&call_tool(&server(&all(), &Fake::saying(&long)), "git_status", json!({})));
    assert!(cut.ends_with("5 more characters; ask for less)"), "{}", &cut[cut.len() - 40..]);
    // What went wrong is a sentence, whatever the command wrote it as.
    for (out, err, wanted) in [
        ("", "cursio git: this folder is not a git repository\n", "this folder is not a git repository"),
        ("", "cursio: a.txt: it is not a text file (8 bytes): its contents are not shown\n", "a.txt: it is not a text file (8 bytes): its contents are not shown"),
        ("{\"ok\":false,\"message\":\"nothing is staged, so there is nothing to commit\"}\n", "", "nothing is staged, so there is nothing to commit"),
        ("{\"ok\":false,\"kept\":true,\"message\":\"x: kept, nothing was taken away: 2 files with changes\"}", "", "x: kept, nothing was taken away: 2 files with changes"),
    ] {
        let (out, err) = (out.to_string(), err.to_string());
        let fake = Fake::giving(move |_| outcome(1, &out, &err));
        let answer = call_tool(&server(&all(), &fake), "git_status", json!({}));
        assert_eq!((text_of(&answer), answer["result"]["isError"].clone()), (wanted.to_string(), json!(true)));
    }
}

#[test]
fn what_a_command_says_is_made_plain_without_losing_what_is_not_the_program_name() {
    assert_eq!(plain("cursio git: this folder is not a git repository\n"), "this folder is not a git repository");
    assert_eq!(plain("cursio project: x"), "x");
    assert_eq!(plain("cursio: no pane is called nobody"), "no pane is called nobody");
    assert_eq!(plain("cursio is a program: here"), "cursio is a program: here");
    assert_eq!(plain("{\"ok\":false,\"error\":{\"kind\":\"no_git\"},\"message\":\"git is not installed\"}"), "git is not installed");
    assert_eq!(plain("{\"ok\":false}"), "{\"ok\":false}");
    assert_eq!(plain("{\"ok\":true,\"message\":\"fine\"}"), "{\"ok\":true,\"message\":\"fine\"}");
    assert_eq!(plain("  padded \n"), "padded");
}

#[test]
fn the_server_tells_an_agent_about_the_tools_it_has_and_only_those() {
    let fake = Fake::saying("");
    let said = |options: &Options| server(options, &fake).instructions();
    let usual = said(&Options::default());
    assert!(usual.contains("git_status") && usual.contains("worktree_new") && usual.contains("not the user's word"), "{usual}");
    assert!(!usual.contains("git_commit"), "publishing is not mentioned to an agent that does not have it");
    let everything = said(&all());
    assert!(everything.contains("git_commit") && everything.contains("pr_create") && everything.contains("do not expect a failing hook to be skipped"));
    assert!(!said(&Options::parse(&words(&["--panes"])).unwrap()).contains("git_status"));
}

// ---- odd arguments ----

/// What an agent that is confused, careless or hostile might give for any argument.
fn odd() -> Vec<Value> {
    vec![
        json!(null),
        json!(true),
        json!(false),
        json!(0),
        json!(-1),
        json!(1),
        json!(2.5),
        json!(1e308),
        json!(-1e308),
        json!(u64::MAX),
        json!(i64::MIN),
        json!(f64::MAX),
        json!(""),
        json!(" "),
        json!("\0"),
        json!("a\0b"),
        json!("\n"),
        json!("\r\n"),
        json!("--"),
        json!("-"),
        json!("--no-verify"),
        json!("--force"),
        json!("-rf"),
        json!("../.."),
        json!("/etc/passwd"),
        json!("~"),
        json!("$(id)"),
        json!("`id`"),
        json!("a;b && c"),
        json!("*"),
        json!(":(top,glob)*"),
        json!("e\u{301}\u{301}\u{301}"),
        json!("\u{202e}gpj.exe"),
        json!("\u{feff}bom"),
        json!("🙂".repeat(300)),
        json!("x".repeat(70_000)),
        json!("NaN"),
        json!("1e999"),
        json!("[5]"),
        json!(" 12 "),
        json!("true"),
        json!([]),
        json!(["a"]),
        json!([1, null, { "a": 1 }]),
        json!([["nested"]]),
        json!([""]),
        json!(["--no-verify", "a\0b"]),
        json!({}),
        json!({ "a": [1, 2, 3] }),
    ]
}

/// What each tool needs to be called at all.
fn good() -> Map<String, Value> {
    let mut given = Map::new();
    for (key, value) in [("name", json!("task")), ("message", json!("a message")), ("paths", json!(["a.rs"])), ("title", json!("a title")), ("path", json!("a.rs"))] {
        given.insert(key.to_string(), value);
    }
    given
}

/// What was run must keep to the rules whatever it was given: no word that could skip a hook, force, or throw work away is
/// an option; nothing has a NUL; a path is after the `--` that ends the options.
fn kept_to_the_rules(tool: &str, given: &Value, calls: &[Call]) {
    const VALUED: [&str; 13] = [
        "--machine",
        "--pane",
        "--base",
        "--agent",
        "--prompt",
        "--timeout",
        "--find",
        "--limit",
        "--from",
        "--to",
        "--max",
        "--title",
        "--body-file",
    ];
    const NEVER: [&str; 12] = ["--no-verify", "-n", "--force", "--force-with-lease", "-f", "--amend", "--yes", "--hard", "-D", "--delete", "--mirror", "--tools"];
    assert!(calls.len() <= 2, "{tool} {given}: {} commands", calls.len());
    for call in calls {
        let stops = call.argv.iter().position(|word| word == "--").unwrap_or(call.argv.len());
        let mut skip = false;
        for word in &call.argv[..stops] {
            assert!(!word.contains('\0'), "{tool} {given}: a NUL in {:?}", call.argv);
            if std::mem::take(&mut skip) {
                continue;
            }
            skip = VALUED.contains(&word.as_str()) || word == "-F";
            assert!(!NEVER.contains(&word.as_str()), "{tool} {given}: {word} in {:?}", call.argv);
        }
        assert!(call.argv.iter().all(|word| !word.contains('\0')) && call.stdin.as_deref().is_none_or(|stdin| !stdin.contains('\0')), "{tool} {given}");
        // What names a file or a task is after the `--` that ends the options, wherever else the same word stands.
        for key in ["path", "paths", "name"] {
            let named: Vec<&str> = match given.get(key) {
                Some(Value::String(word)) => vec![word.as_str()],
                Some(Value::Array(items)) => items.iter().filter_map(Value::as_str).collect(),
                _ => Vec::new(),
            };
            for word in named.into_iter().filter(|word| !word.is_empty()) {
                if let Some(at) = call.argv.iter().rposition(|argv| argv == word) {
                    assert!(at > stops, "{tool} {given}: {word:?} is not after `--` in {:?}", call.argv);
                }
            }
        }
    }
}

#[test]
fn every_argument_of_every_tool_is_given_odd_values_and_what_is_run_keeps_to_the_rules() {
    let fake = Fake::saying("fine");
    let in_seven = Server::new(&all(), Box::new(Arc::clone(&fake))).in_pane(Some(7));
    let tools = all_tools(&all());
    let mut asked = 0;
    for tool in tools.iter().filter(|tool| matches!(tool.group, Group::Project | Group::Publish)) {
        for arg in &tool.args {
            for value in odd() {
                let mut given = good();
                given.insert(arg.name.to_string(), value);
                let given = Value::Object(given);
                let before = fake.calls().len();
                let answer = ask_for(&in_seven, tool.name, given.clone());
                asked += 1;
                // An answer that is a tool's, with a text, or one of the protocol's: never none, never a panic.
                if answer.get("error").is_some() {
                    assert_eq!(answer["error"]["code"], -32602, "{}", answer["error"]);
                } else {
                    assert!(answer["result"]["isError"].is_boolean(), "{} {given}", tool.name);
                    assert!(answer["result"]["content"][0]["text"].is_string(), "{} {given}", tool.name);
                }
                kept_to_the_rules(tool.name, &given, &fake.calls()[before..]);
            }
        }
    }
    assert!(asked > 600, "{asked}");
}

#[test]
fn tools_given_two_or_three_odd_arguments_at_once_keep_to_the_rules_too() {
    // A fixed sequence of numbers (xorshift): the same run every time, and different pairs each step.
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = move |below: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % below as u64) as usize
    };
    let fake = Fake::saying("fine");
    let in_seven = Server::new(&all(), Box::new(Arc::clone(&fake))).in_pane(Some(7));
    let tools: Vec<Tool> = all_tools(&all()).into_iter().filter(|tool| matches!(tool.group, Group::Project | Group::Publish)).collect();
    let values = odd();
    for _ in 0..1500 {
        let tool = &tools[next(tools.len())];
        let mut given = good();
        for _ in 0..1 + next(3) {
            given.insert(tool.args[next(tool.args.len())].name.to_string(), values[next(values.len())].clone());
        }
        // Names that are not the tool's are given too.
        if next(4) == 0 {
            given.insert(["force", "root", "cwd", "no_verify"][next(4)].to_string(), json!(true));
        }
        let given = Value::Object(given);
        let before = fake.calls().len();
        let answer = ask_for(&in_seven, tool.name, given.clone());
        assert!(answer.get("error").is_some() || answer["result"]["isError"].is_boolean(), "{} {given}", tool.name);
        kept_to_the_rules(tool.name, &given, &fake.calls()[before..]);
    }
}

#[test]
fn what_is_not_an_object_is_refused_for_every_tool() {
    let fake = Fake::saying("fine");
    let server = server(&all(), &fake);
    for tool in all_tools(&all()) {
        for arguments in [json!([]), json!("text"), json!(5), json!(true)] {
            let answer = ask_for(&server, tool.name, arguments.clone());
            assert_eq!(answer["result"]["isError"], true, "{} {arguments}", tool.name);
            assert!(text_of(&answer).contains("the arguments should be an object"), "{}", text_of(&answer));
        }
    }
    assert!(fake.calls().is_empty());
}
