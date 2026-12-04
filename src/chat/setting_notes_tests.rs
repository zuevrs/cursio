//! The quiet note that a change of a setting leaves in the Thread, and the rule that keeps a run of changes of one setting as one line (`build142` t4 and t5):
//! the words are one function for both doors, five moves of a slider leave one note with the last value, an answer or another setting ends the run, a
//! move that comes back to where the run began takes the note away, and an agent's refusal leaves its red note alone. A Thread that nobody has written to
//! has no note for a press, because the chip under its field already says the value (`fix474`); a typed command answers there as everywhere.

use super::setting_notes::{Called, Noted, WHAT_APPROVAL, WHAT_CONTEXT, WHAT_MODE, WHAT_MODEL, WHAT_THINKING, drawn, set_words};
use super::*;

fn setting(id: &str, category: &str, current: &str, values: &[&str]) -> Setting {
    Setting {
        id: id.into(),
        name: id.into(),
        category: category.into(),
        current: current.into(),
        choices: values.iter().map(|value| Choose { value: value.to_string(), name: value.to_uppercase(), note: String::new(), group: String::new() }).collect(),
        note: String::new(),
    }
}

/// A Thread whose agent is up and has a model (`a`, `b`, `c`) and how much it thinks (`low`, `medium`, `high`, `max`), and in which nothing was said yet: the
/// first screen.
fn fresh() -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "A".into(), cwd: "/a".into(), ready: true, session: None });
    log.apply(Event::Settings {
        items: vec![
            setting("model", "model", "a", &["a", "b", "c"]),
            setting("effort", "thought_level", "low", &["low", "medium", "high", "max"]),
        ],
    });
    log
}

/// The same Thread after its first message: a change of a setting is a line of the Thread from here on.
fn up() -> ChatLog {
    let mut log = fresh();
    log.apply(Event::User { text: "hello".into(), queued: false, files: Vec::new() });
    log
}

fn model(title: &str) -> Called {
    Called { what: WHAT_MODEL, title: title.into() }
}

fn thinking(title: &str) -> Called {
    Called { what: WHAT_THINKING, title: title.into() }
}

/// What the window does for a press on a row of a menu: it reads the value that the agent last said, asks, and the agent says its settings at once.
fn press(log: &mut ChatLog, id: &str, value: &str, called: &Called, answers: bool) -> Noted {
    let before = log.setting_value(id).map(str::to_string);
    let noted = log.note_setting(id, value, called, before.as_deref(), answers);
    let mut items = log.settings.clone();
    if let Some(setting) = items.iter_mut().find(|setting| setting.id == id) {
        setting.current = value.to_string();
    }
    log.apply(Event::Settings { items });
    noted
}

/// A slider stop or a row of the model's menu: the press of a person, which does not answer for the value that is lit.
fn pressed(log: &mut ChatLog, id: &str, value: &str, called: &Called) -> Noted {
    press(log, id, value, called, false)
}

/// What the Thread says in its notes, in order: the words and whether the note is red.
fn notes(log: &ChatLog) -> Vec<(String, bool)> {
    log.items
        .iter()
        .filter_map(|item| match item {
            Item::Note { text, bad } => Some((text.clone(), *bad)),
            _ => None,
        })
        .collect()
}

fn words(log: &ChatLog) -> Vec<String> {
    notes(log).into_iter().map(|(text, _)| text).collect()
}

fn said(log: &mut ChatLog, text: &str) {
    log.apply(Event::Said { text: text.into(), fresh: true });
}

#[test]
fn one_function_says_the_words_for_every_door() {
    assert_eq!(set_words("Model", "Claude Opus 4.1"), "Model set to Claude Opus 4.1.");
    assert_eq!(set_words(WHAT_THINKING, "High"), "Thinking set to High.");
    assert_eq!((WHAT_MODEL, WHAT_THINKING, WHAT_MODE, WHAT_CONTEXT), ("Model", "Thinking", "Mode", "Context"));
}

