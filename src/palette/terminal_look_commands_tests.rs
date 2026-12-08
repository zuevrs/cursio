//! The commands of the palette for the look of the terminal that Rex Beta's palette sets by words (b5126, b5130, b5132, b5134, b5138, b5139, b5141): each is listed once, has no key of its own, is found by the
//! words for what it does and first for its own title, and has the chevron only where a list comes next (the typed questions have none, as `Change line height...` has none). Nothing here pins a word of
//! the window: the queries are the command's own title as it is written, and single words of what it does.
use super::*;

/// The commands of this file, and whether a list comes after them: the strength and the opacity of the line round the pane in front and the families of the fonts are lists, the others ask.
const COMMANDS: [(Command, bool); 8] = [
    (Command::ChangeActivePaneHighlightStrength, true),
    (Command::ChangeActivePaneHighlightOpacity, true),
    (Command::ChangeSelectionBackground, false),
    (Command::ChangeSelectionForeground, false),
    (Command::ChangeTerminalFont, true),
    (Command::ChangeFontSize, false),
    (Command::ChangeCharacterSpacing, false),
    // The time between the cursor's blinks in milliseconds (b5126): it took Settings to its row before and asks now, with no chevron.
    (Command::ChangeCursorBlinkInterval, false),
];

fn place(command: Command, query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(command))
}

#[test]
fn each_is_listed_once_has_no_key_and_has_the_chevron_only_where_a_list_comes_next() {
    for (command, list) in COMMANDS {
        assert_eq!(Command::ALL.iter().filter(|each| **each == command).count(), 1, "{command:?} is listed once");
        assert_eq!(command.key_id(), None, "{command:?} has no key of its own");
        assert_eq!(command.shortcut(), None, "{command:?}");
        assert_eq!(command.opens_a_list(), list, "{command:?}");
        assert!(command.title().ends_with('\u{2026}'), "{command:?} asks or lists, and its title says so: {}", command.title());
    }
    // The lists of a few values have a page of their words; the families of the fonts are found at the moment they are asked for and have none.
    for (command, has_page) in [
        (Command::ChangeActivePaneHighlightStrength, true),
        (Command::ChangeActivePaneHighlightOpacity, true),
        (Command::ChangeTerminalFont, false),
        (Command::ChangeSelectionBackground, false),
        (Command::ChangeFontSize, false),
    ] {
        assert_eq!(command.values_page().is_some(), has_page, "{command:?}");
    }
}

#[test]
fn each_is_found_by_the_words_for_what_it_does_and_first_for_its_own() {
    // The keywords are searched one word at a time, so a person who looks for a command by what it does types ONE of them; a phrase is found through the title.
    for (command, words) in [
        (Command::ChangeActivePaneHighlightStrength, ["border", "thickness", "outline"]),
        (Command::ChangeActivePaneHighlightOpacity, ["border", "transparency", "faint"]),
        (Command::ChangeSelectionBackground, ["fill", "hex", "highlight"]),
        (Command::ChangeSelectionForeground, ["ink", "hex", "highlight"]),
        (Command::ChangeTerminalFont, ["family", "typeface", "monospace"]),
        (Command::ChangeFontSize, ["points", "zoom", "typed"]),
        (Command::ChangeCharacterSpacing, ["tracking", "kerning", "letter"]),
        (Command::ChangeCursorBlinkInterval, ["milliseconds", "delay", "typed"]),
    ] {
        for query in words {
            assert!(place(command, query).is_some(), "{command:?} is found by {query:?}");
        }
        let own = command.title().trim_end_matches('.').to_lowercase();
        assert_eq!(place(command, &own), Some(0), "first for its own words: {own:?}");
    }
}

// Rex Beta's `Enable Terminal Font Smoothing` and `Disable Terminal Font Smoothing` (b5134) are the one list of the weight of the text: thicker text is the word Thicker there (his A1163d, "the same
// thing twice"), so the words of that smoothing find the list and no second command stands beside it.
#[test]
fn the_words_of_font_smoothing_find_the_list_of_the_weight_and_no_second_command_stands_beside_it() {
    for query in ["smoothing", "thicken", "smooth", "antialiasing"] {
        assert!(place(Command::ChangeFontWeight, query).is_some(), "the weight is found by {query:?}");
    }
    let weight = Command::ChangeFontWeight;
    assert!(weight.opens_a_list() && weight.values_page().is_some());
    let own: Vec<&Command> = Command::ALL.iter().filter(|command| command.title().to_lowercase().contains("smoothing")).collect();
    assert!(own.is_empty(), "no command of the palette is called smoothing: {own:?}");
}

#[test]
fn a_remove_line_names_its_computer_is_found_by_its_words_and_is_quiet_at_rest() {
    let entry = Entry::forget_computer("studio");
    assert_eq!(entry.title, "Remove studio");
    assert_eq!(entry.choice, Choice::ForgetComputer("studio".to_string()));
    assert_eq!(entry.choice.kind(), Some(Kind::Computer), "it stands with the computers when something is typed");
    assert!(entry.choice.quiet_at_rest(), "and not among them when nothing is");
    assert_eq!(entry.choice.key(), None, "a choice that is not remembered: the computer it names may be gone the next time");
    let keywords = entry.keywords.to_lowercase();
    for word in ["remove", "forget", "studio", "ssh", "computer"] {
        assert!(keywords.contains(word), "{word} finds it: {keywords}");
    }
    assert_eq!(probe_name(&entry.choice, &mut HashMap::new()), "palette-remove-computer-studio", "a script presses it by the computer's name");
    assert_eq!(icon_for(&entry.choice), assets::TRASH);
}

#[test]
fn a_computer_at_rest_has_its_go_to_line_and_no_remove_line_among_the_computers() {
    let entries = [Entry::machine("studio", "studio", Some("me@studio"), true), Entry::forget_computer("studio")];
    let rows = at_hand(&entries, &One { sources: Sources::default(), recent: Vec::new() });
    let titles: Vec<&str> = rows.iter().map(|row| row.entry.title.as_str()).collect();
    assert!(titles.contains(&"Switch to studio"), "{titles:?}");
    assert!(!titles.contains(&"Remove studio"), "{titles:?}");
}

#[test]
fn the_word_remove_and_a_name_find_the_line_of_that_computer_only() {
    let entries = [Entry::forget_computer("studio"), Entry::forget_computer("box"), Entry::disconnect("studio")];
    let hits = rank(&entries, "remove studio");
    let first = hits.first().map(|hit| entries[hit.entry].title.as_str());
    assert_eq!(first, Some("Remove studio"), "the line of the computer that was named comes first");
    assert!(!hits.iter().any(|hit| entries[hit.entry].title == "Remove box"), "the other computer's line does not answer to this one's name");
}
