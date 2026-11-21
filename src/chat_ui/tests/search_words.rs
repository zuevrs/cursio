//! What the row of a search says it was for: the pattern and then where (`Searched HashMap in src/`), whatever way the agent worded its title. Claude Code
//! words a grep as the command line it ran (`grep -n "HashMap" src/`: its flags and its quotes in) and a glob with its pattern in backticks, so the row
//! said `Searched -n "HashMap" src/` and ``Searched `src/**/*.rs` ``. The drawing is `rich::search`; the words are `chat_tools::words` and
//! `activity::object_of`, which the live line and the fold ask too, and they say it alike.

use crate::chat::{Tool, ToolState};
use crate::{activity, chat_tools as tools};

fn search(title: &str) -> Tool {
    Tool { id: "s".into(), title: title.into(), kind: "search".into(), state: ToolState::Done, details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None, purpose: None }
}

/// What the row says, as its verb and its object, for a call of the kind `search` with this title that has ended.
fn said(title: &str) -> (String, String) {
    tools::words(&search(title), ToolState::Done)
}

fn object(title: &str) -> String {
    said(title).1
}

#[test]
fn the_grep_of_claude_code_is_its_pattern_and_its_place_with_no_flag_and_no_quote() {
    let cases = [
        (r#"grep -n "HashMap" src/"#, "HashMap in src/"),
        (r#"grep -rn -i "fn main" src tests"#, "fn main in src, tests"),
        (r#"grep -n -A 3 -B 2 "todo" ."#, "todo in ."),
        (r#"grep -e "a b" -n src"#, "a b in src"),
        (r#"grep -n --glob "*.rs" "x" src"#, "x in src"),
        (r#"grep -n 'it'"'"'s' src"#, "it's in src"),
        (r#"grep "fn main" src"#, "fn main in src"),
        (r#"grep -n "HashMap""#, "HashMap"),
        (r#"grep -n "a\"b" src"#, "a\"b in src"),
        (r#"grep -n "fn \w+" src --include=*.rs"#, r"fn \w+ in src"),
        (r#"grep -n -- "-x" src"#, "-x in src"),
        (r#"Grep "HashMap" in src/"#, "HashMap in src/"),
    ];
    for (title, expected) in cases {
        assert_eq!(said(title), ("Searched".to_string(), expected.to_string()), "{title}");
    }
}

#[test]
fn a_glob_is_said_without_its_backticks() {
    assert_eq!(said("Find `src/**/*.rs`"), ("Searched".into(), "src/**/*.rs".into()));
    assert_eq!(object("Find `*.rs` in `src`"), "*.rs in src");
    assert_eq!(object("Find `fn main` in `src`"), "fn main in src");
    // A backtick inside a word is a character of it, and one that does not close stays.
    assert_eq!(object("Find a`b"), "a`b");
    assert_eq!(object("Find `src/**/*.rs"), "`src/**/*.rs");
}

#[test]
fn words_that_say_it_already_are_left_as_they_are() {
    // The words the dialect makes for an agent that sends no title (`Search HashMap in src/`) and what a person or an agent says plainly.
    assert_eq!(said("Search HashMap in src/"), ("Searched".into(), "HashMap in src/".into()));
    assert_eq!(said("Search TODO"), ("Searched".into(), "TODO".into()));
    assert_eq!(said("List src/"), ("Searched".into(), "src/".into()));
    assert_eq!(said("Grep TODO"), ("Searched".into(), "TODO".into()));
    // A search that is not a line of `grep` (a `find` with its test) is not taken apart: it is said as it was, but for the verb that the row has.
    assert_eq!(object("find . -name '*.rs'"), ". -name '*.rs'");
}

#[test]
fn what_does_not_read_as_a_pattern_and_its_places_is_said_whole_and_nothing_hangs() {
    for title in [r#"grep -n "HashMap src/"#, "grep -n -i", r#"grep -n "" src"#, r#"grep "'"#, "grep '", "grep \"a\\"] {
        let object = object(title);
        assert_eq!(object, tools::words(&search(title), ToolState::Done).1, "{title:?} is the same each time");
        assert!(!object.is_empty(), "{title:?} says something");
    }
    assert_eq!(object(r#"grep -n "HashMap src/"#), r#"-n "HashMap src/"#);
    // A title of a few thousand letters and one of a few thousand words are read once from the front, and a longer one is left as it came.
    let long = format!("grep -n \"{}\" src/", "a".repeat(5_000));
    assert_eq!(object(&long), long.trim_start_matches("grep ").to_string());
    let words = format!("grep -n \"x\" {}", "src ".repeat(1_000));
    let said = object(&words);
    assert!(said.starts_with("x in src, src"), "{}", &said[..said.len().min(40)]);
    let ticks = "`a ".repeat(1_500);
    assert!(!object(&format!("Find {ticks}")).is_empty());
}

#[test]
fn the_live_line_and_the_fold_say_it_as_the_row_does() {
    assert_eq!(activity::object_of("search", r#"grep -n "HashMap" src/"#), "HashMap in src/");
    assert_eq!(activity::object_of("search", "Find `src/**/*.rs`"), "src/**/*.rs");
    assert_eq!(activity::Act::of_tool(&search(r#"grep -n "HashMap" src/"#)).what, "HashMap in src/");
    // What is not a search is not touched: a read of a file with quotes round its name, a command with a flag.
    assert_eq!(activity::object_of("read", "Read `src/main.rs`"), "`src/main.rs`");
    assert_eq!(activity::object_of("execute", "Run -n"), "-n");
}
