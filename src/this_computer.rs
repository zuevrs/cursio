//! What the computer that the window is on is called, where its owner has given it no name: `This Mac` on a Mac, and a PC's own word on Windows. The lists of tabs, the
//! Computers page, the palette and the sentence that says where no agent was found all say it through here, so that they say one thing (`os_words` has the two forms and
//! a test that reads them).

/// As the name of the computer in a list: `This Mac` on a Mac and in a test of the window, `This PC` on Windows.
pub fn in_a_list() -> &'static str {
    tr!(crate::os_words::system_words(tr_const!("This Mac")))
}

/// Inside a sentence: `this Mac` on a Mac and in a test of the window, `this PC` on Windows.
pub fn in_a_sentence() -> &'static str {
    tr!(crate::os_words::system_words(tr_const!("this Mac")))
}

#[cfg(test)]
mod language_tests;

#[cfg(test)]
mod tests {
    /// A sentence of a page that has the computer in it says it through one word (`in_a_sentence`, or `os_words::system_words("this Mac")` where this module is not built), so
    /// that a PC reads `this PC` where a Mac reads `this Mac`. A `this Mac` typed into a line of these files would be a Mac's on every system.
    #[test]
    fn the_sentences_of_the_pages_that_name_this_computer_say_it_through_the_one_word_and_keep_no_mac_of_their_own() {
        let files = [
            ("src/settings_ui/computers.rs", include_str!("settings_ui/computers.rs")),
            ("src/settings_ui/customize.rs", include_str!("settings_ui/customize.rs")),
            ("src/settings_ui/plugins_page.rs", include_str!("settings_ui/plugins_page.rs")),
            ("src/remote.rs", include_str!("remote.rs")),
        ];
        for (name, text) in files {
            // What is after the tests of a file is not what a page says.
            let code = text.split("\n#[cfg(test)]").next().unwrap_or(text);
            for (at, line) in code.lines().enumerate() {
                let line = line.trim_start();
                if line.starts_with("//") {
                    continue;
                }
                let said = line.split("//").next().unwrap_or(line).replace("system_words(\"this Mac\")", "");
                assert!(
                    !said.contains("this Mac") && !said.contains("This Mac") && !said.contains("your Mac"),
                    "{name}:{}: a line says the computer in a Mac's words, and a PC reads them too: say it through `this_computer::in_a_sentence`: {line}",
                    at + 1
                );
            }
        }
    }

    #[test]
    fn the_two_ways_to_say_this_computer_are_the_macs_in_a_test_of_the_window_and_say_pc_on_windows() {
        assert_eq!((super::in_a_list(), super::in_a_sentence()), ("This Mac", "this Mac"), "the window of a test is a Mac's on every system");
        assert_eq!(crate::os_words::system_words_as(true, "This Mac"), "This PC");
        assert_eq!(crate::os_words::system_words_as(true, "this Mac"), "this PC");
        // The line of a computer that is reached is made of the same word, so a PC says `Same version as this PC`, and a Mac and a test say it as they did.
        assert_eq!(crate::remote::same_version_line(), "Same version as this Mac");
    }
}