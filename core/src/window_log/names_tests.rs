//! The window's log holds no path of a person's file (what `window_log` says of itself): no call that writes a line to it puts a path or an address into the words. A path
//! of the data folder has the name of whoever logs in in it, and the log is a file that a person is asked to look at and to send.

use crate::testkit::sources::rust_files;

/// The ways that a path or an address is put into a line: what a path is written out with, and the names that a variable of one has.
const SPELLINGS: &[&str] = &[".display()", "to_string_lossy", "{path", "{file", "{folder", "{dir", "{url", "{address", "{cwd"];

/// The text of a file without its inline module of tests, which ends the code that a person's run has: a `#[cfg(test)]` over a `mod NAME {`. (A `#[cfg(test)]` over any other item
/// is left in: the code after it is the program's.)
fn without_its_tests(text: &str) -> &str {
    const OVER: &str = "\n#[cfg(test)]\n";
    let mut from = 0;
    while let Some(found) = text[from..].find(OVER) {
        let at = from + found;
        let next = text[at + OVER.len()..].lines().next().unwrap_or("");
        if next.starts_with("mod ") && next.trim_end().ends_with('{') {
            return &text[..at];
        }
        from = at + 1;
    }
    text
}

/// Whether the file is one of tests, or of the scripted runs, which write what they please to the files that they are given.
fn is_for_tests(name: &str) -> bool {
    name.contains("_tests") || name.contains("/tests/") || name.contains("testkit") || name.contains("harness") || name.ends_with("_test.rs")
}

#[test]
fn no_call_that_writes_a_line_to_the_window_log_puts_a_path_or_an_address_in_it() {
    let mut told = Vec::new();
    for (name, text) in rust_files() {
        // The log's own file, with what it says of itself.
        if name == "core/src/window_log.rs" || name.contains("/window_log/") || is_for_tests(name) {
            continue;
        }
        let code = without_its_tests(text);
        for (at, _) in code.match_indices("window_log::note(") {
            let call = &code[at..code[at..].find(");").map_or(code.len(), |end| at + end)];
            if let Some(spelling) = SPELLINGS.iter().find(|spelling| call.contains(**spelling)) {
                let line = code[..at].matches('\n').count() + 1;
                told.push(format!("{name}:{line}: a line of the window's log has `{spelling}` in it"));
            }
        }
    }
    assert!(told.is_empty(), "{}", told.join("\n"));
}

/// A guard that cannot see is no guard: the scan finds the calls of the program, not the ones of its tests, and is not blind to a path in one.
#[test]
fn the_scan_of_the_calls_finds_a_path_in_one_and_leaves_the_tests_of_a_file_alone() {
    let text = "fn a() {\n    crate::window_log::note(&format!(\"gone: {}\", path.display()));\n}\n\n#[cfg(test)]\nfn only_here() {}\n\nfn b() {\n    crate::window_log::note(\"fine\");\n}\n\n#[cfg(test)]\nmod tests {\n    fn t() {\n        window_log::note(&path.to_string_lossy());\n    }\n}\n";
    let code = without_its_tests(text);
    assert!(code.contains("fn b()") && code.contains("path.display()"), "the program's own code stays: {code}");
    assert!(!code.contains("to_string_lossy"), "the module of tests is cut off: {code}");
    let calls: Vec<&str> = code.match_indices("window_log::note(").map(|(at, _)| &code[at..code[at..].find(");").map_or(code.len(), |end| at + end)]).collect();
    assert_eq!(calls.len(), 2);
    assert!(SPELLINGS.iter().any(|spelling| calls[0].contains(spelling)), "{}", calls[0]);
    assert!(!SPELLINGS.iter().any(|spelling| calls[1].contains(spelling)), "{}", calls[1]);
}
