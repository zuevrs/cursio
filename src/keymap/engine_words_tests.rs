//! What the words and the files of the engine say of keys, asked of the key table: the commands that end the application are called as the system calls them, the doctor names the
//! prompt keys that the table binds, and the settings file of Windows names the keys that the window has there. The words and the file are the engine's (`os_words`, `config`); the table is the window's.

use crate::os_words::{prompt_keys_as, title_of_as, windows_words};

// The key table is the window's: it is read where there is a window (the headless shape has no table to read).
#[cfg(feature = "gui")]
#[test]
fn the_two_commands_that_end_the_application_say_exit_on_windows_and_quit_on_a_mac_and_no_other_name_changes() {
    for (id, windows) in [("quit", "Exit Cursio"), ("quit-and-end-sessions", "Exit and end all panes")] {
        let row = crate::keymap::table::row_of(id).expect("the command is a row of the key table");
        assert!(row.words.starts_with("Quit"), "{id} is the Mac's {:?}", row.words);
        assert_eq!(title_of_as(false, id, row.words), row.words, "a Mac says it as the table does");
        assert_eq!(title_of_as(true, id, row.words), windows, "Windows says Exit");
    }
    assert_eq!(title_of_as(true, "new-tab", "New tab"), "New tab", "a command that is the same on both is not touched");
    assert!(!windows_words(), "the tests of the window read a Mac's words on every system");
}

// The line of the doctor names the keys of the table, which are read where there is a window.
#[cfg(feature = "gui")]
#[test]
fn the_prompt_keys_that_the_doctor_names_are_the_ones_the_key_table_binds_on_each_system() {
    use crate::keymap::table::row_of;
    use crate::keymap::windows::home_chords;
    assert_eq!(home_chords("previous-prompt"), ["ctrl-up"], "Windows: the previous prompt, which the line names first");
    assert_eq!(home_chords("next-prompt"), ["ctrl-down"], "Windows: the next prompt, which the line names second");
    assert_eq!(prompt_keys_as(true), "Ctrl+Up and Ctrl+Down");
    assert_eq!(row_of("previous-prompt").expect("a row").default_chords(), ["cmd-up"], "a Mac: the previous prompt");
    assert_eq!(row_of("next-prompt").expect("a row").default_chords(), ["cmd-down"], "a Mac: the next prompt");
    assert_eq!(prompt_keys_as(false), "Cmd-Up and Cmd-Down");
}

/// A key of the window as the table of Windows has it, in the words the file uses: `ctrl-shift-c` is `Ctrl-Shift-C`.
#[cfg(feature = "gui")]
fn chord_words(chord: &str) -> String {
    chord
        .split('-')
        .map(|part| {
            let mut letters = part.chars();
            letters.next().map(|first| first.to_uppercase().chain(letters).collect::<String>()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join("-")
}

/// The keys that the file names are the ones that the window has on Windows (`keymap::windows`), not the Mac's chord with another name for Command: when the table moves a
/// chord, this says which words of `windows_template.txt` follow it.
#[cfg(feature = "gui")]
#[test]
fn the_keys_the_file_names_are_the_ones_the_window_has_on_windows() {
    use crate::keymap::windows::{Plan, plan_of};
    let file = crate::testkit::config::template_for(true).into_owned();
    for (id, words) in [
        ("copy", "Ctrl-Shift-C"),
        ("new-tab", "Ctrl-Shift-T"),
        ("new-thread", "Ctrl-Shift-N"),
        ("new-terminal", "Alt-Shift-N"),
        ("previous-prompt", "Ctrl-Up"),
        ("next-prompt", "Ctrl-Down"),
        ("command-palette", "Ctrl-Shift-P"),
        ("equalize-panes", "Ctrl-Shift-E"),
    ] {
        let Some(Plan::Keys(binds)) = plan_of(id) else { panic!("{id} has no key on Windows, and the file names one") };
        let chord = binds.iter().flat_map(|bind| bind.chords.iter()).next().expect("a chord");
        assert_eq!(chord_words(chord), words, "{id}: the table has {chord}");
        assert!(file.contains(words), "{id}: the file does not say {words}");
    }
}
