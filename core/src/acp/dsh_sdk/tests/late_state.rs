//! A command of dsh's own whose effect dsh says as an event (`/goal`, `/permission`), at the bridge: the answer to the prompt that carried it names the update that is its effect where the command ended with no words of its
//! own, so that the engine does not call it empty before the update comes (`engine/late_state.rs`), and the effect is told once, whichever of the answer and the event comes first. The events are in the shape that
//! `commands.rs` reads; no real dsh was asked.

use super::*;

/// The commands that dsh says the effect of as an event, with the kind of update that the Thread is told of it.
const COMMANDS: [(&str, &str); 2] = [("/goal make the build green", "goal_updated"), ("/permission danger-full-access", "config_option_update")];

/// The event by which dsh says what `line` did.
fn effect_of(line: &str, session: &str) -> String {
    if line.starts_with("/goal") {
        event(session, "goal/change", json!({"operation": "create", "goal": {"objective": "make the build green", "phase": "active"}}))
    } else {
        event(session, "permission/preset", json!({"preset": "danger-full-access"}))
    }
}

/// The answer of a prompt that a command ended well, with the update that is its effect named.
fn follows(kind: &str) -> Value {
    json!({"stopReason": "end_turn", "stateFollows": [kind]})
}

/// The answer of a prompt that a command ended well and that says nothing more.
fn plain() -> Value {
    json!({"stopReason": "end_turn"})
}

#[test]
fn a_goal_or_permission_that_ends_well_with_no_words_names_the_update_that_is_its_effect() {
    for (line, kind) in COMMANDS {
        let (mut rig, session) = open_rig(Server::new());
        rig.engine(&prompt_request(3, &session, line));
        assert_eq!(rig.response_to(3), Some(Ok(follows(kind))), "{line}: the command is over when the server says so, and the update is named, not waited for here: {:?}", rig.told);
    }
}

#[test]
fn a_command_that_printed_words_or_has_no_event_of_its_own_or_was_refused_names_no_update() {
    // The words that the server printed are the answer of `/goal` and `/permission`, and nothing is waited for after them.
    for (line, _) in COMMANDS {
        let (mut rig, session) = open_rig(Server::new().answer("session/query", Reply::Result(json!({"output": "the answer of the command"}))));
        rig.engine(&prompt_request(3, &session, line));
        assert_eq!(rig.response_to(3), Some(Ok(plain())), "{line}");
    }
    // `/compact` has its own card, and no event of its effect is waited for.
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "/compact"));
    assert_eq!(rig.response_to(3), Some(Ok(plain())));
    // A refusal, in each of the two shapes that dsh says one in, is the refusal and nothing more: the engine is answered with it at once.
    for (line, _) in COMMANDS {
        for reply in [Reply::Failure(-32000, "no such thing"), Reply::Result(json!({"kind": "command", "execution": {"commandId": "c1", "result": {"kind": "error", "text": "no such thing"}}}))] {
            let (mut rig, session) = open_rig(Server::new().answer("session/query", reply));
            rig.engine(&prompt_request(3, &session, line));
            let Some(Err(why)) = rig.response_to(3) else { panic!("{line}: a refusal is an answer of failure: {:?}", rig.told) };
            assert!(why.contains("no such thing"), "{line}: {why}");
        }
    }
}

#[test]
fn the_effect_of_a_command_is_told_once_whether_it_comes_after_the_answer_or_before_it() {
    for (line, kind) in COMMANDS {
        // After: the answer is given at once, and the event that comes is news.
        let (mut rig, session) = open_rig(Server::new());
        rig.engine(&prompt_request(3, &session, line));
        assert_eq!(rig.response_to(3), Some(Ok(follows(kind))), "{line}");
        rig.forget();
        rig.server_says(&effect_of(line, &session));
        assert_eq!(rig.updates_of(kind).len(), 1, "{line}: {:?}", rig.updates());
        // Before: the event is told while the command waits, and the answer that the end of the command gives after it names the update all the same: it does not look at what was told before it.
        let name = line[1..].split(' ').next().unwrap_or_default();
        for end in ["notice", "event"] {
            let (mut rig, session) = open_rig(Server::new().answer("session/query", Reply::Silence));
            rig.engine(&prompt_request(3, &session, line));
            rig.forget();
            rig.server_says(&effect_of(line, &session));
            assert_eq!(rig.updates_of(kind).len(), 1, "{line}: {:?}", rig.updates());
            assert!(rig.response_to(3).is_none(), "{line}: the command is not over until the server says so");
            let over = if end == "notice" { server_notice("session.query.completed", json!({"sessionId": session})) } else { event(&session, "command/done", json!({"name": name})) };
            rig.server_says(&over);
            assert_eq!(rig.response_to(3), Some(Ok(follows(kind))), "{line}: ended by the {end}");
            assert_eq!(rig.updates_of(kind).len(), 1, "{line}: told once");
        }
    }
}

#[test]
fn a_change_of_one_state_never_makes_the_kind_of_update_that_names_the_effect_of_the_other_command() {
    // `/goal` names `goal_updated` and `/permission` names `config_option_update`, and no event of the one makes the other's kind: the engine can tell the effect of the command it waits for from a change of another state.
    let (mut rig, session) = open_rig(Server::new());
    rig.forget();
    rig.server_says(&effect_of("/goal x", &session));
    assert!(rig.updates_of("config_option_update").is_empty(), "{:?}", rig.updates());
    rig.forget();
    rig.server_says(&effect_of("/permission x", &session));
    assert!(rig.updates_of("goal_updated").is_empty(), "{:?}", rig.updates());
}
