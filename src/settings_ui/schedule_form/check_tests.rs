//! The free check in the form of an Automation (`only_if`): what a draft writes of it, what a schedule of the config opens the form with, and when the options that hold it open by themselves.

use super::*;

/// A draft of a command with this check.
fn command(check: &str) -> Draft {
    Draft { name: "tidy".into(), when: "daily 09:00".into(), starts: Starts::Command, command: "make".into(), only_if: check.into(), ..Draft::blank() }
}

#[test]
fn a_draft_writes_the_check_for_either_kind_and_nothing_where_it_is_blank() {
    assert_eq!(command(" git status --short ").fields().only_if.as_deref(), Some("git status --short"), "the words are trimmed");
    let agent = Draft { starts: Starts::Agent, agent: "claude".into(), ..command("git status --short") };
    assert_eq!(agent.fields().only_if.as_deref(), Some("git status --short"), "an agent is asked after the check too");
    for blank in ["", "   ", "\t"] {
        assert_eq!(command(blank).fields().only_if, None, "{blank:?} is no check");
    }
    assert_eq!(
        command("git status --short").fields(),
        ScheduleFields { name: "tidy".into(), when: "daily 09:00".into(), command: Some("make".into()), only_if: Some("git status --short".into()), ..Default::default() },
        "and nothing else moves"
    );
}

#[test]
fn what_a_schedule_of_the_config_says_of_its_check_is_what_the_form_opens_with_and_writes_back() {
    let text = "[[schedule]]\nname = \"build\"\nwhen = \"weekdays 18:30\"\ncommand = \"make\"\nonly_if = \"git diff --stat\"\n[[schedule]]\nname = \"plain\"\nwhen = \"daily 09:00\"\ncommand = \"make\"\n";
    let list = config::Config::parse(text).unwrap().schedules.list;
    let build = Draft::of(&list[0]);
    assert_eq!(build.only_if, "git diff --stat");
    assert_eq!(build.fields().only_if.as_deref(), Some("git diff --stat"), "a change that changes nothing writes the same key");
    assert_eq!(Draft::of(&list[1]).only_if, "", "an Automation with no check opens with none");
    assert_eq!(Draft::blank().only_if, "", "and so does a new one");
}

#[test]
fn the_options_open_by_themselves_for_an_automation_that_has_a_check_and_not_for_a_new_form() {
    assert!(editing_has_options(&command("git status --short"), true));
    assert!(!editing_has_options(&command(""), true));
    assert!(!editing_has_options(&command("   "), true), "spaces are no check");
    assert!(!editing_has_options(&command("git status --short"), false), "a new form begins with its defaults");
}
