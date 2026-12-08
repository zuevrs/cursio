//! The flags of a command against its words (checks 1 and 7 of the audit): what a usage line names is what the parser takes, read from the
//! code of the parser itself, and a command that reads its words by hand says an option it has not got instead of dropping it.

use crate::control::{check_options, unknown_option};
use crate::usage_of;
use std::collections::{BTreeMap, BTreeSet};
use crate::testkit::small::{strings as words};

/// The source of `control.rs` without its tests.
fn control_source() -> &'static str {
    let source = include_str!("../control.rs");
    &source[..source.find("#[cfg(test)]\nmod tests {").expect("control.rs has its tests at the end")]
}

/// A source without its tests: up to the first `#[cfg(test)]` that stands at the start of a line. The files of `control/` keep their tests last (a `mod tests;` or a few `mod ..._tests;`);
/// `control.rs` has test items among its code and is cut by `control_source`.
fn without_tests(source: &str) -> &str {
    &source[..source.find("\n#[cfg(test)]").map_or(source.len(), |at| at + 1)]
}

/// How the verb that a call of `Args::read` reads its flags for is told.
enum Verb {
    /// The function that holds the call names it: `tab_new` is `tab`, `agent_start` is `agent` (`control.rs`).
    OfFunction,
    /// The file is of one verb, and its functions are named for what they do and not for the verb (`control/arrange_verb.rs` reads the flags of `pane`, in a function called `read`).
    Always(&'static str),
    /// The file is of two or more: the verb by the name of the function that holds the call.
    ByFunction(&'static [(&'static str, &'static str)]),
}

/// A file of the control family that reads flags, with the verb or verbs it reads them for. A file that reads flags and is not here is found by
/// `every_file_of_the_control_family_that_reads_flags_is_in_the_scan`, so that a verb that moves out of `control.rs` is not lost to the test that reads its flags.
struct Parser {
    /// The path under `src/`.
    file: &'static str,
    text: &'static str,
    verb: Verb,
}

fn parsers() -> Vec<Parser> {
    vec![
        Parser { file: "control.rs", text: control_source(), verb: Verb::OfFunction },
        Parser { file: "control/arrange_verb.rs", text: without_tests(include_str!("../control/arrange_verb.rs")), verb: Verb::Always("pane") },
        Parser { file: "control/events_verb.rs", text: without_tests(include_str!("../control/events_verb.rs")), verb: Verb::Always("events") },
        Parser { file: "control/run_verb.rs", text: without_tests(include_str!("../control/run_verb.rs")), verb: Verb::Always("run") },
        Parser { file: "control/workflow_verb.rs", text: without_tests(include_str!("../control/workflow_verb.rs")), verb: Verb::Always("workflow") },
        Parser {
            file: "control/open.rs",
            text: without_tests(include_str!("../control/open.rs")),
            verb: Verb::ByFunction(&[("open", "open"), ("run_in_tab", "-e")]),
        },
    ]
}

/// The name of the function that holds the code at the end of `head`: the last line before it that begins a function at the margin.
fn function_before(head: &str) -> &str {
    head.lines()
        .rev()
        .find_map(|line| {
            let line = ["pub(super) ", "pub(crate) ", "pub "].iter().find_map(|prefix| line.strip_prefix(prefix)).unwrap_or(line);
            line.strip_prefix("fn ").and_then(|rest| rest.split(['(', '<']).next())
        })
        .expect("a call is inside a function")
}

/// The call that begins at `start`, up to its closing parenthesis: a parenthesis inside a string is no part of the count.
fn call_at(source: &str, start: usize) -> &str {
    let (mut depth, mut inside) = (0usize, false);
    for (at, letter) in source[start..].char_indices() {
        match letter {
            '"' => inside = !inside,
            '(' if !inside => depth += 1,
            ')' if !inside => {
                depth -= 1;
                if depth == 0 {
                    return &source[start..start + at + 1];
                }
            }
            _ => {}
        }
    }
    panic!("the call that begins {:?} does not end", &source[start..(start + 40).min(source.len())]);
}

/// The flags that each command of the control family takes, from the `Args::read(...)` that reads them (`parsers` says where, and how the verb of a call is told),
/// and every string in the call that begins with a dash is a flag.
fn parsed_flags() -> BTreeMap<String, BTreeSet<String>> {
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for parser in parsers() {
        let source = parser.text;
        let mut at = 0;
        while let Some(start) = source[at..].find("Args::read(").map(|found| found + at) {
            let call = call_at(source, start);
            let function = function_before(&source[..start]);
            let verb = match &parser.verb {
                Verb::OfFunction => function.split('_').next().unwrap(),
                Verb::Always(verb) => *verb,
                Verb::ByFunction(verbs) => verbs.iter().find(|(name, _)| *name == function).map(|(_, verb)| *verb).unwrap_or_else(|| {
                    panic!("{}: the function {function} reads flags, and `parsers` does not say for which verb", parser.file)
                }),
            };
            for piece in call.split('"').skip(1).step_by(2) {
                if piece.starts_with('-') {
                    found.entry(verb.to_string()).or_default().insert(piece.to_string());
                }
            }
            at = start + call.len();
        }
    }
    found
}

/// The files under `dir` that are not tests, as paths under `src/`.
fn sources_under(dir: &std::path::Path, base: &std::path::Path, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.expect("an entry of the folder").path();
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        if path.is_dir() {
            sources_under(&path, base, found);
        } else if name.ends_with(".rs") && name != "tests.rs" && !name.ends_with("_tests.rs") {
            found.push(path.strip_prefix(base).expect("under src").to_string_lossy().replace('\\', "/"));
        }
    }
}

/// The words of a usage text that are options: `--json`, `-n`.
fn options_named(usage: &str) -> BTreeSet<String> {
    usage
        .split(|letter: char| !(letter.is_ascii_alphanumeric() || letter == '-'))
        .filter(|word| word.starts_with('-') && word.len() > 1 && word.trim_start_matches('-').chars().next().is_some_and(|c| c.is_ascii_alphabetic()))
        .map(str::to_string)
        .collect()
}

#[test]
fn the_flags_that_the_parsers_of_the_control_family_take_are_all_in_the_usage_of_their_verb() {
    let parsed = parsed_flags();
    assert!(parsed.len() >= 12, "the scan found only {:?}: the code of the parsers moved", parsed.keys().collect::<Vec<_>>());
    let mut missing = Vec::new();
    for (verb, flags) in &parsed {
        // A verb that has a parser and no lines in `cursio --help` was `cursio machine update`, which only the Skill named.
        let Some(usage) = usage_of(verb) else {
            missing.push(format!("cursio {verb} has a parser and no lines in the usage text"));
            continue;
        };
        let named = options_named(&usage);
        for flag in flags {
            if !named.contains(flag) {
                missing.push(format!("cursio {verb} takes {flag}, and its usage does not name it"));
            }
        }
    }
    assert!(missing.is_empty(), "{missing:#?}");
}

#[test]
fn the_usage_of_a_verb_of_the_control_family_names_no_flag_that_its_parser_has_not() {
    let parsed = parsed_flags();
    let mut extra = Vec::new();
    for (verb, flags) in &parsed {
        let Some(usage) = usage_of(verb) else { continue };
        for named in options_named(&usage) {
            // `--machine` is read before the verb is, and `--help` before the parser; `-e` is a verb that is spelled like an option, and its own line names it.
            if !flags.contains(&named) && named != *verb && !["--machine", "--help"].contains(&named.as_str()) {
                extra.push(format!("the usage of cursio {verb} names {named}, and its parser does not take it"));
            }
        }
    }
    assert!(extra.is_empty(), "{extra:#?}");
}

/// The scan read `control.rs` alone, so the flags of `cursio pane`, which `control/arrange_verb.rs` reads, were in no check at all: a flag added there, or one that the usage forgot, went by.
#[test]
fn the_scan_sees_the_flags_of_the_verbs_that_have_a_file_of_their_own() {
    let parsed = parsed_flags();
    let seen: [(&str, &[&str]); 5] = [
        ("pane", &["--right", "--same-folder", "--run", "--share", "--on", "--off", "--alone", "--beside", "--edge", "--toward", "--steps", "--width", "--height"]),
        ("events", &["--json", "--pane", "--kind"]),
        ("run", &["--timeout", "--cwd", "--same-folder"]),
        ("workflow", &["--phase", "--id", "--pane"]),
        ("-e", &["--wait", "--close", "--name", "--timeout"]),
    ];
    for (verb, flags) in seen {
        for flag in flags {
            assert!(parsed.get(verb).is_some_and(|read| read.contains(*flag)), "the scan does not see {flag} of cursio {verb}: {:?}", parsed.get(verb));
        }
    }
}

/// The files of `control/` that read flags with `Args::read` and are not among `known`.
fn unscanned(known: &BTreeSet<&str>) -> Vec<String> {
    let src = crate::testkit::tree::root().join("src");
    let mut files = Vec::new();
    sources_under(&src.join("control"), &src, &mut files);
    assert!(files.len() >= 5, "the folder holds only {files:?}: it moved");
    files
        .into_iter()
        .filter(|file| {
            let text = std::fs::read_to_string(src.join(file)).expect("a source file");
            without_tests(&text).contains("Args::read(") && !known.contains(file.as_str())
        })
        .collect()
}

/// A verb that moves into a file of its own is not lost to the scan: a file of `control/` that reads flags with `Args::read` and is not in `parsers` is a fault of this test.
#[test]
fn every_file_of_the_control_family_that_reads_flags_is_in_the_scan() {
    let known: BTreeSet<&str> = parsers().iter().map(|parser| parser.file).collect();
    let unread = unscanned(&known);
    assert!(unread.is_empty(), "{unread:?} read flags with `Args::read`, and `parsers` of this file does not scan them");
}

#[test]
fn a_file_that_reads_flags_and_is_left_out_of_the_table_is_found() {
    let mut known: BTreeSet<&str> = parsers().iter().map(|parser| parser.file).collect();
    assert!(known.remove("control/arrange_verb.rs"), "the table names the file that holds the flags of `cursio pane`");
    assert_eq!(unscanned(&known), vec!["control/arrange_verb.rs".to_string()]);
}

#[test]
fn an_option_that_a_command_has_not_got_is_found_up_to_a_double_dash_and_not_after_it() {
    assert_eq!(unknown_option(&words(&["list", "--claude"]), &["--json"]), Some("--claude"));
    assert_eq!(unknown_option(&words(&["list", "--json"]), &["--json"]), None);
    assert_eq!(unknown_option(&words(&["install", "-x", "--json"]), &["--json"]), Some("-x"));
    // After `--` a word is the program's own; a lone dash is a name (standard input); a number's minus is no option's.
    assert_eq!(unknown_option(&words(&["--", "--claude"]), &[]), None);
    assert_eq!(unknown_option(&words(&["claude", "-"]), &[]), None);
    assert_eq!(unknown_option(&words(&[]), &[]), None);
}

#[test]
fn the_words_for_an_option_that_is_not_one_say_the_command_and_the_option() {
    let said = check_options("cursio mcp status", &words(&["--all"]), &[]).unwrap_err();
    assert_eq!(said, "cursio mcp status: --all is not an option of this command (`cursio mcp status --help` says which are)");
    assert_eq!(check_options("cursio mcp status", &words(&[]), &[]), Ok(()));
}

#[test]
fn adapters_say_an_option_they_have_not_got_and_do_nothing_for_it() {
    // `cursio adapters install` with no name installs every adapter, so `install --claude` is not to be read as that.
    for line in [&["install", "--claude"][..], &["list", "--jsno"], &["--all"], &["update", "-x"]] {
        assert!(crate::adapters::options_ok(&words(line)).is_err(), "{line:?}");
        assert_eq!(crate::adapters::command(&words(line)), 2, "{line:?}");
    }
    for line in [&["list", "--json"][..], &["install"], &["path", "claude"]] {
        assert_eq!(crate::adapters::options_ok(&words(line)), Ok(()), "{line:?}");
    }
}

#[test]
fn hooks_look_says_an_option_it_has_not_got_and_reads_nothing_for_it() {
    assert_eq!(crate::hooks::hooks_command(&words(&["look", "--claude"])), 2);
    assert_eq!(crate::hooks::look_options_ok(&words(&["claude", "--usage"])), Ok(()));
    assert!(crate::hooks::look_options_ok(&words(&["claude", "--use"])).is_err());
}

#[test]
fn mcp_status_takes_no_option() {
    assert_eq!(crate::mcp_setup::status_options_ok(&words(&[])), Ok(()));
    assert!(crate::mcp_setup::status_options_ok(&words(&["--json"])).is_err());
    assert_eq!(crate::mcp::command(&words(&["status", "--json"])), 2);
}

#[test]
fn the_options_that_cursio_mcp_parses_are_all_in_its_usage_text_and_only_the_two_old_aliases_are_not() {
    let source = include_str!("../mcp.rs");
    let from = source.find("pub fn parse(args").expect("mcp.rs has `Options::parse`");
    let parse = &source[from..from + source[from..].find("pub fn from_scope").expect("and `from_scope` after it")];
    let named = options_named(crate::mcp::USAGE);
    // `--read` and `--git` are the old words of `--read-only` and `--project`; the usage says the new ones.
    let aliases = ["--read", "--git"];
    let mut missing = Vec::new();
    for piece in parse.split('"').skip(1).step_by(2) {
        let is_option = piece.starts_with("--") && piece.len() > 2 && piece.chars().all(|ch| ch == '-' || ch.is_ascii_lowercase());
        if is_option && !aliases.contains(&piece) && !named.contains(piece) {
            missing.push(piece.to_string());
        }
    }
    assert!(missing.is_empty(), "`cursio mcp` takes {missing:?} and its usage does not name them");
}

// `gitops::answer` is the window build's (the headless server has no window to ask it), so the test that reads the usage through it is too.
#[cfg(feature = "gui")]
#[test]
fn the_flags_that_cursio_git_reads_are_all_in_its_usage_text() {
    // The parser reads each flag by asking for it (`line.flag("--yes")`, `line.value("-F")`, `line.values("-m")`), so the asks are the list.
    let source = include_str!("../gitops/cli.rs");
    let source = &source[..source.find("#[cfg(test)]").unwrap_or(source.len())];
    let (code, usage, _) = crate::gitops::answer(&["--help".to_string()]);
    assert_eq!(code, 0, "{usage}");
    let named = options_named(&usage);
    let mut read = BTreeSet::new();
    for ask in ["line.flag(\"", "line.value(\"", "line.values(\""] {
        for (at, _) in source.match_indices(ask) {
            let flag: String = source[at + ask.len()..].chars().take_while(|letter| *letter != '"').collect();
            read.insert(flag);
        }
    }
    assert!(read.len() >= 25, "the scan found only {read:?}: the parser of `cursio git` moved");
    let missing: Vec<&String> = read.iter().filter(|flag| !named.contains(*flag)).collect();
    assert!(missing.is_empty(), "`cursio git` reads {missing:?} and its usage does not name them");
}

