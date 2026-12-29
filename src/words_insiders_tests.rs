//! The words that only the code knows (fix125, `w4`). The footer of dsh said `door` and `HTTP`: the code's own names for the address that
//! its tools are given at, which a person has never met. `words_test.rs` keeps the window's vocabulary (a Thread is not a chat); this keeps
//! a second thing, the words of the machinery that a person reads by mistake in a sentence of the window: in the Thread's notes, in the
//! footer's cards, in a line of a Settings page or in what a command prints.
//!
//! WHAT IT READS. Every string literal of `src/` that is not test code (a file that `#[cfg(test)]` takes in as a module, a `#[cfg(test)]`
//! item, a comment and an attribute are none of them read) and that `words_test::not_read_by_place` does not say is a log line, a key or
//! a path (`contains("...")`, `println!`, `assert!`, a pattern) or a command. The look of the text is NOT asked of `words_test::not_read`:
//! it takes a sentence of three words in lower case with no punctuation for a list of search words, and a Thread's note may be just that
//! (`the door is shut`). A text with no blank in it is a name and is not read: a probe name (`probe::named(.., || "chat-footer-door".into())`),
//! a config key, a CLI word, an environment variable (`CURSIO_DOOR_HOLD_MS`), a list of schemes (`=http,https`), the Debug text of a type
//! (`Door(..)`). A name does not change with the window's words. One word of letters with a capital or in upper case (`Door`, `HTTP`) is a
//! label and is read. What stands between braces or backticks is not read (`read_as_prose`: it is the thing itself, a command or a file),
//! and nor are the names of the two products that carry one of the words in their own name (`PRODUCT_NAMES`): a person looks the Agent
//! Client Protocol up by it.
//!
//! WHAT IT LOOKS FOR. `INSIDERS`: the words, each as a whole word in any case (`https` is another word, a URL is not prose, and a plural is
//! the same word), with what a person reads in its place. `door` is the first and the strict one: it has no row in `ALLOWED`, ever.
//!
//! WHAT IS ALLOWED. `ALLOWED` is a table of `(file, word, how many strings, why)`, as `accent_rules.rs` keeps its budget: the word is the
//! thing itself (the name of a scheme that a person types, the status of a provider's reply), or the string is not for a person (a
//! phrase that an error is matched against, a keyword of a language, a text that an agent or a client reads, a developer's note). The count
//! is exact and only goes down: a new string with one of the words fails and says which; a string that was mended fails until its row is
//! lowered or taken out. A row that is added is the owner's to say yes to, so it has a reason that a person can check.

use crate::words_test::{is_command, is_test_file, literals, not_read_by_place, read_as_prose, root, without_test_items};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// A word that only the code knows, and what a person reads in its place.
struct Insider {
    /// The word, in lower case. It is found as a whole word in any case, with an `s` after it too (`doors`, `tool servers`), but `http` is
    /// not `https`: that is the scheme, another word.
    word: &'static str,
    /// What to write instead, in the line of the failure.
    instead: &'static str,
}

/// The words, in the order of how sure the owner is that a person does not know them.
const INSIDERS: &[Insider] = &[
    Insider { word: "door", instead: "address (of the tools), or the way in" },
    Insider { word: "http", instead: "address, or the web page" },
    Insider { word: "tool server", instead: "tools (MCP servers only where the person set them up)" },
    Insider { word: "initialize", instead: "the start, or the first message" },
    Insider { word: "protocol", instead: "the way the agent talks (the Agent Client Protocol by its name where the person must look it up)" },
    Insider { word: "handshake", instead: "the start" },
    Insider { word: "payload", instead: "what was sent" },
    Insider { word: "socket", instead: "address, or connection" },
    Insider { word: "wire", instead: "the way the agent talks, or what was sent" },
    Insider { word: "stand-in", instead: "Sample agent (the glossary's word)" },
    Insider { word: "pty", instead: "Terminal" },
];

/// The products that carry one of the words in their own name. A person looks them up by the name, so the name stays in a sentence.
const PRODUCT_NAMES: &[&str] = &["Agent Client Protocol", "Model Context Protocol"];

