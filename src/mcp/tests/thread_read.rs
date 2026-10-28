//! Tests only: the tool `thread_read` (the last rows of an earlier Thread of the project of the pane the server runs in). What it is as a
//! command, what is put in by the server and never by the agent, what it refuses before anything is run, and where it stands among the
//! tools. The reading itself (another project's id, a made-up id, the pane's own Thread) is in the tests of `project::threads`.

use super::*;

fn tool(name: &str) -> Tool {
    all_tools(&Options::parse(&words(&["--all"])).unwrap()).into_iter().find(|tool| tool.name == name).unwrap()
}

fn ran(fake: &Arc<Fake>) -> Vec<String> {
    fake.calls().last().expect("a command was run").argv.clone()
}

#[test]
fn the_tool_is_a_read_of_the_project_group_that_is_there_at_every_level_of_tools_but_none() {
    let thread_read = tool("thread_read");
    assert_eq!((thread_read.group, thread_read.effect), (Group::Project, Effect::Reads));
    assert!(thread_read.strict, "a misspelt argument is told, not let be");
    assert!(!thread_read.web);
    // The end of the project's list: what the others of it are pinned in is not moved.
    let names: Vec<&str> = project_tools().iter().map(|tool| tool.name).collect();
    assert_eq!(names.last(), Some(&"thread_read"), "{names:?}");
    // It takes a session and a tail, and no project and no machine: the project is the pane's own.
    let args: Vec<&str> = thread_read.args.iter().map(|arg| arg.name).collect();
    assert_eq!(args, ["session", "tail"]);
    assert!(thread_read.args[0].need && !thread_read.args[1].need);
    // Every level of Cursio's tools in a Thread has it, and so has read-only: it only looks.
    use crate::config::ChatTools;
    for level in [ChatTools::Read, ChatTools::Panes, ChatTools::All] {
        let words: Vec<String> = level.serve().unwrap().iter().map(|word| word.to_string()).collect();
        let tools = server(&Options::parse(&words).unwrap(), &Fake::saying("")).tools().iter().map(|tool| tool.name).collect::<Vec<_>>();
        assert!(tools.contains(&"thread_read"), "{level:?}: {tools:?}");
    }
    let looking = server(&Options::parse(&words(&["--read-only"])).unwrap(), &Fake::saying(""));
    assert!(looking.tools().iter().any(|tool| tool.name == "thread_read"));
    // It is told of in the words of the tools: `cursio mcp --help` and what the server tells an agent it has.
    assert!(USAGE.contains("thread_read"), "{USAGE}");
    assert!(looking.instructions().contains("thread_read"), "{}", looking.instructions());
    assert!(thread_read.about.contains("never your own") && thread_read.about.contains("another project's"), "{}", thread_read.about);
}

#[test]
fn the_command_is_the_projects_thread_verb_with_the_session_after_two_dashes_and_the_tail_bounded() {
    let fake = Fake::saying("rows");
    let server = server(&Options::parse(&words(&["--all"])).unwrap(), &fake);
    for (given, wanted) in [
        (json!({ "session": "abc-1" }), vec!["project", "thread", "--", "abc-1"]),
        (json!({ "session": "  abc-1  " }), vec!["project", "thread", "--", "abc-1"]),
        (json!({ "session": "abc-1", "tail": 5 }), vec!["project", "thread", "--tail", "5", "--", "abc-1"]),
        (json!({ "session": "abc-1", "tail": "7" }), vec!["project", "thread", "--tail", "7", "--", "abc-1"]),
        (json!({ "session": "abc-1", "tail": 99999 }), vec!["project", "thread", "--tail", "40", "--", "abc-1"]),
    ] {
        let answer = call_tool(&server, "thread_read", given.clone());
        assert_ne!(answer["result"]["isError"], true, "{given}: {answer}");
        assert_eq!(ran(&fake), wanted, "{given}");
        assert_eq!(text_of(&answer), "rows");
    }
    let call = fake.calls().last().unwrap().clone();
    assert!(call.most <= 60_000 && call.most >= 50_000, "what is given back is bounded: {}", call.most);
}

