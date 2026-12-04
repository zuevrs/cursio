//! A Thread's words for its folder are made into a path in ONE place (b713, `fix181` t1). `ChatLog::cwd` is what the engine SAID (`~/proj`), and `PathBuf::from` of it is a
//! relative path that no folder is: the side's pane, the revert of a turn's files, the hunks of a tool and the branch of the folder each took it so, and the server dropped
//! the folder without a word and started the pane in `/`. `ChatLog::folder` is the way (`chat/folder.rs`).
//!
//! The lint reads the program's sources and finds a line (a line that begins with `.` is the one above it, as a chain is written, and a call whose brackets are left open goes on
//! in the lines after it) that makes a path with `PathBuf::from` or `Path::new` of one of the names that a Thread's words go by (`log.cwd`, `chat.cwd`, `log_cwd` ...): the name
//! has to stand IN the call, as its argument, and a name that only stands beside it (`let log_cwd = Path::new(&spec.cwd)`) is not the words. It is a tripwire for the shape that was
//! found, not a proof: a word that is put in another name first goes by it, and a reader of this file knows the way. Comments, test files and `#[cfg(test)]` items are not read;
//! there is no table of exceptions.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// The names a Thread's words (`ChatLog::cwd`) go by where they are read: the field of the log as it is called in the places that read one, and the variables that took it.
const WORDS: &[&str] = &["log.cwd", "chat.cwd", "c.cwd", "l.cwd", "log_cwd", "chat_cwd"];

/// What makes a path of words.
const MAKERS: &[&str] = &["PathBuf::from", "Path::new"];

/// Whether `name` stands in `line` as a name of its own: not the end of a longer one (`terminal.cwd` is no `l.cwd`) and not the start of one (`log.cwd_of`).
fn names(line: &str, name: &str) -> bool {
    let word = |ch: char| ch.is_alphanumeric() || ch == '_';
    line.match_indices(name).any(|(at, _)| {
        line[..at].chars().next_back().is_none_or(|before| !word(before)) && line[at + name.len()..].chars().next().is_none_or(|after| !word(after))
    })
}

/// The lines of production code of a file, as `(number, line)`: a comment is left out, a line that begins with `.` is joined to the line above it, and an item that carries
/// `#[cfg(test)]` (a module, a function, a `use`) is skipped to its end.
fn logical_lines(text: &str) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = Vec::new();
    let (mut open, mut joined) = (0i32, 0usize);
    let mut lines = text.lines().enumerate().peekable();
    while let Some((at, line)) = lines.next() {
        let trimmed = line.trim();
        if trimmed.starts_with("//") {
            continue;
        }
        if trimmed.starts_with("#[cfg(test)]") || trimmed.starts_with("#[cfg(all(test") {
            // The item that the attribute is of: more attributes, then up to the `;` that ends it or the brace that closes its body.
            let mut depth = 0i32;
            let mut opened = false;
            for (_, item) in lines.by_ref() {
                let item = item.trim();
                if !opened && (item.starts_with("#[") || item.is_empty()) {
                    continue;
                }
                for ch in item.chars() {
                    match ch {
                        '{' => {
                            depth += 1;
                            opened = true;
                        }
                        '}' => depth -= 1,
                        _ => {}
                    }
                }
                if (opened && depth <= 0) || (!opened && item.ends_with(';')) {
                    break;
                }
            }
            continue;
        }
        if (trimmed.starts_with('.') || (open > 0 && joined < MOST_JOINED))
            && let Some(last) = out.last_mut()
        {
            if !trimmed.starts_with('.') {
                last.1.push(' ');
            }
            last.1.push_str(trimmed);
            joined += 1;
        } else {
            out.push((at + 1, trimmed.to_string()));
            joined = 0;
        }
        // The brackets that the line (as far as it is joined) leaves open: the call goes on in the lines after it.
        open = out.last().map_or(0, |(_, line)| line.matches('(').count() as i32 - line.matches(')').count() as i32);
    }
    out
}

