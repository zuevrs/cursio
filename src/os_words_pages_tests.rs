//! What the settings, the first screen and the notices of the window say about the computer, read from the source of the files that say it: the words that `os_words` keeps
//! for a Mac and for a PC are asked for by each of them, and none says them twice by hand. The tests of the words themselves are in `os_words`; these read files of the
//! window, so they are the root's own and name no more than the source files they read.

use crate::os_words::{system_words, system_words_as};
use crate::testkit::os_lines::SETTINGS_LINES;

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
