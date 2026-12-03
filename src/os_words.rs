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
    system_words_as(windows_words() || a_test_says_pc(), words)
}

/// Whether the body of a test has said that its window is a PC's (`keymap::windows::as_a_pc`): the lines of the settings are then the PC's, as the keys beside them are. The window
/// of a test is a Mac's otherwise, and the program is never asked this (`windows_words` is the program's). The keys are the window's, so the headless shape has none to ask.
fn a_test_says_pc() -> bool {
    #[cfg(test)]
    {
        test_window::says_pc()
    }
    #[cfg(not(test))]
    {
        false
    }
}

/// What a test of the window says, asked of the window's keys; a test of a build with no window has none to ask.
#[cfg(test)]
mod test_window {
    #[cfg(feature = "gui")]
    pub fn says_pc() -> bool {
        crate::keymap::windows::windows_keys()
    }

    #[cfg(not(feature = "gui"))]
    pub fn says_pc() -> bool {
        false
    }
}

/// `system_words` for a system that is Windows (`windows`) or is not, so that one test says both.
pub(crate) fn system_words_as(windows: bool, words: &str) -> &str {
    match (windows, words) {
        (true, "Option as Meta") => "Alt as Meta",
        // The click that moves the cursor of the line at a prompt is made with the key that a Mac calls Option and a PC Alt (`alt_click_moves_cursor`, b3631).
        (true, "Option-click moves the cursor") => "Alt-click moves the cursor",
        (true, "tmux and vim over ssh copy to this Mac, only while you are in their pane") => "tmux and vim over ssh copy to this computer, only while you are in their pane",
        // The click on the icon of the menu bar is a Mac's (the row says that it is not here), and so is the key that shows the window then: the line says what a click does.
        (true, "Opens the Quick Entry bar, or the menu. A right click always opens the menu, and Option shows or hides the window") => "Opens the Quick Entry bar, or the menu. A right click always opens the menu",
        (true, "The number on the Dock icon, for the states ticked under Badge") => "The number on the icon of the app, for the states ticked under Badge",
        // The row of General that keeps the computer awake while an agent works does it on a PC too (`prevent_idle_sleep`), and says PC where it said Mac.
        (true, "Keep the Mac awake") => "Keep this PC awake",
        (true, "Stops the Mac\u{2019}s idle sleep while any agent is working. Closing the lid still sleeps it.") => {
            "Stops the PC\u{2019}s idle sleep while any agent is working. Closing the lid may still sleep it."
        }
        // The row of the menu bar icon is the icon of the program in the tray on a PC (`tray.rs`, `build300_win_long_tail_window_place`, item 1): the row is titled for the place, its line says
        // what the icon does there (not the Mac's Option-click), and the words that find it say where a PC keeps such an icon.
        (true, "Menu bar icon") => "Tray icon",
        (true, "\u{2325}-click shows or hides the window") => "Closing the window keeps Cursio running. Click the icon to bring it back, right-click for its menu",
        (true, "tray status bar menu list") => "tray notification area taskbar icon overflow close window keeps running background",
        // The first screen says that no agent was found on the computer it is on: a PC is no Mac.
        (true, "No agent found on this Mac") => "No agent found on this PC",
        // The computer that the window is on has no name from its owner: a PC is no Mac, in a list and in a sentence (`this_computer`). The two words have a row of their own in Russian
        // (`tr_const!` says that they are asked for), which the notices that name the computer through a hole are read with: a PC says them in Russian as a Mac does.
        (true, "This Mac") => tr_const!("This PC"),
        (true, "this Mac") => tr_const!("this PC"),
        // The block of the Computers page that names it.
        (true, "Name this Mac") => "Name this PC",
        (true, "Empty: it is called This Mac.") => "Empty: it is called This PC.",
        // The words of the computer, where a sentence says whose it is.
        (true, "your Mac") => "your PC",
        // The row of the Rail page for the agents that run outside Cursio names a terminal that only a Mac has: they report from any other terminal the same way.
        (true, "Chats of Cursor, sessions in iTerm or over ssh: they tell Cursio about themselves through hooks") => {
            "Chats of Cursor, sessions in another terminal or over ssh: they tell Cursio about themselves through hooks"
        }
        // The row of Terminal that keeps other programs from reading the keys is a Mac's alone (`mac_only`); the line under it still says whose other programs they are.
        (true, "Other programs on this Mac cannot read what you type in Cursio") => "Other programs on this PC cannot read what you type in Cursio",
        // The third level of what agents may do has the tools for the screen, which are a Mac's (`screen.rs`: "the screen tools are for macOS only"); the rest of the level is the same
        // on a PC, so the words keep what it still gives and say what it does not.
        (true, "Everything in Panes and browser, and any window on your Mac: agents can see it, click and type in it. They can also commit, push and open pull requests. macOS asks first.") => {
            "Everything in Panes and browser. They can also commit, push and open pull requests. Seeing and working other windows is not available on Windows."
        }
        (true, "For example: an agent that tests a desktop app by clicking through it.") => "For example: an agent that opens a pull request when the tests pass.",
        // The wheel of a mouse with the key that makes it five times faster: the keys are one and the PC's is Alt, as `modifiers.alt` is on every system.
        // MENDED to the new fact (his A980b): the arms for `Option` (the name of that key on the choice of the sidebar swipe, `build205`, k7) and for the two sentences that said the Dock (the row `Auto-hide the tab list`,
        // fix434) went with the two rows, which the one row `Tab list` replaced; its sentence names no Mac thing, so it is the same on a PC.
        (true, "Multiplies wheel and trackpad; Option on a wheel is five times faster") => "Multiplies wheel and trackpad; Alt on a wheel is five times faster",
        _ => words,
    }
}

