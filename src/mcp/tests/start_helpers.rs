//! The word `helpers` of the tool `agent_start`: one call starts several Threads at the same time, one row each. A helper of the list is the start that
//! `agent_start` always made, run on its own, so the caps on helpers and the power of the Manager are asked for each of them by the server
//! (`server_caps_tests.rs`, `server_power_tests.rs`); here only what the tool hands on, and the words of its answer.

use super::*;
use std::sync::atomic::AtomicUsize;

/// What a start prints when it made the pane: its number, alone.
fn made(pane: u32) -> Outcome {
    outcome(0, &format!("{pane}\n"), "")
}

/// What a call that started helpers says after its rows (his A984d): where more work for one of them goes. The three answers below that were the rows alone are
/// mended to the new fact and say so; a call where no helper started, or where a hold stopped one, has no such line.
const NEXT: &str = "More work for a helper: agent_prompt {pane: N, prompt}, N from its row; a new agent_start only for separate work that has to run beside it.";

/// What the command says when the server refused the start (exit 5, the server's own words after `cursio:`).
const REFUSAL: &str = "refused: pane 3 already started 6 agents that are still at work (starting, working or waiting for you); wait for one to finish, do the work yourself, or tell the person.";

fn helpers(fake: &Arc<Fake>, given: Value) -> Value {
    call_tool(&server(&Options::default(), fake), "agent_start", given)
}

fn is_error(answer: &Value) -> bool {
    answer["result"]["isError"].as_bool().expect("a result says whether it is an error")
}

/// The commands that were run, in an order that does not depend on which one a thread reached first.
fn seen(fake: &Fake) -> Vec<Vec<String>> {
    let mut seen: Vec<Vec<String>> = fake.calls().into_iter().map(|call| call.argv).collect();
    seen.sort();
    seen
}

#[test]
fn one_call_starts_each_helper_with_a_command_of_its_own_and_answers_with_a_row_for_each() {
    let fake = Fake::giving(|call| match call.argv.last().map(String::as_str) {
        Some("claude") => made(11),
        _ => made(12),
    });
    let answer = helpers(
        &fake,
        json!({ "helpers": [
            { "command": "claude", "name": "builder", "prompt": "build it" },
            { "command": "codex --model x", "name": "reviewer", "prompt": "review it", "cwd": "/w", "model": "gpt" },
        ] }),
    );
    assert_eq!(
        seen(&fake),
        vec![
            words(&["agent", "start", "--name", "builder", "--prompt", "build it", "--", "claude"]),
            words(&["agent", "start", "--name", "reviewer", "--cwd", "/w", "--model", "gpt", "--prompt", "review it", "--", "codex --model x"]),
        ]
    );
    assert!(!is_error(&answer));
    assert_eq!(text_of(&answer), format!("Started 2 helpers:\n1. builder: pane 11\n2. reviewer: pane 12\n{NEXT}"));
    // Each is given the time that a Thread takes to come up, as a start with a prompt always was.
    assert!(fake.calls().iter().all(|call| call.limit == Duration::from_secs(COMING_UP + 15)));
}

#[test]
fn the_rows_are_in_the_order_of_the_list_and_a_helper_with_no_name_is_called_by_its_program() {
    // The second is the quicker one: its row is still the second.
    let fake = Fake::giving(|call| {
        if call.argv.last().map(String::as_str) == Some("claude") {
            std::thread::sleep(Duration::from_millis(150));
            made(21)
        } else {
            made(22)
        }
    });
    let answer = helpers(&fake, json!({ "helpers": [{ "command": "claude" }, { "command": "codex --model x" }] }));
    assert_eq!(text_of(&answer), format!("Started 2 helpers:\n1. claude: pane 21\n2. codex: pane 22\n{NEXT}"));
}

#[test]
fn the_helpers_are_started_at_the_same_time() {
    // Each start waits, for as long as two seconds, until all three are running: a start that waited for the one before it would never see them together.
    let running = Arc::new(AtomicUsize::new(0));
    let together = Arc::new(AtomicUsize::new(0));
    let fake = {
        let (running, together) = (running.clone(), together.clone());
        Fake::giving(move |_| {
            let now = running.fetch_add(1, Ordering::SeqCst) + 1;
            let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(2));
            while running.load(Ordering::SeqCst) < 3 && std::time::Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            together.fetch_max(running.load(Ordering::SeqCst).max(now), Ordering::SeqCst);
            made(30)
        })
    };
    helpers(&fake, json!({ "helpers": [{ "command": "a" }, { "command": "b" }, { "command": "c" }] }));
    assert_eq!(together.load(Ordering::SeqCst), 3, "the three starts were not running together");
}

