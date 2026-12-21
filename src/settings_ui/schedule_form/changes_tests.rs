//! What the form of a change says it changes (`preview::changes_of`): a line for each thing that is different against the entry as the config has it and none for what stays, none for a key that
//! the form does not write, words that are not the person's own are shown plain and cut, and the name of a draft is one that no other Automation has (`free_name`).

use super::preview::changes_of;
use super::*;
use crate::config::Config;
use crate::schedule_make::sketch::Origin;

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

/// An entry as the config reads it from `text`.
fn plain(text: &str) -> ScheduleConfig {
    Config::parse(text).expect("the entry reads").schedules.list.remove(0)
}

/// What a message says of an Automation, in a Thread that is not the one that the Automation was made for: its words, the time that it said on the clock that it said it on, and a Thread of another agent,
/// folder and Computer.
fn said(when: Option<&str>, clock: Clock, words: &str) -> Sketch {
    let thread = Origin { folder: Some("~/other".into()), agent: Some("codex".into()), computer: Some("far".into()) };
    Sketch { name: "nightly".into(), prompt: words.into(), altered: false, when: when.map(str::to_string), when_unread: false, clock, origin: thread }
}

/// The same for a message that says something of when that made no time: more than one, or one that cannot be read.
fn said_unread(clock: Clock, words: &str) -> Sketch {
    Sketch { when_unread: true, ..said(None, clock, words) }
}

#[test]
fn what_a_message_leaves_unsettled_in_the_time_of_an_automation_is_told_and_what_it_leaves_alone_is_not() {
    // Daily at 03:00 on the clock of Tokyo.
    let was = entry();
    let left = |sketch: Sketch| Draft::time_left_over(&was, &sketch);
    assert_eq!(left(said(Some("weekdays 07:30"), Clock::Named("Asia/Tokyo".into()), "words")), None, "a time on the Automation's own clock is laid over it and told by the lines of what changes");
    assert_eq!(left(said(Some("weekdays 07:30"), Clock::Named("Europe/Berlin".into()), "words")), Some(TimeLeft::OtherClock), "another zone");
    assert_eq!(left(said(Some("weekdays 07:30"), Clock::Local, "words")), Some(TimeLeft::OtherClock), "this computer's clock is not the Automation's");
    assert_eq!(left(said(Some("weekdays 07:30"), Clock::Unclear("EST".into()), "words")), Some(TimeLeft::OtherClock), "a clock that cannot be read");
    assert_eq!(left(said_unread(Clock::Named("Asia/Tokyo".into()), "words")), Some(TimeLeft::Unread), "something of when that made no time is told, on whatever clock");
    assert_eq!(left(said_unread(Clock::Unclear("EST".into()), "words")), Some(TimeLeft::Unread));
    assert_eq!(left(said(None, Clock::Local, "words")), None, "a message that says nothing of when leaves the time as it is and asks nothing");
    // An Automation with no zone of its own is on this computer's clock, which is the one that a message with no zone means.
    let local = plain("[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\nagent = \"claude\"\nprompt = \"Look\"\nproject = \"~/app\"\n");
    assert_eq!(Draft::time_left_over(&local, &said(Some("weekdays 07:30"), Clock::Local, "words")), None);
    assert_eq!(Draft::time_left_over(&local, &said(Some("weekdays 07:30"), Clock::Named("Asia/Tokyo".into()), "words")), Some(TimeLeft::OtherClock));
    // What is unsettled is not written over: the draft keeps the time of the Automation as it is, and the words that the message gave are laid over it.
    for sketch in [said_unread(Clock::Local, "Look at the new failures"), said(Some("weekdays 07:30"), Clock::Local, "Look at the new failures")] {
        let over = Draft::of_sketch_over(&was, &sketch);
        assert_eq!((over.when.as_str(), over.prompt.as_str()), ("daily 03:00", "Look at the new failures"));
        assert_eq!(changes_of(&was, &over.fields()).len(), 1, "only the words are a change");
    }
    // Two reasons are two lines: the person is told which one it is.
    assert_ne!(TimeLeft::Unread.words(), TimeLeft::OtherClock.words());
}

#[test]
fn a_message_over_an_automation_that_is_there_changes_its_words_and_its_time_and_nothing_that_the_thread_has() {
    // The entry asks claude in ~/app, on the clock of Tokyo and the Computer `box`, and is off.
    let was = entry();
    let over = Draft::of_sketch_over(&was, &said(Some("weekdays 07:30"), Clock::Named("Asia/Tokyo".into()), "Look at the failing tests and fix them"));
    assert_eq!((over.when.as_str(), over.prompt.as_str()), ("weekdays 07:30", "Look at the failing tests and fix them"));
    // Who is asked and where is the Automation's own, whatever Thread the message is in.
    assert_eq!((over.agent_line(), over.project.as_str()), ("claude", "~/app"));
    let fields = over.fields();
    assert_eq!((fields.agent.as_deref(), fields.project.as_deref(), fields.tz.as_deref(), fields.machine.as_deref()), (Some("claude"), Some("~/app"), None, None), "{fields:?}");
    let lines = changes_of(&was, &fields);
    assert_eq!(lines.len(), 2, "the time and the words, and nothing that the Thread has: {lines:?}");
    assert!(lines.iter().all(|line| !line.contains("codex") && !line.contains("~/other") && !line.contains("far")), "{lines:?}");
    // The same message again is no change at all.
    let again = Draft::of_sketch_over(&was, &said(None, Clock::Local, "Look at the failing tests"));
    assert!(changes_of(&was, &again.fields()).is_empty(), "{:?}", changes_of(&was, &again.fields()));
}

