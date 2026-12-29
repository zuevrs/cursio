//! What the form of an Automation says of the runs that are to come (`preview.rs`): up to three times that are the ones the scheduler arms, each on a clock that is named, why there are none where
//! there are none, and what a run would start, on which Computer and in which Folder. Nothing is armed, started or written to tell it: it is a function of a draft, a history and the clock.

use super::preview::{Card, MOST, Why, card_of, entry_of};
use super::*;
use crate::runs::{Run, Status};
use crate::scheduler::preview::Preview;
use crate::testkit::zone::local_in_test;
use crate::zone::{DAY, days_from_civil};

/// The instant, in UTC, of a day and a time on it.
fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> i64 {
    days_from_civil(year, month, day) * DAY + hour * 3600 + minute * 60
}

/// The instant of a time on a clock that is `offset` hours east of UTC.
fn at(offset: i64, year: i64, month: i64, day: i64, hour: i64, minute: i64) -> i64 {
    utc(year, month, day, hour, minute) - offset * 3600
}

/// The name of the entry that these tests change. It is no other test's: the moments that the scheduler has armed are kept by name, for the whole run of the tests.
const NAMED: &str = "form-preview-nightly";

/// Ten in the morning of a Tuesday, in UTC.
fn now() -> i64 {
    utc(2026, 12, 15, 10, 0)
}

/// The United States' Eastern time: its clocks go forward on 2026-03-08 and back on 2026-11-01.
fn new_york() -> Zone {
    Zone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap()
}

/// What a person typed for a command, at this time.
fn draft(when: &str) -> Draft {
    Draft { name: "tidy".into(), when: when.into(), starts: Starts::Command, command: "make".into(), ..Draft::blank() }
}

/// An entry as the config keeps it, to be changed: `more` is lines that are added to its table.
fn base(when: &str, more: &str) -> ScheduleConfig {
    let text = format!("[[schedule]]\nname = \"{NAMED}\"\nwhen = '{when}'\ncommand = \"make\"\nproject = \"~/app\"\n{more}\n");
    let config = config::Config::parse(&text).unwrap();
    assert_eq!(config.schedules.problems, Vec::<String>::new(), "{when}");
    config.schedules.list[0].clone()
}

fn card(draft: &Draft, base: Option<&ScheduleConfig>, history: &[Run], now: i64) -> Card {
    card_of(&entry_of(draft, base), history, &[], now)
}

fn machine(name: &str) -> config::MachineConfig {
    config::MachineConfig { name: name.into(), host: format!("me@{name}"), command: None, ssh_args: Vec::new(), watch: false }
}

#[test]
fn a_draft_is_asked_as_the_entry_it_would_be_saved_as_and_an_old_entry_keeps_what_the_form_has_no_box_for() {
    let typed = Draft { queue: true, only_if: "git status --short".into(), about: "tidies".into(), project: "~/app".into(), ..draft("daily 09:00") };
    let new = entry_of(&typed, None);
    assert_eq!((new.when.as_str(), new.command_text(), new.project_dir(), new.on_overlap), ("daily 09:00", Some("make"), Some("~/app"), Overlap::Queue));
    assert_eq!((new.only_if_text(), new.about_text(), new.enabled, new.machine_name(), new.tz.as_deref()), (Some("git status --short"), Some("tidies"), true, None, None));
    assert_ne!(new.name, "tidy", "a new one is asked under a name that no history and no moment of arming belong to: what the scheduler knows of an Automation that was taken out is not told of this one");

    // The reader of the config keeps only an entry whose Computer is in the file, and a `done` only where its moment is: the two are put in by hand.
    let old = ScheduleConfig {
        machine: Some("box".into()),
        done: Some("at 2026-11-06 09:00".into()),
        ..base("daily 03:00", "tz = \"UTC\"\nenabled = false\nmax_minutes = 15")
    };
    let changed = entry_of(&typed, Some(&old));
    assert_eq!(changed.name, NAMED, "a change is asked under the entry's own name, which is what its runs are kept by");
    assert_eq!(changed.when, "daily 09:00", "what is typed is what is asked");
    assert_eq!((changed.tz.as_deref(), changed.machine_name(), changed.enabled, changed.max_minutes, changed.done.as_deref()), (Some("UTC"), Some("box"), false, 15, Some("at 2026-11-06 09:00")), "the zone, the Computer, the switch and the rest are the entry's");
    // The agent chip and the start line are one thing, as they are when saved: a command has no agent.
    let agent = Draft { starts: Starts::Agent, agent: "claude --model opus".into(), prompt: "tidy up".into(), command: "ignored".into(), ..draft("daily 09:00") };
    let entry = entry_of(&agent, None);
    assert_eq!((entry.agent_name(), entry.prompt_text(), entry.command_text()), (Some("claude --model opus"), Some("tidy up"), None));
}

