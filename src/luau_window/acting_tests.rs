//! What a line that a plugin added to a menu of words can answer with, and how the window's half takes it (`Order::Act`, `Said::Acted`): the example plugins `bug-report` and `plan-to-task` run in the VM that
//! a plugin check uses, on made-up notes and plans in more than one language, and what they answer goes through the same reading that the Thread puts every answer through (`plugin_action::outcome`) and, for a
//! rewrite of the draft, through the marks of the chips (`plugin_action::anchors`). A plugin that is gone, a function that is not there and a function that never returns are answered as what they are.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::half::{Half, Order, Said};
use super::world_tests::World;
use crate::plugin_action::anchors::{self, MARK_FIRST};
use crate::plugin_action::material::Material;
use crate::plugin_action::outcome::{self, Made, Outcome};
use crate::plugin_check::{Ask, check_folder};
use crate::plugin_message::Role;
use crate::plugin_proto::PluginStatus;
use crate::scrollsave::SavedChip;

/// What the example `plugin` answers when its `function` is called with `with`, as the check calls it; what the check said was wrong is nothing.
fn gave(plugin: &str, function: &str, with: Value) -> Value {
    let ask = Ask { function: function.into(), with };
    let report = check_folder(&crate::testkit::tree::root().join("plugins").join(plugin), Some(&ask));
    assert!(report.problems.is_empty(), "the example does not load: {:?}", report.problems);
    report.answer.expect("the function answered").gave
}

/// What `bug-report` makes of these `notes`, given as a plugin is given the whole draft.
fn report_of(notes: &str, anchors: Value) -> Value {
    gave("bug-report", "transform_report", json!({ "api": 1, "transform": "report", "on": "draft", "text": notes, "cut": false, "anchors": anchors }))
}

/// What `plan-to-task` makes of the words of an answer of the agent.
fn task_of(plan: &str) -> Value {
    gave("plan-to-task", "act_task", json!({ "api": 1, "action": "task", "on": "message", "role": "agent", "text": plan, "cut": false }))
}

fn made(answer: &Value) -> Made {
    match outcome::read(answer).expect("the answer is taken as words") {
        Outcome::Made(made) => made,
        Outcome::Nothing { note } => panic!("the plugin made nothing: {note}"),
    }
}

const CRASH: &str = "Crash when saving a file\nSteps:\n1. Open the project\n2. Edit a.rs\n3. Press Cmd+S\nExpected: the file is saved\nActual: the app freezes\nEnv: macOS 15";

#[test]
fn report_recognizes_both_typed_and_pasted_line_endings() {
    let notes = format!("{CRASH}\n```\na\n\nb\n```");
    let expected = report_of(&notes, json!([]));
    for newline in ["\r", "\r\n"] {
        assert_eq!(report_of(&notes.replace('\n', newline), json!([])), expected);
    }
}

#[test]
fn the_notes_of_a_bug_become_a_report_with_its_parts_in_order_and_the_plugin_says_what_it_found() {
    let answer = report_of(CRASH, json!([]));
    let made = made(&answer);
    assert_eq!(
        made.text,
        "## Summary\nCrash when saving a file\n\n## Steps to reproduce\n1. Open the project\n2. Edit a.rs\n3. Press Cmd+S\n\n## Expected\nthe file is saved\n\n## Actual\nthe app freezes\n\n## Environment\nEnv: macOS 15"
    );
    assert_eq!(made.note, "3 steps, expected, actual");
    assert_eq!(made.hidden, 0, "nothing in the report is a character that shows nothing");
}