/// The modifiers that a key of the window may be held with, as a note or an error says them: a Mac has Command, Control and Option, and a PC has Ctrl and Alt (the Windows key is the
/// system's, and no key of the window is made with it).
pub(crate) fn held_with() -> &'static str {
    held_with_as(windows_words())
}

/// `held_with` for a system that is Windows (`windows`) or is not, so that one test says both.
pub(crate) fn held_with_as(windows: bool) -> &'static str {
    if windows { "Ctrl or Alt" } else { "Command, Control or Option" }
}

/// The key that a Mac calls Option and a PC calls Alt, for a line that says what it does.
pub(crate) fn alt_key() -> &'static str {
    alt_key_as(windows_words())
}

/// `alt_key` for a system that is Windows (`windows`) or is not, so that one test says both.
pub(crate) fn alt_key_as(windows: bool) -> &'static str {
    if windows { "Alt" } else { "Option" }
}

/// The two keys that go from one prompt of a pane to the next and back, as a line of the doctor says them. Windows' are the ones of its key table (`previous-prompt` and
/// `next-prompt` of `keymap::windows`, which a test of the table reads), and the Mac's are as they were.
pub(crate) fn prompt_keys() -> &'static str {
    prompt_keys_as(windows_words())
}

/// `prompt_keys` for a system that is Windows (`windows`) or is not, so that one test says both.
pub(crate) fn prompt_keys_as(windows: bool) -> &'static str {
    if windows { "Ctrl+Up and Ctrl+Down" } else { "Cmd-Up and Cmd-Down" }
}

/// A chord as the file of the keys writes it, for the example in a line that says how the file writes them: `cmd-shift-u` on a Mac, `ctrl-shift-u` on a PC (where `cmd` is the
/// Windows key, which no key of the window is made with). `mac` is the example as a Mac says it.
pub(crate) fn example_chord(mac: &str) -> String {
    example_chord_as(windows_words(), mac)
}

