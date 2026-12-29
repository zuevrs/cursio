//! What a Thread Manager does with the wake of a helper that has shown nothing for 15 minutes (`server_quiet`, b27): a wake that is Working
//! and carries a report and a sentence. Every other Working wake says only that the helper is at work, and tells nothing.

use super::hostile::{at_work, dones, ends_turn};
use super::*;

fn wake(state: AgentState, message: Option<&str>, report: Option<&str>, waited: bool) -> chat::Input {
    chat::Input::SubagentWake(crate::wire::SubagentWake {
        background: 0,
        parent_pane: 1,
        child_pane: 2,
        child_name: Some("builder".into()),
        state,
        message: message.map(str::to_string),
        ask: None,
        report: report.map(str::to_string),
        waited,
    })
}

const NOTE: &str = "builder has shown nothing for 15 minutes; it last said it was doing: Ran cargo test";
const REPORT: &str = "[cursio] pane 2 (builder) has shown nothing for 15 minutes; it last said it was doing: \"Ran cargo test\" (read it: cursio read 2)";

#[test]
fn a_quiet_helper_is_a_note_in_the_thread_and_a_report_to_the_model() {
    let mut talk = at_work();
    ends_turn(&mut talk, 3);
    talk.heard();
    talk.says(wake(AgentState::Working, Some(NOTE), Some(REPORT), false));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: false } if text == NOTE)), "{told:?}");
    assert_eq!(prompts_sent(&talk).last().map(String::as_str), Some(REPORT), "the model is told, as for a helper that finished");
}

#[test]
fn a_working_wake_without_a_report_and_one_that_was_waited_for_tell_nothing() {
    let mut talk = at_work();
    ends_turn(&mut talk, 3);
    talk.heard();
    let before = prompts_sent(&talk).len();
    talk.says(wake(AgentState::Working, None, None, false));
    talk.says(wake(AgentState::Working, Some(NOTE), Some(REPORT), true));
    assert_eq!(prompts_sent(&talk).len(), before, "nothing was told to the model");
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { .. })), "{told:?}");
    assert_eq!(dones(&told), 0);
}