#[test]
fn notes_in_russian_come_through_whole_and_their_labels_are_found() {
    let notes = "\u{41f}\u{440}\u{438}\u{43b}\u{43e}\u{436}\u{435}\u{43d}\u{438}\u{435} \u{43f}\u{430}\u{434}\u{430}\u{435}\u{442} \u{43f}\u{440}\u{438} \u{441}\u{43e}\u{445}\u{440}\u{430}\u{43d}\u{435}\u{43d}\u{438}\u{438}\n\u{428}\u{430}\u{433}\u{438}: \u{43e}\u{442}\u{43a}\u{440}\u{44b}\u{442}\u{44c} \u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442}\n- \u{438}\u{437}\u{43c}\u{435}\u{43d}\u{438}\u{442}\u{44c} \u{444}\u{430}\u{439}\u{43b}\n\u{41e}\u{436}\u{438}\u{434}\u{430}\u{43b}: \u{444}\u{430}\u{439}\u{43b} \u{441}\u{43e}\u{445}\u{440}\u{430}\u{43d}\u{438}\u{442}\u{441}\u{44f}\n\u{41f}\u{43e}\u{43b}\u{443}\u{447}\u{438}\u{43b}: \u{437}\u{430}\u{432}\u{438}\u{441}\u{430}\u{43d}\u{438}\u{435}";
    let made = made(&report_of(notes, json!([])));
    assert_eq!(
        made.text,
        "## Summary\n\u{41f}\u{440}\u{438}\u{43b}\u{43e}\u{436}\u{435}\u{43d}\u{438}\u{435} \u{43f}\u{430}\u{434}\u{430}\u{435}\u{442} \u{43f}\u{440}\u{438} \u{441}\u{43e}\u{445}\u{440}\u{430}\u{43d}\u{435}\u{43d}\u{438}\u{438}\n\n## Steps to reproduce\n1. \u{43e}\u{442}\u{43a}\u{440}\u{44b}\u{442}\u{44c} \u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442}\n2. \u{438}\u{437}\u{43c}\u{435}\u{43d}\u{438}\u{442}\u{44c} \u{444}\u{430}\u{439}\u{43b}\n\n## Expected\n\u{444}\u{430}\u{439}\u{43b} \u{441}\u{43e}\u{445}\u{440}\u{430}\u{43d}\u{438}\u{442}\u{441}\u{44f}\n\n## Actual\n\u{437}\u{430}\u{432}\u{438}\u{441}\u{430}\u{43d}\u{438}\u{435}"
    );
}

#[test]
fn a_summary_that_is_too_long_is_cut_at_a_letter_and_never_in_the_middle_of_one() {
    // Letters of Cyrillic with no space in them, with and without a letter of ASCII before them: a cut by bytes would fall inside a letter at one of the two.
    for prefix in ["", "a"] {
        for letters in [48, 49, 50, 51, 60] {
            let word = format!("{prefix}{}", "\u{436}".repeat(letters));
            let made = made(&report_of(&word, json!([])));
            let summary = made.text.lines().nth(1).expect("the summary line");
            assert!(summary.chars().all(|ch| ch == '\u{436}' || ch == 'a' || ch == '.'), "{prefix:?} {letters}: only whole letters and the dots: {summary:?}");
            if word.len() > 100 {
                assert!(summary.ends_with("...") && summary.len() <= 100 + 3, "{prefix:?} {letters}: a cut summary says so: {summary:?}");
                assert!(word.starts_with(summary.trim_end_matches('.')), "{prefix:?} {letters}: what is left is the start of the words");
            } else {
                assert_eq!(summary, word, "{prefix:?} {letters}: a summary that fits is as it was");
            }
        }
    }
}

