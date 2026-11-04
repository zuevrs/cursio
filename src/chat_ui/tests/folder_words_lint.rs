//! The words of a Thread's folder are not handed on as text to a place that compares them with a path (`fix186` t5, b760).
//!
//! `ChatLog::cwd` is what the engine SAID for a person (`~/proj`), not a path. `govern` compared it with the whole paths of the files that an agent names (`category`, `drift`)
//! and so never saw a file inside the project of a Thread that lives under the home folder. The way is `govern::folder_of`, which gives the folder of the disk (or none). This lint
//! reads the program's sources, line by line (comments and the test module at the end of a file are not read), and finds a place that passes one of the names a Thread's words go
//! by on as text: `&log.cwd`, `log.cwd.clone()`, `log.cwd.as_str()`. The part of the program that reads the words for a path has NO such place (`govern.rs`); the others are in the table
//! below, each with how many it may have, and the number only goes down: a new place is a fault, a mended one lowers its row. The places that make a PATH of the words are `fix181` t1's
//! (`ChatLog::folder`), and its own lint refuses them; the rows that name it fall away when it is merged.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// The names a Thread's words (`ChatLog::cwd`) go by where they are read.
const WORDS: &[&str] = &["log.cwd", "chat.cwd", "c.cwd", "l.cwd", "log_cwd", "chat_cwd"];

/// What the only way in looks like: the words go to `folder_of`, which expands them into a folder of the disk. It is taken out of a line before the line is looked at.
const THE_WAY: &str = "folder_of(&log.cwd)";

/// The files that still hand the words on, how many lines of each, and why: `shown` (the words are put in front of a person or in a message, as words) or `path` (a path is made of them,
/// which `fix181` t1 mends with `ChatLog::folder`). The number only goes down.
const STILL: &[(&str, usize, &str)] = &[
    ("src/chat_states.rs", 2, "path: the folder of a Thread whose agent is down; shown: the room's line"),
    ("src/chat_ui/cards.rs", 1, "path: `derive_suggestions` expands the words by its own copy of the rule"),
    ("src/chat_ui/cursor.rs", 1, "shown: the words are given to a card"),
    ("src/chat_ui/newroom.rs", 1, "shown: the room of an empty Thread says its folder"),
    ("src/chat_ui/omp_sheets/windows.rs", 1, "shown: the sheet says the folder it was made for"),
    ("src/chat_ui/render.rs", 1, "shown: the words are given to the empty room"),
    ("src/chat_ui/side/slot.rs", 1, "path: the folder of the side's pane"),
    ("src/chat_ui/view_draft.rs", 1, "path: the folder a draft's files are found from"),
    ("src/chat_ui/view_edit.rs", 1, "path: the folder of an edit's undo"),
    ("src/chat_ui/view_hunks.rs", 2, "path: the folder of the hunks of a tool"),
    ("src/chat_ui/view_offers.rs", 2, "path: the folder the offers are found from"),
    ("src/workspace/agent_switch.rs", 2, "path: the folder a switched agent starts in"),
    ("src/workspace/card/preview.rs", 1, "path: the folder of a Thread's preview"),
    ("src/workspace/carry_summary.rs", 1, "path: the folder the carry reads from"),
    ("src/workspace/cursor_bridge.rs", 1, "path: the folder of a Cursor Thread"),
    ("src/workspace/handoff.rs", 3, "path: the folder a handoff starts in"),
    ("src/workspace/harness.rs", 1, "shown: the dump of a script says the folder"),
];

/// Whether `ch` is a letter of a name.
fn word(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

/// How many places of `line` hand one of the names on as text: `&name`, `name.clone()` or `name.as_str()`, where the name stands whole (not the end of a longer one, and
/// not the start of one). A name that is only asked a question (`log.cwd.is_empty()`) is not handed on.
fn hands_on(line: &str) -> usize {
    let line = line.replace(THE_WAY, "");
    WORDS
        .iter()
        .map(|name| {
            line.match_indices(name)
                .filter(|(at, _)| {
                    let before = line[..*at].chars().next_back();
                    let after = &line[at + name.len()..];
                    let whole = before.is_none_or(|ch| !word(ch)) && after.chars().next().is_none_or(|ch| !word(ch));
                    whole && (before == Some('&') || after.starts_with(".clone()") || after.starts_with(".as_str()"))
                })
                .count()
        })
        .sum()
}

/// The lines of a file that hand the words on, as `(number, line)`: a comment is left out and so is the test module at the end of the file (the first `#[cfg(test)]` that
/// is followed by a module with a body).
fn places_in(text: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("#[cfg(test)]") && lines.get(at + 1).is_some_and(|next| next.trim_start().starts_with("mod ") && next.trim_end().ends_with('{')) {
            break;
        }
        if trimmed.starts_with("//") {
            continue;
        }
        if hands_on(line) > 0 {
            found.push((at + 1, trimmed.to_string()));
        }
    }
    found
}

