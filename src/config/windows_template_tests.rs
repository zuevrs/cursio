//! The settings file on Windows (`windows_template.rs`, `build208_win_words_and_dead_rows`, w4): a Mac's file is the template itself, and the file of Windows says none of
//! the words of a Mac except the ones that a table here gives a reason for.

use super::windows_template::{RULES, for_windows, template_for};
use super::{Config, TEMPLATE};
use std::borrow::Cow;

/// The nine words that nothing on Windows says, as the task that made this file names them.
const WORDS: [&str; 9] = ["Mac", "Option", "Cmd", "menu bar", "macOS", "Dock", "System Settings", "Finder", "Spotlight"];

/// What stays in the file of Windows although a line of it carries one of the nine, and why: the line as it is, and the reason. The table only shrinks: a line that is in
/// it and no longer in the file is a failure too, so that nothing is left in it that has no use.
const STAYS: &[(&str, &str)] = &[];

fn is_token_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Which of the nine a line carries. A word is the word alone: `Mac` (and `Macs`, `Mac's`) is not `MacBook` and is not the middle of a name, `Dock` is not `Docker`; `menu bar` is
/// found in any case, as it is a phrase.
fn carried_by(line: &str) -> Vec<&'static str> {
    let tokens: Vec<&str> = line.split(|c: char| !is_token_char(c)).collect();
    WORDS
        .iter()
        .copied()
        .filter(|word| match *word {
            "Mac" => tokens.iter().any(|token| *token == "Mac" || *token == "Macs"),
            "menu bar" => line.to_lowercase().contains("menu bar"),
            "System Settings" => line.contains("System Settings"),
            word => tokens.contains(&word),
        })
        .collect()
}

fn windows() -> String {
    template_for(true).into_owned()
}

#[test]
fn the_counter_finds_the_words_by_what_they_are() {
    assert_eq!(carried_by("hold Option and Cmd on this Mac"), ["Mac", "Option", "Cmd"]);
    assert_eq!(carried_by("the Mac's menu bar, the Dock and macOS: System Settings, Finder, Spotlight, Option and Cmd"), WORDS);
    assert_eq!(carried_by("The Menu Bar"), ["menu bar"]);
    for line in ["a MacBook", "this_mac_name = \"Studio\"", "Docker and Dockerfile", "Options", "the macros", "Alt and Ctrl"] {
        assert!(carried_by(line).is_empty(), "{line}");
    }
    let mac = TEMPLATE.lines().filter(|line| !carried_by(line).is_empty()).count();
    assert!(mac > 0, "the Mac's template says the words, and the counter has to see them or the next test proves nothing");
}

#[test]
fn the_file_of_a_mac_is_the_template_itself() {
    assert!(matches!(template_for(false), Cow::Borrowed(text) if text == TEMPLATE));
    // Tests read the one template, whatever the system they run on: what Windows writes is asked for by `template_for(true)`.
    assert_eq!(super::template(), TEMPLATE);
    // The rules are the only difference: with none, what comes out is the template, byte for byte.
    assert_eq!(for_windows(TEMPLATE, "").unwrap(), (TEMPLATE.to_string(), Vec::<String>::new()));
    assert_eq!(for_windows(TEMPLATE, "# a note\n\n").unwrap().0, TEMPLATE);
}

#[test]
fn every_rule_finds_what_it_acts_on() {
    let (_, idle) = for_windows(TEMPLATE, RULES).expect("the rules are rules");
    assert!(idle.is_empty(), "rules that found nothing in the template (they are out of date, or mistyped): {idle:#?}");
}

#[test]
fn a_text_that_is_not_a_rule_is_refused_with_its_line() {
    for (text, line) in [("leave\n", 1), ("# note\nleave key a\nforget it\n", 3), ("as nothing\n", 1), ("as => x\n", 1)] {
        let error = for_windows("# a = 1\n", text).unwrap_err();
        assert!(error.contains(&format!("line {line} ")), "{text:?}: {error}");
    }
    let (said, idle) = for_windows("# a = 1\n# b = 2\n\n# [t]\n# c = 3\n", "leave key a\nleave table t\nas 2 => two\\n\\\\\nas 9 => nine\nleave key d\n").unwrap();
    assert_eq!(said, "# b = two\n\\\n");
    assert_eq!(idle, ["as 9", "leave key d"]);
}

