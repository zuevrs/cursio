//! The flags that the completions offer after a verb are the flags that its parser takes.
//!
//! A parser has no list of its flags to read: each command writes them where it reads its words, in a call `Args::read(words, &[flags], &[options that take
//! a value])`, and there are some ninety of those calls in twenty files, none of which says which verb it is for. So this holds the verbs whose whole parser is
//! the one call of a file of their own (`sessions`: `src/sessions/cli.rs`) to their row in `VERBS`, by reading the call; a verb that is added to `PARSERS`
//! is held to its parser from then on.

use super::*;
use std::collections::BTreeSet;

/// A verb, and the text of the file in which one `Args::read(` call is the whole of its parser.
fn parsers_text() -> [(&'static str, &'static str); 1] {
    [("sessions", crate::testkit::tree::read("core/src/sessions/cli.rs"))]
}

/// What the completions offer that no parser reads: `--machine NAME` is taken off by the command line before a command sees its words (`control::take_machine`),
/// and a command answers `--help` before it reads them.
const NOT_READ_BY_A_PARSER: &[&str] = &["--machine", "--help"];

/// The flags and the options that take a value, as the one `Args::read(` call of `source` has them.
fn read_by<'a>(verb: &str, source: &'a str) -> BTreeSet<&'a str> {
    let calls: Vec<&str> = source.split("Args::read(").skip(1).collect();
    assert_eq!(calls.len(), 1, "the parser of `{verb}` is not the one `Args::read(` call of its file any more: say in PARSERS where its flags are read");
    let call = calls[0].split(';').next().unwrap_or("");
    // What is between quotes in the call, and begins with a dash: the first of the words is the words of the command, which has no quote.
    call.split('"').skip(1).step_by(2).filter(|word| word.starts_with('-')).collect()
}

#[test]
fn the_flags_the_completions_offer_after_a_verb_are_the_ones_its_parser_takes() {
    for (name, source) in &parsers_text() {
        let verb = VERBS.iter().find(|verb| verb.name == *name).unwrap_or_else(|| panic!("no verb {name}"));
        let offered: BTreeSet<&str> = verb.flags.iter().copied().filter(|flag| !NOT_READ_BY_A_PARSER.contains(flag)).collect();
        let taken = read_by(name, source);
        assert!(taken.len() >= 3, "`cursio {name}`: the call of its parser gave {taken:?}");
        let lacking: Vec<&&str> = taken.difference(&offered).collect();
        let more: Vec<&&str> = offered.difference(&taken).collect();
        assert!(
            lacking.is_empty() && more.is_empty(),
            "`cursio {name}`: its parser takes {lacking:?}, which its completions do not offer, and its completions offer {more:?}, which its parser does not take"
        );
    }
}

#[test]
fn the_reading_of_a_parser_gives_its_flags_and_its_options_and_no_other_word() {
    let source = "fn list(args: &[String]) {\n    let args = Args::read(args, &[\"--json\", \"--all\"], &[\"--root\", \"-n\"])?;\n    other(\"--not-this\");\n}";
    assert_eq!(read_by("x", source), BTreeSet::from(["--json", "--all", "--root", "-n"]));
    let split = "let args = Args::read(\n    rest,\n    &[\"--wait\"],\n    &[\"--name\"],\n)?;\nlet x = \"--after\";";
    assert_eq!(read_by("x", split), BTreeSet::from(["--wait", "--name"]), "a call over several lines is read to its end");
}
