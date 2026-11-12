//! `cursio --help` on Windows (`build208_win_words_and_dead_rows`, w5), and on a Mac, which it leaves as it was. The text is one, written as a Mac says it;
//! `help_as` takes the system as a value, so that a test reads the help of Windows on every system, and `help` in a test is a Mac's whatever system runs it.

use crate::doctor::windows::NOT_YET;
use crate::win_help::{self, PHRASES};
use crate::{HELP_HEAD, HELP_TAIL, config, control, help, help_as, usage_of, windows_not_yet, worktree};

/// The verb of each entry of a usage text, in order.
fn entries(text: &str) -> Vec<String> {
    text.lines().filter_map(|line| win_help::verb_named(line).map(str::to_string)).collect()
}

#[test]
fn the_help_of_a_mac_and_of_linux_is_what_it_was_byte_for_byte() {
    // The text as the program has always put it together, here written out once more.
    let was = format!("{HELP_HEAD}{}{}\n{}\n{HELP_TAIL}", worktree::USAGE, control::USAGE, control::NOTES);
    assert_eq!(help_as(false, "C:\\a\\place\\that\\is\\not\\used"), was);
    assert_eq!(help(), was, "the help in a test is a Mac's on every system");
    assert!(was.ends_with("Settings: \u{2318}, in the window, or\n~/.config/cursio/config.toml\n"), "{was}");
}

#[test]
fn on_windows_the_help_ends_with_the_key_of_the_settings_and_the_file_that_the_program_makes() {
    // The file is read from the function that makes its place, and not typed.
    let made = config::config_path_text();
    let text = help_as(true, &made);
    assert!(text.ends_with(&format!("again brings them back. Settings: Ctrl+, in the window, or\n{made}\n")), "{text}");
    assert!(!text.contains('\u{2318}'), "no Command mark is left in the help of Windows");
    assert!(!text.contains("~/.config"), "nor the Mac's place of the file");
    // Whatever place it is given is said whole, on a line of its own.
    let place = r"C:\Users\Ann Lee\AppData\Roaming\cursio\config.toml";
    assert!(help_as(true, place).ends_with(&format!("Settings: Ctrl+, in the window, or\n{place}\n")));
    // What the Mac says before its sentence is kept.
    assert!(text.contains("Programs started in Cursio keep running when the window is closed; opening it\nagain brings them back. "));
}

#[test]
fn on_windows_the_help_does_not_offer_the_verbs_that_the_program_refuses_there_and_keeps_every_other_entry() {
    let (mac, windows) = (help_as(false, ""), help_as(true, "x"));
    let refused: Vec<&str> = NOT_YET.iter().filter_map(|row| row.verb).collect();
    let (mac_entries, windows_entries) = (entries(&mac), entries(&windows));
    let left_out: Vec<&str> = mac_entries.iter().map(String::as_str).filter(|verb| refused.contains(verb)).collect();
    assert!(left_out.contains(&"screen"), "`screen` is a verb that the Mac's help offers and Windows refuses: {left_out:?}");
    for verb in &refused {
        assert!(!windows_entries.iter().any(|named| named == verb), "`cursio {verb}` is refused on Windows and its help offers it");
        // What `main` refuses is what is left out, one list.
        assert!(windows_not_yet(verb), "{verb}");
    }
    let kept: Vec<String> = mac_entries.iter().filter(|verb| !refused.contains(&verb.as_str())).cloned().collect();
    assert_eq!(windows_entries, kept, "every other entry stays, and in its place");
    // An entry goes whole: none of its lines is left under the next one.
    for verb in left_out {
        for line in usage_of(verb).expect("the Mac's help has the lines of the verb").lines() {
            assert!(!windows.contains(line), "a line of `cursio {verb}` is left in the help of Windows: {line}");
        }
    }
}

#[test]
fn the_browser_is_run_on_windows_so_main_does_not_refuse_it_and_its_entry_stays_in_the_help_there() {
    // `browser` was the fifth verb of `NOT_YET`; it runs now (`browser::win`), and the help of Windows offers it as it offers every verb that is run.
    assert!(!windows_not_yet("browser"));
    assert!(NOT_YET.iter().all(|row| row.verb != Some("browser") && !row.what.contains("browser")));
    assert!(entries(&help_as(false, "")).iter().any(|verb| verb == "browser"), "the Mac's help has the entry");
    assert!(entries(&help_as(true, "x")).iter().any(|verb| verb == "browser"), "and so has the help of Windows");
}

#[test]
fn on_windows_the_open_line_says_this_computer_and_every_phrase_of_the_table_is_said_once_by_a_mac_and_by_a_pc_not_at_all() {
    let (mac, windows) = (help_as(false, ""), help_as(true, "x"));
    assert!(mac.contains("of this Mac, and start Cursio when it is not running"), "{mac}");
    assert!(windows.contains("of this computer, and start Cursio when it is not running"), "{windows}");
    for (said_by_a_mac, said_on_windows) in PHRASES {
        assert_eq!(mac.matches(said_by_a_mac).count(), 1, "`{said_by_a_mac}` is said once by the Mac's help (else take it out of the table)");
        assert!(!windows.contains(said_by_a_mac), "`{said_by_a_mac}` is left in the help of Windows");
        assert!(windows.contains(said_on_windows), "`{said_on_windows}` is not said");
    }
}
