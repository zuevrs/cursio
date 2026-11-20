//! The third pass of the audit `night_wire_hostile_agent` (2026-11-15), item 5, the side of the engine: what a window is given of the lists that an agent says.
//! The window looks at every value of a list in each frame (the bar at rest asks which of them name a window of context) and again for each key typed in the
//! model menu, which draws a row for each of them: the menu of the window test did not open in thirteen minutes over a list of a hundred thousand models (that
//! program is not optimised, and how long it takes in the shipped build is not measured). The bound is here,
//! where the list comes in: the first `MOST_CHOICES` that the agent listed and the one that the session holds, not more than `MOST_SETTINGS` settings, and the
//! names and notes cut for the window (the value, which goes back to the agent, never).

use super::hostile_third::{need, own_folder, Window};
use super::*;
use crate::testkit::matrix::Matrix;

/// `count` models as an agent lists the values of a choice.
fn models(count: usize) -> Vec<Value> {
    (0..count).map(|n| json!({"value": format!("vendor/model-{n}"), "name": format!("Model number {n}"), "description": "a model"})).collect()
}

/// What the window holds after an agent says its session.
fn told(session: Value) -> Window {
    let mut talk = Talk::new(Options { cwd: own_folder(), ..chatty() });
    talk.up_saying(session);
    let mut window = Window::default();
    window.take(&mut talk);
    window
}

fn setting_of<'a>(window: &'a Window, id: &str) -> Result<&'a chat::Setting, String> {
    window.log.settings.iter().find(|setting| setting.id == id).ok_or_else(|| format!("the window has no setting {id}"))
}