/// The strings that may still hold one of the words: the file, the word, how many strings, and why. The count is exact and only goes
/// down. The rows are in the order of the files.
const ALLOWED: &[(&str, &str, usize, &str)] = &[
    ("core/src/acp/engine/retry.rs", "payload", 1, "a phrase that a provider's error is matched against (`payload too large`): it is never shown"),
    ("core/src/acp/engine/retry.rs", "socket", 1, "a phrase that a program's error is matched against (`socket hang up`): it is never shown"),
    ("core/src/acp/omp_rpc.rs", "http", 1, "the status of a provider's reply in omp's error line (`HTTP 429`): the web's own name for it, which a person looks up"),
    ("core/src/browser/mod.rs", "http", 1, "the schemes that the address field of the browser takes (`http, https, file and data`): what a person types"),
    ("core/src/browser/stream.rs", "http", 2, "the schemes that the panel opens, and the command `python3 -m http.server` that its note names: what a person types"),
    ("core/src/codex_bridge.rs", "socket", 6, "Codex's own word for the file of its shared server (`app-server-control.sock`), seen behind Details of a failed resume; one is a thread's name"),
    ("core/src/complete.rs", "initialize", 1, "git's own description of its `submodule` command, in the list that the shell completes from"),
    ("core/src/config.rs", "socket", 1, "the error of a CURSIO_HOME that is too deep, read by the person who set it: `socket path` is the system's own word for it"),
    ("src/highlight/code.rs", "protocol", 2, "the keywords of the Swift language, for colouring code in a Thread's code block: they are code and not words of the window"),
    ("core/src/mcp.rs", "http", 1, "a tool's note for the agent (`An address: http, https, file, or about`): the schemes, read by the agent"),
    ("core/src/mcp_http/wire.rs", "http", 1, "what the address answers a client that did not ask in HTTP/1: the client reads it, a person does not"),
    ("src/pc_setup/texts.rs", "protocol", 1, "the parameter `-Protocol` of the command that makes the firewall rule for ssh, in a PowerShell command that a person copies and pastes: PowerShell's own word, not a sentence of the window"),
    ("core/src/plugin_host.rs", "protocol", 2, "the number of a plugin's protocol, for the person who writes the plugin (`protocol` is the key of its first line)"),
    ("core/src/plugin_install.rs", "protocol", 1, "the same sentence, when a plugin is installed"),
    ("core/src/switch_timeline.rs", "initialize", 1, "the name of a stage in the timing table of `cursio doctor` (`adapter answered initialize`): a person who measures a slow start reads it"),
    // Two rows that the owner has not said yes to yet: the refusals of an address that the Browser says in one plain sentence name the schemes that a person types, as the rows of `browser.rs` and `browser/stream.rs` do.
    ("src/workspace/browser_view.rs", "http", 3, "the refusals of an address in the Browser: the schemes it opens (`http and https`, twice) and the command `python3 -m http.server` that serves a folder, which a person types"),
    ("src/workspace/browser_view/native_pane.rs", "http", 1, "the hint for a page that is not on a secure connection (`Try the address with https instead of http`): the two schemes, which a person types in the address field"),
];

/// A string of the code that holds an insider word.
#[derive(Debug, PartialEq, Eq, Clone)]
struct Hit {
    line: usize,
    word: &'static str,
}

/// Whether the word stands in the text (already in lower case) as a whole word, with an `s` after it too. A `http` that begins a URL
/// (`http://`) is the address itself and not a word of the window.
fn holds(lower: &str, insider: &Insider) -> bool {
    let word = insider.word;
    let plural = word != "http";
    let mut from = 0;
    while let Some(found) = lower[from..].find(word) {
        let start = from + found;
        let mut end = start + word.len();
        let before_ok = lower[..start].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        if plural && lower[end..].starts_with('s') {
            end += 1;
        }
        let after_ok = lower[end..].chars().next().is_none_or(|c| !c.is_alphanumeric());
        let is_url = word == "http" && lower[end..].starts_with("://");
        if before_ok && after_ok && !is_url {
            return true;
        }
        from = start + word.len();
    }
    false
}

