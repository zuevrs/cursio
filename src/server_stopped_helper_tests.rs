//! What a Manager's agent is told of a helper that was stopped: that it was stopped, and that it gave no answer. The words that a stop ends a turn with (`Cancelled`) are never handed
//! over as its last answer, and a helper that finished or failed is told as it always was.

use super::*;

fn report(state: AgentState, detail: &str) -> ChildReport {
    ChildReport {
        background: 0,
        child_pane: 9,
        child_name: "builder".into(),
        state,
        duration: Duration::from_secs(30),
        detail: detail.into(),
        at: Instant::now(),
        folder: None,
        said: None,
        wait: None,
    }
}

#[test]
fn a_helper_that_was_stopped_is_told_as_stopped_with_no_last_answer() {
    for detail in ["Cancelled", "Stopped", "Stopped to send your message"] {
        let told = format_single_child_report(&report(AgentState::Done, detail), 0);
        assert!(!told.contains("finished") && !told.contains("last answer"), "{detail}: {told}");
        assert!(told.contains("pane 9") && told.contains("builder") && told.contains("cursio read 9"), "{detail}: {told}");
    }
    let why = format_single_child_report(&report(AgentState::Done, "Stopped: out of tokens"), 0);
    assert!(why.contains("out of tokens"), "the reason that the stop gave is told: {why}");
}

#[test]
fn a_helper_that_finished_or_failed_is_told_with_its_words_as_before() {
    let done = format_single_child_report(&report(AgentState::Done, "All tests pass."), 0);
    assert!(done.contains("finished") && done.contains("All tests pass."), "{done}");
    let failed = format_single_child_report(&report(AgentState::Error, "Cancelled by the proxy"), 0);
    assert!(failed.contains("failed") && failed.contains("Cancelled by the proxy"), "{failed}");
}