#[test]
fn a_helper_that_is_refused_has_the_servers_words_in_its_row_and_the_others_still_start() {
    let fake = Fake::giving(|call| if call.argv.iter().any(|word| word == "second") { outcome(5, "", &format!("cursio: {REFUSAL}")) } else { made(11) });
    let answer = helpers(&fake, json!({ "helpers": [{ "command": "claude", "name": "first" }, { "command": "claude", "name": "second" }] }));
    assert!(!is_error(&answer), "one pane was made: the call is not a failure");
    assert_eq!(text_of(&answer), format!("Started 1 of 2 helpers; the others did not start:\n1. first: pane 11\n2. second: {REFUSAL}\n{NEXT}"));
}

#[test]
fn when_no_helper_started_the_call_is_an_error_and_every_row_says_why() {
    let fake = Fake::giving(|_| outcome(5, "", &format!("cursio: {REFUSAL}")));
    let answer = helpers(&fake, json!({ "helpers": [{ "command": "claude", "name": "a" }, { "command": "codex", "name": "b" }] }));
    assert!(is_error(&answer));
    assert_eq!(text_of(&answer), format!("None of the 2 helpers started:\n1. a: {REFUSAL}\n2. b: {REFUSAL}"));
}

#[test]
fn a_list_that_is_not_right_starts_none_of_its_helpers() {
    let long_list: Vec<Value> = (0..13).map(|at| json!({ "command": format!("agent{at}") })).collect();
    let wrong = [
        (json!({ "helpers": [] }), "helpers is empty"),
        (json!({ "helpers": [{ "command": "claude" }, { "name": "no-command" }] }), "helper 2"),
        (json!({ "helpers": [{ "command": "claude" }, { "command": "  " }] }), "helper 2"),
        (json!({ "helpers": [{ "command": "claude", "flavour": "x" }] }), "flavour"),
        (json!({ "helpers": ["claude"] }), "helper 1 should be an object"),
        (json!({ "helpers": [{ "command": "claude", "prompt": ["go"] }] }), "helper 1: prompt should be text"),
        (json!({ "helpers": long_list }), "at most 12"),
    ];
    for (given, why) in wrong {
        let fake = Fake::saying("11");
        let answer = helpers(&fake, given.clone());
        assert!(is_error(&answer), "{given}");
        assert!(text_of(&answer).contains(why), "{given}: {}", text_of(&answer));
        assert!(fake.calls().is_empty(), "{given}: a start was made though the list was not right");
    }
}

#[test]
fn what_each_helper_says_of_itself_is_not_said_a_second_time_beside_the_list() {
    for single in [("command", json!("claude")), ("profile", json!("Review")), ("prompt", json!("go")), ("name", json!("n")), ("cwd", json!("/w")), ("model", json!("m"))] {
        let fake = Fake::saying("11");
        let mut given = json!({ "helpers": [{ "command": "claude" }] });
        given[single.0] = single.1;
        let answer = helpers(&fake, given);
        assert!(is_error(&answer), "{}", single.0);
        let text = text_of(&answer);
        assert!(text.contains(&format!("`{}`", single.0)) && text.contains("helpers"), "{text}");
        assert!(fake.calls().is_empty(), "{}: a start was made", single.0);
    }
    // A wait holds the next call back for an agent that runs one call after another: with several helpers it is one `pane_wait`, as it always was.
    let fake = Fake::saying("11");
    let answer = helpers(&fake, json!({ "helpers": [{ "command": "claude", "prompt": "go" }], "wait": true }));
    assert!(is_error(&answer));
    assert!(text_of(&answer).contains("pane_wait"), "{}", text_of(&answer));
    assert!(fake.calls().is_empty());
    // `wait: false` says nothing that the list does not.
    let answer = helpers(&fake, json!({ "helpers": [{ "command": "claude" }], "wait": false }));
    assert!(!is_error(&answer), "{}", text_of(&answer));
}