/// Whether a text is a name and not a sentence: nothing in it, or no blank in it. One word of letters is a name when it is in lower
/// case (a key, a CLI word) and a label when it has a capital (`Door`, `HTTP`); a full stop or a colon after it does not change that.
fn is_a_name(text: &str) -> bool {
    let text = text.trim();
    if text.is_empty() {
        return true;
    }
    if text.contains(char::is_whitespace) {
        return false;
    }
    let bare = text.trim_end_matches(['.', ':', '!', '?']);
    if bare.chars().all(|c| c.is_alphabetic() || c == '\'') {
        return bare.chars().all(char::is_lowercase);
    }
    true
}

/// The strings of a source (a file of the program that is not a test) that hold an insider word, each once for each word.
fn hits_in(source: &str) -> Vec<Hit> {
    let mut hits = Vec::new();
    for literal in literals(&without_test_items(source)) {
        if not_read_by_place(&literal) || is_command(&literal.text) {
            continue;
        }
        let prose = read_as_prose(&literal.text);
        if is_a_name(&prose) {
            continue;
        }
        let mut lower = prose.to_lowercase();
        for name in PRODUCT_NAMES {
            lower = lower.replace(&name.to_lowercase(), " ");
        }
        for insider in INSIDERS {
            if holds(&lower, insider) {
                hits.push(Hit { line: literal.line, word: insider.word });
            }
        }
    }
    hits
}