// Mended to the new fact in b1784: a message of more than `wire::MOST_PARTS` (a quarter of a million) parts is not read at all, so the longest list that one
// message can bring is some sixty thousand models (four parts each), forty thousand modes and as many models of the older way (three each), or twenty-five
// thousand settings (nine each); the lists of the cells below are that long, where they were a hundred thousand each, and the bounds they judge are the same.
#[test]
fn a_list_of_sixty_thousand_values_is_given_to_the_window_as_the_first_that_were_listed_and_the_one_that_is_held() {
    // The cells hold their own copies of a list that is tens of megabytes as a value (`up_saying` and `hears` copy it, as the cell does), so each may hold forty
    // times the bytes that the list has on the wire: what is held by the engine and the window is the bound of the first cell's check, which is the length.
    let mut matrix = Matrix::new("model lists");
    let most = super::engine::MOST_CHOICES;
    let options = |current: &str| json!([{"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": current, "options": models(60_000)}]);
    // The value that is held is among the first: they are the first that were listed.
    let early = options("vendor/model-5");
    matrix.cell_costing("60,000 models in a choice, the one that is held among the first", 6_000_000, 1, 40, || {
        let window = told(json!({"configOptions": early}));
        let model = setting_of(&window, "model")?;
        need(model.choices.len() == most, || format!("{} values, not {most}", model.choices.len()))?;
        need(model.choices[0].value == "vendor/model-0" && model.choices[most - 1].value == format!("vendor/model-{}", most - 1), || "the values are not the first that were listed, in order".to_string())?;
        need(model.current == "vendor/model-5", || format!("the setting holds {:?}", model.current))
    });
    // The value that is held is last in the list: it is kept, and takes the place of the last of the first.
    let late = options("vendor/model-59999");
    matrix.cell_costing("60,000 models in a choice, the one that is held the last", 6_000_000, 1, 40, || {
        let window = told(json!({"configOptions": late}));
        let model = setting_of(&window, "model")?;
        need(model.choices.len() == most, || format!("{} values, not {most}", model.choices.len()))?;
        need(model.choices.last().map(|choice| choice.value.as_str()) == Some("vendor/model-59999"), || "the value that is held is not in the list".to_string())?;
        need(model.choices[most - 2].value == format!("vendor/model-{}", most - 2), || "the values before it are not the first that were listed".to_string())
    });
    // The older way of saying the models and the modes, which an agent that has no options uses.
    let older = json!({
        "modes": {"availableModes": (0..40_000).map(|n| json!({"id": format!("mode-{n}"), "name": format!("Mode {n}")})).collect::<Vec<_>>(), "currentModeId": "mode-39999"},
        "models": {"availableModels": (0..40_000).map(|n| json!({"modelId": format!("m{n}"), "name": format!("Model {n}")})).collect::<Vec<_>>(), "currentModelId": "m39999"},
    });
    matrix.cell_costing("40,000 models and 40,000 modes in the older way", 4_800_000, 1, 40, || {
        let window = told(older.clone());
        for (id, last) in [("model", "m39999"), ("mode", "mode-39999")] {
            let setting = setting_of(&window, id)?;
            need(setting.choices.len() == most, || format!("{id}: {} values, not {most}", setting.choices.len()))?;
            need(setting.choices.last().map(|choice| choice.value.as_str()) == Some(last), || format!("{id}: the value that is held is not in the list"))?;
        }
        Ok(())
    });
    // As many values as the bound is all of them.
    matrix.cell_costing("the most that are given, all of them", 400_000, 1, 40, || {
        let window = told(json!({"configOptions": [{"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "vendor/model-7", "options": models(most)}]}));
        let model = setting_of(&window, "model")?;
        need(model.choices.len() == most && model.choices[most - 1].value == format!("vendor/model-{}", most - 1), || format!("{} values of {most}", model.choices.len()))
    });
    matrix.end();
}

#[test]
fn twenty_five_thousand_settings_and_a_name_of_a_megabyte_are_given_to_the_window_within_what_it_draws() {
    let mut matrix = Matrix::new("setting lists");
    let many = json!((0..25_000)
        .map(|n| json!({"id": format!("s{n}"), "name": format!("Setting {n}"), "type": "select", "currentValue": "a", "options": [{"value": "a", "name": "A"}]}))
        .collect::<Vec<_>>());
    // A setting with one value is a tree of about nine parts, which is some two kilobytes as values for a hundred bytes on the wire, and the cell holds three
    // such trees (its own, the copy that `json!` makes of it and the one that the engine reads), so it may hold eighty times what was said.
    matrix.cell_costing("25,000 settings of one value each", 2_500_000, 1, 80, || {
        let window = told(json!({"configOptions": many}));
        let held = window.log.settings.len();
        need(held > 0 && held <= 100, || format!("{held} settings are given to the window"))
    });
    // The words of a setting and of its values are cut for the window, by letters and never in the middle of one; the value itself goes back to the agent whole.
    let long = "\u{e9}".repeat(1_000_000);
    let wordy = json!([{"id": "model", "name": long, "description": long, "category": "model", "type": "select", "currentValue": "v",
        "options": [{"value": "v", "name": long, "description": long}, {"value": long, "name": long}, {"name": "Group", "options": [{"value": "w", "name": long}]}]}]);
    matrix.cell_costing("a name and a note of a megabyte", 8_000_000, 1, 40, || {
        let window = told(json!({"configOptions": wordy}));
        let model = setting_of(&window, "model")?;
        need(model.name.chars().count() <= 200 && model.note.chars().count() <= 2_000, || format!("the setting's name is {} letters and its note {}", model.name.chars().count(), model.note.chars().count()))?;
        for choice in &model.choices {
            need(choice.name.chars().count() <= 200 && choice.note.chars().count() <= 2_000 && choice.group.chars().count() <= 200, || format!("a value has a name of {} letters", choice.name.chars().count()))?;
        }
        need(model.choices.iter().any(|choice| choice.value.chars().count() == 1_000_000), || "the value that is a megabyte was cut: it goes back to the agent as it is".to_string())
    });
    matrix.end();
}

// ---- what a helper ends with: the lines of its summary are what its row is ended by, and a window takes no event of more than `osc::REPORT_LIMIT` bytes

/// A Thread of an agent that says its helpers (Claude Code's kind), with its first message sent and heard.
fn at_work_with_helpers() -> Talk {
    let mut talk = Talk::new(Options { cwd: own_folder(), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "claude-agent-acp"}}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.says(chat::Input::Say { text: "inspect repo".into(), files: vec![] });
    let _ = talk.heard();
    talk
}

#[test]
fn a_helper_that_ends_with_a_summary_of_thousands_of_lines_has_its_row_ended_by_an_event_that_a_window_takes() {
    use crate::acp::transcript::{HEAD, TAIL};
    let mut talk = at_work_with_helpers();
    talk.update(json!({"sessionUpdate": "subagent_spawned", "subagentSessionId": "s1:subagent:a1", "name": "Explore", "task": "Read the handlers"}));
    let _ = talk.heard();
    let lines: Vec<String> = (0..3_000).map(|n| format!("finding {n}: the handler reads the token twice")).collect();
    talk.update(json!({"sessionUpdate": "subagent_state_update", "subagentSessionId": "s1:subagent:a1", "status": "completed", "summary": lines.join("\n")}));
    let events = talk.heard();
    // A window drops an event of more than that whole, and tells nobody: the row of the helper would stay at work for good.
    for event in &events {
        let bytes = chat::event_command(&key(), event).len();
        assert!(bytes <= crate::osc::REPORT_LIMIT, "an event of {bytes} bytes is more than a window takes: {}", format!("{event:?}").chars().take(60).collect::<String>());
    }
    let ended = events.iter().find_map(|event| match event {
        chat::Event::ToolEnded { id, ok, details, .. } if id == "s1:subagent:a1" => Some((*ok, details)),
        _ => None,
    });
    let (ok, details) = ended.expect("the row of the helper was ended");
    // What a card shows of what a tool printed (`transcript::cap`): its first lines and its last, and how many are between.
    assert!(ok);
    assert_eq!(details.first(), Some(&Detail::Output(lines[0].clone())));
    assert_eq!(details.last(), Some(&Detail::Output(lines[2_999].clone())));
    assert!(details.len() <= HEAD + TAIL + 1 && details.contains(&Detail::Left(3_000 - HEAD - TAIL)), "{details:?}");
}
#[test]
fn a_command_of_a_hundred_thousand_letters_is_a_row_that_begins_and_ends_in_events_that_a_window_takes() {
    let mut talk = at_work_with_helpers();
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Run", "kind": "execute", "status": "in_progress", "rawInput": {"command": "z".repeat(100_000)}}));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed"}));
    let events = talk.heard();
    // A window drops an event of more than that whole, and tells nobody: the row of the call never came, and the line of what the agent does said nothing.
    for event in &events {
        let bytes = chat::event_command(&key(), event).len();
        assert!(bytes <= crate::osc::REPORT_LIMIT, "an event of {bytes} bytes is more than a window takes: {}", format!("{event:?}").chars().take(60).collect::<String>());
    }
    let titles: Vec<&str> = events
        .iter()
        .filter_map(|event| match event {
            chat::Event::ToolBegan { id, title, .. } | chat::Event::ToolEnded { id, title, .. } if id == "t1" => Some(title.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(titles.len(), 2, "the row began and ended: {events:?}");
    // What was cut is the end of the command, and the row says so.
    for title in titles {
        assert!(title.contains("zzzz") && title.ends_with('\u{2026}'), "{} letters", title.chars().count());
    }
    assert!(events.iter().any(|event| matches!(event, chat::Event::Working { doing: Some(doing), .. } if doing.contains("zzzz"))), "what the agent does is said");
}
#[test]
fn a_helper_whose_task_is_a_hundred_thousand_letters_is_listed_in_an_event_that_a_window_takes_with_its_words_cut_as_a_record_of_one_is() {
    let mut talk = at_work_with_helpers();
    let task = "t".repeat(100_000);
    talk.update(json!({"sessionUpdate": "subagent_spawned", "subagentSessionId": "s1:subagent:a1", "name": "n".repeat(100_000), "task": task}));
    talk.update(json!({"sessionUpdate": "subagent_state_update", "subagentSessionId": "s1:subagent:b2", "status": "running", "summary": task}));
    let events = talk.heard();
    // The roster is one event with every helper in it: a window that drops it has no list of helpers at all.
    for event in &events {
        let bytes = chat::event_command(&key(), event).len();
        assert!(bytes <= crate::osc::REPORT_LIMIT, "an event of {bytes} bytes is more than a window takes: {}", format!("{event:?}").chars().take(60).collect::<String>());
    }
    let roster = events.iter().rev().find_map(|event| match event {
        chat::Event::Subagents { items } => Some(items),
        _ => None,
    });
    let roster = roster.expect("the roster was told");
    assert_eq!(roster.len(), 2);
    for helper in roster {
        // What the readers of a record of a helper keep (`plan::snapshot_of`): its type in at most 200 letters, its words in at most 2,000.
        assert!(helper.agent.chars().count() <= 200 && helper.description.chars().count() <= 2_000 && helper.task.chars().count() <= 2_000, "{} {} {}", helper.agent.chars().count(), helper.description.chars().count(), helper.task.chars().count());
        assert!(helper.description.starts_with('t') || helper.agent.starts_with('n'));
    }
}