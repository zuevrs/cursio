//! What the page for people who write code for Windows says of the tables of `win_rules`: how many kinds of place they hold, and that each kind has its line in the list.
//! A table is added in `src/win_rules/tests.rs` and the page has to follow it, as the count of `win_rules` itself is held by its own tests.

const PAGE: &str = include_str!("../../docs/WINDOWS.md");
const TABLES: &str = include_str!("../win_rules/tests.rs");

/// The numbers up to twenty in words, as the page writes them.
const WORDS: [&str; 21] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
    "twenty",
];

/// How many kinds of place `win_rules` holds: the length of the array of its tables.
fn kinds_held() -> usize {
    let start = "const TABLES: [&Table; ";
    let at = TABLES.find(start).expect("src/win_rules/tests.rs has the array of its tables");
    let rest = &TABLES[at + start.len()..];
    rest[..rest.find(']').expect("the length ends")].parse().expect("the length of the array is a number")
}

#[test]
fn the_page_for_windows_says_how_many_kinds_of_place_win_rules_holds_and_has_a_line_for_each() {
    let held = kinds_held();
    assert!(held < WORDS.len(), "{held} kinds: add the number in words to WORDS");
    let says = format!("{} kinds of place", WORDS[held]);
    let at = PAGE.find(&says).unwrap_or_else(|| panic!("docs/WINDOWS.md does not say `{says}`, and src/win_rules/tests.rs holds {held}"));
    let listed = PAGE[at..].lines().skip(1).skip_while(|line| !line.starts_with("- ")).take_while(|line| line.starts_with("- ")).count();
    assert_eq!(listed, held, "docs/WINDOWS.md says `{says}` and lists {listed}");
}

#[test]
fn the_page_for_windows_does_not_quote_the_numbers_of_the_file_of_the_check() {
    // The line of `.github/windows-errors.txt` goes down in the rounds that mend, so a page that quotes it is wrong at the next one: it names the file and what its numbers are.
    for line in PAGE.lines().filter(|line| line.contains(".github/windows-errors.txt")) {
        let quoted: Vec<&str> = line.split('`').skip(1).step_by(2).filter(|code| code.split(' ').count() == 3 && code.split(' ').all(|word| !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit()))).collect();
        assert!(quoted.is_empty(), "docs/WINDOWS.md quotes the numbers {quoted:?} of the file that only goes down: {line}");
    }
}