#[test]
fn the_project_is_the_pane_the_server_runs_in_and_nothing_an_agent_says_can_change_it() {
    let fake = Fake::saying("rows");
    let in_seven = Server::new(&Options::parse(&words(&["--all"])).unwrap(), Box::new(Arc::clone(&fake))).in_pane(Some(7));
    call_tool(&in_seven, "thread_read", json!({ "session": "abc-1", "tail": 3 }));
    assert_eq!(ran(&fake), ["project", "thread", "--pane", "7", "--tail", "3", "--", "abc-1"]);
    // A project or a machine of its own is not an argument of this tool: the call is refused, and nothing is run.
    let before = fake.calls().len();
    for extra in [json!({ "project": "2" }), json!({ "project": "api" }), json!({ "machine": "m" }), json!({ "pane": 2 })] {
        let mut given = json!({ "session": "abc-1" });
        given.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        let answer = call_tool(&in_seven, "thread_read", given.clone());
        assert_eq!(answer["result"]["isError"], true, "{given}");
        assert!(text_of(&answer).contains("is not an argument of this tool"), "{}", text_of(&answer));
    }
    assert_eq!(fake.calls().len(), before, "a refused call runs nothing");
    // Where the server runs in no pane, the project is the folder it was started in, as for the other tools of the project.
    let alone = self::server(&Options::parse(&words(&["--all"])).unwrap(), &fake);
    call_tool(&alone, "thread_read", json!({ "session": "abc-1" }));
    assert_eq!(ran(&fake), ["project", "thread", "--", "abc-1"]);
}

#[test]
fn a_session_that_is_no_session_id_is_refused_before_anything_is_run() {
    let fake = Fake::saying("ran");
    let server = server(&Options::parse(&words(&["--all"])).unwrap(), &fake);
    let long = "x".repeat(129);
    for bad in ["", "   ", "a b", "a/b", "../x", "a\nb", "a\u{1b}[31mb", "a;b", long.as_str()] {
        let answer = call_tool(&server, "thread_read", json!({ "session": bad }));
        assert_eq!(answer["result"]["isError"], true, "{bad:?}");
    }
    assert_eq!(call_tool(&server, "thread_read", json!({}))["result"]["isError"], true, "a session is needed");
    for tail in [json!(0), json!(-1), json!("many"), json!(1.5)] {
        let answer = call_tool(&server, "thread_read", json!({ "session": "abc-1", "tail": tail.clone() }));
        assert_eq!(answer["result"]["isError"], true, "{tail}");
    }
    assert!(fake.calls().is_empty(), "nothing was run: {:?}", fake.calls());
    // An id that begins with a dash is one, and goes after the two dashes: it can never be taken for an option.
    call_tool(&server, "thread_read", json!({ "session": "--tail", "tail": 2 }));
    assert_eq!(ran(&fake), ["project", "thread", "--tail", "2", "--", "--tail"]);
}

#[test]
fn what_the_command_says_is_given_as_it_is_and_a_refusal_of_it_is_an_error_with_its_words() {
    let fake = Fake::giving(|call| {
        if call.argv.contains(&"mine-1".to_string()) {
            outcome(1, "", "cursio: that is the Thread you are in: it is in front of you already, and it is not read back to you\n")
        } else {
            outcome(0, "Thread: Fix the login bug (Claude Code, 2026-10-14, 2 turns)\nSession id: abc-1\n", "")
        }
    });
    let server = server(&Options::parse(&words(&["--all"])).unwrap(), &fake);
    let read = call_tool(&server, "thread_read", json!({ "session": "abc-1" }));
    assert!(text_of(&read).starts_with("Thread: Fix the login bug"), "{}", text_of(&read));
    let refused = call_tool(&server, "thread_read", json!({ "session": "mine-1" }));
    assert_eq!(refused["result"]["isError"], true);
    assert!(text_of(&refused).contains("that is the Thread you are in"), "{}", text_of(&refused));
}