#[test]
fn a_block_of_code_goes_through_whole_and_a_chip_is_put_back_where_the_mark_stands_once() {
    // The draft `see @trace.txt crash on save` with a block of code, as the field keeps it: one chip.
    let text = "see @trace.txt crash on save\n```\npanic at src/a.rs:3\n    nested   spaces\n```\nExpected: no crash";
    let start = text.find("@trace.txt").expect("the chip's words");
    let chips = vec![SavedChip { start, end: start + "@trace.txt ".len(), id: "file:trace.txt".into(), label: "trace.txt".into() }];
    let masked = anchors::mask(text, 0..text.len(), &chips).expect("the draft is masked");
    let material = Material::draft(masked.clone(), true).expect("a draft that a plugin may be given");
    let mark = char::from_u32(MARK_FIRST).expect("the first mark");
    assert!(material.text().contains(mark) && !material.text().contains("trace.txt"), "the plugin is given a mark and no path: {:?}", material.text());

    let answer = gave("bug-report", "transform_report", material.argument("report"));
    let made = made(&answer);
    assert_eq!(made.text.matches(mark).count(), 1, "the mark is in the report once: {:?}", made.text);
    assert!(made.text.contains("## Log\n```\npanic at src/a.rs:3\n    nested   spaces\n```"), "the code goes through as it stood, spaces and fences: {:?}", made.text);
    assert!(made.text.ends_with(&format!("## Attachments\n{mark}")), "the chips are put together at the end: {:?}", made.text);

    let rebuilt = masked.rebuild(&made.text).expect("the report holds every mark once");
    assert_eq!(rebuilt.chips.len(), 1);
    let (put, kept) = anchors::replaced(text, 0..text.len(), &chips, &rebuilt).expect("the report takes the place of the draft");
    assert_eq!(&put[kept[0].start..kept[0].end], "@trace.txt ", "the chip stands on its own words in the new draft");
    assert_eq!((kept[0].id.as_str(), kept[0].label.as_str()), ("file:trace.txt", "trace.txt"));
}

#[test]
fn notes_with_nothing_in_them_make_nothing_and_the_plugin_says_why() {
    let answer = report_of("  \n \n", json!([]));
    match outcome::read(&answer).expect("an answer that holds a note only is taken") {
        Outcome::Nothing { note } => assert!(note.contains("no notes"), "{note}"),
        Outcome::Made(made) => panic!("nothing to make, and it made {made:?}"),
    }
}

#[test]
fn a_plan_with_steps_becomes_a_task_draft_with_a_checklist_and_a_little_of_what_was_around_them() {
    let plan = "## Plan: fix the cache\n1. Add a test that fails\n2. Fix `lookup`\n3. Run the suite\n\n```sh\n- not a step\n```\nNotes: this needs the new index";
    let made = made(&task_of(plan));
    assert_eq!(
        made.text,
        "Task: fix the cache\n\nSteps:\n- [ ] Add a test that fails\n- [ ] Fix `lookup`\n- [ ] Run the suite\n\nContext:\n> Notes: this needs the new index"
    );
    assert_eq!(made.note, "3 steps");

    let russian = "\u{41f}\u{43b}\u{430}\u{43d}: \u{43f}\u{43e}\u{447}\u{438}\u{43d}\u{438}\u{442}\u{44c} \u{43a}\u{44d}\u{448}\n1. \u{414}\u{43e}\u{431}\u{430}\u{432}\u{438}\u{442}\u{44c} \u{442}\u{435}\u{441}\u{442}\n2. \u{418}\u{441}\u{43f}\u{440}\u{430}\u{432}\u{438}\u{442}\u{44c} \u{43f}\u{43e}\u{438}\u{441}\u{43a}";
    assert_eq!(
        made_text(&task_of(russian)),
        "Task: \u{41f}\u{43b}\u{430}\u{43d}: \u{43f}\u{43e}\u{447}\u{438}\u{43d}\u{438}\u{442}\u{44c} \u{43a}\u{44d}\u{448}\n\nSteps:\n- [ ] \u{414}\u{43e}\u{431}\u{430}\u{432}\u{438}\u{442}\u{44c} \u{442}\u{435}\u{441}\u{442}\n- [ ] \u{418}\u{441}\u{43f}\u{440}\u{430}\u{432}\u{438}\u{442}\u{44c} \u{43f}\u{43e}\u{438}\u{441}\u{43a}"
    );
}

fn made_text(answer: &Value) -> String {
    made(answer).text
}

#[test]
fn words_with_no_list_in_them_make_no_task_and_the_plugin_says_so() {
    match outcome::read(&task_of("Let us think about it for a while.")).expect("a note only is taken") {
        Outcome::Nothing { note } => assert!(note.contains("no steps"), "{note}"),
        Outcome::Made(made) => panic!("no steps, and it made {made:?}"),
    }
    let only_code = "```\n- a\n- b\n```";
    assert!(matches!(outcome::read(&task_of(only_code)), Ok(Outcome::Nothing { .. })), "a list inside a block of code is code");
}