#[test]
fn a_key_goes_with_the_words_above_it_and_a_table_with_its_keys() {
    let template = "# top\n# a = 1\n\n# words of b\n# more words\n# b = 2\n# c = 3\n\n# words of t\n# [t]\n# x = 1\n\n# [u]\n# y = 1\n# z = 2\n";
    let (text, idle) = for_windows(template, "leave key b\nleave table t\nleave key u.z\nleave key u.nothing\n").unwrap();
    assert_eq!(text, "# top\n# a = 1\n\n# c = 3\n\n# [u]\n# y = 1\n");
    assert_eq!(idle, ["leave key u.nothing"]);
    // `v.z` is the key of `[v]` only: another table's `z` is not touched (and a table that loses its keys keeps its line: `leave table` is for that), while a key with no table named is taken wherever it is.
    let (text, _) = for_windows("# [u]\n# z = 1\n\n# [v]\n# z = 2\n", "leave key v.z\n").unwrap();
    assert_eq!(text, "# [u]\n# z = 1\n\n# [v]\n");
    let (text, _) = for_windows("# [u]\n# z = 1\n\n# [v]\n# z = 2\n", "leave key z\n").unwrap();
    assert_eq!(text, "# [u]\n\n# [v]\n");
}

#[test]
fn the_file_of_windows_says_no_word_of_a_mac_except_where_a_reason_is_given() {
    let file = windows();
    let mut said: Vec<String> = Vec::new();
    for line in file.lines() {
        let words = carried_by(line);
        if !words.is_empty() && !STAYS.iter().any(|(stays, _)| *stays == line) {
            said.push(format!("    (r#\"{line}\"#, \"why it stays\"), // {}", words.join(", ")));
        }
    }
    assert!(said.is_empty(), "the file of Windows says a Mac's words: say them another way in `windows_template.txt`, or give a reason in STAYS:\n{}", said.join("\n"));
    for (stays, why) in STAYS {
        assert!(file.lines().any(|line| line == *stays), "STAYS has a line that the file no longer has, so it comes out of the table: {stays}");
        assert!(!why.trim().is_empty(), "no reason is given for {stays}");
    }
}

/// The word rule turns `macOS` into `Windows` wherever a sentence says it, and a sentence that names a version of macOS then names a version that Windows does not have (`macOS 14` read `Windows 14`: the
/// Browser's page said it on the Settings page). A version is said by a rule of its own, above the word's, and what the page needs on Windows is the runtime that draws it.
#[test]
fn the_file_of_windows_names_what_the_browser_page_needs_and_no_version_of_windows_that_does_not_exist() {
    let file = windows();
    let versions: Vec<&str> = file
        .split("Windows ")
        .skip(1)
        .map(|rest| rest.split(|c: char| !c.is_ascii_digit()).next().unwrap_or_default())
        .filter(|number| !number.is_empty() && !matches!(*number, "10" | "11"))
        .collect();
    assert!(versions.is_empty(), "a version of Windows that does not exist is in the file (a version of macOS that the word rule turned into one): {versions:?}");
    assert!(TEMPLATE.contains("it needs macOS 14 or later, and wherever it cannot be shown the Browser draws pictures)."), "the Mac's template is as it was");
    // The name of the runtime is not written in this file: only the files of the Windows page of the Browser name it (`win_image_tests::clean_pc`), so the sentence is held by the words that end it.
    assert!(file.contains(" runtime of Windows, and wherever it cannot be shown\n# the Browser draws pictures)."), "the page says what it is drawn by on Windows");
    assert!(file.contains("\n# browser_view = \"native\"\n"), "the key stays");
}