/// Every `.rs` file under a folder, in order.
fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            walk(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

/// The modules that a `#[cfg(test)]` takes in from their own file (`#[cfg(test)] mod docs_tests;`), as the path of the file or the
/// folder without `.rs`: the whole of such a file is test code, and so is everything under its folder.
fn test_modules(files: &[(String, String)]) -> BTreeSet<String> {
    let mut modules = BTreeSet::new();
    for (rel, text) in files {
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        let folder = match rel.rsplit_once('/') {
            Some((dir, name)) if name == "main.rs" || name == "lib.rs" || name == "mod.rs" => dir.to_string(),
            Some((dir, name)) => format!("{dir}/{}", name.trim_end_matches(".rs")),
            None => String::new(),
        };
        for (at, line) in lines.iter().enumerate() {
            if !(line.starts_with("#[cfg(test)]") || line.starts_with("#[cfg(all(test")) {
                continue;
            }
            // The attributes that follow it, and then the line of the module.
            let declaration = lines[at + 1..].iter().find(|next| !next.starts_with("#[") && !next.is_empty() && !next.starts_with("//"));
            let Some(declaration) = declaration else { continue };
            let declaration = match declaration.strip_prefix("pub(") {
                Some(rest) => rest.split_once(')').map_or(*declaration, |(_, after)| after.trim_start()),
                None => declaration.trim_start_matches("pub "),
            };
            if let Some(name) = declaration.strip_prefix("mod ").and_then(|rest| rest.strip_suffix(';')) {
                modules.insert(format!("{folder}/{name}"));
            }
        }
    }
    modules
}

/// Whether a file is test code: a test file by the vocabulary test's own word for it, or a module that `#[cfg(test)]` takes in.
fn is_test_code(rel: &str, modules: &BTreeSet<String>) -> bool {
    if is_test_file(rel) {
        return true;
    }
    let stem = rel.trim_end_matches(".rs");
    modules.iter().any(|module| stem == module || stem.starts_with(&format!("{module}/")))
}

/// What the program holds now: for each file and word, the lines of the strings.
fn found_in_the_program() -> BTreeMap<(String, &'static str), Vec<usize>> {
    let mut paths = Vec::new();
    walk(&root().join("core/src"), &mut paths);
    walk(&root().join("src"), &mut paths);
    let files: Vec<(String, String)> = paths
        .iter()
        .map(|path| (path.strip_prefix(root()).unwrap().to_string_lossy().replace('\\', "/"), std::fs::read_to_string(path).unwrap_or_default()))
        .collect();
    let modules = test_modules(&files);
    let mut found: BTreeMap<(String, &'static str), Vec<usize>> = BTreeMap::new();
    for (rel, text) in &files {
        if is_test_code(rel, &modules) {
            continue;
        }
        for hit in hits_in(text) {
            found.entry((rel.clone(), hit.word)).or_default().push(hit.line);
        }
    }
    found
}

/// What a planted source holds, as the words that were found.
fn words_of(source: &str) -> Vec<&'static str> {
    let mut words: Vec<&'static str> = hits_in(source).into_iter().map(|hit| hit.word).collect();
    words.sort_unstable();
    words.dedup();
    words
}

/// A source with one string in it, as a function of the program would hold it.
fn planted(text: &str) -> String {
    format!("fn shown() -> String {{\n    \"{text}\".to_string()\n}}\n")
}

#[test]
fn the_strings_of_the_program_hold_no_word_of_the_machinery_that_the_table_does_not_allow() {
    let found = found_in_the_program();
    let mut wrong = Vec::new();
    for ((rel, word), lines) in &found {
        let allowed = ALLOWED.iter().find(|row| row.0 == rel && row.1 == *word).map_or(0, |row| row.2);
        let instead = INSIDERS.iter().find(|insider| insider.word == *word).map_or("", |insider| insider.instead);
        if lines.len() > allowed {
            wrong.push(format!(
                "{rel}: `{word}` is in {} strings that a person may read, the table allows {allowed} (lines {lines:?}); write {instead}, or give a row in ALLOWED with the reason, which is the owner's to say yes to",
                lines.len()
            ));
        } else if lines.len() < allowed {
            wrong.push(format!("{rel}: `{word}` is in {} strings now and the table allows {allowed}: lower the row (the budget only goes down)", lines.len()));
        }
    }
    for (file, word, count, _) in ALLOWED {
        if !found.contains_key(&((*file).to_string(), *word)) {
            wrong.push(format!("{file}: the row for `{word}` ({count}) is stale, the file has no such string any more: take it out"));
        }
    }
    assert!(wrong.is_empty(), "words that only the code knows (fix125):\n{}", wrong.join("\n"));
}

#[test]
fn the_table_is_short_door_has_no_row_and_every_row_says_why() {
    assert!((6..=12).contains(&INSIDERS.len()), "a short table of words: {} now", INSIDERS.len());
    for insider in INSIDERS {
        assert_eq!(insider.word, insider.word.to_lowercase(), "the words are in lower case");
        assert!(!insider.instead.is_empty(), "`{}` says what to write instead", insider.word);
    }
    assert!(ALLOWED.iter().all(|row| row.1 != "door"), "`door` has no row: a person never reads it, and what is the code's own name is a name (no blank in it)");
    let mut last = "";
    for (file, word, count, why) in ALLOWED {
        assert!(INSIDERS.iter().any(|insider| insider.word == *word), "{file}: `{word}` is not a word of the table");
        assert!(root().join(file).is_file(), "{file}: the file is not there, take the row out");
        assert!(*count >= 1, "{file}: a row with no string is no row");
        assert!(why.split_whitespace().count() >= 6, "{file}: a row says why in a few words that a person can check");
        assert!(*file >= last, "{file}: the rows are in the order of the files");
        last = *file;
    }
    let pairs: BTreeSet<(&str, &str)> = ALLOWED.iter().map(|row| (row.0, row.1)).collect();
    assert_eq!(pairs.len(), ALLOWED.len(), "one row for each file and word");
}

#[test]
fn the_sentences_that_the_footer_said_before_the_mend_are_found() {
    let old = [
        ("dsh takes tools over HTTP, so Cursio gives it its tools (panes) through a door that only this Thread has, on this computer.", vec!["door", "http"]),
        ("Cursio could not open a door for its tools to dsh: permission was denied.", vec!["door"]),
        ("dsh could not reach the door that Cursio opened for its tools, so this Thread has none.", vec!["door"]),
        ("dsh takes tool servers at an address only, so db is left out.", vec!["tool server"]),
        ("this computer gave no random numbers for the key, so the door stays shut", vec!["door"]),
    ];
    for (sentence, words) in old {
        assert_eq!(words_of(&planted(sentence)), words, "{sentence}");
    }
    assert_eq!(words_of(&planted("All the DOORS are shut")), ["door"], "a plural, in upper case");
    assert_eq!(words_of(&planted("Door")), ["door"], "a label of one word with a capital is read");
    assert_eq!(words_of(&planted("HTTP")), ["http"], "and so is one in upper case");
}

#[test]
fn the_new_sentences_of_the_tools_address_are_clean() {
    let new = [
        "dsh takes tools at an address, so Cursio gives it its tools (panes) at a private address of this Thread, on this computer only.",
        "Cursio could not open an address to give its tools to dsh: permission was denied.",
        "dsh could not reach the address that Cursio opened for its tools, so this Thread has none.",
        "dsh takes tools only at an address, so db is left out: only Cursio's own tools are given to it.",
        "this computer gave no random numbers to keep the address private",
    ];
    for sentence in new {
        assert!(words_of(&planted(sentence)).is_empty(), "{sentence}");
    }
}

#[test]
fn a_name_a_comment_a_test_and_a_thing_itself_are_not_read() {
    for name in ["chat-footer-door", "door", "CURSIO_DOOR_HOLD_MS", "Door({})", "=http,https", "http://127.0.0.1:8080/mcp", "HTTP/1.1", "chat-footer-http"] {
        assert!(words_of(&planted(name)).is_empty(), "{name} is a name");
    }
    let probe = "fn f(card: &Card) { probe::named(card, || \"chat-footer-door\".into()); let _ = format!(\"chat-footer-{}\", slug); }";
    assert!(words_of(probe).is_empty(), "a probe name never changes with the words");
    let source = "// the door is open over HTTP\n/// A doc comment about the door.\nfn shown() -> &'static str { \"Tools: none\" }\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() { assert_eq!(super::shown(), \"the door is shut\"); let _ = \"an HTTP door\"; }\n}\n";
    assert!(words_of(source).is_empty(), "a comment and a test are not what a person reads");
    assert!(words_of(&planted("run `python3 -m http.server` and open {door}")).is_empty(), "what is in backticks or braces is the thing itself");
    assert!(words_of("fn f() { println!(\"the door says {}\", 1); assert!(x, \"the door\"); }").is_empty(), "a log line and an assert are not read");
}

#[test]
fn a_word_is_a_whole_word_and_the_names_of_the_products_stay() {
    assert!(words_of(&planted("an empty folder, a doorway and https pages, then a payment")).is_empty(), "`pty`, `door` and `http` inside other words");
    assert_eq!(words_of(&planted("the payloads were cut")), ["payload"], "a plural is the same word");
    assert_eq!(words_of(&planted("the protocol of the agent")), ["protocol"]);
    assert!(words_of(&planted("does it speak the Agent Client Protocol?")).is_empty(), "the name that a person looks up");
    assert!(words_of(&planted("run the Cursio Model Context Protocol server")).is_empty(), "so is this one");
    assert_eq!(words_of(&planted("version 2 of the Agent Client Protocol, which is a protocol")), ["protocol"], "the bare word is still found");
    assert_eq!(words_of(&planted("the agent did a handshake over a socket and the wire")), ["handshake", "socket", "wire"]);
    assert_eq!(words_of(&planted("a stand-in agent in a pty")), ["pty", "stand-in"]);
}

#[test]
fn a_file_that_a_test_module_takes_in_is_test_code() {
    let files = vec![
        ("src/main.rs".to_string(), "mod real;\n#[cfg(test)]\nmod words_insiders_tests;\n#[cfg(test)]\n#[allow(dead_code)]\npub(crate) mod testkit;\n#[cfg(test)]\npub(super) mod more;\n".to_string()),
        ("core/src/acp/write.rs".to_string(), "#[cfg(test)]\nmod checks;\nmod plain;\n".to_string()),
        ("src/acp/mod.rs".to_string(), "#[cfg(all(test, feature = \"gui\"))]\nmod windowed;\n".to_string()),
    ];
    let modules = test_modules(&files);
    for rel in ["src/words_insiders_tests.rs", "src/testkit/fuzz.rs", "src/testkit.rs", "src/more.rs", "src/acp/write/checks.rs", "src/acp/windowed.rs", "src/acp/windowed/deep.rs"] {
        assert!(is_test_code(rel, &modules), "{rel} is test code");
    }
    for rel in ["src/real.rs", "src/acp/write/plain.rs", "core/src/acp/write.rs", "src/words_insiders.rs"] {
        assert!(!is_test_code(rel, &modules), "{rel} is not test code");
    }
}
