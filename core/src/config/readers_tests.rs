//! Every key of the config is read by something. A key that is in the struct, in the reference and in the person's file, and that no part of the program asks for, is a switch that
//! does nothing: a person can set it and nothing happens, and the next reader of the file wonders what it was for (`diff_kit` was one: a prototype viewer was cut, and its key and
//! its words stayed). A key that is meant to be read and ignored, so that an older file is not wrong, is listed here with the reason, and the list only shrinks.
//!
//! "Read" is looked for by name in every file of `src` that is neither the config's own nor a test: `.name` (the field, or the method that reads it) or `"name"` (a key that is said as
//! a string, as the pickers and the readers of a table say it). That is a net with wide holes on purpose: it cannot tell a read from a write, so a key that is only written is not
//! found. It finds the key that nothing at all names, which is the one that was left behind.

use crate::testkit::{sources, test_files};
use std::collections::BTreeSet;

/// The fields of `Config` that nothing outside the config names, and why each stays.
const NOT_READ: &[(&str, &str)] = &[
    ("new_page", "the key of a switch that is gone: read and ignored, so that a file that has it is not wrong"),
    ("diff_kit", "the key of a prototype viewer that is gone: read and ignored, so that a file that has it is not wrong"),
    ("tab_facts_named", "not a key of the file: `parse` sets it from the text, and `tab_facts` reads it, both in the config"),
];

/// The names of the fields of `Config`, in the order of the struct.
fn fields() -> Vec<String> {
    let source = crate::testkit::tree::read("core/src/config.rs");
    let body = source.split("pub struct Config {\n").nth(1).expect("the struct Config is in config.rs");
    let body = body.split("\n}\n").next().expect("the struct ends");
    body.lines().filter_map(|line| line.strip_prefix("    pub ")).filter_map(|rest| rest.split_once(':')).map(|(name, _)| name.trim().to_string()).collect()
}

/// What a line says before its comment: up to the first `//` that is not inside a string (an even number of quotes before it), or the whole line.
fn code_of(line: &str) -> &str {
    let mut from = 0;
    while let Some(found) = line[from..].find("//") {
        let at = from + found;
        if line[..at].matches('"').count() % 2 == 0 {
            return &line[..at];
        }
        from = at + 2;
    }
    line
}

/// The names that a text asks for: after a dot (a field, a method) or between double quotes (a key said as a string). A comment is not read.
fn asked<'a>(text: &'a str, into: &mut BTreeSet<&'a str>) {
    for line in text.lines() {
        let code = code_of(line);
        let bytes = code.as_bytes();
        for (at, mark) in bytes.iter().enumerate() {
            if *mark != b'.' && *mark != b'"' {
                continue;
            }
            let start = at + 1;
            let length = bytes[start..].iter().take_while(|byte| byte.is_ascii_alphanumeric() || **byte == b'_').count();
            let end = start + length;
            if length > 0 && (*mark == b'.' || bytes.get(end) == Some(&b'"')) {
                into.insert(&code[start..end]);
            }
        }
    }
}

#[test]
fn every_key_of_the_config_is_read_by_something_or_is_listed_with_its_reason() {
    let fields = fields();
    assert!(fields.len() > 150, "the struct Config has {} fields here: the way the fields are found no longer fits the file", fields.len());
    let mut named = BTreeSet::new();
    for (path, text) in sources::rust_files() {
        let own = path == "core/src/config.rs" || path.starts_with("core/src/config/") || path.starts_with("src/testkit/");
        if !own && !test_files::is_test_file(path) {
            asked(text, &mut named);
        }
    }
    assert!(named.contains("check_updates"), "the walk over src found no reader of a key that is read all over");
    let listed: BTreeSet<&str> = NOT_READ.iter().map(|(name, _)| *name).collect();
    let nothing: Vec<&String> = fields.iter().filter(|name| !named.contains(name.as_str()) && !listed.contains(name.as_str())).collect();
    assert!(
        nothing.is_empty(),
        "a key that nothing outside the config reads: it does nothing. Read it, or make it a key that is read and ignored (list it in NOT_READ with its reason): {nothing:?}"
    );
    // The list only shrinks: a key that is read now leaves it, and a name that is no field is a mistake of the list.
    let read_now: Vec<&str> = listed.iter().copied().filter(|name| named.contains(name)).collect();
    assert!(read_now.is_empty(), "these are read now, so they leave NOT_READ: {read_now:?}");
    let not_fields: Vec<&str> = listed.iter().copied().filter(|name| !fields.iter().any(|field| field.as_str() == *name)).collect();
    assert!(not_fields.is_empty(), "these are no field of Config: {not_fields:?}");
}

#[test]
fn a_name_is_asked_for_after_a_dot_or_between_quotes_and_not_in_a_comment() {
    let mut named = BTreeSet::new();
    asked("let on = config.glass && self.theme_for(\"language\"); // not config.hidden", &mut named);
    asked("/// the key `diff_kit` is not asked for here\nlet url = \"https://x.test/a.b\"; let c = d.shown();", &mut named);
    for name in ["glass", "theme_for", "language", "shown"] {
        assert!(named.contains(name), "{name} is asked for: {named:?}");
    }
    for name in ["hidden", "diff_kit"] {
        assert!(!named.contains(name), "{name} is only in a comment: {named:?}");
    }
}