#[test]
fn a_time_that_the_message_says_on_another_clock_or_not_clearly_is_not_carried_over_to_an_automation() {
    // Daily at 03:00 on the clock of Tokyo.
    let was = entry();
    let kept = |sketch: Sketch| Draft::of_sketch_over(&was, &sketch).when;
    assert_eq!(kept(said(Some("weekdays 07:30"), Clock::Named("Europe/Berlin".into()), "words")), "daily 03:00", "another zone");
    assert_eq!(kept(said(Some("weekdays 07:30"), Clock::Local, "words")), "daily 03:00", "this computer's clock is not the Automation's");
    assert_eq!(kept(said(Some("weekdays 07:30"), Clock::Unclear("EST".into()), "words")), "daily 03:00", "a clock that cannot be read");
    assert_eq!(kept(said(None, Clock::Named("Asia/Tokyo".into()), "words")), "daily 03:00", "no time said");
    // An Automation with no zone of its own is on this computer's clock, which is the one that a message with no zone means.
    let local = plain("[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\nagent = \"claude\"\nprompt = \"Look\"\nproject = \"~/app\"\n");
    assert_eq!(Draft::of_sketch_over(&local, &said(Some("weekdays 07:30"), Clock::Local, "words")).when, "weekdays 07:30");
    assert_eq!(Draft::of_sketch_over(&local, &said(Some("weekdays 07:30"), Clock::Named("Asia/Tokyo".into()), "words")).when, "daily 03:00", "a zone that it does not have");
}

#[test]
fn the_same_words_in_a_thread_of_another_folder_or_computer_are_not_the_change_of_an_automation() {
    // The entry runs in ~/app on the Computer `box`.
    let was = entry();
    let in_a_thread = |folder: Option<&str>, computer: Option<&str>| {
        Draft::is_of_the_place(&was, &Origin { folder: folder.map(str::to_string), agent: Some("codex".into()), computer: computer.map(str::to_string) })
    };
    assert!(in_a_thread(Some("~/app"), Some("box")), "its own folder and Computer, whatever agent the Thread has");
    assert!(in_a_thread(None, Some("box")), "a Thread that says no folder does not say another one");
    assert!(!in_a_thread(Some("~/other"), Some("box")), "another folder");
    assert!(!in_a_thread(Some("~/app"), None), "this Computer is not `box`");
    assert!(!in_a_thread(Some("~/app"), Some("elsewhere")), "another Computer");
    // An Automation with no folder of its own runs where the server does, and no folder of a Thread on its Computer is another one.
    let loose = plain("[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\n");
    assert!(Draft::is_of_the_place(&loose, &Origin { folder: Some("~/app".into()), agent: None, computer: None }));
    assert!(!Draft::is_of_the_place(&loose, &Origin { folder: Some("~/app".into()), agent: None, computer: Some("box".into()) }), "it runs on this Computer");
}

// The page no longer offers an Automation that starts a command to `of_sketch_over` (`takes_the_words`): this is the second guard, so that no path puts the words of a message into a program.
#[test]
fn a_message_over_an_automation_that_starts_a_command_gives_it_no_words_and_keeps_what_it_runs() {
    let was = plain("[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\ncommand = \"make test\"\nproject = \"~/app\"\n");
    let over = Draft::of_sketch_over(&was, &said(Some("weekdays 07:30"), Clock::Local, "Run the tests every weekday"));
    let fields = over.fields();
    assert_eq!((fields.command.as_deref(), fields.prompt.as_deref(), fields.agent.as_deref()), (Some("make test"), None, None), "a command has no words to ask and no agent: {fields:?}");
    let lines = changes_of(&was, &fields);
    assert_eq!(lines.len(), 1, "only the time: {lines:?}");
}

#[test]
fn only_an_automation_that_starts_an_agent_has_a_place_for_the_words_of_a_message() {
    assert!(Draft::takes_the_words(&entry()), "it asks claude");
    let command = plain("[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\ncommand = \"make test\"\nproject = \"~/app\"\n");
    assert!(!Draft::takes_the_words(&command), "it starts a program, which a message gives no words to");
    // The same line that the Edit of the rule draws it by: a rule that the page calls a program is the one that the form calls a command.
    assert!(Draft::of(&command).starts == Starts::Command && Draft::of(&entry()).starts == Starts::Agent);
}
