//! The command that lists what runs in the pane in front (`Show what is running`): it is a command of the list, found by the words of what it lists, never remembered, and it
//! shifts no place of the other commands.

use super::*;

#[test]
fn show_what_is_running_is_a_command_found_by_the_words_of_what_it_lists_and_never_remembered() {
    for thread in [true, false] {
        let row = Entry::show_running(thread);
        assert_eq!(row.title, "Show what is running");
        assert_eq!(row.choice, Choice::ShowRunning);
        assert_eq!(row.choice.kind().map(Kind::heading), Some("Commands"));
        assert_eq!(row.choice.key(), None, "what runs is a thing of now, so it is not remembered");
        let mut counts = HashMap::new();
        assert_eq!(probe_name(&row.choice, &mut counts), "palette-show-running");
        assert!(counts.is_empty(), "it has a name of its own and does not shift the places of the commands");
        for typed in ["running", "processes", "servers", "background"] {
            assert_eq!(rank(std::slice::from_ref(&row), typed).len(), 1, "typing {typed:?} finds it");
        }
        assert_eq!(rank(&[row], "zzz").len(), 0, "and typing others does not");
    }
}

#[test]
fn what_the_row_says_it_lists_is_the_thread_s_list_for_a_thread_and_the_pane_s_programs_for_a_terminal() {
    assert_eq!(Entry::show_running(true).detail.as_deref(), Some("Left running by the agent"));
    assert_eq!(Entry::show_running(false).detail.as_deref(), Some("Processes in this pane"));
}