#[test]
fn the_file_of_windows_is_the_same_kind_of_file_and_is_read_the_same_way() {
    let file = windows();
    assert!(file.ends_with('\n') && !file.contains("\n\n\n") && !file.contains('\r'));
    assert!(file.lines().all(|line| line.is_empty() || line.starts_with('#')), "the template is documentation until something is changed");
    let mac: Vec<&str> = TEMPLATE.lines().collect();
    assert!(file.lines().count() < mac.len(), "what only a Mac has is left out");
    assert!(file.starts_with("# Cursio settings. Everything is optional;"));
    let (read, mac_read) = (Config::parse(&file).expect("the file of Windows is a config"), Config::parse(TEMPLATE).expect("and the Mac's"));
    assert_eq!(read, mac_read, "both are comments only, so both read as the defaults");
    // The keys that only a Mac has are not in it, and the others are: the first key and the last of the file are the Mac's.
    // `# focus_mute = ` joined the list with the switch of the tone in a Focus (b2336): a Focus is a Mac's, and the Settings page of Windows has no row for it (`settings_ui::mac_only`).
    // Mended to the NEW fact (b2604): the key that takes a picture of the window in front is a Mac's, so `[capture]` is left out of the file of Windows with the words above it.
    for gone in ["# glass = ", "# interface_style = ", "# secure_keyboard_entry = ", "# swap_ctrl_cmd = ", "# focus_mute = ", "# [menubar]", "# [region]", "# [capture]", "# [voice]"] {
        assert!(TEMPLATE.contains(gone) && !file.contains(gone), "{gone}");
    }
    // Mended to the NEW fact (b2597): the keys that work from any program are Windows keys since b1929 (`hotkey::win32`; they start off and the switch of the Shortcuts page sets them), so the
    // tables of Show Cursio and of Quick Entry are in the file of Windows (`# [hotkey]` and `# [quick_entry]` were in the list above, as a Mac's), said as a PC has them: off at the start, and
    // with what only a Mac has of them (the dropdown panel, the app that has the whole screen, the icon in the menu bar) left out.
    for kept in ["# [hotkey]\n# enabled = false\n# key = \"ctrl-alt-c\"\n", "# [quick_entry]\n# key = \"\"\n", "Keys that work from any app, on the Shortcuts page of Settings"] {
        assert!(file.contains(kept), "{kept}");
    }
    for gone in ["# style = \"window\"", "# hide_on_blur = ", "# over_fullscreen = ", "dropdown", "menubar_click", "opt-space", "Raycast", "ChatGPT"] {
        assert!(!file.contains(gone), "{gone}: what only a Mac has of the two tables is not in the file of Windows");
    }
    assert!(TEMPLATE.contains("# [hotkey]\n# enabled = true\n") && TEMPLATE.contains("# [quick_entry]\n# key = \"ctrl-alt-q\"\n"), "a Mac's template is as it was: the keys are on at its start");
    // Mended to the NEW fact (build209, n5 and n6): the number on the Dock icon is laid over the taskbar button on Windows, so `dock_badge`, what it counts and the badge cells of
    // the grid are in the file of Windows (they were left out of it, and `# dock_badge = ` was in the list above).
    for kept in ["# theme = \"auto\"", "# scrollback = 10000", "# option_as_meta = \"auto\"", "# [window]", "# bell = false", "# dock_badge = true", "# dock_badge_counts = ", "# needs_badge = true", "# done_badge = false"] {
        assert!(TEMPLATE.contains(kept) && file.contains(kept), "{kept}");
    }
    assert!(file.contains("badge is the number\n# on the icon of the app") && file.contains("# The number on the icon of the app: how many agents ask for you"), "the place of the number is said as Windows says it");
    assert!(file.contains("in place of This PC.") && file.contains("Empty is This PC."), "the name of this computer in the list of tabs is the one a PC shows (`this_computer`)");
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
    let file = windows();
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