#[test]
fn the_words_for_all_of_them_go_to_each_command_and_the_key_is_told_apart_for_each_helper() {
    let fake = Fake::saying("11");
    helpers(
        &fake,
        json!({
            "helpers": [{ "command": "claude", "name": "a" }, { "command": "codex", "name": "b" }],
            "machine": "devbox", "same_folder": true, "notify": "stuck", "idem": "k",
        }),
    );
    assert_eq!(
        seen(&fake),
        vec![
            words(&["agent", "start", "--machine", "devbox", "--same-folder", "--name", "a", "--idem", "k-1", "--notify", "stuck", "--", "claude"]),
            words(&["agent", "start", "--machine", "devbox", "--same-folder", "--name", "b", "--idem", "k-2", "--notify", "stuck", "--", "codex"]),
        ]
    );
    // With no key said there is none: a start with no key is made again by a second call, as it always was.
    let fake = Fake::saying("11");
    helpers(&fake, json!({ "helpers": [{ "command": "claude" }, { "command": "codex" }] }));
    assert!(fake.calls().iter().all(|call| !call.argv.iter().any(|word| word == "--idem")));
}

#[test]
fn a_list_of_one_is_the_start_that_a_single_helper_makes() {
    let single = argv("agent_start", json!({ "command": "claude", "name": "n", "prompt": "go", "cwd": "/w", "model": "m" }));
    let fake = Fake::saying("11");
    helpers(&fake, json!({ "helpers": [{ "command": "claude", "name": "n", "prompt": "go", "cwd": "/w", "model": "m" }] }));
    assert_eq!(seen(&fake), vec![single]);
}

#[test]
fn a_start_that_the_hold_of_the_door_stopped_is_said_to_be_going_on_and_is_not_to_be_started_again() {
    let fake = Fake::giving(|call| {
        if call.argv.iter().any(|word| word == "slow") {
            Outcome { code: 0, out: "41\n".to_string(), err: String::new(), end: End::TimedOut }
        } else {
            made(40)
        }
    });
    let held = Server::new(&Options::default(), Box::new(Arc::clone(&fake))).in_pane(None).with_hold(Some(Duration::from_secs(50)));
    let answer = call_tool(&held, "agent_start", json!({ "helpers": [{ "command": "claude", "name": "quick", "prompt": "go" }, { "command": "claude", "name": "slow", "prompt": "go" }] }));
    let text = text_of(&answer);
    assert!(text.contains("1. quick: pane 40"), "{text}");
    assert!(text.contains("2. slow: pane 41, still going after 50 seconds"), "{text}");
    assert!(text.contains("Do not call agent_start again") && text.contains("pane_list"), "{text}");
    assert!(!is_error(&answer));
    // Each start was given the hold and no more, as one start is.
    assert!(fake.calls().iter().all(|call| call.limit <= Duration::from_secs(50)));
}

#[test]
fn the_list_says_what_helpers_is_in_a_few_words_and_the_texts_of_the_tool_stay_inside_their_bytes() {
    let tools = all_tools(&Options::default());
    let tool = tools.iter().find(|tool| tool.name == "agent_start").expect("agent_start is a tool");
    let schema = tool.listed();
    let property = &schema["inputSchema"]["properties"]["helpers"];
    assert_eq!(property["type"], json!("array"), "{property}");
    assert_eq!(property["items"]["type"], json!("object"), "{property}");
    for field in ["command", "name", "prompt", "cwd", "model"] {
        assert_eq!(property["items"]["properties"][field]["type"], json!("string"), "{field}: {property}");
    }
    assert_eq!(property["items"]["required"], json!(["command"]), "{property}");
    let about = property["description"].as_str().unwrap_or_default();
    assert!(about.contains("pane_wait") && about.contains("same time"), "{about}");
    // What the argument costs in every turn of every agent that holds the list: the whole of it is held to a few hundred bytes.
    assert!(property.to_string().len() <= 480, "`helpers` takes {} bytes of the list", property.to_string().len());
    assert!(tool.about.len() <= MOST_ABOUT, "the tool's own text holds {} bytes", tool.about.len());
    let required: Vec<&str> = schema["inputSchema"]["required"].as_array().map(|list| list.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    assert!(!required.contains(&"helpers"), "a start of one helper has no list: {required:?}");
}
