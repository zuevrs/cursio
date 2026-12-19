//! A form that was opened on an Automation which someone else changed after (`rebase::rebase`): what the form holds once the other change is in it, which of the two wins where both touched a thing,
//! and what is said of the other change. The entries are the test's own values: no file is read or written, and nothing is run.

use super::rebase::rebase;
use super::*;
use crate::config::Config;

/// An entry that asks an agent something in a folder, and has keys that the form does not write (its zone, its Computer, whether it is on, how long a run may take).
fn entry() -> ScheduleConfig {
    let text = concat!(
        "[[machine]]\nname = \"box\"\nhost = \"me@box.example\"\n\n",
        "[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\nagent = \"claude\"\nprompt = \"Look at the failing tests\"\nproject = \"~/app\"\n",
        "tz = \"Asia/Tokyo\"\nmachine = \"box\"\nmax_minutes = 5\n",
    );
    Config::parse(text).expect("the entry reads").schedules.list.remove(0)
}

/// The form as it was opened on `was`, and as a person has changed it.
fn opened(was: &ScheduleConfig) -> Draft {
    Draft::of(was)
}

#[test]
fn a_thing_that_only_the_other_change_touched_is_as_it_left_it_and_a_thing_the_person_touched_stays_theirs() {
    let was = entry();
    let opened = opened(&was);
    let mine = Draft { prompt: "Look at the failing tests and fix them".into(), ..opened.clone() };
    let now = ScheduleConfig { agent: Some("codex".into()), ..was.clone() };
    let rebased = rebase(&was, &opened, &mine, &now).expect("the agent changed");
    assert_eq!(rebased.draft.agent_line(), "codex", "the agent that is asked is the one that the other change chose");
    assert_eq!(rebased.draft.prompt, mine.prompt, "what the person typed is theirs still");
    assert_eq!(rebased.draft.when, mine.when);
    assert_eq!(rebased.lines.len(), 1, "one thing was done: {:?}", rebased.lines);
    assert!(rebased.lines[0].contains("claude") && rebased.lines[0].contains("codex"), "it says what it was and what it became: {:?}", rebased.lines);
}

#[test]
fn a_thing_that_both_touched_stays_the_persons_and_the_other_change_is_still_told() {
    let was = entry();
    let opened = opened(&was);
    let mine = opened.clone().picking("omp");
    let now = ScheduleConfig { agent: Some("codex".into()), ..was.clone() };
    let rebased = rebase(&was, &opened, &mine, &now).expect("the agent changed");
    assert_eq!(rebased.draft.agent_line(), "omp", "the agent that the person chose is not taken back by a change that came while they chose");
    assert_eq!(rebased.draft.agent_pick, "omp");
    assert!(rebased.lines.iter().any(|line| line.contains("claude") && line.contains("codex")), "what the other change did is told whichever won: {:?}", rebased.lines);
}

#[test]
fn the_same_change_on_both_sides_is_one_change() {
    let was = entry();
    let opened = opened(&was);
    let mine = opened.clone().picking("codex");
    let now = ScheduleConfig { agent: Some("codex".into()), ..was.clone() };
    let rebased = rebase(&was, &opened, &mine, &now).expect("the agent changed");
    assert!(rebased.draft.says_the_same(&Draft::of(&now)), "nothing is left for a Save to change: {:?}", rebased.draft);
}

#[test]
fn a_form_that_nothing_was_typed_in_comes_to_the_entry_as_it_is_now() {
    let was = entry();
    let opened = opened(&was);
    let now = ScheduleConfig {
        when: "weekdays 07:30".into(),
        agent: Some("codex --model fast".into()),
        prompt: Some("Fix the failing tests".into()),
        on_overlap: Overlap::Queue,
        only_if: Some("git status --short".into()),
        ..was.clone()
    };
    let rebased = rebase(&was, &opened, &opened.clone(), &now).expect("five things changed");
    assert!(rebased.draft.says_the_same(&Draft::of(&now)), "{:?}", rebased.draft);
    assert_eq!(rebased.lines.len(), 5, "the time, the agent, the words, the wait and the check: {:?}", rebased.lines);
}

#[test]
fn what_the_other_change_left_to_the_file_is_not_asked_about() {
    let was = entry();
    let opened = opened(&was);
    let mine = Draft { prompt: "Look again".into(), ..opened.clone() };
    // A switch, a zone, a Computer, a limit and the mark of a run that is done are not the form's: Save writes none of them, so they are no reason to hold a Save.
    let now = ScheduleConfig { enabled: false, tz: Some("UTC".into()), machine: None, max_minutes: 90, done: Some("echo done".into()), ..was.clone() };
    assert_ne!(now, was, "the entry did change");
    assert_eq!(rebase(&was, &opened, &mine, &now), None);
    assert_eq!(rebase(&was, &opened, &mine, &was), None, "an entry that is as it was is nothing to tell");
}

#[test]
fn a_change_of_what_starts_comes_with_its_command_and_the_persons_words_stay_in_the_form() {
    let was = entry();
    let opened = opened(&was);
    let mine = Draft { prompt: "Look at the failing tests and fix them".into(), ..opened.clone() };
    let now = ScheduleConfig { agent: None, prompt: None, command: Some("make test".into()), ..was.clone() };
    let rebased = rebase(&was, &opened, &mine, &now).expect("it starts a command now");
    assert_eq!(rebased.draft.starts, Starts::Command);
    assert_eq!(rebased.draft.command, "make test");
    assert_eq!(rebased.draft.agent_line(), "", "the agent that was asked is gone with the change");
    assert_eq!(rebased.draft.prompt, mine.prompt, "what the person typed for the agent is kept, for the form that asks an agent again");
    let fields = rebased.draft.fields();
    assert_eq!((fields.command.as_deref(), fields.agent, fields.prompt), (Some("make test"), None, None), "a command has no agent to ask, so a Save writes none");
}

#[test]
fn a_space_at_an_end_is_no_touch_of_the_persons() {
    let was = entry();
    let opened = opened(&was);
    let mine = Draft { prompt: format!("{} ", opened.prompt), ..opened.clone() };
    let now = ScheduleConfig { prompt: Some("Fix the failing tests".into()), ..was.clone() };
    let rebased = rebase(&was, &opened, &mine, &now).expect("the words changed");
    assert_eq!(rebased.draft.prompt, "Fix the failing tests", "a form that says what it said when it opened takes what the other change wrote");
}
