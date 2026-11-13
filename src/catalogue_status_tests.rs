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
    let said = |answer: Value| Reply::Initialized { who: None, ways: ways.clone(), signed_in: signed_in_of(&answer) };
    assert_eq!(state_after(&said(json!({"state": "not_required"})), false), State::Ready);
    assert_eq!(state_after(&said(json!({"state": "unauthenticated"})), true), State::NeedsSignIn);
    assert_eq!(state_after(&said(json!({"state": "unknown"})), true), State::Ready);
    assert_eq!(state_after(&said(json!({"state": "unknown"})), false), State::NeedsSignIn);
}
