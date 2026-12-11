//! What dsh's card reads of its helpers from the three answers that its ACP profile gives (`helper_frame`): the call `subagent`, which is answered at once with `started subagent NAME` while the helper runs on, `list_agents` and
//! `wait_agent`. The frames are the real ones of `traces/dsh/dsh_first.jsonl` (14 and 15 for the launch, 33 to 40 for the wait and the list) with their words replaced; the rest are the shapes that only look like them,
//! which must be left as they came, because the card is asked for every frame of every call.

use super::reword::{Earlier, HelperFrame};
use super::VendorId;
use serde_json::{Value, json};

const CALL: &str = "call_00_O0TwTkLgbF07ztF82GlQ1197";

/// What the call that launches a helper was given (frame 14, `tool_call`): what it is for, the name it asks for and the task. Its words are replaced.
fn launch_input() -> Value {
    json!({"description": "Research the parser", "name": "researcher", "prompt": "Read the parser and say how it handles a bad line."})
}

/// The frame that completes a call with the one text given (frame 15 and frame 35): the answer and nothing else, with no input and no title of its own.
fn answered(words: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": CALL, "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": words}}]})
}

/// What the card says of a frame of the call that the engine knows by `title` and `input`.
fn said(update: &Value, title: &str, input: Option<&Value>) -> Option<HelperFrame> {
    VendorId::Dsh.spec().acp_quirks.helper_frame(update, Some(Earlier { title, input }))
}

#[test]
fn the_answer_of_the_call_that_launches_a_helper_leaves_the_call_at_work_and_names_the_helper() {
    let input = launch_input();
    let Some(HelperFrame::Launched { update, helper, kind, title, task }) = said(&answered("started subagent researcher"), "Research the parser", Some(&input)) else {
        panic!("the launch of a helper was not read");
    };
    assert_eq!(helper, "researcher");
    assert_eq!(kind, None);
    assert_eq!(title.as_deref(), Some("Research the parser"));
    assert_eq!(task.as_deref(), Some("Read the parser and say how it handles a bad line."));
    // The call that said Done at the launch said it while the helper works: it is read as at work, with the answer left out, and it is the same call.
    assert_eq!(update["status"], "in_progress");
    assert_eq!(update["toolCallId"], CALL);
    assert!(update.get("content").is_none(), "{update}");
}

#[test]
fn an_answer_that_only_looks_like_a_launch_is_left_as_it_came() {
    let input = launch_input();
    let launch = answered("started subagent researcher");
    // A call that asked for no task: the answer of a command may begin with the same words.
    for other in [json!({"command": "echo started subagent researcher"}), json!({}), json!({"prompt": "   "})] {
        assert_eq!(said(&launch, "bash", Some(&other)), None, "{other}");
    }
    assert_eq!(said(&launch, "Research the parser", None), None, "a frame that comes with no call before it");
    // What dsh answers when it could not make the helper (its depth limit), and what is no name.
    for words in ["could not start a subagent: the depth limit is 1", "started subagent ", "started subagent \n", "something started subagent researcher", ""] {
        assert_eq!(said(&answered(words), "Research the parser", Some(&input)), None, "{words:?}");
    }
    // A call that failed, one that is still at work, and the frame that began the call.
    let mut failed = launch.clone();
    failed["status"] = json!("failed");
    let mut running = launch.clone();
    running["status"] = json!("in_progress");
    let mut began = launch.clone();
    began["sessionUpdate"] = json!("tool_call");
    for frame in [failed, running, began] {
        assert_eq!(said(&frame, "Research the parser", Some(&input)), None, "{frame}");
    }
    // An answer that has no text.
    let silent = json!({"sessionUpdate": "tool_call_update", "toolCallId": CALL, "status": "completed", "content": []});
    assert_eq!(said(&silent, "Research the parser", Some(&input)), None);
}

