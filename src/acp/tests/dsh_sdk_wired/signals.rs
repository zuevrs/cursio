//! What woke the agent of dsh over its SDK, with the engine of the Thread and the bridge joined: a helper that ran in the background settles, dsh tells the agent, and the agent answers in a turn of its own. The
//! Thread says that the agent was told, before the words of that turn, and the calls about helpers have the same words here as on the ACP profile. The frames are the shapes that the program's own packages build;
//! no real dsh is run.

use super::*;

/// The Thread at the end of a turn that began a helper (`scout`, session `child-1`) that runs on.
fn after_the_turn_that_began_a_helper() -> (DshWired, String) {
    let mut wired = DshWired::start(Server::new());
    let session = wired.session();
    wired.server_says(&user_message(&session, "m1", "go"));
    wired.server_says(&calls(&session, "c7", "subagent", json!({"name": "scout", "task": "find the loaders"})));
    wired.server_says(&server_notice("subagent.started", json!({"parentSessionId": session, "childSessionId": "child-1"})));
    wired.server_says(&turn_end(&session, "completed"));
    wired.heard();
    (wired, session)
}

#[test]
fn the_settle_notice_of_a_helper_is_a_note_before_the_turn_that_it_woke() {
    let (mut wired, session) = after_the_turn_that_began_a_helper();
    let notice = json!({
        "id": "n1",
        "role": "user",
        "content": [{"type": "text", "text": "Background subagent child-1 finished. It cannot receive follow-up messages."}],
        "source": {"kind": "subagent-settled", "form": "notice", "senderSessionId": "child-1"},
    });
    wired.server_says(&sdk_event(&session, "user/message", notice));
    wired.server_says(&server_notice("subagent.finished", json!({"parentSessionId": session, "childSessionId": "child-1", "status": "ok", "stopReason": "end_turn"})));
    // The agent answers the notice in a turn that nobody asked for.
    wired.server_says(&sdk_event(&session, "assistant/message", json!({"message": {"id": "a2", "content": [{"type": "text", "text": "The scout found the loaders."}]}})));
    let told = wired.heard();
    assert_eq!(said_notes(&told), ["Subagent scout finished"], "{told:?}");
    let note = told.iter().position(|event| matches!(event, chat::Event::Note { text, .. } if text == "Subagent scout finished"));
    let words = told.iter().position(|event| matches!(event, chat::Event::Said { text, .. } if text == "The scout found the loaders."));
    assert!(note.is_some() && words.is_some() && note < words, "the note comes before the words that answer it: {told:?}");
}

#[test]
fn a_job_that_ended_is_said_with_the_line_that_dsh_wrote_of_it_and_a_helper_with_no_name_is_a_subagent() {
    let (mut wired, session) = after_the_turn_that_began_a_helper();
    let job = json!({"id": "n2", "role": "user", "content": [{"type": "text", "text": "background job bash-1 finished."}], "source": {"kind": "tool-jobs", "form": "notice", "summary": "bash sleep 30 exited 0"}});
    wired.server_says(&sdk_event(&session, "user/message", job));
    let stranger = json!({"id": "n3", "role": "user", "content": [{"type": "text", "text": "Background subagent elsewhere-7 was stopped before it finished."}], "source": {"kind": "subagent-settled", "form": "notice", "senderSessionId": "elsewhere-7"}});
    wired.server_says(&sdk_event(&session, "user/message", stranger));
    let told = wired.heard();
    assert_eq!(said_notes(&told), ["Background job finished: bash sleep 30 exited 0", "A subagent was stopped"], "{told:?}");
}

#[test]
fn the_calls_about_helpers_have_the_same_words_over_the_sdk_as_on_the_acp_profile() {
    let mut wired = DshWired::start(Server::new());
    let session = wired.session();
    wired.server_says(&user_message(&session, "m1", "go"));
    wired.heard();
    wired.server_says(&calls(&session, "w1", "wait_agent", json!({"timeout_ms": 120000})));
    wired.server_says(&calls(&session, "l1", "list_agents", json!({})));
    wired.server_says(&sdk_event(&session, "tool/result", json!({"message": {"toolCallId": "w1", "isError": false, "content": [{"type": "text", "text": "{\"timedOut\":false}"}]}})));
    let told = wired.heard();
    let titles: Vec<&str> = told.iter().filter_map(|event| match event {
        chat::Event::ToolBegan { id, title, .. } if id == "w1" || id == "l1" => Some(title.as_str()),
        _ => None,
    }).collect();
    assert_eq!(titles, ["Waiting on subagents", "Listing agents"], "{told:?}");
    let ended = told.iter().find_map(|event| match event {
        chat::Event::ToolEnded { id, details, .. } if id == "w1" => Some(format!("{details:?}")),
        _ => None,
    });
    assert!(ended.is_some_and(|details| details.contains("A subagent finished")), "a wait that ended is said as a sentence: {told:?}");
}
