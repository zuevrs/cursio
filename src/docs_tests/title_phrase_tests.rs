//! What the product is called where a stranger first meets it (b1878). The word "Cursio" alone is used by other services and looks like Cursor, so every line that says what the product is
//! calls it "a Mac terminal for coding agents": the package, the Homebrew formula, the install page, the README and the About box of the repository's page. A line that went back to
//! another phrase fails here. The window and the command line are not read: the command line also runs on other systems, where "Mac" would be false.

use super::root;

/// The phrase as the package says it, with the name.
const PHRASE: &str = "Cursio, a Mac terminal for coding agents";

/// The two parts of it that every one of those lines has, in lower case (a formula's line may not begin with the name or with an article, so it has no more).
const PARTS: [&str; 2] = ["mac terminal for", "coding agents"];

/// The old ways of saying it, which no line may use again.
const OLD: [&str; 3] = ["terminal workspace", "cockpit", "(the mac app)"];

/// The places that say what the product is, as `(file, how its line begins)`: the first line of the file that begins so is the one that is read.
const PLACES: [(&str, &str); 5] = [
    ("Cargo.toml", "description = "),
    ("README.md", "Cursio is a"),
    ("docs/INSTALL.md", "Cursio is a"),
    ("release/homebrew/cursio.rb", "desc "),
    ("launch/GITHUB_SETTINGS.md", "Cursio is a"),
];

fn text(relative: &str) -> String {
    std::fs::read_to_string(root().join(relative)).unwrap_or_else(|error| panic!("{relative}: {error}")).replace("\r\n", "\n")
}

/// The line of `file` that says what the product is.
fn line_of(file: &str, begins: &str) -> String {
    text(file).lines().map(str::trim).find(|line| line.starts_with(begins)).unwrap_or_else(|| panic!("{file} has no line that begins `{begins}`")).to_string()
}

#[test]
fn every_line_that_says_what_the_product_is_calls_it_a_mac_terminal_for_coding_agents() {
    for (file, begins) in PLACES {
        let line = line_of(file, begins).to_lowercase();
        for part in PARTS {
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