#[test]
fn a_list_of_the_agents_says_which_run_and_which_are_over() {
    // The three lines of frame 40, with the lead (the agent itself, always running) and two helpers.
    let list = "lead [running] — root agent\nresearcher [running] — Research the parser\nwriter [inactive] — Write the notes";
    assert_eq!(
        said(&answered(list), "Listing agents", None),
        Some(HelperFrame::Heard { at_work: vec!["lead".into(), "researcher".into()], over: vec!["writer".into()], one_over: false })
    );
    // A line of another shape and a state that is neither is no helper's word; a list that says none of them says nothing.
    let odd = "lead [running] — root agent\nno brackets here\n [inactive] — a state with no name\nwho [sleeping] — a state nobody knows\nopen [inactive";
    assert_eq!(said(&answered(odd), "Listing agents", None), Some(HelperFrame::Heard { at_work: vec!["lead".into()], over: Vec::new(), one_over: false }));
    assert_eq!(said(&answered("no agents"), "Listing agents", None), None);
    // The same words under the title of another call are that call's answer.
    assert_eq!(said(&answered(list), "bash", None), None);
}

#[test]
fn a_wait_that_ended_says_that_one_helper_is_over_and_one_that_ran_out_says_nothing() {
    // The engine reads the answer of the wait after the card made a sentence of `{"timedOut":false}` (`result_without_marks`), so the sentence is what the frame says.
    assert_eq!(said(&answered("A subagent finished"), "Waiting on subagents", None), Some(HelperFrame::Heard { at_work: Vec::new(), over: Vec::new(), one_over: true }));
    assert_eq!(said(&answered("Timed out, a subagent is still at work"), "Waiting on subagents", None), None);
    assert_eq!(said(&answered("A subagent finished"), "Listing agents", None), None, "the words of a wait are no list's");
    assert_eq!(said(&answered("A subagent finished"), "bash", None), None, "nor another call's");
    // The sentence is the card's own: what it makes of the real answer is what it reads here.
    let made = VendorId::Dsh.spec().acp_quirks.result_without_marks(&answered("{\"timedOut\":false}")).expect("the answer of a wait that ended is said as a sentence");
    assert_eq!(said(&made, "Waiting on subagents", None), Some(HelperFrame::Heard { at_work: Vec::new(), over: Vec::new(), one_over: true }));
}

#[test]
fn a_helper_that_no_answer_ended_is_closed_by_the_turns_and_the_cards_of_other_agents_do_not_read_these_answers() {
    assert!(VendorId::Dsh.spec().acp_quirks.holds_helpers_by_turn());
    // The card of an agent whose helpers say their own end does not read these answers.
    let input = launch_input();
    for vendor in [VendorId::Claude, VendorId::Codex, VendorId::Cursor] {
        assert_eq!(vendor.spec().acp_quirks.helper_frame(&answered("started subagent researcher"), Some(Earlier { title: "Research the parser", input: Some(&input) })), None, "{vendor:?}");
    }
}

// Mended to the new fact: Hermes Agent was seen to leave its helper at work after a Stop as well (a real run of 2026-12-11), so two cards say it where one did. Its note counts the helpers and names no way to end them.
#[test]
fn only_dsh_and_hermes_say_that_their_stop_leaves_their_helpers_at_work_and_the_note_under_the_stop_counts_them() {
    let leaving: Vec<VendorId> = VendorId::ALL.iter().copied().filter(|id| id.spec().acp_quirks.stop_leaves_helpers()).collect();
    assert_eq!(leaving, [VendorId::Dsh, VendorId::Hermes]);
    let card = VendorId::Dsh.spec().acp_quirks;
    assert_eq!(card.stop_leaves_helpers_note(1).as_deref(), Some("The helper goes on. Ask dsh to end it."));
    assert_eq!(card.stop_leaves_helpers_note(3).as_deref(), Some("3 helpers go on. Ask dsh to end them."));
    let hermes = VendorId::Hermes.spec().acp_quirks;
    assert!(hermes.stop_leaves_helpers_note(1).is_some_and(|words| !words.contains("Ask")), "no way to end a helper was seen");
    assert!(hermes.stop_leaves_helpers_note(3).is_some_and(|words| words.contains('3') && !words.contains("Ask")));
    // A card that does not say it has no note, whatever the count.
    for vendor in VendorId::ALL.iter().copied().filter(|id| ![VendorId::Dsh, VendorId::Hermes].contains(id)) {
        assert_eq!(vendor.spec().acp_quirks.stop_leaves_helpers_note(2), None, "{vendor:?}");
    }
}
