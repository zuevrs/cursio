//! The `controls` step of a script (`controls /tmp/c.txt [fresh]`): the file it writes and whether the dump is only what the window draws now.

use super::controls_request;

#[test]
fn a_controls_step_names_its_file_and_may_ask_for_what_is_drawn_now() {
    assert_eq!(controls_request("/tmp/c.txt"), ("/tmp/c.txt", false), "the file only: what the registry has, as it always was");
    assert_eq!(controls_request("/tmp/c.txt fresh"), ("/tmp/c.txt", true), "the word after the file asks for the dump of what is drawn now");
    assert_eq!(controls_request("  /tmp/c.txt   fresh  "), ("/tmp/c.txt", true), "the spaces round the words do not matter");
    assert_eq!(controls_request("/tmp/c.txt stale"), ("/tmp/c.txt", false), "a word that is not `fresh` asks for nothing");
    assert_eq!(controls_request(""), ("", false), "no file: nothing is written, and nothing is forgotten");
}