/// What `plan-to-task` makes of words that were selected in a message: a list that the window drew gives its steps back without their markers.
fn task_of_selection(words: &str) -> Value {
    gave("plan-to-task", "act_task", json!({ "api": 1, "action": "task", "on": "selection", "role": "agent", "text": words, "cut": false }))
}

#[test]
fn lines_selected_in_a_drawn_list_come_without_markers_and_make_a_task_of_their_lines() {
    let made_of = made(&task_of_selection("Add a test that fails\nFix `lookup`\nRun the suite"));
    assert!(made_of.text.contains("Steps:\n- [ ] Add a test that fails\n- [ ] Fix `lookup`\n- [ ] Run the suite"), "one step for each line: {:?}", made_of.text);
    assert_eq!(made_of.note, "3 steps");

    // A bullet that the window drew and a box are no part of the words of a step, and the blank lines of a drag from one step to the next are no step.
    let marked = made_text(&task_of_selection("\u{2022} Add a test\n\n\u{2022} Fix it\n[ ] Run it"));
    assert!(marked.contains("Steps:\n- [ ] Add a test\n- [ ] Fix it\n- [ ] Run it"), "{marked}");

    let russian = made_text(&task_of_selection("\u{414}\u{43e}\u{431}\u{430}\u{432}\u{438}\u{442}\u{44c} \u{442}\u{435}\u{441}\u{442}\n\u{418}\u{441}\u{43f}\u{440}\u{430}\u{432}\u{438}\u{442}\u{44c} \u{43a}\u{44d}\u{448}"));
    assert!(russian.contains("- [ ] \u{418}\u{441}\u{43f}\u{440}\u{430}\u{432}\u{438}\u{442}\u{44c} \u{43a}\u{44d}\u{448}"), "{russian}");

    // Words that have their markers are read as before, and what is no list stays no list: one line, code, and the whole message with no markers.
    assert_eq!(made(&task_of_selection("- one\n- two")).note, "2 steps");
    for nothing in [task_of_selection("Fix the cache and add tests"), task_of_selection("```\na\nb\n```"), task_of("Add a test\nFix it")] {
        assert!(matches!(outcome::read(&nothing), Ok(Outcome::Nothing { .. })), "no list, no task: {nothing}");
    }
}

/// A half whose words arrive on a channel.
fn half() -> (Half, mpsc::Receiver<Said>) {
    let (words, heard) = mpsc::channel();
    (Half::start(move |said| drop(words.send(said))), heard)
}

/// What the half says of asking `ticket`.
fn acted(heard: &mpsc::Receiver<Said>, ticket: u64) -> Result<Value, String> {
    let by = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
    loop {
        match heard.recv_timeout(by.saturating_duration_since(Instant::now())) {
            Ok(Said::Acted { ticket: got, answer }) if got == ticket => return answer,
            Ok(_) => {}
            Err(_) => panic!("the half did not answer asking {ticket} in time"),
        }
    }
}

fn running(heard: &mpsc::Receiver<Said>) {
    let by = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
    loop {
        match heard.recv_timeout(by.saturating_duration_since(Instant::now())) {
            Ok(Said::Standing(standing)) if standing.values().all(|status| *status == PluginStatus::Running) && !standing.is_empty() => return,
            Ok(_) => {}
            Err(_) => panic!("the plugin did not start in time"),
        }
    }
}