/// How many lines a call may go on over, at most: a bracket inside a string that no other closes would join the rest of a file.
const MOST_JOINED: usize = 8;

/// The text between the brackets that open at the start of `rest` (the arguments of a call), or all of `rest` when they are not closed on this line; none when `rest` does
/// not begin with a bracket (the name is not called: `.map(PathBuf::from)`).
fn arguments(rest: &str) -> Option<&str> {
    if !rest.starts_with('(') {
        return None;
    }
    let mut depth = 0usize;
    for (at, ch) in rest.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&rest[1..at]);
                }
            }
            _ => {}
        }
    }
    Some(&rest[1..])
}

/// Whether the line makes a path of a Thread's words: one of the names stands in the arguments of a maker, or, where the maker is handed on as a function
/// (`.map(PathBuf::from)`), anywhere before it on the line, since the chain gives it its value.
fn makes_a_path_of_the_words(line: &str) -> bool {
    MAKERS.iter().any(|maker| {
        line.match_indices(maker).any(|(at, _)| match arguments(&line[at + maker.len()..]) {
            Some(given) => WORDS.iter().any(|name| names(given, name)),
            None => WORDS.iter().any(|name| names(&line[..at], name)),
        })
    })
}

/// The faults of one file: a line to read for each place that makes a path of a Thread's words.
fn faults_in(path: &str, text: &str) -> Vec<String> {
    if crate::testkit::test_files::is_test_file(path) {
        return Vec::new();
    }
    logical_lines(text)
        .into_iter()
        .filter(|(_, line)| makes_a_path_of_the_words(line))
        .map(|(number, line)| format!("{path}:{number}: {}", line.trim()))
        .collect()
}

/// Every source file of the program, by path from the crate's folder.
fn read_sources() -> BTreeMap<String, String> {
    fn walk(dir: &Path, root: &Path, into: &mut BTreeMap<String, String>) {
        let Ok(entries) = fs::read_dir(dir) else { return };
        let mut entries: Vec<_> = entries.filter_map(|entry| entry.ok().map(|entry| entry.path())).collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                walk(&path, root, into);
            } else if path.extension().is_some_and(|extension| extension == "rs")
                && let (Ok(text), Ok(relative)) = (fs::read_to_string(&path), path.strip_prefix(root))
            {
                into.insert(relative.to_string_lossy().replace('\\', "/"), text);
            }
        }
    }
    let root = crate::testkit::tree::root();
    let mut sources = BTreeMap::new();
    walk(&root.join("src"), root, &mut sources);
    sources
}

#[test]
fn a_threads_words_for_its_folder_are_made_into_a_path_by_the_log_and_by_nothing_else() {
    let sources = read_sources();
    // The scan must have read what it looks for: a folder that was not found would pass with nothing to say. The file that has the way in it is one of them.
    assert!(sources.contains_key("src/chat/folder.rs") && sources.len() > 500, "the scan did not read the sources ({} read)", sources.len());
    let faults: Vec<String> = sources.iter().flat_map(|(path, text)| faults_in(path, text)).collect();
    assert!(
        faults.is_empty(),
        "`ChatLog::cwd` is what an engine says (`~/proj`), not a path: ask `ChatLog::folder()` (b713), which gives the folder of the disk or none:\n{}",
        faults.join("\n")
    );
}