/// Every source file of the program that is not a test file, by path from the crate's folder.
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
                let relative = relative.to_string_lossy().replace('\\', "/");
                if !crate::words_test::is_test_file(&relative) {
                    into.insert(relative, text);
                }
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut sources = BTreeMap::new();
    walk(&root.join("src"), root, &mut sources);
    sources
}

#[test]
fn govern_gives_the_words_of_a_folder_to_folder_of_and_to_nothing_else() {
    let sources = read_sources();
    let text = sources.get("src/chat_ui/govern.rs").expect("the scan reads the file that compares a folder with the paths of an agent's files");
    assert!(sources.len() > 500, "the scan did not read the sources ({} read)", sources.len());
    let places = places_in(text);
    assert!(
        places.is_empty(),
        "`ChatLog::cwd` is what an engine says (`~/proj`), not a path: `govern` asks `folder_of(&log.cwd)`, which gives the folder of the disk or none (b760):\n{}",
        places.iter().map(|(number, line)| format!("src/chat_ui/govern.rs:{number}: {line}")).collect::<Vec<_>>().join("\n")
    );
    assert!(text.matches(THE_WAY).count() >= 2, "`allowance` and `strays_of` ask the way in");
}

#[test]
fn no_new_place_hands_the_words_of_a_folder_on_as_text() {
    let sources = read_sources();
    let mut faults = Vec::new();
    for (path, text) in &sources {
        let places = places_in(text);
        let allowed = STILL.iter().find(|(file, _, _)| file == path).map_or(0, |(_, most, _)| *most);
        if places.len() > allowed {
            let lines: Vec<String> = places.iter().map(|(number, line)| format!("  {path}:{number}: {line}")).collect();
            faults.push(format!("{path}: {} places, {allowed} allowed\n{}", places.len(), lines.join("\n")));
        }
    }
    assert!(
        faults.is_empty(),
        "a Thread's `cwd` is words for a person (`~/proj`): where they are compared with a path, or made into one, ask `govern::folder_of` (b760) or `ChatLog::folder()` (b713), never `&log.cwd` as it is:\n{}",
        faults.join("\n")
    );
    for (file, _, why) in STILL {
        assert!(sources.contains_key(*file), "{file} is in the table ({why}) and is not a file of the program: take the row out");
    }
}

#[test]
fn the_places_that_hand_the_words_on_are_found_and_the_questions_asked_of_them_are_not() {
    for hands in [
        "let key = category(&kind, &title, &a, &b, &log.cwd)?;",
        "let words = log.cwd.clone();",
        "let words = chat.cwd.as_str();",
        "let folder = expand(&c.cwd);",
        "Some(log.cwd.clone()).filter(|cwd| !cwd.is_empty())",
        "let shown = &log_cwd;",
        "(log.who.trim().to_string(), log.cwd.clone(), true)",
    ] {
        assert_eq!(hands_on(hands), 1, "{hands}");
    }
    for plain in [
        "if log.cwd.is_empty() { return None; }",
        "let n = log.cwd.len();",
        "let own = terminal.cwd.clone();",
        "let here = &terminal.cwd;",
        "let shown = &log.cwd_words;",
        "let there = &catalog.cwd;",
        "let path = folder_of(&log.cwd);",
        "let a = &blog.cwd;",
    ] {
        assert_eq!(hands_on(plain), 0, "{plain}");
    }
    // A comment and the test module at the end of a file are not read, and what is under a `#[cfg(test)]` that is no module is.
    let text = "// category(&log.cwd) was the way\nfn a(log: &ChatLog) { let x = log.cwd.clone(); }\n#[cfg(test)]\nmod tests {\n    fn t(log: &ChatLog) { let x = log.cwd.clone(); }\n}\n";
    let places = places_in(text);
    assert_eq!(places.len(), 1, "{places:?}");
    assert_eq!(places[0].0, 2);
    let declared = "#[cfg(test)]\nmod x_tests;\nfn a(log: &ChatLog) { let x = &log.cwd; }\n";
    assert_eq!(places_in(declared).len(), 1, "a registration of a test file is no test module with a body");
}