#[test]
fn a_change_leaves_one_quiet_note_at_the_end() {
    let mut log = up();
    said(&mut log, "Hello.");
    assert_eq!(pressed(&mut log, "model", "b", &model("Claude Opus 4.1")), Noted::Added);
    assert_eq!(notes(&log), vec![("Model set to Claude Opus 4.1.".to_string(), false)]);
    assert!(matches!(log.items.last(), Some(Item::Note { bad: false, .. })), "the note ends the Thread");
    let lines = log.describe();
    assert!(lines.iter().any(|line| line == "note: Model set to Claude Opus 4.1."), "{lines:?}");
}

#[test]
fn a_note_that_the_window_put_stays_when_the_agent_says_it_is_up_again() {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "A".into(), cwd: "/a".into(), ready: false, session: None });
    log.apply(Event::Settings { items: vec![setting("model", "model", "a", &["a", "b"])] });
    // MENDED to the new fact by fix474: a press says nothing on a Thread that nobody wrote to, so the line of this Thread is the answer to a typed command.
    press(&mut log, "model", "b", &model("B"), true);
    log.apply(Event::Hello { who: "A".into(), cwd: "/a".into(), ready: true, session: None });
    assert_eq!(words(&log), vec!["Model set to B."]);
}

#[test]
fn five_moves_of_one_slider_leave_one_note_with_the_last_value() {
    let mut log = up();
    assert_eq!(pressed(&mut log, "effort", "medium", &thinking("Medium")), Noted::Added);
    let told = log.told;
    for (value, title) in [("high", "High"), ("max", "Max"), ("high", "High"), ("medium", "Medium")] {
        assert_eq!(pressed(&mut log, "effort", value, &thinking(title)), Noted::Replaced, "{value}");
    }
    assert_eq!(words(&log), vec!["Thinking set to Medium."]);
    assert!(log.told > told, "a line that was changed in place is news to the window");
    assert_eq!(log.setting_value("effort"), Some("medium"));
}

#[test]
fn a_move_that_says_the_line_again_changes_nothing() {
    let mut log = up();
    pressed(&mut log, "effort", "high", &thinking("High"));
    let told = log.told;
    // The agent's own frame of its settings is an event of its own and is left out: it is the note that is counted.
    assert_eq!(log.note_setting("effort", "high", &thinking("High"), Some("high"), true), Noted::Nothing);
    assert_eq!(words(&log), vec!["Thinking set to High."]);
    assert_eq!(log.told, told, "nothing was written, so nothing is told");
}

#[test]
fn a_move_an_answer_and_a_move_leave_two_notes() {
    let mut log = up();
    pressed(&mut log, "effort", "medium", &thinking("Medium"));
    said(&mut log, "Done.");
    log.apply(Event::Done { how: How::Fine, words: String::new(), secs: 1 });
    assert_eq!(pressed(&mut log, "effort", "high", &thinking("High")), Noted::Added);
    assert_eq!(words(&log), vec!["Thinking set to Medium.", "Thinking set to High."]);
}

#[test]
fn a_message_or_a_row_of_work_after_the_note_ends_the_run() {
    let mut log = up();
    pressed(&mut log, "effort", "medium", &thinking("Medium"));
    log.apply(Event::User { text: "go on".into(), queued: false, files: Vec::new() });
    assert_eq!(pressed(&mut log, "effort", "high", &thinking("High")), Noted::Added);
    log.apply(Event::ToolBegan { id: "t1".into(), title: "Run it".into(), kind: "execute".into(), parent: None, agent: None, args: None });
    assert_eq!(pressed(&mut log, "effort", "max", &thinking("Max")), Noted::Added);
    assert_eq!(words(&log), vec!["Thinking set to Medium.", "Thinking set to High.", "Thinking set to Max."]);
}

