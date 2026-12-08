//! The keys `only_if` and `about` of an Automation: what the file says (a free check that is asked before a run that comes by itself, and one line of what the Automation is for), what a blank
//! word comes to, what is refused (a check on a computer that is not this one), what the writer of the form puts in and takes out, and the places that tell them (the template and the reference).
use super::*;
use crate::config_edit::{Change, ScheduleFields, apply};
use crate::testkit::small::template_line;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// An Automation called `tests` with `more` lines in its entry.
fn entry(more: &str) -> String {
    format!("[[schedule]]\nname = \"tests\"\nwhen = \"every 30m\"\ncommand = \"cargo test\"\n{more}\n")
}

#[test]
fn the_check_and_the_line_are_read_trimmed_and_a_blank_one_says_nothing() {
    let config = Config::parse(&entry("only_if = \"  git status --short  \"\nabout = \" Says what changed \"")).unwrap();
    assert_eq!(config.schedules.problems, Vec::<String>::new());
    let one = &config.schedules.list[0];
    assert_eq!((one.only_if_text(), one.about_text()), (Some("git status --short"), Some("Says what changed")));
    for blank in ["", "   "] {
        let config = Config::parse(&entry(&format!("only_if = \"{blank}\"\nabout = \"{blank}\""))).unwrap();
        let one = &config.schedules.list[0];
        assert_eq!((one.only_if_text(), one.about_text()), (None, None), "{blank:?} says nothing");
    }
    // An older file that has neither keeps what it did: no check is asked, and no line is shown.
    let one = Config::parse(&entry("")).unwrap().schedules.list.remove(0);
    assert_eq!((one.only_if, one.about), (None, None));
    // A check that is not text is the entry's mistake, and the entries beside it still run.
    let config = Config::parse(&format!("{}{}", entry("only_if = 3"), "\n[[schedule]]\nname = \"plain\"\nwhen = \"daily 09:00\"\ncommand = \"true\"\n")).unwrap();
    assert_eq!(config.schedules.list.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(), ["plain"], "{:?}", config.schedules.problems);
    assert_eq!(config.schedules.problems.len(), 1);
}

#[test]
fn a_check_that_is_to_run_on_another_computer_is_refused_and_the_other_entries_still_run() {
    let machine = "[[machine]]\nname = \"devbox\"\nhost = \"me@devbox\"\n";
    let plain = "\n[[schedule]]\nname = \"plain\"\nwhen = \"daily 09:00\"\ncommand = \"true\"\n";
    let config = Config::parse(&format!("{machine}{}{plain}", entry("only_if = \"true\"\nmachine = \"devbox\""))).unwrap();
    assert_eq!(config.schedules.list.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(), ["plain"]);
    let problems = config.schedules.problems.join("\n");
    assert!(problems.contains("\"tests\": only_if is asked on this computer only, so it cannot go with machine"), "{problems}");
    // The same entry with a blank check is no such mistake, and a check with no computer is none either.
    for more in ["only_if = \"  \"\nmachine = \"devbox\"", "only_if = \"true\"", "machine = \"devbox\""] {
        let config = Config::parse(&format!("{machine}{}{plain}", entry(more))).unwrap();
        assert_eq!((config.schedules.list.len(), config.schedules.problems.len()), (2, 0), "{more}: {:?}", config.schedules.problems);
    }
}

#[test]
fn the_writer_puts_the_check_and_the_line_in_and_takes_them_out_and_leaves_what_it_does_not_know() {
    let had = "# mine\n[[schedule]]\nname = \"tests\"   # the one\nwhen = \"every 30m\"\ntz = \"UTC\"\ncommand = \"cargo test\"\nmax_minutes = 20\n";
    let with = ScheduleFields {
        name: "tests".into(),
        when: "every 30m".into(),
        command: Some("cargo test".into()),
        only_if: Some("git status --short".into()),
        about: Some("Keeps the tree green".into()),
        ..Default::default()
    };
    let written = apply(had, &[Change::UpdateSchedule { name: "tests".into(), fields: with.clone() }]).unwrap();
    assert!(written.contains("# mine") && written.contains("# the one"), "what the file says around it stays: {written}");
    let one = &Config::parse(&written).unwrap().schedules.list[0];
    assert_eq!((one.only_if_text(), one.about_text()), (Some("git status --short"), Some("Keeps the tree green")), "{written}");
    assert_eq!((one.tz.as_deref(), one.max_minutes), (Some("UTC"), 20), "a key that the form does not know stays");
    // Written again as it is, it is the same; a check that is blank, or none, is taken out with its line.
    assert_eq!(apply(&written, &[Change::UpdateSchedule { name: "tests".into(), fields: with.clone() }]).unwrap(), written);
    for blank in [None, Some("   ".to_string())] {
        let without = ScheduleFields { only_if: blank.clone(), about: blank, ..with.clone() };
        let cleared = apply(&written, &[Change::UpdateSchedule { name: "tests".into(), fields: without }]).unwrap();
        assert!(!cleared.contains("only_if") && !cleared.contains("about"), "{cleared}");
        assert!(cleared.contains("tz = \"UTC\"") && cleared.contains("max_minutes = 20"), "{cleared}");
    }
    // A new entry has them too, and a check that the quotes of a shell would break is written so that it is read back the same.
    let line = "test -n \"$(git status --short)\" && echo 'changes'";
    let added = ScheduleFields { only_if: Some(line.into()), ..with };
    let after = apply("", &[Change::AddSchedule(added)]).unwrap();
    assert_eq!(Config::parse(&after).unwrap().schedules.list[0].only_if_text(), Some(line), "{after}");
}

#[test]
fn the_template_and_the_reference_tell_the_two_keys() {
    for key in ["only_if", "about"] {
        let line = template_line(key);
        assert!(line.starts_with(&format!("{key} = \"")), "{line}");
    }
    let row = REFERENCE.lines().find(|line| line.starts_with("| `[[schedule]]` |")).expect("the reference has a row for [[schedule]]");
    assert!(row.contains("`only_if`") && row.contains("`about`"), "the row lists the keys");
    assert!(row.contains("prints something") && row.contains("quiet"), "and says what the check does");
}
