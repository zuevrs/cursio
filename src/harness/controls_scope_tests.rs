//! The window that a `controls` step may ask for (`controls /tmp/c.txt fresh agent`): the window of an agent that was moved out of the first, or the first window itself.

use super::controls_scope;

#[test]
fn a_controls_step_may_ask_for_one_window_after_its_file() {
    assert_eq!(controls_scope("/tmp/c.txt"), None, "the file only: every control that is known, as it always was");
    assert_eq!(controls_scope("/tmp/c.txt fresh"), None, "and `fresh` is not a window");
    assert_eq!(controls_scope("/tmp/c.txt agent"), Some("agent"), "the window of the agent that was moved out");
    assert_eq!(controls_scope("/tmp/c.txt fresh main"), Some("main"), "the first window, after `fresh`");
    assert_eq!(controls_scope("agent"), None, "the word that is the file is the file, not a window");
    assert_eq!(controls_scope("/tmp/c.txt other"), None, "a word that names no window asks for none");
}