#[test]
fn a_model_change_and_an_effort_change_leave_two_notes_and_each_run_folds_alone() {
    let mut log = up();
    assert_eq!(pressed(&mut log, "model", "b", &model("B")), Noted::Added);
    assert_eq!(pressed(&mut log, "effort", "medium", &thinking("Medium")), Noted::Added);
    assert_eq!(pressed(&mut log, "effort", "high", &thinking("High")), Noted::Replaced);
    assert_eq!(words(&log), vec!["Model set to B.", "Thinking set to High."]);
    // The model after the effort is a line of its own: the run that ended the Thread is the effort's.
    assert_eq!(pressed(&mut log, "model", "c", &model("C")), Noted::Added);
    assert_eq!(words(&log), vec!["Model set to B.", "Thinking set to High.", "Model set to C."]);
}

#[test]
fn the_same_command_typed_twice_is_one_note() {
    let mut log = up();
    assert_eq!(press(&mut log, "model", "b", &model("Claude Opus 4.1"), true), Noted::Added);
    assert_eq!(press(&mut log, "model", "b", &model("Claude Opus 4.1"), true), Noted::Nothing);
    assert_eq!(words(&log), vec!["Model set to Claude Opus 4.1."]);
}

#[test]
fn a_command_typed_for_the_value_in_use_still_answers() {
    let mut log = up();
    assert_eq!(press(&mut log, "model", "a", &model("A"), true), Noted::Added, "the command answers, as it always did");
    assert_eq!(words(&log), vec!["Model set to A."]);
}

#[test]
fn a_press_on_the_row_that_is_lit_says_nothing() {
    let mut log = up();
    assert_eq!(pressed(&mut log, "model", "a", &model("A")), Noted::Nothing);
    assert!(notes(&log).is_empty());
    assert!(log.setting_run.is_none(), "no run began");
}

#[test]
fn a_move_that_comes_back_to_where_the_run_began_takes_the_note_away() {
    let mut log = up();
    pressed(&mut log, "effort", "high", &thinking("High"));
    assert_eq!(pressed(&mut log, "effort", "low", &thinking("Low")), Noted::TookAway);
    assert!(notes(&log).is_empty(), "{:?}", log.items.len());
    assert!(log.setting_run.is_none());
    // The next move begins a run of its own, from where the setting is now.
    assert_eq!(pressed(&mut log, "effort", "medium", &thinking("Medium")), Noted::Added);
    assert_eq!(words(&log), vec!["Thinking set to Medium."]);
}

#[test]
fn a_typed_command_that_comes_back_to_where_the_run_began_still_answers() {
    let mut log = up();
    assert_eq!(press(&mut log, "effort", "high", &thinking("High"), true), Noted::Added);
    // A person who typed two commands is answered by the second as well: the line says what is set now, and is not taken away.
    assert_eq!(press(&mut log, "effort", "low", &thinking("Low"), true), Noted::Replaced);
    assert_eq!(words(&log), vec!["Thinking set to Low."]);
}

#[test]
fn five_moves_that_end_where_they_began_leave_nothing() {
    let mut log = up();
    for (value, title) in [("medium", "Medium"), ("high", "High"), ("max", "Max"), ("medium", "Medium"), ("low", "Low")] {
        pressed(&mut log, "effort", value, &thinking(title));
    }
    assert!(notes(&log).is_empty());
}

#[test]
fn a_return_does_not_take_a_note_that_was_answered_after() {
    let mut log = up();
    pressed(&mut log, "effort", "high", &thinking("High"));
    said(&mut log, "An answer.");
    // The run is over, and the setting is back where it was before the note: a new line, as the Thread was told that it was high in between.
    assert_eq!(pressed(&mut log, "effort", "low", &thinking("Low")), Noted::Added);
    assert_eq!(words(&log), vec!["Thinking set to High.", "Thinking set to Low."]);
}

