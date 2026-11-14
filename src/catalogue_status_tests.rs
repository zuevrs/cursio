//! What an agent answers to `auth/status` (`signed_in_of`): the shape that the unstable schema of the protocol gives the answer, an object with a
//! `state`, and the older shape that the catalogue was first written for, a bool called `authenticated`.

use super::*;

#[test]
fn the_answer_to_auth_status_is_read_in_the_schemas_shape_and_in_the_older_one() {
    let table: [(Value, Option<bool>); 14] = [
        // The schema's shape: the `state` decides, and the accounts that come with it are display information and are not read.
        (json!({"state": "authenticated"}), Some(true)),
        (json!({"state": "authenticated", "accounts": [{"label": "Claude Max", "email": "me@example.com", "active": true}]}), Some(true)),
        (json!({"state": "unauthenticated", "accounts": []}), Some(false)),
        // No sign-in is needed (a local model): there is nothing left for the person to do, as for an agent that offers no way to sign in.
        (json!({"state": "not_required"}), Some(true)),
        // The agent cannot tell, and a word of a newer protocol is read as that, as the schema says: neither is a verdict.
        (json!({"state": "unknown"}), None),
        (json!({"state": "a-state-that-a-newer-protocol-adds"}), None),
        (json!({"state": 3}), None),
        // The older shape, as it was read before.
        (json!({"authenticated": true, "message": "Credentials are configured"}), Some(true)),
        (json!({"authenticated": false}), Some(false)),
        (json!({"authenticated": "yes"}), None),
        // Nothing to read, or not an answer of an object at all.
        (json!({}), None),
        (json!(true), None),
        // When an answer has both, the schema's `state` is the word and the older bool is not asked.
        (json!({"state": "unknown", "authenticated": true}), None),
        (json!({"state": "unauthenticated", "authenticated": true}), Some(false)),
    ];
    for (answer, signed_in) in table {
        assert_eq!(signed_in_of(&answer), signed_in, "{answer}");
    }
    // What the check makes of it: an agent that needs no sign-in is ready whatever ways it lists, one that says it needs one is not, and one
    // that cannot tell leaves it to the sign on this Mac, as one that said nothing does.
    let ways = vec![Way { id: "login".into(), name: "Log in".into(), terminal: true }];
    let said = |answer: Value| Reply::Initialized { who: None, ways: ways.clone(), signed_in: signed_in_of(&answer), not_required: is_not_required(&answer) };
    assert_eq!(state_after(&said(json!({"state": "not_required"})), false), State::Ready);
    assert_eq!(state_after(&said(json!({"state": "unauthenticated"})), true), State::NeedsSignIn);
    assert_eq!(state_after(&said(json!({"state": "unknown"})), true), State::Ready);
    assert_eq!(state_after(&said(json!({"state": "unknown"})), false), State::NeedsSignIn);
}

/// `signed_in_of` reads `not_required` as a yes, as it does `authenticated`, because for the state of the agent both leave nothing to do; what a person is told of its sign-in is
/// not the same (b1472: an agent that needs none was told as one whose sign-in was found), so the reply keeps the two apart.
#[test]
fn an_agent_that_needs_no_sign_in_is_told_from_one_that_is_signed_in() {
    let ways = [Way { id: "login".into(), name: "Log in".into(), terminal: true }];
    let said = |answer: Value, ways: &[Way]| {
        Reply::Initialized { who: None, ways: ways.to_vec(), signed_in: signed_in_of(&answer), not_required: is_not_required(&answer) }
    };
    // (what `auth/status` answered, the ways it lists, whether the page says that no sign-in is needed)
    let table: [(Value, &[Way], bool); 10] = [
        (json!({"state": "not_required"}), &ways, true),
        (json!({"state": "not_required"}), &[], true),
        (json!({"state": "authenticated"}), &ways, false),
        (json!({"state": "authenticated"}), &[], false),
        (json!({"state": "unauthenticated"}), &ways, false),
        (json!({"state": "unauthenticated"}), &[], false),
        // It cannot tell, or it was not asked: with ways it is taken to need one, and with none the card says `ready` for there is nothing to do.
        (json!({"state": "unknown"}), &ways, false),
        (json!({}), &ways, false),
        (json!({"state": "unknown"}), &[], true),
        (json!({}), &[], true),
    ];
    for (answer, listed, none_needed) in table {
        assert_eq!(said(answer.clone(), listed).needs_no_sign_in(), none_needed, "{answer} with {} ways", listed.len());
    }
    // An agent that did not answer `initialize` says nothing of it.
    for reply in [Reply::AuthRequired("sign in".into()), Reply::Refused("no".into()), Reply::Silent, Reply::Unstarted("no".into())] {
        assert!(!reply.needs_no_sign_in(), "{reply:?}");
    }
}
