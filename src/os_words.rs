//! The words that a system says its own way where Cursio says one thing on every system, each a function of the system: a place that shows one asks here, and no place keeps a copy
//! of another system's word. A Mac says Quit; a Windows program says Exit, in its menu and on its Alt+F4 line (`build199_win_one_row_native`, p3). The keys have the same rule
//! (`keymap::windows`) and so has the shape of the window (`caption::windows_window`).

/// Whether the words are Windows': in the program on Windows. The tests of the window are the Mac's on every system, so a test reads the Mac's words wherever it runs, and the
/// Windows ones are read through the `_as` forms.
pub(crate) fn windows_words() -> bool {
    cfg!(windows) && !cfg!(test)
}

/// The name of the command `id` as a person reads it: `words`, which is the row's own name (a Mac's), and Windows' where Windows says it another way. The two commands that end
/// the application are `Quit` on a Mac and `Exit` on Windows.
pub(crate) fn title_of(id: &str, words: &'static str) -> &'static str {
    title_of_as(windows_words(), id, words)
}

/// `title_of` for a system that is Windows (`windows`) or is not, so that one test says both.
pub(crate) fn title_of_as(windows: bool, id: &str, words: &'static str) -> &'static str {
    match (windows, id) {
        (true, "quit") => "Exit Cursio",
        (true, "quit-and-end-sessions") => "Exit and end all panes",
        _ => words,
    }
}

/// A line that names the file manager of the system, in the words of the system that the window is on: a Mac shows a file in Finder and puts what is thrown away in the Trash, Windows
/// shows it in Explorer (and calls to reveal a file to show it). `words` is the line as a Mac says it, and it stays so on a Mac and in a test of the window. This is the one place that
/// knows the other words: a line that goes through it needs a form here (a test reads every line that is given to it), and a line that says Finder, Reveal or Trash and does not go
/// through it is a row of `win_rules` that only goes down.
pub(crate) fn file_words(words: &str) -> &str {
    file_words_as(windows_words(), words)
}

/// `file_words` for a system that is Windows (`windows`) or is not, so that one test says both.
pub(crate) fn file_words_as(windows: bool, words: &str) -> &str {
    match (windows, words) {
        (true, "Show in Finder") => "Show in Explorer",
        (true, "Reveal the file in Finder") => "Show the file in Explorer",
        (true, "Open it in an editor, or show it in Finder.") => "Open it in an editor, or show it in Explorer.",
        _ => words,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// The lines that go through `file_words`, as a Mac says them and as Windows does. A new line is given a pair here and a test of `win_rules` finds it by what it passes.
    const FILE_LINES: [(&str, &str); 3] = [
        ("Show in Finder", "Show in Explorer"),
        ("Reveal the file in Finder", "Show the file in Explorer"),
        ("Open it in an editor, or show it in Finder.", "Open it in an editor, or show it in Explorer."),
    ];

    #[test]
    fn a_line_that_names_the_file_manager_says_explorer_on_windows_and_is_a_mac_s_byte_for_byte_elsewhere() {
        for (mac, windows) in FILE_LINES {
            assert_eq!(file_words_as(false, mac), mac, "a Mac says it as it was written");
            assert_eq!(file_words_as(true, mac), windows, "Windows says Explorer");
            assert_eq!(file_words(mac), mac, "the window of a test is a Mac's on every system");
            assert!(!["Finder", "Reveal", "Trash"].iter().any(|word| windows.contains(word)), "{windows}: no word of the Mac's is left");
        }
        assert_eq!(file_words_as(true, "Copy path"), "Copy path", "a line that has no word of the file manager is not touched");
    }
}