#[test]
fn a_setting_the_agent_never_named_is_never_taken_away() {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "A".into(), cwd: "/a".into(), ready: true, session: None });
    // MENDED to the new fact by fix474: the Thread has had its first message (a press on a Thread that nobody wrote to says nothing).
    log.apply(Event::User { text: "hello".into(), queued: false, files: Vec::new() });
    // `before` is not known, so a move that says the same value again is a move and not a return.
    assert_eq!(log.note_setting("effort", "high", &thinking("High"), None, false), Noted::Added);
    assert_eq!(log.note_setting("effort", "low", &thinking("Low"), None, false), Noted::Replaced);
    assert_eq!(log.note_setting("effort", "high", &thinking("High"), None, false), Noted::Replaced);
    assert_eq!(words(&log), vec!["Thinking set to High."]);
}

#[test]
fn a_refusal_of_the_value_takes_the_quiet_note_away_and_its_red_note_stands_alone() {
    let mut log = up();
    pressed(&mut log, "model", "b", &model("Claude Opus 4.1"));
    // The engine puts the setting back and says why.
    log.apply(Event::Settings { items: vec![setting("model", "model", "a", &["a", "b", "c"]), setting("effort", "thought_level", "low", &["low", "medium", "high", "max"])] });
    log.apply(Event::Note { text: "model did not change to b: not on your plan".into(), bad: true });
    assert_eq!(notes(&log), vec![("model did not change to b: not on your plan".to_string(), true)]);
    assert!(log.setting_run.is_none(), "the run is over with its note");
}

#[test]
fn a_refusal_of_another_value_or_another_setting_leaves_the_quiet_note() {
    let mut log = up();
    pressed(&mut log, "model", "b", &model("B"));
    log.apply(Event::Note { text: "model did not change to c: not on your plan".into(), bad: true });
    log.apply(Event::Note { text: "effort did not change to b: no".into(), bad: true });
    assert_eq!(
        notes(&log),
        vec![
            ("Model set to B.".to_string(), false),
            ("model did not change to c: not on your plan".to_string(), true),
            ("effort did not change to b: no".to_string(), true)
        ]
    );
}

#[test]
fn a_refusal_that_comes_after_something_else_leaves_both_notes_in_the_order_they_came() {
    let mut log = up();
    pressed(&mut log, "model", "b", &model("B"));
    said(&mut log, "Working on it.");
    log.apply(Event::Note { text: "model did not change to b: not on your plan".into(), bad: true });
    assert_eq!(notes(&log), vec![("Model set to B.".to_string(), false), ("model did not change to b: not on your plan".to_string(), true)]);
}

#[test]
fn a_plain_note_of_the_agent_after_the_note_is_no_refusal() {
    let mut log = up();
    pressed(&mut log, "model", "b", &model("B"));
    log.apply(Event::Note { text: "model did not change to b: not on your plan".into(), bad: false });
    assert_eq!(words(&log), vec!["Model set to B.", "model did not change to b: not on your plan"]);
}

#[test]
fn a_message_that_waits_is_not_after_the_note() {
    let mut log = up();
    pressed(&mut log, "effort", "medium", &thinking("Medium"));
    log.apply(Event::User { text: "when you are done".into(), queued: true, files: Vec::new() });
    // The move folds into the note that stands right before what waits, and what waits stays the last.
    assert_eq!(pressed(&mut log, "effort", "high", &thinking("High")), Noted::Replaced);
    assert_eq!(words(&log), vec!["Thinking set to High."]);
    assert!(matches!(log.items.last(), Some(Item::User { queued: true, .. })));
    // Another setting is a line of its own, written before what waits.
    assert_eq!(pressed(&mut log, "model", "b", &model("B")), Noted::Added);
    assert_eq!(words(&log), vec!["Thinking set to High.", "Model set to B."]);
    assert!(matches!(log.items.last(), Some(Item::User { queued: true, .. })));
    // MENDED to the new fact by fix474: the first message, the two lines and what waits (the Thread began with the message, which a line needs before it).
    assert_eq!(log.items.len(), 4);
}

