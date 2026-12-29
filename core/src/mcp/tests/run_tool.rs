//! The tool `run` (build137, t2): the command `cursio run --json` that it stands for, what its answer is made of, that the code a command ends with
//! is data and a refusal is not, that a pane's own Thread may call it (it starts a pane of its own and types into none), and that a Thread whose
//! tools are `read` or `none` is not offered it.

use super::*;

/// The JSON that `cursio run --json` prints for a command that ended with `exit`.
fn said_by_run(exit: i32) -> String {
    format!("{{\"exit\":{exit},\"output\":\"x\\n\",\"truncated\":false,\"timed_out\":false}}\n")
}

fn listed_names(options: &Options) -> Vec<String> {
    let fake = Fake::saying("");
    let answer = ask(&server(options, &fake), json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })).expect("an answer");
    answer["result"]["tools"]
        .as_array()
        .expect("a list of tools")
        .iter()
        .filter_map(|tool| tool["name"].as_str().map(str::to_string))
        .collect()
}

#[test]
fn run_is_the_command_run_with_json_and_each_word_of_the_program_apart() {
    let hostile = "it's \"a\" test; $(date) `x`";
    let call = comes_to(
        "run",
        json!({ "command": "make", "args": ["-C", "my dir", hostile], "timeout": 5, "cwd": "/work", "machine": "devbox" }),
        &Options::default(),
    )
    .unwrap();
    assert_eq!(
        call.argv,
        words(&["run", "--json", "--machine", "devbox", "--timeout", "5", "--cwd", "/work", "--", "make", "-C", "my dir", hostile])
    );
    assert_eq!(call.limit, Duration::from_secs(5 + RUN_OVER), "the command's own wait, and a little for its start and the reading of it");
    assert!(call.verbatim, "what it prints is the answer as it is");
    assert_eq!(call.most, MOST_RUN);
}

#[test]
fn a_command_line_with_no_args_is_one_word_and_the_wait_is_two_minutes_unless_said() {
    let call = comes_to("run", json!({ "command": "cd src && make" }), &Options::default()).unwrap();
    assert_eq!(call.argv, words(&["run", "--json", "--timeout", "120", "--", "cd src && make"]));
    assert_eq!(call.limit, Duration::from_secs(120 + RUN_OVER));
    let short = comes_to("run", json!({ "command": "ls", "timeout": 0 }), &Options::default()).unwrap();
    assert!(short.argv.windows(2).any(|pair| pair == ["--timeout", "1"]), "a wait of no time is one second: {:?}", short.argv);
    let long = comes_to("run", json!({ "command": "ls", "timeout": 99999 }), &Options::default()).unwrap();
    assert!(long.argv.windows(2).any(|pair| pair == ["--timeout", "3600"]), "{:?}", long.argv);
}

#[test]
fn a_run_with_no_command_is_a_fault_before_anything_runs() {
    assert!(comes_to("run", json!({}), &Options::default()).is_err());
    assert!(comes_to("run", json!({ "args": ["ls"] }), &Options::default()).is_err());
}

#[cfg(unix)]
#[test]
fn the_code_a_command_ends_with_is_an_answer_and_a_refusal_or_a_fault_of_the_verb_is_not() {
    for code in [0, 1, 2, 3, 7, 124, 255] {
        let fake = Fake::giving(move |_| outcome(code, &said_by_run(code), ""));
        let answer = call_tool(&server(&Options::default(), &fake), "run", json!({ "command": "sh", "args": ["-c", "exit 7"] }));
        assert_eq!(answer["result"]["isError"], false, "a command that ends with {code} is an answer");
        assert!(text_of(&answer).contains(&format!("\"exit\":{code}")), "{}", text_of(&answer));
    }
    // 2 is the verb's own fault too: when it says words on the error stream and nothing on the output, it is one.
    let fault = Fake::giving(|_| outcome(2, "", "cursio: run wants a command"));
    let answer = call_tool(&server(&Options::default(), &fault), "run", json!({ "command": "true" }));
    assert_eq!(answer["result"]["isError"], true);
    assert!(text_of(&answer).contains("run wants a command"), "{}", text_of(&answer));
    // 5 is the refusal that every verb shares.
    let refused = Fake::giving(|_| outcome(5, "", "cursio: refused: a worker does not get more power than its Manager"));
    let answer = call_tool(&server(&Options::default(), &refused), "run", json!({ "command": "claude", "args": ["--dangerously-skip-permissions"] }));
    assert_eq!(answer["result"]["isError"], true);
    assert!(text_of(&answer).contains("refused:"), "{}", text_of(&answer));
}

#[test]
fn the_json_of_a_long_output_is_given_whole() {
    // 64 KB of output with every byte a control character that JSON writes as six letters: the longest the verb can print.
    let output = "\\u0001".repeat(64 * 1024);
    let said = format!("{{\"exit\":0,\"output\":\"{output}\",\"truncated\":true,\"timed_out\":false}}\n");
    let fake = Fake::giving(move |_| outcome(0, &said, ""));
    let answer = call_tool(&server(&Options::default(), &fake), "run", json!({ "command": "yes" }));
    let text = text_of(&answer);
    let parsed: Value = serde_json::from_str(&text).expect("the answer is still JSON");
    assert!(text.len() > 6 * 64 * 1024, "the text is the whole of what was printed: {} bytes", text.len());
    assert_eq!(parsed["output"].as_str().map(str::len), Some(64 * 1024), "each escape is one control character once it is read");
}

#[test]
fn a_thread_may_call_it_from_its_own_pane_for_it_starts_a_pane_of_its_own() {
    let fake = Fake::saying(&said_by_run(0));
    let server = Server::new(&Options::default(), Box::new(Arc::clone(&fake))).in_pane(Some(7));
    let answer = call_tool(&server, "run", json!({ "command": "true" }));
    assert_eq!(answer["result"]["isError"], false, "{}", text_of(&answer));
    let calls = fake.calls();
    assert_eq!(calls.len(), 1, "the call was run, and nothing else was asked: {calls:?}");
    assert_eq!(calls[0].argv.first().map(String::as_str), Some("run"));
}

#[test]
fn it_is_listed_as_a_pane_tool_that_does_and_only_where_a_thread_may_do() {
    let run = listing().into_iter().find(|tool| tool.name == "run").expect("the tool is listed");
    assert_eq!((run.group, run.level, run.effect), ("panes", "panes", "does"));
    assert!(run.args.contains(&("command", true)), "{:?}", run.args);
    assert!(run.args.contains(&("args", false)), "{:?}", run.args);
    let read = Options::from_scope("read").unwrap().expect("read is a scope");
    let panes = Options::from_scope("panes").unwrap().expect("panes is a scope");
    assert!(!listed_names(&read).contains(&"run".to_string()), "a Thread that may only read is not offered a tool that runs code");
    assert!(listed_names(&panes).contains(&"run".to_string()));
    assert!(listed_names(&Options::default()).contains(&"run".to_string()));
    assert!(Options::from_scope("none").unwrap().is_none(), "none names no server at all, so no tool");
}
