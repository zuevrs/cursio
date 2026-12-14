//! What the product is called where a stranger first meets it (b1878). The word "Cursio" alone is used by other services and looks like Cursor, so every line that says what the product is
//! names what it is and for whom: the package, the Homebrew formula and the install page call it "an agentic development environment for coding agents", and the README and the About box of the
//! repository's page say it in two sentences ("an agentic development environment for ... coding agents", then "an app for the Mac"), since the page offers a first build for Windows 11 as well and
//! "a Mac ..." in its first line said the opposite of its own Install part (b4370). Mended to the new fact (the owner's order of 2026-12-14): these lines called the product "a terminal", which left
//! out the Thread and the Worktree of every task, the review and undo of every turn and the way on to the pull request, so the pin is now the phrase that says all of it. A line that went back
//! to another phrase fails here. The window and the command line are not read: the command line also runs on other systems, where "Mac" would be false.

use super::root;

/// The phrase as the package says it, with the name.
const PHRASE: &str = "Cursio, an agentic development environment for coding agents";

/// The two parts of it that a line with the phrase in one piece has, in lower case (a formula's line may not begin with the name or with an article, so it has no more).
const PARTS: [&str; 2] = ["agentic development environment", "coding agents"];

/// What the README and the About box have instead of the phrase in one piece: the same three facts in two sentences. Mended to the new fact (b4370): they had `PARTS`, and the first sentence no
/// longer says "Mac", because the README itself says in its Install part that there is a build for Windows.
const TWO_SENTENCES: [&str; 3] = ["agentic development environment", "coding agents", "app for the mac"];

/// The old ways of saying it, which no line may use again.
const OLD: [&str; 5] = ["terminal workspace", "cockpit", "(the mac app)", "mac terminal", "a terminal for"];

/// The places that say what the product is, as `(file, how its line begins, the parts that the line has)`: the first line of the file that begins so is the one that is read.
const PLACES: [(&str, &str, &[&str]); 5] = [
    ("Cargo.toml", "description = ", &PARTS),
    ("README.md", "Cursio is a", &TWO_SENTENCES),
    ("docs/INSTALL.md", "Cursio is a", &PARTS),
    ("release/homebrew/cursio.rb", "desc ", &PARTS),
    ("launch/GITHUB_SETTINGS.md", "Cursio is a", &TWO_SENTENCES),
];

fn text(relative: &str) -> String {
    std::fs::read_to_string(root().join(relative)).unwrap_or_else(|error| panic!("{relative}: {error}")).replace("\r\n", "\n")
}

/// The line of `file` that says what the product is.
fn line_of(file: &str, begins: &str) -> String {
    text(file).lines().map(str::trim).find(|line| line.starts_with(begins)).unwrap_or_else(|| panic!("{file} has no line that begins `{begins}`")).to_string()
}

#[test]
fn every_line_that_says_what_the_product_is_names_the_environment_and_the_coding_agents() {
    for (file, begins, parts) in PLACES {
        let line = line_of(file, begins).to_lowercase();
        for part in parts {
            assert!(line.contains(part), "{file}: the line that says what the product is has no `{part}`: {line}");
        }
        for old in OLD {
            assert!(!line.contains(old), "{file}: the line that says what the product is went back to `{old}`: {line}");
        }
    }
}

#[test]
fn the_package_says_the_phrase_with_the_name() {
    let line = line_of("Cargo.toml", "description = ");
    assert_eq!(line, format!("description = \"{PHRASE}.\""), "the description of the package is the phrase of every title, with the name");
}