/// `example_chord` for a system that is Windows (`windows`) or is not, so that one test says both.
pub(crate) fn example_chord_as(windows: bool, mac: &str) -> String {
    match (windows, mac.strip_prefix("cmd-")) {
        (true, Some(rest)) => format!("ctrl-{rest}"),
        _ => mac.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    const SETTINGS_LINES: [(&str, &str); 19] = [
        ("Option as Meta", "Alt as Meta"),
        ("Option-click moves the cursor", "Alt-click moves the cursor"),
        ("tmux and vim over ssh copy to this Mac, only while you are in their pane", "tmux and vim over ssh copy to this computer, only while you are in their pane"),
        (
            "Opens the Quick Entry bar, or the menu. A right click always opens the menu, and Option shows or hides the window",
            "Opens the Quick Entry bar, or the menu. A right click always opens the menu",
        ),
        ("The number on the Dock icon, for the states ticked under Badge", "The number on the icon of the app, for the states ticked under Badge"),
        // The row of General that keeps the computer awake while an agent works does it on a PC too (`prevent_idle_sleep`), and says PC where it said Mac.
        ("Keep the Mac awake", "Keep this PC awake"),
        (
            "Stops the Mac’s idle sleep while any agent is working. Closing the lid still sleeps it.",
            "Stops the PC’s idle sleep while any agent is working. Closing the lid may still sleep it.",
        ),
        // Mended to the NEW fact (build300, item 1): the row of the menu bar icon is the tray icon on a PC, so it is titled and told for the tray (the line was "A click on it shows or
        // hides the window" while the row said that it was not here), and its search words name the notification area.
        ("Menu bar icon", "Tray icon"),
        ("⌥-click shows or hides the window", "Closing the window keeps Cursio running. Click the icon to bring it back, right-click for its menu"),
        ("tray status bar menu list", "tray notification area taskbar icon overflow close window keeps running background"),
        // The first screen says that no agent was found on the computer it is on: a PC is no Mac.
        ("No agent found on this Mac", "No agent found on this PC"),
        // The computer that the window is on has no name from its owner: a PC is no Mac, in a list and in a sentence (`this_computer`).
        ("This Mac", "This PC"),
        ("this Mac", "this PC"),
        // The block of the Computers page that names it.
        ("Name this Mac", "Name this PC"),
        ("Empty: it is called This Mac.", "Empty: it is called This PC."),
        ("Multiplies wheel and trackpad; Option on a wheel is five times faster", "Multiplies wheel and trackpad; Alt on a wheel is five times faster"),
        // The words of the computer in a sentence that has more in it (the Needs line of the catalogue), and the line of the Rail page for the agents that run outside Cursio.
        ("your Mac", "your PC"),
        (
            "Chats of Cursor, sessions in iTerm or over ssh: they tell Cursio about themselves through hooks",
            "Chats of Cursor, sessions in another terminal or over ssh: they tell Cursio about themselves through hooks",
        ),
        ("Other programs on this Mac cannot read what you type in Cursio", "Other programs on this PC cannot read what you type in Cursio"),
        // MENDED to the new fact (his A980b): `Option` (the choice of the sidebar swipe) and the two sentences that said the Dock (the row `Auto-hide the tab list`, fix434) left this table with the two rows; the test
        // below asks that every line here is said by a page, so a line that no page says would fail it. The row `Tab list` that replaced them says nothing of a Mac.
    ];

    /// The two sentences of the third level of what agents may do (`settings_ui::tools_page::LEVELS`), which the page keeps as constants and asks for here when it draws them: the page is
    /// read for the call, and not for the line in quotes, as the pages of `SETTINGS_LINES` are.
    const SCREEN_LEVEL_LINES: [(&str, &str); 2] = [
        (
            "Everything in Panes and browser, and any window on your Mac: agents can see it, click and type in it. They can also commit, push and open pull requests. macOS asks first.",
            "Everything in Panes and browser. They can also commit, push and open pull requests. Seeing and working other windows is not available on Windows.",
        ),
        ("For example: an agent that tests a desktop app by clicking through it.", "For example: an agent that opens a pull request when the tests pass."),
    ];

    #[test]
    fn the_third_level_of_what_agents_may_do_says_on_windows_what_it_still_gives_and_that_the_screen_is_not_there_and_is_a_mac_s_byte_for_byte_elsewhere() {
        for (mac, windows) in SCREEN_LEVEL_LINES {
            assert_eq!(system_words_as(false, mac), mac, "a Mac says it as it was written");
            assert_eq!(system_words_as(true, mac), windows, "Windows says what is there");
            assert_eq!(system_words(mac), mac, "the window of a test is a Mac's on every system");
            assert!(!["Mac", "macOS"].iter().any(|word| windows.contains(word)), "{windows}: a word of the Mac's is left");
        }
        assert!(SCREEN_LEVEL_LINES[0].1.contains("commit, push and open pull requests"), "the level still gives what is not the screen's");
        // The page draws the two sentences of a level through this call, and keeps the Mac's words in the constants that its own tests read.
        let page = include_str!("settings_ui/tools_page.rs");
        assert!(page.contains("system_words(level.what)") && page.contains("system_words(level.example)"), "the Tools page draws the sentences of a level as they are");
    }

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
            ("src/settings_ui/rail_page.rs", include_str!("settings_ui/rail_page.rs")),
            ("src/settings_ui/catalogue_page/find.rs", include_str!("settings_ui/catalogue_page/find.rs")),
            ("src/welcome/plan.rs", include_str!("welcome/plan.rs")),
            ("src/welcome_ui.rs", include_str!("welcome_ui.rs")),
            // The tests of this one say its lines in quotes to read them, and are no page: only what is before them is.
            ("src/this_computer.rs", include_str!("this_computer.rs").split("\n#[cfg(test)]").next().unwrap_or_default()),
        ];
        // A page writes a letter that is not ASCII as an escape (`\u{2019}`), as the rest of the settings do, so that is how its line is looked for.
        let in_source = |line: &str| line.chars().map(|ch| if ch.is_ascii() { ch.to_string() } else { format!("\\u{{{:x}}}", ch as u32) }).collect::<String>();
        for (mac, _) in SETTINGS_LINES {
            let source = in_source(mac);
            let said: usize = pages.iter().map(|(_, text)| text.matches(&format!("\"{source}\"")).count()).sum();
            // A page that says a line through the language layer asks for it as `system_words(tr_const!("..."))` (the Welcome's `src/welcome/plan.rs`): still one call.
            let asked: usize = pages
                .iter()
                .map(|(_, text)| text.matches(&format!("system_words(\"{source}\")")).count() + text.matches(&format!("system_words(tr_const!(\"{source}\"))")).count())
                .sum();
            assert_eq!(said, asked, "`{mac}` is said {said} times in the pages and {asked} of them go through `os_words::system_words`");
            assert!(asked >= 1, "`{mac}` is not said by any page");
        }
    }

    #[test]
    fn the_words_of_the_modifiers_the_alt_key_the_prompt_keys_and_the_example_are_a_pc_s_on_windows_and_a_mac_s_everywhere_else() {
        assert_eq!(held_with_as(false), "Command, Control or Option");
        assert_eq!(held_with_as(true), "Ctrl or Alt");
        assert_eq!((alt_key_as(false), alt_key_as(true)), ("Option", "Alt"));
        assert_eq!(prompt_keys_as(false), "Cmd-Up and Cmd-Down");
        assert_eq!(prompt_keys_as(true), "Ctrl+Up and Ctrl+Down");
        for (mac, pc) in [("cmd-shift-u", "ctrl-shift-u"), ("cmd-shift-p", "ctrl-shift-p"), ("cmd-j", "ctrl-j"), ("ctrl-u", "ctrl-u")] {
            assert_eq!(example_chord_as(false, mac), mac, "a Mac says it as it was written");
            assert_eq!(example_chord_as(true, mac), pc, "a PC's example is held with Ctrl, where the Mac's is held with Command");
        }
        let example = example_chord_as(true, "cmd-shift-u");
        for words in [held_with_as(true), alt_key_as(true), prompt_keys_as(true), example.as_str()] {
            assert!(!["Command", "Option", "Cmd", "cmd", "\u{2318}"].iter().any(|word| words.contains(word)), "{words}: a word of the Mac's is left");
        }
        // In a test of the window the words are the Mac's on every system, as the lines are.
        assert_eq!((held_with(), alt_key(), prompt_keys()), ("Command, Control or Option", "Option", "Cmd-Up and Cmd-Down"));
        assert_eq!(example_chord("cmd-shift-u"), "cmd-shift-u");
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

    /// The files whose failure notices name the computer that the program is on (b2742): a port that is in use, a Tailscale that is off, a plugin that is not built from an agent's pane, a key that
    /// runs a program, a path that is opened from outside, a task that is made, the Changes of a folder where git is not installed. A PC is told `this PC` in each of them, as it is in the pages
    /// (`this_computer`, which the window builds alone: a file that the headless shape builds says it through `system_words("this Mac")`, which `this_computer::in_a_sentence` asks).
    const NOTICES_THAT_NAME_THIS_COMPUTER: [(&str, &str); 7] = [
        ("src/forward.rs", include_str!("forward.rs")),
        ("src/tailscale.rs", include_str!("tailscale.rs")),
        ("src/plugin_cmd.rs", include_str!("plugin_cmd.rs")),
        ("src/workspace/key_run.rs", include_str!("workspace/key_run.rs")),
        ("src/workspace/open_from_outside.rs", include_str!("workspace/open_from_outside.rs")),
        ("src/workspace/isolation/doors.rs", include_str!("workspace/isolation/doors.rs")),
        ("src/workspace/card/ship_view.rs", include_str!("workspace/card/ship_view.rs")),
    ];

    /// A notice that says `this Mac` in these files is a Mac's on every system: a PC reads `Port 8080 is in use on this Mac`. The word is said through `system_words("this Mac")` (or
    /// `this_computer::in_a_sentence()`) and not typed; and each file says it that way at least once, so that what is read is the part of the file that has the notice.
    #[test]
    fn the_failure_notices_that_name_this_computer_say_it_through_the_one_word_and_keep_no_mac_of_their_own() {
        for (name, text) in NOTICES_THAT_NAME_THIS_COMPUTER {
            // What is after the tests of a file is not what a notice says.
            let code = text.split("\n#[cfg(test)]").next().unwrap_or(text);
            let mut through_the_word = 0;
            for (at, line) in code.lines().enumerate() {
                let line = line.trim_start();
                if line.starts_with("//") {
                    continue;
                }
                let said = line.split("//").next().unwrap_or(line);
                if said.contains("system_words(\"this Mac\")") || said.contains("in_a_sentence()") {
                    through_the_word += 1;
                }
                let said = said.replace("system_words(\"this Mac\")", "");
                assert!(
                    !said.contains("this Mac") && !said.contains("This Mac") && !said.contains("your Mac"),
                    "{name}:{}: a notice says the computer in a Mac's words, and a PC reads them too: say it through `os_words::system_words(\"this Mac\")` (`this_computer::in_a_sentence` in the window's files): {line}",
                    at + 1
                );
            }
            assert!(through_the_word >= 1, "{name}: no line says the computer through the one word: the part of the file that is read does not have the notice any more, or the notice is not said");
        }
    }
}

// The notices of the files that the list above does not have.
#[cfg(test)]
mod notice_files_tests;
