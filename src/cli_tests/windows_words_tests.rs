//! What the verbs that Windows refuses say when they end (`windows_refusal` is the root's), set beside the doctor's own list of them. `cursio app-server` is not one of them any more:
//! it goes to the socket that Codex keeps in its home (`codex_bridge::find_socket`), so it is not refused and the doctor does not list it.

use crate::doctor::windows::NOT_YET;

#[test]
fn the_verbs_that_are_refused_keep_their_line_and_the_relay_of_the_shared_server_is_not_one_of_them() {
    // Mended to the new fact: `app-server` ended with the reason that the doctor listed, one sentence in the two places; the relay runs on Windows now, so it is no verb of that list.
    assert!(!crate::windows_not_yet("app-server"));
    assert!(NOT_YET.iter().all(|row| row.verb != Some("app-server")), "the doctor lists a verb that is run");
    // The verbs that were refused before keep what they said (the browser's own words are not in this table any more).
    assert_eq!(crate::windows_refusal("screen"), "cursio screen is not available on Windows yet");
    assert_eq!(crate::windows_refusal("--voice"), "cursio --voice is not available on Windows yet");
    for verb in ["screen", "rail", "--voice"] {
        assert!(crate::windows_not_yet(verb), "{verb}");
    }
}
