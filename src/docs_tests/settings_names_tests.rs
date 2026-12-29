//! The pages, the template of a new config file and the notes over the keys name a row of Settings by its title, in backticks: `Settings, Terminal has the row `Fade inactive panes``, `(Settings, Notifications, `Events`)` and
//! `the row `Trackpad gestures` of Settings, General`. A row that is renamed or joined with another leaves its older title in a page that no row has now, and the reader looks for what is not there:
//! the pages of Settings were made shorter after the reference was written, and a dozen of the longer titles stayed in it. Every title that is named in one of these three ways is a text that the
//! window says, and the table of Russian words (`i18n/ru.tsv`) has a row for each text that the code asks for (a test makes sure of it), so a title with no row there is one that went away. The
//! commands of the palette that turn a switch (`Enable recent paths`) are read by the name of the switch after the verb. A title in any other way of naming (a key, the title of another program,
//! any other command of the palette) is not read.

use super::{documents, root};
use std::collections::BTreeSet;

/// The texts that the window says: the first column of the table of Russian words.
fn said() -> BTreeSet<String> {
    let table = root().join("i18n/ru.tsv");
    let text = std::fs::read_to_string(&table).unwrap_or_else(|error| panic!("{}: {error}", table.display()));
    text.lines().filter_map(|line| line.split('\t').next()).map(str::to_string).collect()
}

/// The titles that a line of text names a row by: after `has the row` (or switch, stepper, choice), after `Settings, ` with the page and the fold that the row is kept behind (`Settings, Agents,
/// More, `), and between `the row` (or switch) and `of` or `in Settings`.
fn named(line: &str) -> Vec<&str> {
    let ticks: Vec<usize> = line.match_indices('`').map(|(at, _)| at).collect();
    let mut found = Vec::new();
    for pair in ticks.as_chunks::<2>().0 {
        let (before, title, after) = (&line[..pair[0]], &line[pair[0] + 1..pair[1]], &line[pair[1] + 1..]);
        let has = ["has the row ", "has the switch ", "has the stepper ", "has the choice "].iter().any(|words| before.ends_with(words));
        let after_page = before
            .rfind("Settings, ")
            .and_then(|from| before[from + "Settings, ".len()..].strip_suffix(", "))
            .is_some_and(|page| page.split([',', ' ']).filter(|word| !word.is_empty()).all(|word| word.starts_with(char::is_uppercase)));
        let between = (before.ends_with("he row ") || before.ends_with("he switch ")) && (after.starts_with(" of ") || after.starts_with(" in Settings"));
        if has || after_page || between {
            found.push(title);
        }
    }
    found
}

/// The commands of the palette that turn a switch, as a line names them in backticks: `Enable` or `Disable` and the name of the switch (`Enable recent paths`).
fn commands(line: &str) -> Vec<&str> {
    let verbs = ["Enable ", "Disable "];
    line.split('`').skip(1).step_by(2).filter(|text| verbs.iter().any(|verb| text.strip_prefix(verb).is_some_and(|name| name.starts_with(char::is_alphabetic)))).collect()
}

/// Whether the window says the name of the switch that follows the verb of a command, as it is or with the capital that a row's title has (`Enable done sound` is made of the row `Done sound`).
fn says(said: &BTreeSet<String>, command: &str) -> bool {
    let name = command.split_once(' ').map_or("", |(_, name)| name);
    let mut letters = name.chars();
    let capital: String = letters.next().into_iter().flat_map(char::to_uppercase).chain(letters).collect();
    said.contains(name) || said.contains(&capital)
}

#[test]
fn a_title_is_read_after_has_the_row_after_a_page_of_settings_and_between_the_row_and_of() {
    assert_eq!(named("| `x` | Settings, Projects has the row `Removal command` |"), ["Removal command"]);
    assert_eq!(named("(Settings, Notifications, `Events`) and Settings, Agents, More, `Idle tabs sleep` writes it"), ["Events", "Idle tabs sleep"]);
    assert_eq!(named("# The row `Trackpad gestures` of Settings, General, is this key."), ["Trackpad gestures"]);
    assert_eq!(named("the switch `Global keys` in Settings, Keyboard is on"), ["Global keys"]);
    // What is not read: a key, a title that follows a title (the second of two rows named after one page), and a row that is only said to be there in a sentence.
    assert!(named("`thread_sleep` is the key, and `Always` is a value of it").is_empty());
    assert_eq!(named("Settings, General, `Ask first`, `Ask before closing`"), ["Ask first"]);
    assert!(named("Settings, Terminal has `Opacity` in the row `Fade inactive panes`.").is_empty());
    assert_eq!(commands("the palette's `Enable recent paths` and `Disable recent paths`, but not `Disable ...` or `Enabled`"), ["Enable recent paths", "Disable recent paths"]);
}

#[test]
fn every_row_of_settings_and_every_switch_command_that_a_page_or_the_template_names_is_one_that_there_is() {
    let said = said();
    let mut texts: Vec<(String, String)> = documents().into_iter().map(|(path, text)| (path.display().to_string(), text)).collect();
    texts.push(("the template of a config file".to_string(), crate::config::TEMPLATE.to_string()));
    // The notes over the keys name rows in the same ways, and the notes are what a person reads when a key is not in the template.
    let notes = root().join("core/src/config.rs");
    texts.push(("the notes over the keys".to_string(), std::fs::read_to_string(&notes).unwrap_or_else(|error| panic!("{}: {error}", notes.display()))));
    let (mut read, mut missing) = (0, Vec::new());
    for (place, text) in &texts {
        for (number, line) in text.lines().enumerate() {
            for title in named(line) {
                read += 1;
                if !said.contains(title) {
                    missing.push(format!("{place}:{}: `{title}`", number + 1));
                }
            }
            for command in commands(line) {
                read += 1;
                if !says(&said, command) {
                    missing.push(format!("{place}:{}: `{command}`", number + 1));
                }
            }
        }
    }
    assert!(read > 20, "the pages name rows of Settings by their titles, and this read only {read} of them");
    assert!(missing.is_empty(), "a title that no row of Settings has now (it was renamed, or joined with another row): {missing:#?}");
}
