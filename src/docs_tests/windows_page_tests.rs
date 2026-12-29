//! What the page for people who write code for Windows says of the tables of `win_rules`: how many kinds of place they hold, and that each kind has its line in the list.
//! A table is added in `src/win_rules/tests.rs` and the page has to follow it, as the count of `win_rules` itself is held by its own tests.

/// The numbers up to twenty in words, as the page writes them.
const WORDS: [&str; 21] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
    "twenty",
];

/// How many kinds of place `win_rules` holds: the length of the array of its tables.
fn kinds_held() -> usize {
    let start = "const TABLES: [&Table; ";
    let at = crate::testkit::tree::read("src/win_rules/tests.rs").find(start).expect("src/win_rules/tests.rs has the array of its tables");
    let rest = &crate::testkit::tree::read("src/win_rules/tests.rs")[at + start.len()..];
    rest[..rest.find(']').expect("the length ends")].parse().expect("the length of the array is a number")
}

#[test]
fn the_page_for_windows_says_how_many_kinds_of_place_win_rules_holds_and_has_a_line_for_each() {
    let held = kinds_held();
    assert!(held < WORDS.len(), "{held} kinds: add the number in words to WORDS");
    let says = format!("{} kinds of place", WORDS[held]);
    let at = crate::testkit::tree::read("docs/WINDOWS.md").find(&says).unwrap_or_else(|| panic!("docs/WINDOWS.md does not say `{says}`, and src/win_rules/tests.rs holds {held}"));
    let listed = crate::testkit::tree::read("docs/WINDOWS.md")[at..].lines().skip(1).skip_while(|line| !line.starts_with("- ")).take_while(|line| line.starts_with("- ")).count();
    assert_eq!(listed, held, "docs/WINDOWS.md says `{says}` and lists {listed}");
}

const FLOW: &str = include_str!("../../.github/workflows/windows.yml");

#[test]
fn the_page_for_windows_says_that_what_github_does_for_windows_is_a_check_that_it_compiles() {
    // The job `windows_check` of the workflow compiles for Windows on a push to `main`, on every pull request of this repository and once a week, so a page that says that nothing on
    // GitHub checks Windows is wrong, and so is one that says it is done on every push: a branch with no pull request is not looked at. What waits for a machine is the other job.
    assert!(
        FLOW.contains("windows_check:") && FLOW.contains("  push:") && FLOW.contains("    branches: [main]") && FLOW.contains("  pull_request:") && FLOW.contains("check.sh headless"),
        ".github/workflows/windows.yml no longer compiles for Windows on a push to main and on every pull request: mend this test and the page together"
    );
    assert!(!crate::testkit::tree::read("docs/WINDOWS.md").contains("Nothing on GitHub checks Windows"), "docs/WINDOWS.md says that nothing on GitHub checks Windows, and a job of .github/workflows/windows.yml compiles for it");
    for line in crate::testkit::tree::read("docs/WINDOWS.md").lines().filter(|line| line.contains("every push")) {
        assert!(line.contains("`main`"), "docs/WINDOWS.md says `every push`, and the workflow runs on a push to `main` and on a pull request only: {line}");
    }
    let line = crate::testkit::tree::read("docs/WINDOWS.md").lines().find(|line| line.starts_with("- ") && line.contains("waits for a machine")).expect("the list of what does not work on Windows names the job that waits for a machine");
    assert!(line.contains("compile"), "the line about GitHub does not say that the check there is one of compiling: {line}");
}

#[test]
fn the_page_for_windows_does_not_say_that_settings_cannot_name_the_browsers_on_a_pc() {
    // `browser::standing` has the port to Windows on (`WINDOWS_BROWSER_PORTED`) and gives a Windows program the name that a person calls it (`chrome.exe` is Google Chrome, `msedge.exe`
    // Microsoft Edge), and the chips of Settings, Tools, Browser are laid out by those names. The page said, before, that Settings did not list the browsers by name there yet.
    assert!(
        crate::testkit::tree::read("core/src/browser/standing.rs").contains("pub const WINDOWS_BROWSER_PORTED: bool = true;") && crate::testkit::tree::read("core/src/browser/standing.rs").contains("(\"msedge\", \"Microsoft Edge\")") && crate::testkit::tree::read("core/src/browser/standing.rs").contains("(\"chrome\", \"Google Chrome\")"),
        "src/browser/standing.rs no longer names the browsers of a Windows: mend this test and the page together"
    );
    assert!(!crate::testkit::tree::read("docs/WINDOWS.md").contains("does not list the browsers by name"), "docs/WINDOWS.md says that Settings does not list the browsers by name on a PC, and the code names them");
}

#[test]
fn the_page_for_windows_does_not_quote_the_numbers_of_the_file_of_the_check() {
    // The line of `.github/windows-errors.txt` goes down in the rounds that mend, so a page that quotes it is wrong at the next one: it names the file and what its numbers are.
    for line in crate::testkit::tree::read("docs/WINDOWS.md").lines().filter(|line| line.contains(".github/windows-errors.txt")) {
        let quoted: Vec<&str> = line.split('`').skip(1).step_by(2).filter(|code| code.split(' ').count() == 3 && code.split(' ').all(|word| !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit()))).collect();
        assert!(quoted.is_empty(), "docs/WINDOWS.md quotes the numbers {quoted:?} of the file that only goes down: {line}");
    }
}
