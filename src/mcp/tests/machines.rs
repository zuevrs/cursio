//! The tool `machines` (build145, t7, R16): the names of the Computers that the `machine` argument of the other tools takes, so that a Manager that is asked
//! which Computers it can use reads them instead of guessing. It looks and changes nothing, so every level of `--tools` that lists tools has it; it stands LAST
//! among the pane tools (what an agent has kept of the list keeps its order); and its words are short enough for a model that reads the whole list in every turn
//! (`list_budget` holds the bytes of the lists).

use super::*;

fn argv_of(given: Value) -> Vec<String> {
    comes_to("machines", given, &Options::default()).unwrap().argv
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

fn the_tool() -> Tool {
    pane_tools().into_iter().find(|tool| tool.name == "machines").expect("the tool is among the pane tools")
}

#[test]
fn it_asks_the_command_that_only_lists_and_asks_the_computers_only_when_told_to() {
    assert_eq!(argv_of(json!({})), words(&["machine", "list", "--json"]));
    assert_eq!(argv_of(json!({ "probe": false })), words(&["machine", "list", "--json"]));
    assert_eq!(argv_of(json!({ "probe": true })), words(&["machine", "list", "--json", "--probe"]));
    // Said as words, as the other tools take them.
    assert_eq!(argv_of(json!({ "probe": "yes" })), words(&["machine", "list", "--json", "--probe"]));
    assert_eq!(argv_of(json!({ "probe": "no" })), words(&["machine", "list", "--json"]));
    // What it is not given it does not pass on: it lists the Computers of this config, whatever else was said.
    assert_eq!(argv_of(json!({ "machine": "devbox", "pane": 3 })), words(&["machine", "list", "--json"]));
}

#[test]
fn a_look_has_the_time_of_a_look_and_a_probe_has_the_time_of_the_probe_and_the_login_of_each() {
    let look = comes_to("machines", json!({}), &Options::default()).unwrap().limit;
    let probe = comes_to("machines", json!({ "probe": true }), &Options::default()).unwrap().limit;
    assert_eq!(look, Duration::from_secs(30), "as the other lists are given");
    let patience = crate::control::machine_list::PROBE_PATIENCE;
    assert!(probe > patience && probe <= Duration::from_secs(60), "{probe:?} for a probe that waits {patience:?} at the most");
}

// It was the last of the pane tools until the ones that arrange panes came after it (`pane_split` to `tab_rename`): what it pins now is its place.
#[test]
fn it_keeps_its_place_among_the_pane_tools_and_only_looks() {
    let tools = pane_tools();
    let at = tools.iter().position(|tool| tool.name == "machines").expect("the tool is among the pane tools");
    assert_eq!(at, 21, "a tool is added at the END of the list: what an agent has kept of the others keeps its place");
    let machines = &tools[at];
    assert_eq!(machines.effect, Effect::Reads);
    assert_eq!(machines.level(), "read", "a tool that only looks is in the first level that has tools");
    assert!(matches!(machines.group, Group::Panes));
    assert!(is_builtin_tool_name("machines") && !is_builtin_tool_name("machine"));
    let listed = listing().into_iter().find(|tool| tool.name == "machines").expect("the tool is listed");
    assert_eq!((listed.group, listed.level, listed.effect), ("panes", "read", "reads"));
    assert_eq!(listed.args, vec![("probe", false)], "one argument and it is not needed: a bare call is a look");
}

#[test]
fn every_level_that_serves_tools_has_it_once() {
    let read = Options::from_scope("read").unwrap().expect("read is a scope");
    let panes = Options::from_scope("panes").unwrap().expect("panes is a scope");
    for (level, options) in [("read", &read), ("panes", &panes), ("all", &Options::default())] {
        let names = listed_names(options);
        assert_eq!(names.iter().filter(|name| *name == "machines").count(), 1, "`--tools {level}` has the tool once: {names:?}");
    }
}

#[test]
fn what_a_model_reads_of_it_is_short_plain_and_says_what_the_answer_is_not() {
    let tool = the_tool();
    assert!(tool.about.len() <= MOST_ABOUT, "{} bytes of words", tool.about.len());
    assert!(tool.about.is_ascii() && !tool.about.contains('!'), "{}", tool.about);
    for word in ["Computers", "machine", "name", "kind", "probe", "ready"] {
        assert!(tool.about.contains(word), "the words of the tool do not say `{word}`: {}", tool.about);
    }
    assert_eq!(tool.args.iter().map(|arg| arg.name).collect::<Vec<_>>(), ["probe"], "one argument, and no `machine`: it is about all of them");
    assert!(!tool.title.is_empty() && tool.title.len() <= 40);
    // It says what it does not know, so that a model does not treat a name as a Computer that is up.
    assert!(tool.about.contains("not whether"), "{}", tool.about);
    assert!(tool.about.contains("never says a host, a command or a key"), "{}", tool.about);
}

#[test]
fn the_answer_is_what_the_command_printed_and_the_call_asks_for_nothing_else() {
    let document = "[\n  {\n    \"name\": \"devbox\",\n    \"kind\": \"ssh\",\n    \"watch\": false,\n    \"ready\": null,\n    \"why\": null\n  }\n]\n";
    let fake = Fake::saying(document);
    let answer = call_tool(&server(&Options::default(), &fake), "machines", json!({}));
    assert_eq!(answer["result"]["isError"], false, "{}", text_of(&answer));
    let told: Value = serde_json::from_str(&text_of(&answer)).expect("the answer is the JSON of the command");
    assert_eq!(told[0]["name"], "devbox");
    let calls = fake.calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0].argv, words(&["machine", "list", "--json"]));
    assert!(calls[0].stdin.is_none(), "nothing is given to it to read");
}

#[test]
fn the_tool_costs_every_list_that_has_it_about_a_thousand_bytes() {
    // The lines of `list_budget` stand above the lists with room for this tool and not for a longer one: what it costs is told here, so that more words are seen.
    let bytes = serde_json::to_string(&the_tool().listed()).expect("a tool is JSON").len();
    assert!(bytes <= 1_100, "the tool is {bytes} bytes of every list that has it: its words may be made shorter, not longer");
}
