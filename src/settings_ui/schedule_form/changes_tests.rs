//! What the form of a change says it changes (`preview::changes_of`): a line for each thing that is different against the entry as the config has it and none for what stays, none for a key that
//! the form does not write, words that are not the person's own are shown plain and cut, and the name of a draft is one that no other Automation has (`free_name`).

use super::preview::changes_of;
use super::*;
use crate::config::Config;

/// An entry that has keys which the form does not write (its zone, its Computer, whether it is on, how long a run may take).
fn entry() -> ScheduleConfig {
    let text = concat!(
        "[[machine]]\nname = \"box\"\nhost = \"me@box.example\"\n\n",
        "[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\nagent = \"claude\"\nprompt = \"Look at the failing tests\"\nproject = \"~/app\"\n",
        "tz = \"Asia/Tokyo\"\nmachine = \"box\"\nenabled = false\nmax_minutes = 5\n",
    );
    Config::parse(text).expect("the entry reads").schedules.list.remove(0)
}

#[test]
fn nothing_the_form_leaves_as_it_is_is_a_change_and_the_keys_it_does_not_write_are_never_told() {
    let was = entry();
    let same = Draft::of(&was).fields();
    assert!(changes_of(&was, &same).is_empty(), "{:?}", changes_of(&was, &same));
    // The zone and the Computer are not the form's to change, so whatever a field of the kind says of them is not a change of the entry.
    let other = ScheduleFields { tz: Some("UTC".into()), machine: Some("elsewhere".into()), ..same };
    assert!(changes_of(&was, &other).is_empty(), "{:?}", changes_of(&was, &other));
}

#[test]
fn each_thing_that_differs_is_one_line_and_a_thing_that_was_not_there_is_said_so() {
    let was = entry();
    let mut now = Draft::of(&was).fields();
    now.when = "weekdays 07:30".into();
    now.project = None;
    now.prompt = Some("Look at the failing tests and fix them".into());
    now.queue = true;
    now.only_if = Some("git status --short".into());
    let lines = changes_of(&was, &now);
    assert_eq!(lines.len(), 5, "the time, the folder, the prompt, the wait and the check: {lines:?}");
    assert!(lines.iter().all(|line| line.contains('\u{2192}')), "each says what it was and what it becomes: {lines:?}");
    let none = tr!("none");
    assert!(lines.iter().any(|line| line.contains("~/app") && line.ends_with(none)), "the folder that goes is said, and what takes its place is none: {lines:?}");
    assert!(lines.iter().any(|line| line.contains(none) && line.contains("git status --short")), "the check that is new was none: {lines:?}");
    // Back to what the entry has: nothing is different.
    assert!(changes_of(&was, &Draft::of(&was).fields()).is_empty());
}

#[test]
fn words_that_are_not_the_persons_own_are_shown_plain_and_cut() {
    let was = entry();
    let mut now = Draft::of(&was).fields();
    now.prompt = Some(format!("Look\u{200b} at\nthe tests \u{202e}{}", "and then some more words ".repeat(40)));
    let lines = changes_of(&was, &now);
    assert_eq!(lines.len(), 1, "{lines:?}");
    let line = &lines[0];
    assert!(!line.contains(['\u{200b}', '\u{202e}', '\n']), "what shows nothing and a line break are not in a line that a person reads: {line:?}");
    assert!(line.chars().count() < 200, "a long text is cut: {} characters", line.chars().count());
}

#[test]
fn the_name_of_a_draft_is_one_that_no_other_automation_has_within_the_length_a_name_may_have() {
    let taken = vec!["summarize".to_string(), "summarize-2".to_string(), "Review".to_string()];
    assert_eq!(free_name("tidy", &taken), "tidy", "a name that is free is the name");
    assert_eq!(free_name("summarize", &taken), "summarize-3", "the first number that is free");
    assert_eq!(free_name("review", &taken), "review-2", "names are held up as the reader of the config holds them, whatever the letter case");
    let long = "x".repeat(crate::config::MOST_SCHEDULE_NAME);
    let made = free_name(&long, std::slice::from_ref(&long));
    assert!(made.chars().count() <= crate::config::MOST_SCHEDULE_NAME && made.ends_with("-2") && made != long, "{made}");
}