#[test]
fn a_return_takes_the_note_out_from_before_a_message_that_waits() {
    let mut log = up();
    pressed(&mut log, "effort", "high", &thinking("High"));
    log.apply(Event::User { text: "when you are done".into(), queued: true, files: Vec::new() });
    assert_eq!(pressed(&mut log, "effort", "low", &thinking("Low")), Noted::TookAway);
    // MENDED to the new fact by fix474: the first message stands before it (a line needs one), so the message and what waits are left.
    assert_eq!(log.items.len(), 2, "only the first message and what waits are left");
    assert!(matches!(&log.items[1], Item::User { queued: true, text, .. } if text == "when you are done"));
}

#[test]
fn a_refusal_takes_the_note_out_from_before_a_message_that_waits_and_stands_in_its_place() {
    let mut log = up();
    pressed(&mut log, "model", "b", &model("B"));
    log.apply(Event::User { text: "when you are done".into(), queued: true, files: Vec::new() });
    log.apply(Event::Note { text: "model did not change to b: no".into(), bad: true });
    // MENDED to the new fact by fix474: the first message stands before the note (a line needs one).
    assert_eq!(log.items.len(), 3);
    assert!(matches!(&log.items[1], Item::Note { bad: true, .. }));
    assert!(matches!(&log.items[2], Item::User { queued: true, .. }));
}

/// MENDED to the new fact by b968. This said that a replay from the beginning took the note out with the rows (`the note goes with the rows`, and the next press
/// told only its own line). The window's note is not what the session told, but it is the person's own change, so it stays across the replay now
/// (`chat::carried_notes`, `carried_notes_tests`) and comes back when the agent is up, there being no message before it. What the replay still forgets is the RUN: the
/// next press of the same setting cannot change that line in place, and adds a line of its own.
#[test]
fn a_conversation_told_again_from_its_beginning_forgets_the_run_and_keeps_its_note() {
    // MENDED to the new fact by fix474: the line that stood before every message is the answer to a typed command (a press writes none on a Thread that nobody wrote to),
    // and the press that follows the replay comes after the first message that the replay told.
    let mut log = fresh();
    press(&mut log, "effort", "high", &thinking("High"), true);
    log.apply(Event::Reset);
    assert!(log.setting_run.is_none());
    assert!(notes(&log).is_empty(), "what the window put is not told by the session: the note is on its way back and the agent is not up yet");
    log.apply(Event::Hello { who: "A".into(), cwd: "/a".into(), ready: true, session: None });
    assert_eq!(words(&log), vec!["Thinking set to High."], "no message of the person stood before it: it comes back when the agent is up");
    log.apply(Event::Settings { items: vec![setting("effort", "thought_level", "high", &["low", "medium", "high", "max"])] });
    log.apply(Event::User { text: "hello".into(), queued: false, files: Vec::new() });
    assert_eq!(pressed(&mut log, "effort", "max", &thinking("Max")), Noted::Added);
    assert_eq!(words(&log), vec!["Thinking set to High.", "Thinking set to Max."], "the run is gone, so the new press is a line of its own");
}

#[test]
fn a_note_in_place_is_news_and_the_list_that_reads_the_thread_sees_the_new_words() {
    let mut log = up();
    pressed(&mut log, "effort", "medium", &thinking("Medium"));
    let (before, told) = (log.describe(), log.told);
    pressed(&mut log, "effort", "high", &thinking("High"));
    let after = log.describe();
    assert!(before.iter().any(|line| line == "note: Thinking set to Medium."), "{before:?}");
    assert!(after.iter().any(|line| line == "note: Thinking set to High."), "{after:?}");
    assert!(!after.iter().any(|line| line.contains("Medium")), "{after:?}");
    assert!(log.told > told);
    // Taking it away is news too.
    let told = log.told;
    pressed(&mut log, "effort", "low", &thinking("Low"));
    assert!(log.told > told);
    assert!(!log.describe().iter().any(|line| line.contains("Thinking set")));
}

