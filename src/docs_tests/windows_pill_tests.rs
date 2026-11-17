//! What the reference says of the three buttons of a Windows window. The row of `chrome_when_list_away` told only what the key does on a Mac; a person on Windows who put the key at
//! `hover` and found the buttons gone had no line that said where they went, how they come back, and which windows keep them.

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn the_row_of_chrome_when_list_away_says_what_a_window_of_windows_does_with_its_three_buttons() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `chrome_when_list_away` |")).expect("docs/REFERENCE.md has the row of chrome_when_list_away");
    for (words, what) in [
        ("On Windows", "the sentence that is about Windows"),
        ("minimize, maximize and close", "the three buttons by their names"),
        ("one pill", "that they come as one pill"),
        ("top right", "where the pill comes"),
        ("maximized", "that a maximized window keeps them drawn"),
    ] {
        assert!(row.contains(words), "the row of chrome_when_list_away does not say {what} ({words:?}): {row}");
    }
}