#[test]
fn the_card_tells_up_to_three_runs_that_are_the_ones_the_scheduler_arms_with_the_clock_and_the_offset_of_each() {
    let _in_new_york = local_in_test(new_york());
    // 2026-03-08: at 02:00 the clock goes to 03:00, so 02:30 is not on it: the run is at the jump, and the nights after it are at their own 02:30.
    let now = at(-5, 2026, 3, 7, 12, 0);
    let told = card(&draft("daily 02:30"), None, &[], now);
    assert_eq!(told.times.len(), MOST, "no more than the scheduler's own preview tells");
    assert_eq!(told.why, Why::Runs, "{told:?}");
    assert!(told.times[0].starts_with("Sun 2026-03-08 03:00 -04:00") && told.times[0].ends_with("(in 14h)"), "{:?}", told.times);
    assert!(told.times[1].starts_with("Mon 2026-03-09 02:30 -04:00") && told.times[2].starts_with("Tue 2026-03-10 02:30 -04:00"), "{:?}", told.times);
    // Each line is what the scheduler's preview says, told on the clock it names: the card has no calendar of its own.
    let entry = entry_of(&draft("daily 02:30"), None);
    let Preview::Runs { zone, times } = Preview::of_entry(&entry, &[], now) else { panic!("it runs") };
    let by_the_scheduler: Vec<String> = times.iter().map(|&time| zone.show(time)).collect();
    assert!(told.times.iter().zip(&by_the_scheduler).all(|(line, said)| line.starts_with(said.as_str())), "{:?} {by_the_scheduler:?}", told.times);
    assert!(!told.care && told.trouble.is_none());
}

#[test]
fn the_time_that_the_clocks_say_twice_and_the_one_that_goes_on_from_its_last_run_are_the_runs_that_the_card_tells() {
    let _in_new_york = local_in_test(new_york());
    // 2026-11-01: at 02:00 the clock goes back to 01:00, so 01:30 is on it twice, and the card tells the first.
    let told = card(&draft("daily 01:30"), None, &[], at(-4, 2026, 10, 31, 12, 0));
    assert!(told.times[0].starts_with("Sun 2026-11-01 01:30 -04:00") && told.times[1].starts_with("Mon 2026-11-02 01:30 -05:00"), "{:?}", told.times);
    // An `every` of an Automation that is changed counts from its last run, as the scheduler does, and a new one from now.
    let every = base("every 6h", "tz = \"UTC\"");
    let began = now() - 2 * 3600;
    let history = [Run { id: 1, schedule: NAMED.into(), started: began, finished: Some(began + 60), status: Status::Done, why: "schedule".into(), seats: Vec::new(), note: None, read: true, finding: None, spent: None }];
    let typed = Draft { name: "nightly".into(), ..draft("every 6h") };
    let from_the_last = card(&typed, Some(&every), &history, now());
    assert!(from_the_last.times[0].contains("(in 4h)") && from_the_last.times[1].contains("(in 10h)"), "{:?}", from_the_last.times);
    let new = card(&typed, None, &history, now());
    assert!(new.times[0].contains("(in 6h)"), "a new one has no last run, though a run of that name is in the history: {:?}", new.times);
}

#[test]
fn where_there_are_no_times_the_card_says_why_and_never_a_time() {
    // What a card is, and not what it says: the kind of it, how many times it tells, and whether it is something to put right.
    let kind = |card: &Card| (card.why, card.times.len(), card.care, card.head.is_empty());
    // Off: nothing is planned until it is switched on, whatever its time is.
    let off = base("daily 09:00", "enabled = false");
    let told = card(&Draft { name: "nightly".into(), ..draft("daily 09:00") }, Some(&off), &[], now());
    assert_eq!(kind(&told), (Why::Off, 0, false, false));
    // An event is not at a time.
    let told = card(&draft("on file_changed \"src/**\""), None, &[], now());
    assert_eq!(kind(&told), (Why::Event, 0, false, false));
    // A moment that ran is used; one that came while nothing ran it is due.
    let used = base("at 2026-12-20 09:00", "tz = \"UTC\"\ndone = \"at 2026-12-20 09:00\"");
    let told = card(&Draft { name: "nightly".into(), ..draft("at 2026-12-20 09:00") }, Some(&used), &[], now());
    assert_eq!(kind(&told), (Why::Spent, 0, false, false));
    // A new one whose moment is behind us has run nothing: it has nothing to come as well, and it is not told used.
    let gone = card(&draft("at 2020-01-01 09:00"), None, &[], now());
    assert_eq!(kind(&gone), (Why::Spent, 0, false, false));
    assert_ne!(gone.head, told.head, "a moment that went by is not the moment that was used: {:?}", gone.head);
    let late = base("at 2026-12-15 08:00", "tz = \"UTC\"");
    let told = card(&Draft { name: "nightly".into(), ..draft("at 2026-12-15 08:00") }, Some(&late), &[], now());
    assert_eq!(kind(&told), (Why::Due, 0, false, false), "a moment has no time after it");
    // Words that cannot be read are told under the time, where they are typed: the card says nothing of them.
    for unread in ["", "sometimes", "every 30x"] {
        let told = card(&draft(unread), None, &[], now());
        assert_eq!(kind(&told), (Why::Unread, 0, false, true), "{unread:?}");
    }
    // A zone that this computer does not know is something to put right, and is told with what the zone files say.
    let nowhere = ScheduleConfig { tz: Some("Nowhere/Land".into()), ..base("daily 09:00", "") };
    let told = card(&Draft { name: "nightly".into(), ..draft("daily 09:00") }, Some(&nowhere), &[], now());
    assert_eq!((told.why, told.care, told.times.is_empty()), (Why::Zone, true, true), "{told:?}");
    assert!(!told.head.is_empty(), "it says what is wrong with the zone: {told:?}");
}

