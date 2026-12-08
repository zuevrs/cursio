//! What the program puts into the agent's inbox for a helper or a job (`signals`), through the bridge: the settle notice of a helper that ran in the background, the notice of a job that ended and the message of a
//! helper to its parent come as a `user/message` whose source is not the person's. Each is said once, as a note of what woke the agent, with the helper's name; none of them is the person's message, so none of them
//! moves a prompt of the Thread's.

use super::*;

/// The message that dsh puts in for a helper that settled, in the shape of its logs: the content, the source, the role and the id on the data.
fn settled(child: &str, first_line: &str) -> Value {
    json!({
        "id": "n1",
        "role": "user",
        "content": [{"type": "text", "text": first_line}, {"type": "text", "text": "Its closing message:"}, {"type": "text", "text": "The loaders are in src/load.rs."}],
        "source": {"kind": "subagent-settled", "form": "notice", "summary": first_line, "senderSessionId": child},
    })
}

/// A Thread at work on a prompt (id 3) with one helper, `child-1`, that was named `scout`; what the engine was told so far is forgotten.
fn with_a_helper() -> (Rig, String) {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "work"));
    rig.server_says(&event(&session, "tool/call", json!({"callId": "c1", "name": "subagent", "arguments": {"name": "scout", "prompt": "look at the loaders"}})));
    rig.server_says(&server_notice("subagent.started", json!({"parentSessionId": session, "childSessionId": "child-1"})));
    rig.forget();
    (rig, session)
}

/// The notes that the engine was told, as (session, level, words).
fn notes(rig: &Rig) -> Vec<(String, String, String)> {
    rig.notices_of("session/update")
        .into_iter()
        .filter(|params| params["update"]["sessionUpdate"] == json!("notice"))
        .map(|params| (params["sessionId"].as_str().unwrap_or_default().to_string(), params["update"]["level"].as_str().unwrap_or_default().to_string(), params["update"]["message"].as_str().unwrap_or_default().to_string()))
        .collect()
}

#[test]
fn a_helper_that_settled_is_a_note_with_its_name_and_how_it_ended() {
    let (mut rig, session) = with_a_helper();
    let ends = [
        ("Background subagent child-1 finished and will do no further work unless you send it more.", "Subagent scout finished"),
        ("Background subagent child-1 was stopped before it finished.", "Subagent scout was stopped"),
        ("Background subagent child-1 ran out of room before it finished.", "Subagent scout did not finish"),
        ("Background subagent child-1 declined the task.", "Subagent scout did not finish"),
        ("Background subagent child-1 failed before it finished.", "Subagent scout did not finish"),
        ("Something that a newer dsh says of child-1.", "Subagent scout reported back"),
    ];
    for (at, (line, said)) in ends.into_iter().enumerate() {
        rig.forget();
        let mut data = settled("child-1", line);
        data["id"] = json!(format!("n{at}"));
        rig.server_says(&event(&session, "user/message", data));
        assert_eq!(notes(&rig), [(session.clone(), "info".to_string(), said.to_string())], "{line}");
    }
}

#[test]
fn a_helper_that_has_no_name_is_a_subagent_and_a_job_that_ended_says_its_line() {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "work"));
    rig.forget();
    rig.server_says(&event(&session, "user/message", settled("child-9", "Background subagent child-9 finished. It cannot receive follow-up messages.")));
    assert_eq!(notes(&rig), [(session.clone(), "info".to_string(), "A subagent finished".to_string())], "a helper that was never told of has no name");
    rig.forget();
    let job = json!({"id": "n2", "role": "user", "content": [{"type": "text", "text": "background job bash-1 (bash: sleep 30) finished exited 0. Read its output with job_output."}], "source": {"kind": "tool-jobs", "form": "notice", "summary": "bash sleep 30 exited 0"}});
    rig.server_says(&event(&session, "user/message", job));
    assert_eq!(notes(&rig), [(session.clone(), "info".to_string(), "Background job finished: bash sleep 30 exited 0".to_string())]);
    rig.forget();
    let bare = json!({"id": "n3", "role": "user", "content": [{"type": "text", "text": "a job ended"}], "source": {"kind": "tool-jobs", "form": "notice"}});
    rig.server_says(&event(&session, "user/message", bare));
    assert_eq!(notes(&rig), [(session, "info".to_string(), "A background job finished".to_string())]);
}