#[test]
fn the_half_calls_a_line_with_the_words_it_is_given_and_answers_the_ticket_it_was_asked_under() {
    let world = World::new("window-half-acting");
    world.plugin("writer", "function act_task(input)\n  return { text = input.action .. ':' .. input.role .. ':' .. input.text, note = 'made' }\nend");
    world.approve("writer");
    let (half, heard) = half();
    half.send(Order::Sync(world.wanted(&["writer"])));
    running(&heard);

    let argument = json!({ "api": 1, "action": "task", "on": "message", "role": "agent", "text": "a b", "cut": false });
    half.send(Order::Act { plugin: "writer".into(), function: "act_task".into(), ticket: 7, argument });
    let answer = acted(&heard, 7).expect("an answer");
    let made = made(&answer);
    assert_eq!((made.text.as_str(), made.note.as_str()), ("task:agent:a b", "made"), "the code was given the line, the role and the words, and made words from them");
}

#[test]
fn two_askings_that_are_out_at_once_are_answered_each_under_its_own_ticket() {
    let world = World::new("window-half-acting-two");
    world.plugin("writer", "function act_task(input)\n  return input.text\nend");
    world.approve("writer");
    let (half, heard) = half();
    half.send(Order::Sync(world.wanted(&["writer"])));
    running(&heard);

    for (ticket, words) in [(1, "first"), (2, "second")] {
        half.send(Order::Act { plugin: "writer".into(), function: "act_task".into(), ticket, argument: json!({ "text": words }) });
    }
    assert_eq!(acted(&heard, 1).expect("the first"), json!("first"), "each answer is the words of the asking that it carries the ticket of");
    assert_eq!(acted(&heard, 2).expect("the second"), json!("second"));
}

#[test]
fn a_line_whose_plugin_was_turned_off_or_whose_function_is_not_there_answers_with_the_reason_and_no_words() {
    let world = World::new("window-half-acting-gone");
    world.plugin("writer", "function act_task(input)\n  return 'here'\nend\nfunction act_broken(input)\n  error('no words today')\nend");
    world.approve("writer");
    let (half, heard) = half();
    half.send(Order::Sync(world.wanted(&["writer"])));
    running(&heard);

    half.send(Order::Act { plugin: "writer".into(), function: "act_missing".into(), ticket: 1, argument: json!({}) });
    let missing = acted(&heard, 1).expect_err("there is no such function");
    assert!(missing.starts_with("unknown_method: "), "{missing}");
    half.send(Order::Act { plugin: "writer".into(), function: "act_broken".into(), ticket: 2, argument: json!({}) });
    assert!(acted(&heard, 2).is_err(), "a function that raises gives no words");

    half.send(Order::Sync(world.wanted(&[])));
    half.send(Order::Act { plugin: "writer".into(), function: "act_task".into(), ticket: 3, argument: json!({}) });
    let gone = acted(&heard, 3).expect_err("the plugin is not there");
    assert!(gone.starts_with("refused: ") && gone.contains("is not running"), "a plugin that was turned off while the menu stood open is asked nothing: {gone}");
}

#[test]
fn a_function_that_never_returns_is_stopped_and_the_answer_says_it_took_too_long() {
    let world = World::new("window-half-acting-slow");
    world.plugin("writer", "function act_task(input)\n  while true do end\nend");
    world.approve("writer");
    let (half, heard) = half();
    half.send(Order::Sync(world.wanted(&["writer"])));
    running(&heard);

    half.send(Order::Act { plugin: "writer".into(), function: "act_task".into(), ticket: 1, argument: json!({}) });
    let slow = acted(&heard, 1).expect_err("a loop that does not end");
    assert!(slow.starts_with("timeout: "), "{slow}");
}

#[test]
fn what_a_plugin_answers_with_is_read_as_words_or_refused_and_never_as_a_place_or_a_program() {
    let _ = Role::Agent;
    for refused in [json!({ "text": "x", "to": "clipboard" }), json!({ "text": "x", "send": true }), json!({ "text": "x", "file": "/tmp/a" }), json!({ "text": "x", "run": "ls" }), json!(7), json!([1, 2])] {
        assert!(outcome::read(&refused).is_err(), "{refused} is not words");
    }
    assert!(matches!(outcome::read(&json!("plain words")), Ok(Outcome::Made(_))));
    assert!(matches!(outcome::read(&Value::Null), Ok(Outcome::Nothing { .. })));
}