#[test]
fn what_the_agent_will_say_of_a_change_is_looked_for_from_the_note_that_it_takes_the_words_of_or_from_the_end() {
    let mut log = up();
    said(&mut log, "Hello.");
    // MENDED to the new fact by fix474: the places are counted from the end that the Thread has after its first message and the answer to it.
    let end = log.items.len();
    assert_eq!(log.change_from("effort", WHAT_THINKING), end, "no note: the end");
    pressed(&mut log, "effort", "medium", &thinking("Medium"));
    assert_eq!(log.change_from("effort", WHAT_THINKING), end, "the note of the run is the place that its words are taken in");
    assert_eq!(log.change_from("model", WHAT_MODEL), end + 1, "another setting asks at the end, after the note");
    assert_eq!(log.change_from("effort", WHAT_MODEL), end + 1, "and the same id under other words is another run");
    log.apply(Event::User { text: "when you are done".into(), queued: true, files: Vec::new() });
    assert_eq!(log.change_from("model", WHAT_MODEL), end + 1, "what waits is not the end: new lines are written before it");
    assert_eq!(log.change_from("effort", WHAT_THINKING), end);
}

#[test]
fn a_refusal_of_a_move_that_said_its_words_in_the_note_of_the_run_is_found_from_where_the_card_looked() {
    let mut log = up();
    pressed(&mut log, "effort", "medium", &thinking("Medium"));
    let from = log.change_from("effort", WHAT_THINKING);
    assert_eq!(pressed(&mut log, "effort", "high", &thinking("High")), Noted::Replaced);
    log.apply(Event::Note { text: "effort did not change to high: no such level".into(), bad: true });
    assert_eq!(log.items.len(), from + 1, "the red note stands where the quiet one stood");
    assert!(matches!(&log.items[from], Item::Note { bad: true, text } if text.starts_with("effort did not change to high: ")), "{:?}", log.items[from]);
}

#[test]
fn the_run_is_about_one_setting_by_its_words_as_well_as_its_id() {
    // The same setting changed by two doors that call it by different words is two lines: the Thread never says one thing as two things.
    let mut log = up();
    pressed(&mut log, "model", "b", &model("B"));
    let other = Called { what: WHAT_CONTEXT, title: "1M".into() };
    assert_eq!(pressed(&mut log, "model", "c", &other), Noted::Added);
    assert_eq!(words(&log), vec!["Model set to B.", "Context set to 1M."]);
}

/// What the window draws for the note of a change is `what: title`, whichever of the five things changed, and a title keeps whatever it holds (a full stop, the words
/// `set to`); a note that is not the words of `set_words` has none, so every other note is drawn as it was.
#[test]
fn the_drawn_words_of_a_change_are_what_it_is_of_and_its_title_and_no_other_note_has_any() {
    for (what, title, said) in [
        (WHAT_THINKING, "Default", "Thinking: Default"),
        (WHAT_MODEL, "Claude Opus 4.1", "Model: Claude Opus 4.1"),
        (WHAT_MODE, "build", "Mode: build"),
        (WHAT_CONTEXT, "1M", "Context: 1M"),
        (WHAT_APPROVAL, "Ask and remember", "Approval mode: Ask and remember"),
        (WHAT_MODEL, "GPT-5.2 set to go.", "Model: GPT-5.2 set to go."),
    ] {
        assert_eq!(drawn(&set_words(what, title)).as_deref(), Some(said), "{what} {title}");
    }
    for not in ["", "Model set to", "Model set to .", "Model set to  .", "Sandbox set to Read only.", "Approval mode set to", "approval mode set to x.", "model set to x.", "effort did not change to high: no", "Continued with Codex", "Thinking: Default"] {
        assert_eq!(drawn(not), None, "{not:?}");
    }
}

// ---- fix474: a Thread that nobody wrote to has no line for a press, and a line never says the level that was only asked for ----------------------------------------

/// The agent says its settings with `value` held for `id`, the others as they were.
fn holds(log: &mut ChatLog, id: &str, value: &str) {
    let mut items = log.settings.clone();
    if let Some(setting) = items.iter_mut().find(|setting| setting.id == id) {
        setting.current = value.to_string();
    }
    log.apply(Event::Settings { items });
}