#[test]
fn a_message_of_a_helper_to_its_parent_says_who_sent_it_and_not_what_it_said() {
    let (mut rig, session) = with_a_helper();
    let sent = json!({
        "id": "n4",
        "role": "user",
        "content": [{"type": "text", "text": "Agent child-1 sent a message: "}, {"type": "text", "text": "The loaders are in src/load.rs."}],
        "source": {"kind": "agent-message", "form": "relay", "senderSessionId": "child-1"},
    });
    rig.server_says(&event(&session, "user/message", sent));
    assert_eq!(notes(&rig), [(session, "info".to_string(), "Subagent scout sent the agent a message".to_string())]);
}

#[test]
fn the_message_comes_nested_as_well_and_a_message_that_the_stream_says_twice_is_said_once() {
    let (mut rig, session) = with_a_helper();
    let nested = json!({"id": "n5", "message": {"role": "user", "content": "Background subagent child-1 finished.", "source": {"kind": "subagent-settled", "form": "notice", "senderSessionId": "child-1"}}});
    rig.server_says(&event(&session, "user/message", nested.clone()));
    rig.server_says(&event(&session, "user/message", nested));
    assert_eq!(notes(&rig).len(), 1, "{:?}", notes(&rig));
    // Two messages are two notes, and a message with no id is said each time: nothing tells it from another.
    let mut again = settled("child-1", "Background subagent child-1 finished.");
    again["id"] = json!("n6");
    rig.server_says(&event(&session, "user/message", again));
    let mut anonymous = settled("child-1", "Background subagent child-1 finished.");
    anonymous.as_object_mut().expect("an object").remove("id");
    rig.server_says(&event(&session, "user/message", anonymous.clone()));
    rig.server_says(&event(&session, "user/message", anonymous));
    assert_eq!(notes(&rig).len(), 4, "{:?}", notes(&rig));
}

#[test]
fn what_is_not_a_signal_says_nothing_and_a_signal_is_no_message_of_the_person() {
    let (mut rig, session) = with_a_helper();
    rig.engine(&prompt_request(4, &session, "and then?"));
    rig.forget();
    let sources = [
        json!({"kind": "plugin", "plugin": "context", "form": "context"}),
        json!({"kind": "schedule", "form": "notice"}),
        json!({"kind": "subagent-settled", "form": "notice"}),
        json!({"kind": "agent-message", "form": "relay"}),
    ];
    for (at, source) in sources.into_iter().enumerate() {
        let data = json!({"id": format!("x{at}"), "role": "user", "content": [{"type": "text", "text": "words"}], "source": source});
        rig.server_says(&event(&session, "user/message", data));
    }
    assert!(notes(&rig).is_empty(), "{:?}", notes(&rig));
    // A notice that the program put in is no message of the person's: the prompt that waits to be read is still waiting.
    rig.server_says(&event(&session, "user/message", settled("child-1", "Background subagent child-1 finished.")));
    assert_eq!(notes(&rig).len(), 1);
    assert!(rig.bridge.prompts.iter().all(|prompt| !prompt.read), "no prompt of the Thread was read by a notice");
    // The person's own message says no note, and it is the one that reads the prompt.
    rig.forget();
    rig.server_says(&user_message(&session, "p1", "and then?"));
    assert!(notes(&rig).iter().all(|(_, _, said)| said.starts_with("dsh ")), "nothing of a helper or a job is said for the person's message: {:?}", notes(&rig));
    assert!(rig.bridge.prompts.iter().any(|prompt| prompt.read), "the person's message was read");
}

#[test]
fn a_notice_in_the_session_of_a_helper_is_the_helpers_own_and_is_not_said() {
    let (mut rig, _session) = with_a_helper();
    rig.server_says(&event("child-1", "user/message", settled("grandchild", "Background subagent grandchild finished.")));
    assert!(rig.told.is_empty(), "a helper's own helpers are its own: {:?}", rig.told);
}
