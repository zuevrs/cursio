//! The line of what an Automation is for (`about`) in the form: what a draft writes of it and what a schedule of the config opens the form with.

use super::*;

/// A draft of a command that says this of itself.
fn command(about: &str) -> Draft {
    Draft { name: "tidy".into(), when: "daily 09:00".into(), starts: Starts::Command, command: "make".into(), about: about.into(), ..Draft::blank() }
}

#[test]
fn a_draft_writes_what_it_is_for_for_either_kind_trimmed_and_nothing_where_it_is_blank() {
    assert_eq!(command("  Builds the docs ").fields().about.as_deref(), Some("Builds the docs"), "the words are trimmed");
    let agent = Draft { starts: Starts::Agent, agent: "claude".into(), ..command("Builds the docs") };
    assert_eq!(agent.fields().about.as_deref(), Some("Builds the docs"), "an agent has a line of it too");
    for blank in ["", "   ", "\t"] {
        assert_eq!(command(blank).fields().about, None, "{blank:?} says nothing");
    }
    assert_eq!(
        command("Builds the docs").fields(),
        ScheduleFields { name: "tidy".into(), when: "daily 09:00".into(), command: Some("make".into()), about: Some("Builds the docs".into()), ..Default::default() },
        "and nothing else moves"
    );
}

#[test]
fn what_a_schedule_of_the_config_says_it_is_for_is_what_the_form_opens_with_and_writes_back() {
    let text = "[[schedule]]\nname = \"build\"\nwhen = \"weekdays 18:30\"\ncommand = \"make\"\nabout = \"Builds the docs\"\n[[schedule]]\nname = \"plain\"\nwhen = \"daily 09:00\"\ncommand = \"make\"\n";
    let list = config::Config::parse(text).unwrap().schedules.list;
    let build = Draft::of(&list[0]);
    assert_eq!(build.about, "Builds the docs");
    assert_eq!(build.fields().about.as_deref(), Some("Builds the docs"), "a change that changes nothing writes the same key");
    assert_eq!(Draft::of(&list[1]).about, "", "an Automation with no line opens with none");
    assert_eq!(Draft::blank().about, "", "and so does a new one");
    assert!(!editing_has_options(&command("Builds the docs"), true), "the line is drawn with the name: it is no reason to open More options");
}
