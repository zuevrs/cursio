//! The line `Disconnect NAME` of the palette (`computers_disconnected`, b4147): it names its computer, is found by typing the word and the name, is never listed at rest (the list of computers at rest is the
//! ones to go to), is no way to be gone back to, and has a picture that says what a press does to the link.

use super::*;

#[test]
fn a_disconnect_line_names_its_computer_is_found_by_its_words_and_is_quiet_at_rest() {
    let entry = Entry::disconnect("studio");
    assert_eq!(entry.title, "Disconnect studio");
    assert_eq!(entry.choice, Choice::Disconnect("studio".to_string()));
    assert_eq!(entry.choice.kind(), Some(Kind::Computer), "it stands with the computers when something is typed");
    assert!(entry.choice.quiet_at_rest(), "and not among them when nothing is");
    assert_eq!(entry.choice.key(), None, "a choice that is not remembered: it means what the link is now");
    let keywords = entry.keywords.to_lowercase();
    for word in ["disconnect", "studio", "ssh", "computer"] {
        assert!(keywords.contains(word), "{word} finds it: {keywords}");
    }
    assert_eq!(probe_name(&entry.choice, &mut HashMap::new()), "palette-disconnect-studio", "a script presses it by the computer's name");
    assert_eq!(icon_for(&entry.choice), assets::PLUG);
}

#[test]
fn a_computer_at_rest_has_its_go_to_line_and_no_disconnect_line_among_the_computers() {
    let entries = [Entry::machine("studio", "studio", Some("me@studio"), true), Entry::disconnect("studio")];
    let rows = at_hand(&entries, &One { sources: Sources::default(), recent: Vec::new() });
    let titles: Vec<&str> = rows.iter().map(|row| row.entry.title.as_str()).collect();
    assert!(titles.contains(&"Switch to studio"), "{titles:?}");
    assert!(!titles.contains(&"Disconnect studio"), "{titles:?}");
}