#[test]
fn a_press_on_a_thread_that_nobody_wrote_to_says_nothing_and_the_agent_still_holds_the_value() {
    let mut log = fresh();
    assert_eq!(pressed(&mut log, "model", "b", &model("B")), Noted::Nothing);
    assert_eq!(pressed(&mut log, "effort", "max", &thinking("Max")), Noted::Nothing);
    assert!(log.items.is_empty(), "the first screen has no line: {:?}", log.items);
    assert!(log.setting_run.is_none(), "and no run began");
    // The chip under the field says the value, and a press that comes after the first message is judged against it.
    assert_eq!((log.setting_value("model"), log.setting_value("effort")), (Some("b"), Some("max")));
}

#[test]
fn the_same_press_after_the_first_message_says_its_line() {
    let mut log = fresh();
    assert_eq!(pressed(&mut log, "effort", "medium", &thinking("Medium")), Noted::Nothing);
    log.apply(Event::User { text: "hello".into(), queued: false, files: Vec::new() });
    assert_eq!(pressed(&mut log, "effort", "high", &thinking("High")), Noted::Added);
    assert_eq!(pressed(&mut log, "model", "b", &model("B")), Noted::Added);
    assert_eq!(words(&log), vec!["Thinking set to High.", "Model set to B."]);
}

#[test]
fn a_message_that_waits_is_a_message_and_the_thread_has_its_lines() {
    let mut log = fresh();
    log.apply(Event::User { text: "when you are ready".into(), queued: true, files: Vec::new() });
    assert_eq!(pressed(&mut log, "model", "b", &model("B")), Noted::Added);
    assert_eq!(words(&log), vec!["Model set to B."]);
}

#[test]
fn a_typed_command_on_a_thread_that_nobody_wrote_to_still_answers() {
    let mut log = fresh();
    assert_eq!(press(&mut log, "effort", "high", &thinking("High"), true), Noted::Added);
    assert_eq!(words(&log), vec!["Thinking set to High."]);
    assert_eq!(press(&mut log, "effort", "max", &thinking("Max"), true), Noted::Replaced, "the second command is answered as well, in the place of the first");
    assert_eq!(words(&log), vec!["Thinking set to Max."]);
}

#[test]
fn a_press_after_a_typed_command_on_a_thread_that_nobody_wrote_to_is_said_in_the_line_that_answered_it() {
    let mut log = fresh();
    press(&mut log, "effort", "high", &thinking("High"), true);
    // The line is the answer to the person and it stands: the press that moves the same setting keeps it true, as on every Thread.
    assert_eq!(pressed(&mut log, "effort", "max", &thinking("Max")), Noted::Replaced);
    assert_eq!(words(&log), vec!["Thinking set to Max."]);
    assert_eq!(pressed(&mut log, "effort", "low", &thinking("Low")), Noted::TookAway, "back where the setting was before the command: nothing to say");
    assert!(log.items.is_empty(), "{:?}", log.items);
    assert_eq!(pressed(&mut log, "effort", "medium", &thinking("Medium")), Noted::Nothing, "and the next press is a press on the first screen again");
}

// The line that a typed command leaves on a Thread in which nobody has written is the one place where nothing else says what the agent holds (the window says what the agent
// changed by itself only from the first message on), so there the line says the value that is held where it is not the one that was asked for.

#[test]
fn a_level_that_the_agent_holds_at_another_value_than_the_one_asked_is_said_as_held() {
    // omp holds `high` for a `max` that its model goes no higher than, and says so after the engine told the asked level at once (the chip says High).
    let mut log = fresh();
    assert_eq!(press(&mut log, "effort", "max", &thinking("Max"), true), Noted::Added);
    assert_eq!(words(&log), vec!["Thinking set to Max."], "the agent held what was asked as far as the engine said: the words are the ones that the command gave");
    let (told, rows) = (log.told, log.items.len());
    holds(&mut log, "effort", "high");
    assert_eq!(words(&log), vec!["Thinking set to HIGH."], "the agent holds High, and the line never says the level that was only asked for");
    assert!(log.told > told, "a line that was changed in place is news to the window");
    assert_eq!(log.items.len(), rows, "in place: the Thread is not shorter or longer for it (the window reads a shorter Thread as one that began again)");
    assert_eq!(log.setting_value("effort"), Some("high"));
    holds(&mut log, "effort", "high");
    assert_eq!(words(&log), vec!["Thinking set to HIGH."], "the same frame again changes nothing");
}