#[test]
fn a_line_that_makes_a_path_of_the_words_is_found_whatever_way_it_is_written() {
    for fault in [
        "let cwd = PathBuf::from(&log.cwd);",
        "let folder = terminal.cwd.clone().unwrap_or_else(|| std::path::PathBuf::from(&log.cwd));",
        "let dir = Path::new(&chat.cwd);",
        "let cwd = terminal.cwd.clone().or_else(|| (!log_cwd.is_empty()).then(|| PathBuf::from(&log_cwd)));",
        "term.chat().map(|chat| chat.cwd.as_str()).filter(|folder| !folder.is_empty()).map(PathBuf::from)",
        "let folder = PathBuf::from(log.cwd.clone());",
        "let dir = Path::new(log.cwd.as_str());",
    ] {
        assert_eq!(faults_in("src/chat_ui/view_x.rs", fault).len(), 1, "{fault}");
    }
    // A call written over lines, with its argument on a line of its own, is one line too.
    let called = "let folder = PathBuf::from(\n    &log.cwd,\n);\nlet other = 1;\n";
    let faults = faults_in("src/workspace/x.rs", called);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert!(faults[0].starts_with("src/workspace/x.rs:1: "), "{faults:?}");
    // A chain that is written over lines is one line.
    let chained = "let folder = term\n    .chat()\n    .map(|chat| chat.cwd.as_str())\n    .map(PathBuf::from);\n";
    let faults = faults_in("src/workspace/y.rs", chained);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert!(faults[0].starts_with("src/workspace/y.rs:1: "), "the line is where the chain begins: {faults:?}");
}

#[test]
fn what_is_no_making_of_a_path_from_the_words_is_not_found() {
    let clean = [
        // The way in.
        "let folder = log.folder();",
        // The words are read for a person, or compared as words.
        "let shown = log.cwd.clone();",
        "if log.cwd.is_empty() { return; }",
        // Another thing that has a `cwd`: the pane's, a session's, a start's, the options of the engine.
        "let dir = PathBuf::from(&spec.cwd);",
        "let here = Path::new(&terminal.cwd);",
        "let from = PathBuf::from(&past.cwd);",
        "let root = PathBuf::from(&options.cwd);",
        // A name that only ends like one of the names, or begins like one.
        "let dir = PathBuf::from(&terminal.cwd);",
        "let dir = PathBuf::from(&log.cwd_of_pane);",
        "let dir = PathBuf::from(&catalog.cwd);",
        // The words stand beside the call and not in it: the name on the left of an `=` is what a person called the variable (`asked.rs`).
        "let log_cwd = Path::new(&said.cwd);",
        "let chat_cwd = PathBuf::from(&past.cwd);",
    ];
    for line in clean {
        assert!(faults_in("src/workspace/z.rs", line).is_empty(), "{line}");
    }
    // A comment, a test file and an item that is for tests only are not read.
    assert!(faults_in("src/workspace/z.rs", "// PathBuf::from(&log.cwd) is what it was\n").is_empty());
    assert!(faults_in("src/chat_ui/window_tests/side.rs", "let x = PathBuf::from(&log.cwd);\n").is_empty());
    assert!(faults_in("src/workspace/z_tests.rs", "let x = PathBuf::from(&log.cwd);\n").is_empty());
    let test_item = "fn a() {}\n#[cfg(test)]\nmod tests {\n    fn t(log: &ChatLog) {\n        let x = PathBuf::from(&log.cwd);\n    }\n}\nfn b() {\n    let y = PathBuf::from(&log.cwd);\n}\n";
    let faults = faults_in("src/workspace/z.rs", test_item);
    assert_eq!(faults.len(), 1, "only the code after the test module is read: {faults:?}");
    assert!(faults[0].starts_with("src/workspace/z.rs:9: "), "{faults:?}");
    let test_fn = "#[cfg(test)]\npub fn helper(log: &ChatLog) -> PathBuf {\n    PathBuf::from(&log.cwd)\n}\nfn b() {}\n";
    assert!(faults_in("src/workspace/z.rs", test_fn).is_empty(), "a function that is for tests only is skipped to its end");
    let test_use = "#[cfg(test)]\nuse std::path::PathBuf;\nfn b(log: &ChatLog) {\n    let y = PathBuf::from(&log.cwd);\n}\n";
    assert_eq!(faults_in("src/workspace/z.rs", test_use).len(), 1, "a `use` that is for tests only ends at its `;` and what follows is read");
}
