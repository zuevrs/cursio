//! What `cursio schedule list` says of the agent word of a schedule (build140, t2): the sentence that the form of an Automation says under its field,
//! one line under the table for each word that no card names, and `agent_known` in every item of `--json`.
use super::*;
use crate::schedule_agent_word::AGENT_UNKNOWN;

const FILE: &str = r#"
[[schedule]]
name = "review"
when = "daily 09:00"
agent = "claude"

[[schedule]]
name = "typo"
when = "daily 09:30"
agent = "claudee"

[[schedule]]
name = "build"
when = "every 1h"
command = "make"

[[schedule]]
name = "mine"
when = "weekdays 18:00"
agent = "my-agent --acp"
enabled = false

[[schedule]]
name = "flags"
when = "weekdays 19:00"
agent = "claude --model opus"
"#;

fn schedules() -> Vec<ScheduleConfig> {
    let config = Config::parse(FILE).expect("the file is read");
    assert!(config.schedules.problems.is_empty(), "{:?}", config.schedules.problems);
    config.schedules.list
}

fn items(list: &[ScheduleConfig]) -> Vec<serde_json::Value> {
    list.iter().map(|schedule| list_item(schedule, None, "never", None)).collect()
}

#[test]
fn every_item_of_the_json_says_whether_its_agent_word_is_known_and_null_where_it_starts_a_command() {
    let list = schedules();
    let items = items(&list);
    let known: Vec<(&str, serde_json::Value)> = items.iter().map(|item| (item["name"].as_str().unwrap(), item["agent_known"].clone())).collect();
    assert_eq!(
        known,
        [
            ("review", serde_json::json!(true)),
            ("typo", serde_json::json!(false)),
            ("build", serde_json::Value::Null),
            ("mine", serde_json::json!(false)),
            ("flags", serde_json::json!(true)),
        ]
    );
    // The key set never depends on the data: a command has the key too, and the keys that were there are still there.
    let keys = |item: &serde_json::Value| item.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert!(items.iter().all(|item| keys(item) == keys(&items[0])), "{:?}", items.iter().map(keys).collect::<Vec<_>>());
    for key in ["name", "when", "tz", "enabled", "next", "next_text", "last", "agent_known"] {
        assert!(items[0].get(key).is_some(), "{key} is in every item");
    }
}

#[test]
fn the_list_in_json_holds_the_shape_of_its_file_for_an_agent_a_command_and_a_word_that_is_none() {
    let shape: serde_json::Value = serde_json::from_str(include_str!("../cli_contract_tests/shapes/schedule-list.json")).expect("the shape file is read");
    let document = serde_json::Value::Array(items(&schedules()));
    let faults = crate::cli_contract_tests::shapes_tests::conforms(&shape, &document);
    assert!(faults.is_empty(), "cursio schedule list --json against shapes/schedule-list.json: {faults:#?}\n{document:#}");
}

#[test]
fn the_lines_under_the_table_name_each_schedule_whose_word_is_no_agent_and_no_other_one() {
    let lines = unknown_agent_lines(&schedules());
    assert_eq!(
        lines,
        [
            format!("typo: agent \"claudee\": {AGENT_UNKNOWN}"),
            format!("mine: agent \"my-agent --acp\": {AGENT_UNKNOWN}"),
        ],
        "a switched-off schedule is told too: the misspelling is found before it is switched on"
    );
    assert!(unknown_agent_lines(&[]).is_empty(), "no schedule, no line");
    let only_known: Vec<ScheduleConfig> = schedules().into_iter().filter(|schedule| matches!(schedule.name.as_str(), "review" | "build" | "flags")).collect();
    assert!(unknown_agent_lines(&only_known).is_empty(), "a known word and a command have nothing to be told");
}

#[test]
fn the_word_that_is_told_is_the_word_that_the_scheduler_types_into_the_pane() {
    for schedule in schedules() {
        let Some(agent) = schedule.agent_name() else { continue };
        let job = scheduler::job_for(&schedule, 1).expect("an agent starts");
        assert_eq!(job.command, agent, "{}: what the form and the listing judge is what runs", schedule.name);
    }
}