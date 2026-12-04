//! What `cursio app-server` and the other verbs that Windows refuses say when they end (`windows_refusal` is the root's), set beside the doctor's own list of them.
//! The doctor's line alone is in `codex_bridge/windows_words_tests.rs`.

use crate::codex_bridge::{WINDOWS_SAYS, WINDOWS_WHY};
use crate::doctor::windows::NOT_YET;

#[test]
fn the_command_ends_with_the_same_reason_as_the_doctor_in_one_line_and_the_others_keep_their_line() {
    let line = crate::windows_refusal("app-server");
    assert_eq!(line, format!("cursio app-server is not available on Windows yet: {}", WINDOWS_WHY));
    assert!(!line.contains('\n'), "{line}");
    // One sentence in the two places that tell it.
    let row = NOT_YET.iter().find(|row| row.verb == Some("app-server")).expect("the doctor lists `cursio app-server`");
    assert_eq!(row.says.strip_prefix("not on Windows yet: "), Some(WINDOWS_WHY));
    assert_eq!(row.says, WINDOWS_SAYS);
    // The verbs that were refused before keep what they said (the browser's own words are not in this table any more).
    assert_eq!(crate::windows_refusal("screen"), "cursio screen is not available on Windows yet");
    assert_eq!(crate::windows_refusal("--voice"), "cursio --voice is not available on Windows yet");
}
