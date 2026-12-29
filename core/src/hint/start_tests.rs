//! `cursio hint --start` (`start_output_of`): the one command that an extension asks for the words that a session which starts in a pane is told. It is the note of the config
//! (`Config::session_note`), so it is told only where the person let agents be told, and it is the very text of the start hook and of the file that Cursio's own start line names.

use super::*;
use crate::config::Config;

#[test]
fn start_prints_the_note_of_the_session_and_nothing_where_agents_are_not_told_or_outside_a_pane() {
    let told = Config { tell_agents: true, ..Config::default() };
    let note = told.session_note().expect("with `tell_agents` on there is a note");
    assert_eq!(start_output_of(Some(4), Some(note.clone())), Some(note.clone()));
    // The words are those of `cursio hint` for the lines that are kept: the one source.
    assert_eq!(note, note_of(told.note_kept()));
    // Outside a pane there is no session of Cursio's to tell.
    assert_eq!(start_output_of(None, Some(note)), None);
    // The default config does not let agents be told, and `--start` is where that is read: nothing is printed, though `cursio hint` itself still prints the lines that are kept.
    let off = Config::default();
    assert_eq!(start_output_of(Some(4), off.session_note()), None);
    assert!(output_of(Some(4), false, off.note_kept()).is_some_and(|text| !text.is_empty()));
}

#[test]
fn start_follows_the_switches_as_the_hook_does_and_the_naming_line_alone_is_still_a_note() {
    let fewer = Config::parse("tell_agents = true\ntell_plugins = false\n").unwrap();
    let said = start_output_of(Some(1), fewer.session_note()).unwrap();
    assert_eq!(said, note_of(fewer.note_kept()));
    assert!(said.lines().count() < note_of(Config { tell_agents: true, ..Config::default() }.note_kept()).lines().count(), "a switch takes its line out of what a start is told");
    // While only the naming switch is on the note is that one line, as it is for the hook.
    let naming = Config { agents_name_tabs: true, ..Config::default() };
    assert_eq!(start_output_of(Some(1), naming.session_note()).unwrap().lines().count(), 1);
}

#[test]
fn start_goes_with_no_other_way_to_print_and_a_word_that_is_not_known_is_refused() {
    // `--json` prints the pane and the facts for a script that counts them; `--start` prints the words for an agent. They are two ways to ask, not one asked two ways.
    assert_eq!(command(&["--start".into(), "--json".into()]), 2);
    assert_eq!(command(&["--stat".into()]), 2);
    assert_eq!(command(&["--help".into()]), 0);
}