#[test]
fn a_frame_that_was_told_before_the_agent_took_the_change_is_not_its_answer() {
    let mut log = fresh();
    // The window asked for `max` and the frame of the agent that was already on its way still says what it held before the asking.
    let before = log.setting_value("effort").map(str::to_string);
    assert_eq!(log.note_setting("effort", "max", &thinking("Max"), before.as_deref(), true), Noted::Added);
    holds(&mut log, "effort", "low");
    assert_eq!(words(&log), vec!["Thinking set to Max."], "a frame from before the asking is no answer to it");
    holds(&mut log, "effort", "max");
    assert_eq!(words(&log), vec!["Thinking set to Max."], "the agent that holds what was asked leaves the words that the command gave");
    holds(&mut log, "effort", "high");
    assert_eq!(words(&log), vec!["Thinking set to HIGH."], "and a frame after that is what the agent holds");
}

#[test]
fn a_level_held_where_the_run_began_is_said_as_held_too_and_the_refusal_that_follows_still_takes_the_line_away() {
    let mut log = fresh();
    press(&mut log, "effort", "max", &thinking("Max"), true);
    // The engine puts the setting back where it was and says why in its red note, the next thing that it tells: between the two the line says what the agent holds.
    holds(&mut log, "effort", "low");
    assert_eq!(words(&log), vec!["Thinking set to LOW."]);
    log.apply(Event::Note { text: "effort did not change to max: no such level".into(), bad: true });
    assert_eq!(notes(&log), vec![("effort did not change to max: no such level".to_string(), true)], "the red note stands alone, as it did");
    assert!(log.setting_run.is_none());
}

#[test]
fn a_typed_command_for_the_value_that_is_held_already_is_said_in_its_words_and_follows_what_the_agent_holds_from_then_on() {
    let mut log = fresh();
    holds(&mut log, "effort", "high");
    // Nothing is asked of the agent that it did not hold: no frame is to come to say that it took the value, so the line is the agent's word from the start.
    assert_eq!(log.note_setting("effort", "high", &thinking("High"), Some("high"), true), Noted::Added);
    holds(&mut log, "effort", "medium");
    assert_eq!(words(&log), vec!["Thinking set to MEDIUM."]);
}

#[test]
fn what_the_agent_holds_changes_the_line_only_while_it_ends_the_thread() {
    let mut log = fresh();
    press(&mut log, "effort", "max", &thinking("Max"), true);
    said(&mut log, "Working on it.");
    holds(&mut log, "effort", "high");
    assert_eq!(words(&log), vec!["Thinking set to Max."], "something came after the line: it says what the Thread was told then");
}

#[test]
fn after_the_first_message_the_line_keeps_what_was_said_because_the_window_says_what_the_agent_changed() {
    // `chat_ui::model_change` writes `Thinking: Max → High` for a level that the agent moved by itself once something was said (`model_line` pins it), so the pair says both what
    // was asked and what came of it, and a line that was changed would leave the second naming a level that the first never said.
    let mut log = up();
    pressed(&mut log, "effort", "max", &thinking("Max"));
    holds(&mut log, "effort", "high");
    assert_eq!(words(&log), vec!["Thinking set to Max."]);
}

#[test]
fn what_another_setting_holds_does_not_change_the_line_of_this_one() {
    let mut log = fresh();
    press(&mut log, "effort", "max", &thinking("Max"), true);
    holds(&mut log, "model", "c");
    assert_eq!(words(&log), vec!["Thinking set to Max."]);
}
