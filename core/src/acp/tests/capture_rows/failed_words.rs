//! What the row of a call says of what it printed or of how it failed, where its agent wrapped words round them or put its reason for asking where the print goes. The recordings are the real ones, run
//! through the engine as the table of this folder runs them; the one frame that a test changes is named in the test.

use super::*;

/// The lines that the row of the call `id` holds as what it printed.
fn printed(log: &chat::ChatLog, id: &str) -> Vec<String> {
    log.items
        .iter()
        .find_map(|item| match item {
            chat::Item::Tool(tool) if tool.id == id => Some(
                tool.details
                    .iter()
                    .filter_map(|detail| match detail {
                        chat::Detail::Output(line) => Some(line.clone()),
                        _ => None,
                    })
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_default()
}

/// A recording played under the card of `vendor`, with each frame that the agent said given to `change` first.
fn played(name: &str, vendor: VendorId, change: impl Fn(&mut Value)) -> Rig {
    let mut steps = steps_of(&read(name));
    for step in &mut steps {
        if let Step::Agent(line) = step {
            change(line);
        }
    }
    let mut rig = Rig::new(vendor, None);
    rig.run(&steps);
    rig
}

/// The frame that ends the command `T1` of `cursor-2026-11-25-long-command` as `status`, with `raw` for what the agent says it came to. The real agent said `completed` and `rawOutput` `{"exitCode": 0,
/// "stdout": "", "stderr": ""}`.
fn ending_as(status: &'static str, raw: Value) -> impl Fn(&mut Value) {
    move |line| {
        if let Some(update) = line.pointer_mut("/params/update")
            && update["toolCallId"] == "T1"
            && update["status"] == "completed"
        {
            update["status"] = json!(status);
            update["rawOutput"] = raw.clone();
        }
    }
}

#[test]
fn the_message_of_a_failed_edit_of_claude_code_is_said_without_the_tags_that_the_model_reads_it_by() {
    let rig = played("claude-2026-12-11-edit-d6e9", VendorId::Claude, |_| {});
    let said = printed(&rig.log, "T2");
    assert_eq!(said, ["String to replace not found in file.", "String: zzz not here"], "{said:?}");
}

#[test]
fn a_command_that_cursor_agent_asked_about_says_what_it_printed_and_not_the_reason_for_the_question() {
    let rig = played("cursor-2026-11-25-long-command", VendorId::Cursor, ending_as("completed", json!({"exitCode": 0, "stdout": "hello from sleep\n", "stderr": ""})));
    let said = printed(&rig.log, "T1");
    assert_eq!(said, ["hello from sleep"], "{said:?}");
}

#[test]
fn a_command_that_cursor_agent_asked_about_and_that_printed_nothing_says_nothing_and_the_question_keeps_its_reason() {
    let rig = played("cursor-2026-11-25-long-command", VendorId::Cursor, |_| {});
    let said = printed(&rig.log, "T1");
    assert!(said.is_empty(), "the reason for the question is no print of the command: {said:?}");
    let asked = rig.log.items.iter().find_map(|item| if let chat::Item::Ask(ask) = item { Some(ask) } else { None }).expect("the question that was put to the person");
    assert!(asked.details.contains(&chat::Detail::Output("Not in allowlist: sleep".into())), "the card that asks says why it asks: {:?}", asked.details);
}

#[test]
fn a_command_that_cursor_agent_asked_about_and_that_failed_says_its_error_and_its_code() {
    let rig = played("cursor-2026-11-25-long-command", VendorId::Cursor, ending_as("failed", json!({"exitCode": 2, "stdout": "", "stderr": "sleep: invalid time interval\n"})));
    let tool = rig.log.items.iter().find_map(|item| if let chat::Item::Tool(tool) = item { Some(tool) } else { None }).expect("the row of the command");
    assert_eq!(tool.state, chat::ToolState::Failed, "{tool:?}");
    assert_eq!(tool.details, [chat::Detail::Output("sleep: invalid time interval".into()), chat::Detail::Exit(2)], "{:?}", tool.details);
}
