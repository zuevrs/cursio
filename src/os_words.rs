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

/// A line of the settings that names a key or a thing that only a Mac has, in the words of the system that the window is on: a Mac has an Option key and a Dock, and a PC has an
/// Alt key and calls itself a computer. `words` is the line as a Mac says it, and it stays so on a Mac and in a test of the window. The row that says the line (a title, its words
/// under it, and the entry of the search that finds it) asks here, so that the three say one thing; a line that goes through it needs a form here (a test reads every one).
pub(crate) fn system_words(words: &str) -> &str {
    system_words_as(windows_words(), words)
}

/// `system_words` for a system that is Windows (`windows`) or is not, so that one test says both.
pub(crate) fn system_words_as(windows: bool, words: &str) -> &str {
    match (windows, words) {
        (true, "Option as Meta") => "Alt as Meta",
        (true, "tmux and vim over ssh copy to this Mac, only while you are in their pane") => "tmux and vim over ssh copy to this computer, only while you are in their pane",
        // The click on the icon of the menu bar is a Mac's (the row says that it is not here), and so is the key that shows the window then: the line says what a click does.
        (true, "Opens the Quick Entry bar, or the menu. A right click always opens the menu, and Option shows or hides the window") => "Opens the Quick Entry bar, or the menu. A right click always opens the menu",
        (true, "The number on the Dock icon, for the states ticked under Badge") => "The number on the icon of the app, for the states ticked under Badge",
        // The row of Appearance that keeps the computer awake while an agent works does it on a PC too (`prevent_idle_sleep`), and says PC where it said Mac.
        (true, "Keep the Mac awake") => "Keep this PC awake",
        (true, "Stops the Mac\u{2019}s idle sleep while any agent is working. Closing the lid still sleeps it.") => {
            "Stops the PC\u{2019}s idle sleep while any agent is working. Closing the lid may still sleep it."
        }
        // The row of the menu bar icon is a Mac's alone (`mac_only`), and the line under it does not name the Mac's Option key where the row says that it is not here.
        (true, "\u{2325}-click shows or hides the window") => "A click on it shows or hides the window",
        // The first screen says that no agent was found on the computer it is on: a PC is no Mac.
        (true, "No agent found on this Mac") => "No agent found on this PC",
        // The computer that the window is on has no name from its owner: a PC is no Mac, in a list and in a sentence (`this_computer`).
        (true, "This Mac") => "This PC",
        (true, "this Mac") => "this PC",
        // The block of the Computers page that names it.
        (true, "Name this Mac") => "Name this PC",
        (true, "Empty: it is called This Mac.") => "Empty: it is called This PC.",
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

    /// The lines that go through `system_words`, as a Mac says them and as Windows does.
    const SETTINGS_LINES: [(&str, &str); 12] = [
        ("Option as Meta", "Alt as Meta"),
        ("tmux and vim over ssh copy to this Mac, only while you are in their pane", "tmux and vim over ssh copy to this computer, only while you are in their pane"),
        (
            "Opens the Quick Entry bar, or the menu. A right click always opens the menu, and Option shows or hides the window",
            "Opens the Quick Entry bar, or the menu. A right click always opens the menu",
        ),
        ("The number on the Dock icon, for the states ticked under Badge", "The number on the icon of the app, for the states ticked under Badge"),
        // The row of Appearance that keeps the computer awake while an agent works does it on a PC too (`prevent_idle_sleep`), and says PC where it said Mac.
        ("Keep the Mac awake", "Keep this PC awake"),
        (
            "Stops the Mac’s idle sleep while any agent is working. Closing the lid still sleeps it.",
            "Stops the PC’s idle sleep while any agent is working. Closing the lid may still sleep it.",
        ),
        // The row of the menu bar icon is a Mac's alone (`mac_only`), and the line under it does not name the Mac's Option key where the row says that it is not here.
        ("⌥-click shows or hides the window", "A click on it shows or hides the window"),
        // The first screen says that no agent was found on the computer it is on: a PC is no Mac.
        ("No agent found on this Mac", "No agent found on this PC"),
        // The computer that the window is on has no name from its owner: a PC is no Mac, in a list and in a sentence (`this_computer`).
        ("This Mac", "This PC"),
        ("this Mac", "this PC"),
        // The block of the Computers page that names it.
        ("Name this Mac", "Name this PC"),
        ("Empty: it is called This Mac.", "Empty: it is called This PC."),
    ];

    #[test]
    fn a_line_of_the_settings_that_names_a_key_or_a_thing_of_a_mac_says_the_pc_s_on_windows_and_is_a_mac_s_byte_for_byte_elsewhere() {
        for (mac, windows) in SETTINGS_LINES {
            assert_eq!(system_words_as(false, mac), mac, "a Mac says it as it was written");
            assert_eq!(system_words_as(true, mac), windows, "Windows says its own");
            assert_eq!(system_words(mac), mac, "the window of a test is a Mac's on every system");
            assert!(!["Option", "Dock", "Mac", "Finder", "\u{2318}"].iter().any(|word| windows.contains(word)), "{windows}: a word of the Mac's is left");
        }
        assert_eq!(system_words_as(true, "Scroll speed"), "Scroll speed", "a line that has no such word is not touched");
    }

    #[test]
    fn the_rows_that_say_a_line_of_the_settings_ask_for_its_form_and_say_none_of_it_twice_by_hand() {
        // The pages say each line (title or words under it, and the entry of the search that finds it) through one call each, and none by hand.
        let pages = [
            ("src/settings_ui.rs", include_str!("settings_ui.rs")),
            ("src/settings_ui/terminal_page.rs", include_str!("settings_ui/terminal_page.rs")),
            ("src/settings_ui/page_words.rs", include_str!("settings_ui/page_words.rs")),
            ("src/welcome/plan.rs", include_str!("welcome/plan.rs")),
            ("src/welcome_ui.rs", include_str!("welcome_ui.rs")),
            ("src/this_computer.rs", include_str!("this_computer.rs")),
        ];
        // A page writes a letter that is not ASCII as an escape (`\u{2019}`), as the rest of the settings do, so that is how its line is looked for.
        let in_source = |line: &str| line.chars().map(|ch| if ch.is_ascii() { ch.to_string() } else { format!("\\u{{{:x}}}", ch as u32) }).collect::<String>();
        for (mac, _) in SETTINGS_LINES {
            let source = in_source(mac);
            let said: usize = pages.iter().map(|(_, text)| text.matches(&format!("\"{source}\"")).count()).sum();
            let asked: usize = pages.iter().map(|(_, text)| text.matches(&format!("system_words(\"{source}\")")).count()).sum();
            assert_eq!(said, asked, "`{mac}` is said {said} times in the pages and {asked} of them go through `os_words::system_words`");
            assert!(asked >= 1, "`{mac}` is not said by any page");
        }
    }
}
