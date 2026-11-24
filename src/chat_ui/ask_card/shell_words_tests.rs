//! The words of the buttons of a shell command's permission (b3399, `shell_words`): the call that runs a command asks `Run`, `Always run` and `Skip`, what will happen and not what is allowed;
//! the permission of every other call (an edit, a page, a tool of a server) keeps `Allow`, `Always allow` and `Reject`, and the agent's own words for its offers are what the tips say
//! as they did. What each button answers is the same for both, so the words are all that a command's ask changes.

use super::always_words::{PLAIN, words, words_as};
use super::*;
use crate::chat::{Ask, AskKind};

/// A permission with the three buttons of an agent that offers `Always allow` and a refusal, for a call of this kind.
fn permission(kind: &str) -> Spec {
    let ask = Ask {
        id: 1,
        what: AskKind::Permission,
        title: "cargo test".to_string(),
        details: Vec::new(),
        offers: vec!["Allow once".to_string(), "Allow always".to_string(), "Reject".to_string()],
        shape: chat::Shape::default(),
        answer: None,
    };
    spec_of(&ask, kind, None, None)
}

/// What the two buttons of the foot say and what each answers: `(allow, reject)` as `(label, offer)`.
fn buttons(spec: &Spec) -> ((String, usize), Option<(String, usize)>) {
    let Foot::Permit { allow, reject, .. } = &spec.foot else { panic!("a permission that has buttons has the foot of one") };
    ((allow.label.clone(), allow.offer), reject.as_ref().map(|verb| (verb.label.clone(), verb.offer)))
}

#[test]
fn a_shell_command_asks_run_and_skip_and_every_other_call_keeps_allow_and_reject() {
    let (allow, reject) = buttons(&permission("execute"));
    assert_eq!(allow.0, "Run", "the button that lets the command go");
    assert_eq!(reject.expect("a refusal").0, "Skip", "and the one that lets it pass");
    for kind in ["edit", "read", "delete", "move", "search", "fetch", "think", "switch_mode", "other", "", "mcp"] {
        let (allow, reject) = buttons(&permission(kind));
        assert_eq!(allow.0, "Allow", "a call of the kind {kind:?} keeps Allow");
        assert_eq!(reject.expect("a refusal").0, "Reject", "and Reject");
    }
}

#[test]
fn the_words_change_and_what_each_button_answers_does_not() {
    let (shell_allow, shell_reject) = buttons(&permission("execute"));
    let (other_allow, other_reject) = buttons(&permission("edit"));
    assert_eq!(shell_allow.1, other_allow.1, "Run answers what Allow answers");
    assert_eq!(shell_reject.map(|reject| reject.1), other_reject.map(|reject| reject.1), "Skip answers what Reject answers");
}

#[test]
fn the_quiet_button_of_a_command_says_always_run_and_the_others_say_always_allow_as_they_did() {
    let own = Always { scope: "Allow this and every later command for this session, without asking".to_string(), offer: None, covers: None };
    let said = words_as(true, &own, &["Skip", "Run"], None);
    assert_eq!(said.label, "Always run", "the plain button of a command");
    assert_eq!(said.tip, own.scope, "its tip says all of it, as it did");
    let same = words(&own, &["Reject", "Allow"], None);
    assert_eq!((same.label.as_str(), same.tip.as_str()), (PLAIN, own.scope.as_str()), "the button of any other call is the one it was");
    // Where the card has the room, it says what it covers, in the same words as the other kinds do.
    let covers = Always { covers: Some("`cargo test`".to_string()), ..own.clone() };
    assert_eq!(words_as(true, &covers, &["Skip", "Run"], Some(592.0)).label, "Always run `cargo test` this session");
    assert_eq!(words(&covers, &["Reject", "Allow"], Some(592.0)).label, "Always allow `cargo test` this session");
    // The agent's own offer keeps its words in its tip, and is never given a label that it did not say.
    let agents = Always { scope: "Allow always in this project".to_string(), offer: Some(1), covers: None };
    let said = words_as(true, &agents, &["Skip", "Run"], Some(592.0));
    assert_eq!((said.label.as_str(), said.tip.as_str()), ("Always run", "Allow always in this project"));
}