#[test]
fn what_a_run_would_start_is_told_with_the_computer_and_the_folder_it_would_use() {
    // The agent, as the card that names it calls it, and the folder as it is typed.
    let agent = Draft { starts: Starts::Agent, agent: "claude --model opus".into(), project: "~/app".into(), ..draft("daily 09:00") };
    let named = crate::vendors::by_name("claude").expect("a card names claude").spec().display_name;
    let told = card(&agent, None, &[], now());
    assert_eq!(told.starts.len(), 3, "what it starts, where, and in which folder: {:?}", told.starts);
    assert!(told.starts[0].contains(named) && told.starts[2].contains("~/app"), "{:?}", told.starts);
    assert_eq!(told.trouble, None);
    // A command, and no folder: no folder is told that is not there.
    let told = card(&draft("daily 09:00"), None, &[], now());
    assert!(told.starts[0].contains("make") && !told.starts[2].contains("~/app"), "{:?}", told.starts);
    // Nothing chosen yet: neither the agent nor the command of another kind is told, and no guess is made.
    let nothing = Draft { starts: Starts::Agent, command: "ignored".into(), ..draft("daily 09:00") };
    let told = card(&nothing, None, &[], now());
    assert!(!told.starts[0].contains("ignored") && !told.starts[0].contains(named), "{:?}", told.starts);
    assert_ne!(told.starts[0], card(&agent, None, &[], now()).starts[0]);
    // An agent that no card names is the word that was written.
    let own = Draft { starts: Starts::Agent, agent: "my-agent".into(), ..draft("daily 09:00") };
    assert!(card(&own, None, &[], now()).starts[0].contains("my-agent"));
}

#[test]
fn an_entry_that_runs_on_a_computer_names_it_and_one_that_is_not_on_the_list_is_told_as_a_trouble() {
    let on_box = ScheduleConfig { machine: Some("box".into()), ..base("daily 09:00", "") };
    let typed = Draft { name: "nightly".into(), ..draft("daily 09:00") };
    let told = card_of(&entry_of(&typed, Some(&on_box)), &[], &[machine("box"), machine("other")], now());
    assert!(told.starts[1].contains("box"), "{:?}", told.starts);
    assert_eq!(told.trouble, None);
    let told = card_of(&entry_of(&typed, Some(&on_box)), &[], &[machine("other")], now());
    assert!(told.starts[1].contains("box"), "the Computer is named though it is not there: {:?}", told.starts);
    assert!(told.trouble.as_deref().is_some_and(|trouble| trouble.contains("box")), "the one thing that is told as a trouble: {:?}", told.trouble);
    assert!(card(&typed, Some(&base("daily 09:00", "")), &[], now()).trouble.is_none(), "a run on this computer has no place to be missing from");
}

#[test]
fn asking_for_the_card_changes_nothing_and_runs_nothing() {
    // The card is a function of what it is given: asked twice it says the same, and the entry that is changed is not touched.
    let old = ScheduleConfig { machine: Some("box".into()), ..base("daily 09:00", "") };
    let before = old.clone();
    let typed = Draft { name: "nightly".into(), ..draft("weekdays 07:30") };
    let first = card_of(&entry_of(&typed, Some(&old)), &[], &[machine("box")], now());
    assert_eq!(first, card_of(&entry_of(&typed, Some(&old)), &[], &[machine("box")], now()));
    assert_eq!(old, before);
    // And the code of it has no way to start, ask, arm or write anything.
    let source = crate::testkit::tree::read("src/settings_ui/schedule_form/preview.rs");
    for line in source.lines().filter(|line| !line.trim_start().starts_with("//")) {
        for word in ["Command::new", "ask_to_run", "RunSchedule", "write_armed", "atomic_file", "fs::write", "Pick::", "SettingsEvent"] {
            assert!(!line.contains(word), "{word}: {line}");
        }
    }
}
