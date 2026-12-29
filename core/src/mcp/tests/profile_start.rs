//! The tools `agent_start` and `agent_list` and a profile (build150 t2, research31d R10): a Manager starts a helper by the name of a profile of the
//! person's config, in place of a `command`, and reads the profiles in the list of agents. The profile is resolved by `cursio agent start --profile`
//! (`profiles_tests.rs`), and its power is held by the server (`server_power_profile_tests.rs`); here only what the tool hands on and what it says.

use super::*;

fn start(given: Value) -> Result<Call, String> {
    comes_to("agent_start", given, &Options::default())
}

#[test]
fn a_profile_starts_a_helper_with_the_word_profile_and_no_command_and_is_given_the_time_a_thread_takes_to_come_up() {
    let call = start(json!({ "profile": "Review" })).unwrap();
    assert_eq!(call.argv, words(&["agent", "start", "--profile", "Review"]));
    // A Thread comes up with its model, effort and mode asked for: the time of a start with a model, and not the 30 s of one that is only a command.
    assert_eq!(call.limit, Duration::from_secs(COMING_UP + 15));
    // The other words of the tool are given on as they are, the profile among them in the order of the line.
    let call = start(json!({ "profile": "Review", "name": "r", "model": "sonnet", "prompt": "go" })).unwrap();
    assert_eq!(call.argv, words(&["agent", "start", "--name", "r", "--model", "sonnet", "--profile", "Review", "--prompt", "go"]));
}

#[test]
fn a_command_is_as_it_was_and_a_start_must_say_one_of_the_two() {
    assert_eq!(argv("agent_start", json!({ "command": "claude" })), words(&["agent", "start", "--", "claude"]));
    assert_eq!(start(json!({ "command": "claude" })).unwrap().limit, Duration::from_secs(30));
    let both = start(json!({ "command": "claude", "profile": "Review" })).unwrap_err();
    assert!(both.contains("both say what to start"), "{both}");
    let neither = start(json!({ "prompt": "go" })).unwrap_err();
    assert!(neither.contains("command is needed") && neither.contains("profile"), "{neither}");
}

#[test]
fn the_list_of_tools_says_what_a_profile_is_and_a_command_is_no_longer_required_of_a_start_that_has_one() {
    let tools = all_tools(&Options::default());
    let tool = |name: &str| tools.iter().find(|tool| tool.name == name).unwrap_or_else(|| panic!("{name} is a tool"));
    let start = tool("agent_start");
    let schema = start.listed();
    let required: Vec<&str> = schema["inputSchema"]["required"].as_array().map(|list| list.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    assert!(!required.contains(&"command"), "a start by a profile has no command: {required:?}");
    assert!(schema["inputSchema"]["properties"]["profile"].is_object(), "{schema}");
    let about = schema["inputSchema"]["properties"]["profile"]["description"].as_str().unwrap_or_default();
    assert!(about.contains("agent_list") && about.contains("more power than you have"), "{about}");
    // A description of a tool may not be longer than 700 bytes (`power_mode_words.rs`), and it is the text a client lists, the whole of it.
    assert!(start.about.len() <= MOST_ABOUT, "{} bytes", start.about.len());
    let list = tool("agent_list");
    // The text of `agent_list` was cut to fit the 700 bytes of the pin above, so it says only that the person's profiles come after the agents and are marked, and
    // `agent_start`'s own `profile` says how to start one (mended to that fact; the pin is not loosened).
    assert!(list.about.contains("profiles") && list.about.contains("`profile: true`"), "{}", list.about);
}
