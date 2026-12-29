//! The line that Cursio typed into a pane's shell to start a Thread is no command that the person ran: the log of the runs that Cursio keeps of its own leaves it out, as the list of the
//! shell's history does (`history::is_own_launch`).

use crate::typeahead::log::worth_keeping;

#[test]
fn the_log_keeps_no_run_of_the_line_that_the_window_typed_to_start_a_thread() {
    assert_eq!(worth_keeping("\"$CURSIO_BIN\" acp --name \"Codex\" -- codex-acp"), None);
    assert_eq!(worth_keeping("$CURSIO_BIN acp --name omp -- omp acp"), None);
    assert_eq!(worth_keeping("git status").as_deref(), Some("git status"));
    assert_eq!(worth_keeping("echo $CURSIO_BIN").as_deref(), Some("echo $CURSIO_BIN"));
}
