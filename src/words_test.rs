//! One vocabulary in the window, kept by a test. A person reads Project, Task, Worktree, Thread, Automation and Session: a
//! conversation with an agent is a Thread (not "chat", not "conversation"), the checkout a task works in is a Worktree (not "a
//! copy"), a rule that repeats is an Automation (not "schedule"), a folder is a Project (not "workspace", not "repository") and
//! another computer is a Computer (not "machine"). The words of the machinery (ACP, TSP, OSC, hook, CoW, pty, stand-in) stay in
//! Settings > Advanced, in the command line and in the logs. The same goes for how a line is written: no "Click to ...", no
//! "Please", no "Successfully". The glossary of the window's words says what to write instead.
//!
//! The test reads the source files of the window (`UI`) and looks at the string literals that can reach the screen: prose, not
//! element ids, search keywords, key contexts, log lines or command lines. A literal that has to keep a banned word (the word is the
//! thing itself: the name of a command a person types, a setting that is about hooks) carries `// words-allow: <reason>` on its own
//! line or the line above, within `WORDS_ALLOW_CAP`. A marker on a line that has no banned word fails too, so markers cannot go stale.
//! It fails with the file, the line and the word.
//!
//! What it cannot see: a text put together from several literals or at run time (`format!("{n} {noun}")` is read as its pieces); a
//! literal of a file that is not in `UI`; a lowercase literal of one word or of three or more words without punctuation (that is
//! how a list of search words looks, so `"chat"` and `"start a new chat"` are read as names and not as prose: the search words of
//! a renamed command keep the old word on purpose, see `the_old_word_still_finds_the_new_one` in `palette.rs`); a line of a dump
//! for the scripts (`describe`: it ends with a newline); text that is not in a `.rs` file (the README, the docs, the pictures); and
//! anything inside `#[cfg(test)]`.
//!
//! The window's words are asked for through `tr!`, `tr_f!`, `tr_n!` and `tr_const!` (`i18n.rs`). A text inside one is read exactly as it was before
//! it was wrapped, and the module `translations` at the end keeps the rest of the layer whole: the table of a language against the code, the holes
//! of a call against its arguments, and the English of the window that is not yet asked for through `tr!`, which only falls.

use std::path::PathBuf;

/// The files whose string literals are the window's words: a path of a file, or of a folder (it ends with a slash) and everything
/// under it. Window-only files are read as text here, so the test runs in every build shape. A new file of the window goes in this list.
const UI: &[&str] = &[
    "src/welcome_ui.rs",
    "src/welcome_ui/",
    "src/welcome.rs",
    "src/welcome/",
    "src/chat_ui.rs",
    "src/chat_ui/",
    "src/chat_states.rs",
    "src/chat_states/",
    "src/chat_offer.rs",
    "src/agent_sheet.rs",
    // The sentences that the writer of the settings sheet says when it refuses (`Refusal::words`).
    "src/agent_sheet/write.rs",
    "src/chat_msgs.rs",
    "src/chat_checkpoint.rs",
    "src/chat_tools.rs",
    "src/chrome_buttons.rs",
    "src/controls.rs",
    "src/widgets.rs",
    "src/palette.rs",
    "src/fuzzy.rs",
    "src/palette/",
    "src/rail.rs",
    "src/rail_ui.rs",
    "src/settings_ui.rs",
    "src/settings_ui/",
    // The sentences of how the browser stands, which the card in Settings, the browser pane and the doctor say.
    "src/browser/standing.rs",
    "src/shell.rs",
    "src/shell/",
    "src/view.rs",
    "src/typeahead/words.rs",
    "src/keymap/typeahead_keys.rs",
    "src/field.rs",
    "src/compose.rs",
    "src/sidebar.rs",
    "src/tabs.rs",
    "src/workspace.rs",
    "src/workspace/",
    "src/files_list.rs",
    "src/findbar.rs",
    "src/find_kit.rs",
    "src/import_ui.rs",
    "src/theme_editor_ui.rs",
    "src/theme_editor_ui/",
    "src/theme/custom/edit.rs",
    "src/theme/custom/edit/",
    "src/theme/custom/save.rs",
    "src/region_ui.rs",
    "src/runs_inbox.rs",
    "src/schedule_words.rs",
    "src/plugin_toast.rs",
    "src/tsp_view.rs",
    "src/panel.rs",
    "src/hud.rs",
    "src/statusbar.rs",
    "src/thumb.rs",
    "src/design/gallery.rs",
    "src/worktree.rs",
    "src/helper_worktree.rs",
    "src/project.rs",
    "src/projects.rs",
    "src/quick_entry.rs",
    "src/quick_entry_ui.rs",
    "src/rail_ui/",
    "src/proc_list.rs",
    "src/words_running.rs",
    "src/app.rs",
    "src/catalogue.rs",
    "src/io_words.rs",
    "src/family.rs",
    "src/waiting.rs",
    "src/session.rs",
    "src/config_edit.rs",
    "src/acp/engine/keep.rs",
    "src/acp/engine/session.rs",
    // The sentences that the row of an agent's update says while the update is followed (build139_agent_update_follows).
    "src/update_check/follow.rs",
];

/// Files that are tests of the window or fixtures: what they say is what they check, not what a person reads.
pub(crate) fn is_test_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name == "tests.rs" || name.ends_with("_tests.rs") || path.contains("/tests/") || path.contains("/window_tests/")
}

/// A word a person does not read in the window, and what to say. `exact` is how it is found: a whole word, with the case of the
/// acronyms kept (`ACP` is the protocol, `acp` is also the name of a command).
struct Banned {
    word: &'static str,
    exact: bool,
    say: &'static str,
}

const BANNED: &[Banned] = &[
    Banned { word: "workspace", exact: false, say: "project" },
    Banned { word: "workspaces", exact: false, say: "projects" },
    Banned { word: "chat", exact: false, say: "Thread" },
    Banned { word: "chats", exact: false, say: "Threads" },
    Banned { word: "conversation", exact: false, say: "Thread" },
    Banned { word: "conversations", exact: false, say: "Threads" },
    Banned { word: "thread", exact: true, say: "Thread" },
    Banned { word: "threads", exact: true, say: "Threads" },
    Banned { word: "schedule", exact: false, say: "automation" },
    Banned { word: "schedules", exact: false, say: "automations" },
    Banned { word: "machine", exact: false, say: "computer" },
    Banned { word: "machines", exact: false, say: "computers" },
    // "git repository" is git's own word and stays (the diagnosis "not in a git repository"); anywhere else it is a project.
    Banned { word: "repository", exact: false, say: "project" },
    Banned { word: "repositories", exact: false, say: "projects" },
    Banned { word: "ACP", exact: true, say: "Thread" },
    Banned { word: "TSP", exact: true, say: "the agent's screen" },
    Banned { word: "OSC", exact: true, say: "what it does" },
    Banned { word: "hook", exact: false, say: "status" },
    Banned { word: "hooks", exact: false, say: "status" },
    Banned { word: "CoW", exact: true, say: "worktree" },
    Banned { word: "pty", exact: false, say: "terminal" },
    Banned { word: "stand-in", exact: false, say: "sample agent" },
    Banned { word: "stand-ins", exact: false, say: "sample agents" },
    // One spelling of the list of things to choose from: the window's is `catalog` (the field of the Plugins page said `catalogue`, b407).
    Banned { word: "catalogue", exact: false, say: "catalog" },
    Banned { word: "catalogues", exact: false, say: "catalogs" },
];

/// Words that are fine when the word before them is this one: `("repository", "git")` lets "not in a git repository" be said.
const BANNED_UNLESS_AFTER: &[(&str, &str)] = &[("repository", "git"), ("repositories", "git")];

/// Phrases of a line that is written the old way: the glossary's rules of writing. A button says what it does, and a tooltip does not
/// tell a person to click. The phrases of a copy in the sense of a task's checkout are here and not the word "copy": there is a Copy
/// button, and "Copy path" is right.
const BANNED_PHRASES: &[(&str, &str)] = &[
    ("click to", "a verb and an object, without \"Click to\""),
    ("click here", "a verb and an object, without \"Click here\""),
    ("please", "no \"Please\""),
    ("successfully", "no \"Successfully\""),
    ("working directory", "folder"),
    ("working directories", "folders"),
    ("a copy of", "a worktree of"),
    ("makes a copy", "makes a worktree"),
    ("making a copy", "making a worktree"),
    ("the copy", "the worktree"),
    ("copies of the project", "worktrees of the project"),
];

/// Words that keep their capital inside a button: the window's own named views and the names of programs and services. A button is in
/// sentence case (`Copy request ID`, `Create branch and commit`): only its first word and these have a capital.
pub(crate) const KEPT_CAPITALS: &[&str] = &[
    "Cursio", "Terminal", "Thread", "Settings", "Automations", "Library", "Board", "Manager", "Sessions", "Files", "Changes", "GitHub", "Git",
    "Mac", "Claude", "Code", "Codex", "Cursor", "Gemini", "OpenCode", "Google", "Chrome", "Finder", "Xcode", "Zed", "iTerm", "Homebrew", "Node",
    // The macOS app that a button sends the person to (`Allow in System Settings`), a proper name as Finder is.
    "System",
    // The pages of Settings, which a button can open, and the names of keys, which a shortcut is spelled with.
    "Computers", "Shortcuts", "Dictation", "Enter", "Return", "Tab", "Esc", "Escape", "Shift", "Space", "Backspace", "Delete",
];

/// The error numbers of the system that a program prints as a name; one of them first in an error is its code, not what happened.
const ERRNOS: &[&str] = &[
    "ENOENT", "EACCES", "EPERM", "EEXIST", "ENOTDIR", "EISDIR", "ENOSPC", "EPIPE", "ECONNREFUSED", "ECONNRESET", "ETIMEDOUT", "EADDRINUSE", "EAGAIN",
    "EINVAL", "EIO",
];

/// The callees whose string is the label of a button: `widgets::button(id, "Label", ..)`, `self.button(name, "Label", ..)`.
const BUTTONS: &[&str] = &["widgets::button", "button", "destructive_button", "look_button", "look_button_as", "button_of", "button_as", "also", "word", "pill", "Way::new"];

/// What a format puts a number in front of when it spells a time by hand: `{} min`, `{secs}s`, `{n} days`, `{} ago`. The window says a time
/// in one way, `crate::elapsed` (`5m`, `2m 14s`, `5m ago`, `just now`), and nothing else in a window file spells one.
const TIME_UNITS: &[&str] = &[
    "s", "m", "h", "d", "w", "y", "mo", "ms", "min", "mins", "sec", "secs", "second", "seconds", "minute", "minutes", "hour", "hours", "day", "days",
    "week", "weeks", "ago",
];

/// What a literal is the argument of, when that is a name, a key, a path, a command or a log line and so never read by a person.
/// A name is what `callee` returns: `KeyBinding::new`, `println!`. (The names of controls, `probe::named(element, || "bar-board")`,
/// are left out by what they look like, `is_not_prose`: `named` wraps a whole element, whose words are read.)
const NOT_READ: &[&str] = &[
    "id", "ElementId::from", "ElementId::new", "KeyBinding::new", "key_context", "expect", "arg", "args", "env", "contains", "starts_with", "ends_with", "strip_prefix",
    "strip_suffix", "split", "split_once", "rsplit_once", "find", "rfind", "replace", "eq_ignore_ascii_case", "get", "insert",
    "remove", "entry", "extension", "file_name", "var", "Command::new", "Path::new", "PathBuf::from", "join", "matches!", "include_str!",
    "env!", "cfg!", "println!", "eprintln!", "print!", "eprint!", "panic!", "assert!", "assert_eq!", "assert_ne!", "debug_assert!",
    "unreachable!", "todo!", "unimplemented!", "debug!", "info!", "warn!", "error!", "trace!", "log", "unwrap_or_default", "has",
];

/// The macros of the window's language (`i18n.rs`) and which of their arguments, from the first to the last, are a text of the window: `tr!("a")`, `tr_f!("a {x}", x = ..)`
/// and `tr_const!("a")` have it first, `tr_n!(n, "one", "few", "many")` has the three forms after the count. A text inside one is read as it was before it was wrapped:
/// the macro is not a name of the chain (a button's label stays a button's label), and the table of a language is kept against these texts (`translations`).
const TRANSLATING: &[(&str, usize, usize)] = &[("tr!", 0, 0), ("tr_f!", 0, 0), ("tr_const!", 0, 0), ("tr_n!", 1, 3)];

/// A string literal of a source, and what surrounds it.
#[derive(Debug)]
pub(crate) struct Literal {
    pub(crate) line: usize,
    pub(crate) text: String,
    /// The names of the calls it is inside of, the innermost first, up to the nearest block, but for the macros of `TRANSLATING`.
    pub(crate) chain: Vec<String>,
    /// The code before it on its line, with the blanks cut off at both ends, and the code after it.
    pub(crate) before: String,
    pub(crate) after: String,
    /// The macro of `TRANSLATING` that holds it as a text of the window, and the place of its argument (from 0); none for any other string.
    pub(crate) wrapped: Option<(&'static str, usize)>,
}

enum Token {
    Text { at: usize, text: String },
    Mark { at: usize, ch: u8 },
}

/// A walk over the tokens of a Rust source that matter here: the strings, and the brackets. Comments and char literals are skipped.
struct Walk<'a> {
    src: &'a [u8],
    at: usize,
}

impl<'a> Walk<'a> {
    fn new(src: &'a str) -> Self {
        Walk { src: src.as_bytes(), at: 0 }
    }

    fn is_word_byte(b: u8) -> bool {
        b.is_ascii_alphanumeric() || b == b'_'
    }

    /// The text between quotes, with the escapes made what they say. A `\` before a newline takes the newline and the blanks that follow.
    fn decode(raw: &[u8]) -> String {
        let mut out: Vec<u8> = Vec::with_capacity(raw.len());
        let mut i = 0;
        while i < raw.len() {
            if raw[i] != b'\\' {
                out.push(raw[i]);
                i += 1;
                continue;
            }
            i += 1;
            match raw.get(i) {
                Some(b'n') => out.push(b'\n'),
                Some(b't') => out.push(b'\t'),
                Some(b'r') => out.push(b'\r'),
                Some(b'0') => out.push(0),
                Some(b'\n') | Some(b'\r') => {
                    while i < raw.len() && matches!(raw[i], b' ' | b'\t' | b'\n' | b'\r') {
                        i += 1;
                    }
                    continue;
                }
                Some(b'u') if raw.get(i + 1) == Some(&b'{') => {
                    let end = raw[i..].iter().position(|b| *b == b'}').map_or(raw.len(), |p| i + p);
                    let hex: String = raw[i + 2..end.min(raw.len())].iter().map(|b| *b as char).filter(|c| *c != '_').collect();
                    let ch = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32).unwrap_or('?');
                    let mut buf = [0u8; 4];
                    out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                    i = end;
                }
                Some(b'x') => {
                    let hex: String = raw[i + 1..(i + 3).min(raw.len())].iter().map(|b| *b as char).collect();
                    out.push(u8::from_str_radix(&hex, 16).unwrap_or(b'?'));
                    i += 2;
                }
                Some(other) => out.push(*other),
                None => {}
            }
            i += 1;
        }
        String::from_utf8_lossy(&out).into_owned()
    }
}

impl Iterator for Walk<'_> {
    type Item = Token;

    fn next(&mut self) -> Option<Token> {
        let s = self.src;
        let n = s.len();
        while self.at < n {
            let i = self.at;
            let c = s[i];
            if c == b'/' && s.get(i + 1) == Some(&b'/') {
                self.at = s[i..].iter().position(|b| *b == b'\n').map_or(n, |p| i + p);
                continue;
            }
            if c == b'/' && s.get(i + 1) == Some(&b'*') {
                let mut depth = 1;
                let mut j = i + 2;
                while j < n && depth > 0 {
                    if s[j] == b'/' && s.get(j + 1) == Some(&b'*') {
                        depth += 1;
                        j += 2;
                    } else if s[j] == b'*' && s.get(j + 1) == Some(&b'/') {
                        depth -= 1;
                        j += 2;
                    } else {
                        j += 1;
                    }
                }
                self.at = j;
                continue;
            }
            // r"..", r#".."#, br"..", cr".." (not the end of a name such as `bar"`)
            if matches!(c, b'r' | b'b' | b'c') && (i == 0 || !Self::is_word_byte(s[i - 1])) {
                let mut j = i;
                if c != b'r' && s.get(j + 1) == Some(&b'r') {
                    j += 1;
                }
                if s[j] == b'r' {
                    let mut k = j + 1;
                    while s.get(k) == Some(&b'#') {
                        k += 1;
                    }
                    if s.get(k) == Some(&b'"') {
                        let hashes = k - j - 1;
                        let body = k + 1;
                        let mut close = vec![b'"'];
                        close.extend(std::iter::repeat_n(b'#', hashes));
                        let end = s[body..].windows(close.len()).position(|w| w == close.as_slice()).map_or(n, |p| body + p);
                        self.at = (end + close.len()).min(n);
                        return Some(Token::Text { at: i, text: String::from_utf8_lossy(&s[body..end.min(n)]).into_owned() });
                    }
                }
                if c != b'r' && s.get(i + 1) == Some(&b'"') {
                    self.at = i + 1;
                    continue;
                }
            }
            if c == b'"' {
                let mut j = i + 1;
                while j < n && s[j] != b'"' {
                    j += if s[j] == b'\\' { 2 } else { 1 };
                }
                self.at = (j + 1).min(n);
                return Some(Token::Text { at: i, text: Self::decode(&s[i + 1..j.min(n)]) });
            }
            if c == b'\'' {
                // A char literal, or a lifetime or a label.
                if s.get(i + 1) == Some(&b'\\') {
                    self.at = s[i + 2..].iter().position(|b| *b == b'\'').map_or(n, |p| i + 2 + p + 1);
                    continue;
                }
                let width = match s.get(i + 1) {
                    Some(b) if *b >= 0xF0 => 4,
                    Some(b) if *b >= 0xE0 => 3,
                    Some(b) if *b >= 0xC0 => 2,
                    Some(_) => 1,
                    None => 0,
                };
                if width > 0 && s.get(i + 1 + width) == Some(&b'\'') {
                    self.at = i + 2 + width;
                } else {
                    self.at = i + 1;
                }
                continue;
            }
            self.at = i + 1;
            if matches!(c, b'(' | b')' | b'[' | b']' | b'{' | b'}' | b';' | b',') {
                return Some(Token::Mark { at: i, ch: c });
            }
        }
        None
    }
}

/// What a call is named, from the code before its `(`: `child`, `probe::named`, `format!`, or nothing for a bare group.
fn callee(before: &[u8]) -> String {
    let mut end = before.len();
    while end > 0 && before[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    let mut name = String::new();
    let mut macro_bang = false;
    if end > 0 && before[end - 1] == b'!' {
        macro_bang = true;
        end -= 1;
    }
    let mut start = end;
    while start > 0 && Walk::is_word_byte(before[start - 1]) {
        start -= 1;
    }
    if start == end {
        return name;
    }
    name.push_str(&String::from_utf8_lossy(&before[start..end]));
    if macro_bang {
        name.push('!');
    }
    // One path segment before it: `probe::named`, `Command::new`.
    if start >= 2 && &before[start - 2..start] == b"::" {
        let mut p = start - 2;
        while p > 0 && Walk::is_word_byte(before[p - 1]) {
            p -= 1;
        }
        if p < start - 2 {
            name = format!("{}::{name}", String::from_utf8_lossy(&before[p..start - 2]));
        }
    }
    name
}

/// The string literals of a source that a person may read: not those of comments or of attributes (`#[cfg(feature = "gui")]`).
/// The `#[cfg(test)]` items are taken out before (`without_test_items`).
pub(crate) fn literals(source: &str) -> Vec<Literal> {
    let bytes = source.as_bytes();
    let mut starts = vec![0usize];
    starts.extend(bytes.iter().enumerate().filter(|(_, b)| **b == b'\n').map(|(i, _)| i + 1));
    let line_of = |at: usize| starts.partition_point(|s| *s <= at);
    let line_text = |line: usize| -> &str {
        let from = starts[line - 1];
        let to = starts.get(line).copied().unwrap_or(bytes.len());
        &source[from..to]
    };

    let mut out = Vec::new();
    let mut stack: Vec<(u8, String)> = Vec::new();
    // The commas met so far in each open bracket: the place of the argument a text stands in.
    let mut commas: Vec<usize> = Vec::new();
    for token in Walk::new(source) {
        match token {
            Token::Mark { at, ch } => match ch {
                b'(' | b'[' | b'{' => {
                    let name = if ch == b'(' { callee(&bytes[..at]) } else { String::new() };
                    stack.push((ch, name));
                    commas.push(0);
                }
                b')' | b']' | b'}' => {
                    stack.pop();
                    commas.pop();
                }
                b',' => {
                    if let Some(met) = commas.last_mut() {
                        *met += 1;
                    }
                }
                _ => {}
            },
            Token::Text { at, text } => {
                let line = line_of(at);
                let row = line_text(line);
                let trimmed = row.trim_start();
                if trimmed.starts_with("#[") || trimmed.starts_with("#![") {
                    continue;
                }
                let col = at - starts[line - 1];
                let before = row[..col.min(row.len())].trim().to_string();
                let after = row[(col + 1).min(row.len())..].trim().to_string();
                let chain: Vec<String> = stack
                    .iter()
                    .rev()
                    .take_while(|(ch, _)| *ch != b'{')
                    .filter(|(ch, name)| *ch == b'(' && !name.is_empty() && !TRANSLATING.iter().any(|(macro_name, _, _)| *macro_name == name.as_str()))
                    .map(|(_, name)| name.clone())
                    .collect();
                let wrapped = match (stack.last(), commas.last()) {
                    (Some((b'(', name)), Some(&place)) => TRANSLATING
                        .iter()
                        .find(|(macro_name, first, last)| *macro_name == name.as_str() && (*first..=*last).contains(&place))
                        .map(|(macro_name, _, _)| (*macro_name, place)),
                    _ => None,
                };
                out.push(Literal { line, text, chain, before, after, wrapped });
            }
        }
    }
    out
}

/// The source with each `#[cfg(test)]` item blanked: what a test is made of is not what a person reads. The newlines stay, so the
/// lines of what is left are the lines of the file. A test that needs GPUI's test context is marked `#[cfg(all(test, feature =
/// "offscreen"))]` and is just as much a test.
pub(crate) fn without_test_items(source: &str) -> String {
    let once = blank_items_marked(source, "#[cfg(test)]");
    blank_items_marked(&once, "#[cfg(all(test, feature = \"offscreen\"))]")
}

/// `source` with each item that stands under the attribute `mark` blanked (see `without_test_items`).
fn blank_items_marked(source: &str, mark: &str) -> String {
    let bytes = source.as_bytes();
    let mut keep = bytes.to_vec();
    let mut pos = 0;
    while let Some(found) = source[pos..].find(mark) {
        let at = pos + found;
        let line_start = source[..at].rfind('\n').map_or(0, |p| p + 1);
        if !source[line_start..at].trim().is_empty() {
            pos = at + 1;
            continue;
        }
        // Walk from the end of the attribute to the end of the item it is on.
        let from = at + mark.len();
        let mut depth = 0i32;
        let mut parens = 0i32;
        let mut opened = false;
        let mut end = bytes.len();
        for token in Walk::new(&source[from..]) {
            if let Token::Mark { at: m, ch } = token {
                match ch {
                    b'(' | b'[' => parens += 1,
                    b')' | b']' => parens = (parens - 1).max(0),
                    b'{' => {
                        depth += 1;
                        opened = true;
                    }
                    b'}' => {
                        if !opened && depth == 0 {
                            end = from + m;
                            break;
                        }
                        depth -= 1;
                        if opened && depth == 0 {
                            end = from + m + 1;
                            break;
                        }
                    }
                    b';' | b',' if !opened && depth == 0 && parens == 0 => {
                        end = from + m + 1;
                        break;
                    }
                    _ => {}
                }
            }
        }
        for b in &mut keep[at..end] {
            if *b != b'\n' {
                *b = b' ';
            }
        }
        pos = end;
    }
    String::from_utf8(keep).unwrap_or_else(|_| source.to_string())
}

/// A key as the tables write it: one or more modifiers and the key, joined by `-` (`ctrl-,`, `cmd-shift-'`, `alt-shift-[`, `shift-f10`). The key is one sign of any kind, so that a comma or a
/// bracket that is the key is no punctuation of a sentence, or the lowercase letters and digits of a name (`left`, `f10`). What has a blank in it is words.
fn is_chord(text: &str) -> bool {
    const MODS: [&str; 9] = ["ctrl", "control", "alt", "option", "shift", "cmd", "command", "super", "win"];
    let mut rest = text;
    let mut mods = 0;
    while let Some((word, after)) = rest.split_once('-') {
        if !MODS.contains(&word) || after.is_empty() {
            break;
        }
        rest = after;
        mods += 1;
    }
    mods > 0 && !rest.contains(char::is_whitespace) && (rest.chars().count() == 1 || (!rest.is_empty() && rest.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())))
}

/// A text that is a name, a key or a list of search words and not a sentence: no blank and nothing but the characters of a name, or
/// only lowercase words with no punctuation (the words a search is also given; what a person types and does not read).
fn is_not_prose(text: &str) -> bool {
    let t = text.trim();
    if t.is_empty() || is_chord(t) {
        return true;
    }
    let name_chars = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "_.:/{}-#@$%+=<>*".contains(c);
    if !t.contains(char::is_whitespace) && t.chars().all(name_chars) {
        return true;
    }
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == ' ' || c == '-' || c == '/' || c == '\'' || c == '\u{2019}';
    t.split_whitespace().count() >= 3 && t.chars().all(plain)
}

/// A command a person types or a program runs: not a sentence of the window.
pub(crate) fn is_command(text: &str) -> bool {
    let t = text.trim_start();
    t.starts_with("cursio ") || t.starts_with("\"$CURSIO_BIN\"") || t.starts_with("$CURSIO_BIN") || t.starts_with("--") || t.starts_with("$ ")
}

/// The text of a literal as a person reads it: without what is in braces (the name of an argument, `{hooks}`), without what is
/// between backticks (a command or a file, which is the thing itself) and without a table of the config file (`[[schedule]]`: the
/// name of a table does not change with the window's words).
pub(crate) fn read_as_prose(text: &str) -> String {
    let mut text = text.to_string();
    while let Some(open) = text.find("[[") {
        let Some(close) = text[open..].find("]]") else { break };
        text.replace_range(open..open + close + 2, "");
    }
    let mut out = String::with_capacity(text.len());
    let (mut braces, mut ticks) = (0, false);
    for c in text.chars() {
        match c {
            '`' => ticks = !ticks,
            '{' if !ticks => braces += 1,
            '}' if !ticks && braces > 0 => braces -= 1,
            _ if braces == 0 && !ticks => out.push(c),
            _ => {}
        }
    }
    out
}

/// The first place where a number that a format puts in is followed by a unit of time: `} min`, `}s`, `} days`, `} ago`. What is between
/// backticks is a command or a file and is left out.
fn spelled_time(text: &str) -> Option<String> {
    // A picture drawn from markup (`<path d="M{x},{y} h{w}">`) has letters that are not words.
    if text.trim_start().starts_with('<') {
        return None;
    }
    let mut plain = String::new();
    let mut ticks = false;
    for c in text.chars() {
        match c {
            '`' => ticks = !ticks,
            _ if !ticks => plain.push(c),
            _ => {}
        }
    }
    let lower = plain.to_lowercase();
    let mut from = 0;
    while let Some(found) = lower[from..].find('}') {
        let after = from + found + 1;
        let rest = &lower[after..];
        let spaced = rest.strip_prefix(' ').unwrap_or(rest);
        let unit: String = spaced.chars().take_while(char::is_ascii_alphabetic).collect();
        if TIME_UNITS.contains(&unit.as_str()) {
            return Some(format!("}}{}{unit}", if spaced.len() < rest.len() { " " } else { "" }));
        }
        from = after;
    }
    None
}

/// The first word of a button's label that has a capital it should not (`Create Branch & Commit`: `Branch`), or its `&`. The first word
/// has one, a word of `KEPT_CAPITALS` keeps it and an acronym (`ID`, `URL`) is not a Title Case word.
pub(crate) fn title_case_in(label: &str) -> Option<String> {
    let plain = read_as_prose(label);
    let mut first = true;
    for word in plain.split_whitespace() {
        if word == "&" {
            return Some("&".to_string());
        }
        // A picture in the label (`\u{2190} Fetch`) is not its first word.
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
        if bare.is_empty() {
            continue;
        }
        let capital = bare.chars().next().is_some_and(char::is_uppercase) && bare.chars().skip(1).any(char::is_lowercase);
        if !first && capital && !KEPT_CAPITALS.contains(&bare) {
            return Some(bare.to_string());
        }
        first = false;
    }
    None
}

/// The code that an error opens with when it should open with what happened: `error:`, `-32603`, `404`, `ENOENT`, `HTTP 429`. The
/// program's own words and numbers are behind `Details`, and the line says it in plain words first.
fn opens_with_code(text: &str) -> Option<String> {
    let text = text.trim_start();
    let first = text.split(|c: char| c.is_whitespace() || c == ':').next().unwrap_or("");
    let digits = first.trim_start_matches('-');
    let numbered = digits.len() >= 3 && digits.chars().all(|c| c.is_ascii_digit());
    let errno = ERRNOS.contains(&first);
    let named = ["error", "err", "fatal", "exception", "errno", "panic"].iter().any(|word| first.eq_ignore_ascii_case(word));
    let colon = text[first.len()..].starts_with(':');
    ((named && colon) || numbered || errno).then(|| first.to_string())
}

/// `Could not`, `Couldn't`, `Cannot` or `Can't` as the first words of an error: an error says what happened with the thing as its subject (`The
/// files did not load`, `Cursor did not start`) and only then, if there is a way on, what to do. `The agent could not load it` has its subject first.
/// `Could not` is read in any case. `Cannot` and `Can't` only with their capital, a sentence that begins so: a lower-case `cannot read ~/x: it
/// is not there` is the piece that `io_words::cannot` makes to go after a colon or inside a sentence of the caller's own (r69, and
/// `error_words_tests.rs` pins it), so it is no opener.
fn opens_with_cannot_or_could_not(text: &str) -> Option<String> {
    let text = text.trim_start();
    let lower = text.to_lowercase();
    if let Some(opener) = ["could not", "couldn't"].into_iter().find(|opener| lower.starts_with(opener)) {
        return Some(opener.to_string());
    }
    ["Cannot", "Can't"].into_iter().find(|opener| text.starts_with(opener)).map(str::to_lowercase)
}

/// The first banned word (or phrase) in a text, and what to say instead.
fn banned_in(text: &str) -> Option<(String, &'static str)> {
    let plain = read_as_prose(text);
    // The words of a text: what is between blanks and marks. A chunk that is a path, a name or a key (`worktree_dir`, `a/b`,
    // `hooks.json`, `--cow`) is the thing itself and not a word.
    let marks = |c: char| c.is_whitespace() || "()[],;:!?\"\u{201c}\u{201d}\u{2026}\u{2014}\u{2013}\u{b7}".contains(c);
    // The word before, for what is allowed after one word only ("git repository"); a chunk that is not a word breaks the pair.
    let mut before = "";
    for chunk in plain.split(marks) {
        let word = chunk.trim_matches(|c: char| matches!(c, '.' | '\'' | '\u{2019}' | '-' | '*'));
        if word.is_empty() || word.contains(['/', '_', '=']) || word.trim_end_matches('.').contains('.') || chunk.starts_with("--") {
            before = "";
            continue;
        }
        // "the chat's footer" says chat; "chat-like" and "chat-based" say it too, and "stand-in" is a word of its own.
        let bare = word.strip_suffix("'s").or_else(|| word.strip_suffix("\u{2019}s")).unwrap_or(word);
        for candidate in std::iter::once(bare).chain(bare.split('-').filter(|part| *part != bare)) {
            for banned in BANNED {
                let hit = if banned.exact { candidate == banned.word } else { candidate.eq_ignore_ascii_case(banned.word) };
                let excused = BANNED_UNLESS_AFTER.iter().any(|(word, after)| *word == banned.word && before.eq_ignore_ascii_case(after));
                if hit && !excused {
                    return Some((candidate.to_string(), banned.say));
                }
            }
        }
        before = bare;
    }
    let lower = plain.to_lowercase();
    for (phrase, say) in BANNED_PHRASES {
        // A phrase at the beginning of a word: "please" is not "pleased".
        let mut from = 0;
        while let Some(found) = lower[from..].find(phrase) {
            let at = from + found;
            let before_ok = lower[..at].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
            let after_ok = lower[at + phrase.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric());
            if before_ok && after_ok {
                return Some((phrase.to_string(), say));
            }
            from = at + phrase.len();
        }
    }
    spelled_time(text).map(|word| (word, "a time from `crate::elapsed`: `5m`, `2m 14s`, `5m ago`, `just now`"))
}

/// What a literal is, when it is not what a person reads.
pub(crate) fn not_read(lit: &Literal) -> bool {
    not_read_by_place(lit) || (is_not_prose(&lit.text) && spelled_time(&lit.text).is_none()) || is_command(&lit.text)
}

/// What a literal is by the place it stands in, whatever it says (fix125: `words_insiders_tests` asks this and not the look of the text, since
/// `is_not_prose` takes a sentence in lower case with no punctuation for a list of search words): the argument of a call that takes a
/// name, a key, a path or a log line, a pattern of a `match` or of a comparison, or a line of a dump for the scripts.
pub(crate) fn not_read_by_place(lit: &Literal) -> bool {
    if lit.chain.iter().any(|name| NOT_READ.contains(&name.as_str())) {
        return true;
    }
    // A pattern: `"name" => ..`, `"a" | "b" =>`, `if x == "name"`.
    if lit.after.starts_with("=>") || lit.after.starts_with('|') || lit.before.ends_with("==") || lit.before.ends_with("!=") {
        return true;
    }
    // A line of a dump for the scripts (`describe`, `dump`): it ends with a newline, which no sentence of the window does.
    lit.text.ends_with('\n')
}

#[derive(Debug, PartialEq)]
struct Hit {
    file: String,
    line: usize,
    word: String,
    say: &'static str,
    text: String,
    code: String,
}

/// The banned words of the literals of one source file that a person may read.
fn scan(file: &str, source: &str) -> Vec<Hit> {
    let source = without_test_items(source);
    let lines: Vec<&str> = source.lines().collect();
    let mut hits = Vec::new();
    for lit in literals(&source) {
        if not_read(&lit) {
            continue;
        }
        let found = banned_in(&lit.text)
            .or_else(|| opens_with_code(&lit.text).map(|code| (code, "an error opens with what happened in plain words, not with its code")))
            .or_else(|| opens_with_cannot_or_could_not(&lit.text).map(|opener| (opener, "an error says what happened with the thing as its subject: `The files did not load`")))
            .or_else(|| {
                let label = lit.chain.first().is_some_and(|name| BUTTONS.contains(&name.as_str()));
                title_case_in(&lit.text).filter(|_| label).map(|word| (word, "a button is in sentence case: `Copy request ID`; only its first word and a proper name have a capital"))
            });
        if let Some((word, say)) = found {
            let code = lines.get(lit.line - 1).map_or(String::new(), |l| l.trim().to_string());
            hits.push(Hit { file: file.to_string(), line: lit.line, word, say, text: lit.text, code });
        }
    }
    hits
}

/// Maximum number of `// words-allow: <reason>` markers across all window files (`UI`).
/// Because each exception sits on or immediately above the line that carries the literal, splitting a file or editing another file never collides.
/// 18 since b22 (it was 16, and full): one marker each for the two places that fix14_states_one_look kept on purpose and that the `Cannot` opener now sees.
/// 19 since b27: the owner's own words `Quiet 15 min` for a helper that has shown nothing for that long (whole minutes the server measured, not an `elapsed` span).
/// 21 since b873: the owner's own words `Open repository...` for the palette's command and for the quiet button of the empty window (R24: what a person pastes
/// is a repository's address, and the word is the one that GitHub and git give them); every other line of that feature says `git repository` or `project`.
/// 23 since build172 (C6): two markers for the name of the kind `hooks` in Customize, which is the agents' own word for it (the pill says `Hooks`): the palette's
/// row `Customize: hooks` and the line of the Agents page that lists the seven kinds of what an agent can use.
/// 25 since fix377: two markers for the owner's question whether a person is told that a Task makes a copy of the project (the chip of a new Task says `a copy of
/// this project, in <folder>`, and the line under its field says it once): the words that a person who has never heard of a Worktree understands, where the
/// glossary's `worktree of` would send them to the word that the question was about.
/// 26 since A1107a: one marker for the line under the row `Show agents that run outside Cursio` (`settings_ui/rail_page.rs`, `outside_about`), which says `Chats of Cursor`: the word of
/// Cursor's own product for what it shows, and the owner's own words for the row (the line is written once and the row and the search both read it).
const WORDS_ALLOW_CAP: usize = 26;
const WORDS_ALLOW_TAG: &str = "// words-allow:";

/// Extracts the reason after `// words-allow:` on `line`, if present.
fn words_allow_reason(line: &str) -> Option<&str> {
    let idx = line.find(WORDS_ALLOW_TAG)?;
    Some(line[idx + WORDS_ALLOW_TAG.len()..].trim())
}

pub(crate) fn root() -> PathBuf {
    crate::testkit::tree::root().to_path_buf()
}

/// Every source file of `UI`, as a path from the root of the crate (with `/`) and its text.
pub(crate) fn ui_sources() -> Vec<(String, String)> {
    let tree = crate::testkit::sources::by_path();
    for entry in UI.iter().filter(|entry| !entry.ends_with('/')) {
        if !tree.iter().any(|(path, _)| path == entry) {
            panic!("src/words_test.rs lists {entry} as a file of the window, and there is none: take it out of UI");
        }
    }
    // A folder of UI is every file under it, and a file of UI that is under one of its folders is there once.
    let listed = |path: &str| UI.iter().any(|entry| if entry.ends_with('/') { path.starts_with(entry) } else { path == *entry });
    tree.iter().filter(|(path, _)| listed(path) && !is_test_file(path)).map(|(path, text)| (path.to_string(), text.to_string())).collect()
}

/// Checks one source file's hits against its inline `// words-allow: <reason>` markers: returns unpardoned hits, stale/empty markers, and total marker count.
fn findings_in_file(file: &str, source: &str) -> (Vec<Hit>, Vec<String>, usize) {
    let stripped = without_test_items(source);
    let lines: Vec<&str> = stripped.lines().collect();
    let mut markers: Vec<(usize, String, bool)> = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        if let Some(reason) = words_allow_reason(line) {
            markers.push((idx + 1, reason.to_string(), false));
        }
    }
    let mut wrong = Vec::new();
    for hit in scan(file, source) {
        let mut pardoned = false;
        for (marker_line, reason, used) in &mut markers {
            if (*marker_line == hit.line || *marker_line + 1 == hit.line) && !reason.is_empty() {
                *used = true;
                pardoned = true;
            }
        }
        if !pardoned {
            wrong.push(hit);
        }
    }
    let mut stale = Vec::new();
    for (marker_line, reason, used) in &markers {
        if reason.is_empty() {
            stale.push(format!("{file}:{marker_line}: `// words-allow:` needs a reason after the colon"));
        } else if !*used {
            stale.push(format!("{file}:{marker_line}: `// words-allow: {reason}` stands on a line with no banned word: take it out"));
        }
    }
    (wrong, stale, markers.len())
}

/// The hits of every file of `UI`, with inline `// words-allow: <reason>` markers applied.
fn findings() -> (Vec<Hit>, Vec<String>, usize) {
    let mut wrong = Vec::new();
    let mut stale = Vec::new();
    let mut total_markers = 0;
    for (file, source) in ui_sources() {
        let (file_wrong, file_stale, count) = findings_in_file(&file, &source);
        wrong.extend(file_wrong);
        stale.extend(file_stale);
        total_markers += count;
    }
    (wrong, stale, total_markers)
}

#[test]
fn the_window_says_project_task_worktree_thread_automation_and_session() {
    let (wrong, _, total_markers) = findings();
    let report: Vec<String> = wrong
        .iter()
        .map(|hit| format!("{}:{}: {:?} says \"{}\"; say {} (the glossary of the window's words), or mark the line with `// words-allow: <reason>`", hit.file, hit.line, hit.text, hit.word, hit.say))
        .collect();
    assert!(report.is_empty(), "words a person must not read in the window:\n{}", report.join("\n"));
    assert!(
        total_markers <= WORDS_ALLOW_CAP,
        "UI files have {total_markers} `// words-allow:` markers, above the cap of {WORDS_ALLOW_CAP}"
    );
}

#[test]
fn every_entry_of_the_allowlist_still_has_a_word_to_allow() {
    let (_, stale, _) = findings();
    assert!(stale.is_empty(), "stale or empty `// words-allow:` markers:\n{}", stale.join("\n"));
}

/// A user-visible string of `UI` that says `thread` or `threads` in lower case as a whole word fails with the file and the line,
/// unless the line or the line above has `// words-allow: <reason>`. Identifiers, `std::thread`, probe names (`"sessions-new-thread"`),
/// search keyword lists (three or more lowercase words with no punctuation), paths, commands and dump lines (`describe`) are left out
/// by `not_read` and `read_as_prose`.
#[test]
fn thread_has_its_capital_wherever_it_names_the_form() {
    let (wrong, _, _) = findings();
    let report: Vec<String> = wrong
        .iter()
        .filter(|hit| matches!(hit.word.as_str(), "thread" | "threads"))
        .map(|hit| format!("{}:{}: {:?} says {:?}; say {} (`fix6_thread_capital`), or mark the line with `// words-allow: <reason>`", hit.file, hit.line, hit.text, hit.word, hit.say))
        .collect();
    assert!(report.is_empty(), "lowercase `thread` or `threads` in user-visible strings ({}):\n{}", report.len(), report.join("\n"));
}

#[test]
fn the_list_of_window_files_is_not_empty_and_has_prose() {
    let sources = ui_sources();
    assert!(sources.len() > 50, "the window's files: {}", sources.len());
    let prose: usize = sources.iter().map(|(_, text)| literals(&without_test_items(text)).iter().filter(|lit| !not_read(lit)).count()).sum();
    assert!(prose > 1500, "the literals that a person may read: {prose}");
}

#[cfg(test)]
mod scanner {
    use super::*;

    fn words(source: &str) -> Vec<String> {
        scan("src/x.rs", source).into_iter().map(|hit| hit.word).collect()
    }

    #[test]
    fn a_banned_word_in_what_a_control_says_is_found() {
        assert_eq!(words(r#"fn f() { div().child("Open the chat"); }"#), ["chat"]);
        assert_eq!(words(r#"fn f() { div().child(format!("{n} Chats")); }"#), ["Chats"]);
        assert_eq!(words("fn f() { tip(\"Set up hooks\"); }"), ["hooks"]);
        assert_eq!(words("fn f() { block(\"Agents over ACP\"); }"), ["ACP"]);
    }

    #[test]
    fn a_planted_word_fails_and_the_same_line_without_it_does_not() {
        assert_eq!(words(r#"fn f() { label("Archive the chat of this task"); }"#), ["chat"]);
        assert!(words(r#"fn f() { label("Archive the Thread of this task"); }"#).is_empty());
        assert_eq!(words(r#"fn f() { label("Archive the copy of this task"); }"#), ["the copy"]);
        assert!(words(r#"fn f() { label("Archive the worktree of this task"); }"#).is_empty());
    }

    #[test]
    fn the_words_the_owner_retired_are_found() {
        for (text, word) in [
            ("New chat", "chat"),
            ("Resume as chats", "chats"),
            ("Couldn't load this conversation", "conversation"),
            ("No schedules yet", "schedules"),
            ("Run a Schedule", "Schedule"),
            ("Choose a machine first", "machine"),
            ("No connection to these machines", "machines"),
            ("Into the default branch of the repository", "repository"),
            ("Open it in its working directory", "working directory"),
            ("A workspace of its own", "workspace"),
            ("The chat\u{2019}s footer", "chat"),
            ("A chat-like view", "chat"),
            ("Makes a copy of {project} from {base}", "a copy of"),
            ("Making the copy", "the copy"),
            ("Takes copies of the project", "copies of the project"),
            ("New thread", "thread"),
            ("Tools for threads", "threads"),
        ] {
            assert_eq!(words(&format!("fn f() {{ say({text:?}); }}")), [word], "{text}");
        }
    }

    #[test]
    fn the_words_the_owner_chose_are_allowed() {
        assert!(words(r#"fn f() { say("A new worktree for this task, and the worktrees of the project"); }"#).is_empty());
        assert!(words(r#"fn f() { say("Open as Thread; the Threads of this project; Thread | Terminal"); }"#).is_empty());
        assert!(words(r#"fn f() { say("New Automation, Automations and one automation run"); }"#).is_empty());
        assert!(words(r#"fn f() { say("Copy path; Copy session id; Copy the path; Copies the text"); }"#).is_empty());
        assert!(words(r#"fn f() { say("This folder is not in a git repository"); }"#).is_empty());
        assert!(words(r#"fn f() { say("Computers and sessions"); }"#).is_empty());
    }

    #[test]
    fn a_repository_is_a_project_unless_it_is_git_s_own() {
        assert_eq!(words(r#"fn f() { say("The repository is gone"); }"#), ["repository"]);
        assert_eq!(words(r#"fn f() { say("A git repository, then the repository"); }"#), ["repository"]);
        assert!(words(r#"fn f() { say("A folder with a Git repository"); }"#).is_empty());
    }

    #[test]
    fn the_old_way_of_writing_a_line_is_found() {
        assert_eq!(words(r#"fn f() { tip("Click to see all the files"); }"#), ["click to"]);
        assert_eq!(words(r#"fn f() { say("Please wait"); }"#), ["please"]);
        assert_eq!(words(r#"fn f() { say("Saved successfully"); }"#), ["successfully"]);
        assert!(words(r#"fn f() { say("Pleased to meet you; unsuccessfully is not a word here"); }"#).is_empty());
    }

    #[test]
    fn a_time_that_is_spelled_by_hand_is_found_and_one_that_comes_from_the_ladder_is_not() {
        for (text, word) in [
            ("{} min ago", "} min"),
            ("{secs}s", "}s"),
            ("waited {n} seconds", "} seconds"),
            ("{} days ago", "} days"),
            ("last seen {} ago", "} ago"),
            ("{} h {} min", "} h"),
        ] {
            assert_eq!(words(&format!("fn f() {{ say(format!({text:?})); }}")), [word], "{text}");
        }
        assert!(words(r#"fn f() { say(format!("finished {}", crate::elapsed::ago(secs))); }"#).is_empty());
        assert!(words(r#"fn f() { say(format!("waiting for {}", crate::elapsed::span(secs))); }"#).is_empty());
        assert!(words(r#"fn f() { say("An agent used it a moment ago, so it was left as it is"); }"#).is_empty());
        assert!(words(r#"fn f() { say(format!("{n} files, {} of them new", count)); }"#).is_empty());
        assert!(words(r#"fn f() { say(format!("Run `sleep {n}s` first")); }"#).is_empty());
        assert!(words(r#"fn f() { say(format!("<path d=\"M{x},{y} h{w}\"/>")); }"#).is_empty(), "markup is not a sentence");
    }

    #[test]
    fn a_button_in_title_case_is_found_and_one_in_sentence_case_is_not() {
        assert_eq!(words(r#"fn f() { widgets::button("x", "Create Branch & Commit", Kind::Primary, theme); }"#), ["Branch"]);
        assert_eq!(words(r#"fn f() { this.button(name, "Undo All", way, cx); }"#), ["All"]);
        assert_eq!(words(r#"fn f() { widgets::button("x", "Copy Request ID", Kind::Primary, theme); }"#), ["Request"]);
        assert_eq!(words(r#"fn f() { widgets::button("x", "Create branch & commit", Kind::Primary, theme); }"#), ["&"]);
        assert!(words(r#"fn f() { widgets::button("x", "Create branch and commit", Kind::Primary, theme); }"#).is_empty());
        assert!(words(r#"fn f() { widgets::button("x", "Open in Terminal", Kind::Primary, theme); }"#).is_empty());
        assert!(words(r#"fn f() { widgets::button("x", "Copy request ID", Kind::Primary, theme); }"#).is_empty());
        assert!(words(r#"fn f() { widgets::button("x", "Back to Thread", Kind::Primary, theme); }"#).is_empty());
        // A heading or a row of the palette is not a button.
        assert!(words(r#"fn f() { heading("Active Automations and Next Up"); }"#).is_empty());
    }

    /// The window's words are asked for through `tr!` and its kin (`i18n.rs`); wrapping a text must not make the lint blind to it.
    #[test]
    fn a_text_inside_tr_is_read_as_it_was_and_a_bad_button_word_inside_it_is_still_found() {
        assert_eq!(words(r#"fn f() { div().child(tr!("Open the chat")); }"#), ["chat"]);
        assert_eq!(words(r#"fn f() { div().child(tr_f!("{n} Chats", n = n)); }"#), ["Chats"]);
        assert_eq!(words(r#"fn f() { div().child(tr_n!(n, "{n} chat", "{n} chats")); }"#), ["chat", "chats"]);
        assert_eq!(words(r#"fn f() { say(tr_const!("Click to see all the files")); }"#), ["click to"]);
        // The macro is not a name of the chain: a button's label is still the button's, whatever wraps it.
        assert_eq!(words(r#"fn f() { widgets::button("x", tr!("Create Branch & Commit"), Kind::Primary, theme); }"#), ["Branch"]);
        assert_eq!(words(r#"fn f() { this.button(name, tr_f!("Undo All {n}", n = n), way, cx); }"#), ["All"]);
        assert!(words(r#"fn f() { widgets::button("x", tr!("Create branch and commit"), Kind::Primary, theme); }"#).is_empty());
        assert!(words(r#"fn f() { heading(tr!("Active Automations and Next Up")); }"#).is_empty());
        // What is not read stays not read: a line of a log, whatever wraps it.
        assert!(words(r#"fn f() { println!("{}", tr!("Open the chat")); }"#).is_empty());
        assert!(words(r#"fn f() { tr!("Open the Thread"); }"#).is_empty());
    }

    #[test]
    fn a_text_knows_the_macro_that_holds_it_and_the_place_of_its_argument() {
        let source = r#"fn f() { a(tr!("one")); b(tr_f!("two {x}", x = "not a text")); c(tr_n!(n, "three", "four", "five", name = "six")); d(tr_const!("seven")); e("eight"); }"#;
        let found: Vec<(String, Option<(&str, usize)>)> = literals(source).into_iter().map(|lit| (lit.text, lit.wrapped)).collect();
        assert_eq!(
            found,
            [
                ("one".to_string(), Some(("tr!", 0))),
                ("two {x}".to_string(), Some(("tr_f!", 0))),
                ("not a text".to_string(), None),
                ("three".to_string(), Some(("tr_n!", 1))),
                ("four".to_string(), Some(("tr_n!", 2))),
                ("five".to_string(), Some(("tr_n!", 3))),
                ("six".to_string(), None),
                ("seven".to_string(), Some(("tr_const!", 0))),
                ("eight".to_string(), None),
            ]
        );
        // A text that goes through a function on its way (`os_words::system_words` says Mac or PC) is the text of the macro that is inside.
        let nested = literals(r#"fn f() { a(tr!(system_words(tr_const!("No agent found")))); }"#);
        assert_eq!(nested.len(), 1);
        assert_eq!(nested[0].wrapped, Some(("tr_const!", 0)));
        assert_eq!(nested[0].chain, ["system_words", "a"]);
    }

    #[test]
    fn an_error_that_opens_with_a_code_is_found_and_one_that_says_what_happened_is_not() {
        for (text, code) in [("error: boom", "error"), ("Error: {}", "Error"), ("-32603: Internal error", "-32603"), ("ENOENT: no such file", "ENOENT")] {
            assert_eq!(words(&format!("fn f() {{ say({text:?}); }}")), [code], "{text}");
        }
        assert!(words(r#"fn f() { say("The Thread did not open"); }"#).is_empty());
        assert!(words(r#"fn f() { say("Exit code 3 is what it said"); }"#).is_empty());
        assert!(words(r#"fn f() { say("Error handling is in Settings"); }"#).is_empty());
    }

    #[test]
    fn could_not_is_not_how_an_error_begins() {
        assert_eq!(words(r#"fn f() { say("Could not save the file"); }"#), ["could not"]);
        assert_eq!(words("fn f() { say(\"Couldn't load this Thread\"); }"), ["couldn't"]);
        assert!(words(r#"fn f() { say("The file did not save"); }"#).is_empty());
        assert!(words(r#"fn f() { say("The agent could not load this session"); }"#).is_empty());
    }

    #[test]
    fn cannot_is_not_how_an_error_begins_either() {
        assert_eq!(words(r#"fn f() { say("Cannot read its list"); }"#), ["cannot"]);
        assert_eq!(words("fn f() { say(\"Can't reach the computer\"); }"), ["can't"]);
        assert_eq!(words(r#"fn f() { say(format!("Cannot reconnect to {machine}: {short}.")); }"#), ["cannot"]);
        assert!(words(r#"fn f() { say("The agent cannot load this session"); }"#).is_empty());
        assert!(words(r#"fn f() { say("The computer can't be reached"); }"#).is_empty());
        assert!(words(r#"fn f() { say("Cannon fire"); }"#).is_empty(), "a word that only begins alike");
        assert!(
            words(r#"fn f() { say("cannot read config.toml: it is not there"); }"#).is_empty(),
            "the lower-case piece of io_words goes after a colon and is not how a sentence begins"
        );
    }

    #[test]
    fn a_word_that_only_looks_like_a_banned_one_is_left_alone() {
        assert!(words(r#"fn f() { say("A webhook, a hookup and a Copy button; chatty and the scheduler are other words"); }"#).is_empty());
        assert!(words(r#"fn f() { say("The cow jumped; acp is a verb of the command line"); }"#).is_empty());
        assert!(words(r#"fn f() { say("Scheduled for tonight; a machinery of words"); }"#).is_empty());
    }

    #[test]
    fn what_a_person_never_reads_is_left_alone() {
        // names of controls, keys, key contexts, search words, commands, patterns
        assert!(words(r#"fn f() { probe::named(div(), || "sessions-new-chat".into()); }"#).is_empty());
        assert!(words(r#"fn f() { probe::named(div(), || format!("tsp-ask-{}", at)); }"#).is_empty());
        assert!(words(r#"fn f() { KeyBinding::new("cmd-k", Open, Some("Workspace")); }"#).is_empty());
        assert_eq!(words(r#"fn f() { row("Chats", "chat chats thread talk conversation"); }"#), ["Chats"]);
        assert!(words(r#"const KEYS: &str = "chat chats schedule schedules conversation machine repository";"#).is_empty());
        assert!(words(r#"fn f() { run("cursio schedule list [--json]"); }"#).is_empty());
        assert!(words(r#"fn f() { match name { "chat" => 1, _ => 2 } }"#).is_empty());
        assert!(words(r#"fn f() { if kind == "Hooks" { go() } }"#).is_empty());
        // a line of a dump for the scripts ends with a newline
        assert!(words("fn f() { out.push_str(\"  machine note: {note}\\n\"); }").is_empty());
        assert_eq!(words("fn f() { out.push_str(\"  machine note: {note}\"); }"), ["machine"]);
        assert!(words(r#"fn f() { eprintln!("Hooks are set up in {}", dir); }"#).is_empty());
    }

    #[test]
    fn names_placeholders_and_commands_inside_a_sentence_are_not_words() {
        assert!(words(r#"fn f() { say(format!("  {}: {}, {hooks}{button}\n", a, b)); }"#).is_empty());
        assert!(words(r#"fn f() { say("worktree_dir is a whole path, or begins with ~/"); }"#).is_empty());
        assert!(words(r#"fn f() { say("chat_tools is a key; [[schedule]] and --machine are written as they are"); }"#).is_empty());
        assert!(words(r#"fn f() { say("It has a setup command in .cursio/worktree.toml; pass --cow to run it"); }"#).is_empty());
        assert!(words(r#"fn f() { say("Run `cursio hooks install claude` to set it up by hand"); }"#).is_empty());
        assert_eq!(words(r#"fn f() { say("The hooks, chat and ACP are gone."); }"#), ["hooks"]);
    }

    #[test]
    fn comments_attributes_and_tests_are_not_the_window() {
        assert!(words("// the chat\n/// Set up hooks\n/* ACP */\nfn f() {}").is_empty());
        assert!(words("#[cfg(feature = \"gui\")]\nfn f() {}\n#[doc = \"Chat\"]\nfn g() {}").is_empty());
        assert!(words("fn f() {}\n#[cfg(test)]\nmod tests {\n    fn t() { say(\"Set up hooks\"); }\n}\n").is_empty());
        assert!(
            words("fn f() {}\n#[cfg(all(test, feature = \"offscreen\"))]\nmod tests {\n    fn t() { say(\"Set up hooks\"); }\n}\nfn g() {}\n").is_empty(),
            "a test module that needs the kit's test context is a test too"
        );
        assert_eq!(words("#[cfg(test)]\nmod tests {\n    fn t() {}\n}\nfn g() { say(\"Set up hooks\"); }\n"), ["hooks"]);
    }

    #[test]
    fn a_line_is_found_where_it_is() {
        let hits = scan("src/x.rs", "fn f() {\n    let a = 1;\n    say(\"The chat is gone\");\n}\n");
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].line, hits[0].file.as_str()), (3, "src/x.rs"));
        assert_eq!(hits[0].code, "say(\"The chat is gone\");");
    }

    #[test]
    fn strings_with_escapes_raw_strings_and_continuations_are_read() {
        assert_eq!(words("fn f() { say(\"A \\\"quoted\\\" chat\"); }"), ["chat"]);
        assert_eq!(words("fn f() { say(r#\"A \"raw\" chat\"#); }"), ["chat"]);
        assert_eq!(words("fn f() { say(\"The cha\\\n            t is made; a chat\"); }"), ["chat"]);
        assert_eq!(words("fn f<'a>(x: &'a str) -> char { let c = 'x'; let d = '\\''; let e = '\u{b7}'; say(\"The chat\"); c }"), ["chat"]);
    }

    #[test]
    fn inline_words_allow_markers_pardon_marked_lines_and_flag_unmarked_or_stale_ones() {
        let unmarked = "fn f() {\n    say(\"Open the chat\");\n}\n";
        let (wrong, stale, count) = findings_in_file("src/x.rs", unmarked);
        assert_eq!(wrong.len(), 1);
        assert!(stale.is_empty());
        assert_eq!(count, 0);

        let marked_same_line = "fn f() {\n    say(\"Open the chat\"); // words-allow: legacy key\n}\n";
        let (wrong, stale, count) = findings_in_file("src/x.rs", marked_same_line);
        assert!(wrong.is_empty());
        assert!(stale.is_empty());
        assert_eq!(count, 1);

        let marked_above = "fn f() {\n    // words-allow: legacy key\n    say(\"Open the chat\");\n}\n";
        let (wrong, stale, count) = findings_in_file("src/x.rs", marked_above);
        assert!(wrong.is_empty());
        assert!(stale.is_empty());
        assert_eq!(count, 1);

        let stale_marker = "fn f() {\n    // words-allow: legacy key\n    say(\"Open the Thread\");\n}\n";
        let (wrong, stale, count) = findings_in_file("src/x.rs", stale_marker);
        assert!(wrong.is_empty());
        assert_eq!(stale.len(), 1);
        assert_eq!(count, 1);

        let empty_reason = "fn f() {\n    say(\"Open the chat\"); // words-allow:   \n}\n";
        let (wrong, stale, _) = findings_in_file("src/x.rs", empty_reason);
        assert_eq!(wrong.len(), 1);
        assert_eq!(stale.len(), 1);

        let tmp = std::env::temp_dir().join(format!("cursio_words_allow_test_{}.rs", std::process::id()));
        std::fs::write(&tmp, unmarked).expect("write temp file");
        let (wrong, stale, _) = findings_in_file("src/tmp.rs", &std::fs::read_to_string(&tmp).expect("read temp file"));
        assert_eq!(wrong.len(), 1);
        assert!(stale.is_empty());
        std::fs::write(&tmp, stale_marker).expect("write temp file");
        let (wrong, stale, _) = findings_in_file("src/tmp.rs", &std::fs::read_to_string(&tmp).expect("read temp file"));
        let _ = std::fs::remove_file(&tmp);
        assert!(wrong.is_empty());
        assert_eq!(stale.len(), 1);
    }
}

/// A "not found" or a "failed" with no next step leaves a person where they were (build262: a Browser that failed in silence, an agent that is not installed and
/// says no more, an editor that is not there and says no more). So a function of the window that says that something is missing or has failed is named
/// `*_missing_words` or `*_failed_words` and says its way on through `io_words::with_next`: a button's name, a line to paste, a place in Settings. This reads the
/// source for it. The older functions that keep the names they had are in `SITES` and are looked for by name; `ALLOWED` is the table of the ones that are named so
/// and have no way on, with the reason, and it only shrinks.
#[cfg(test)]
mod next_step {
    use super::*;

    /// A function named `*_missing_words` or `*_failed_words` that may say its sentence with no way on: file, function, why. It only shrinks.
    const ALLOWED: &[(&str, &str, &str)] = &[
        ("src/acp/engine/session.rs", "session_missing_words", "the words are read by the state card of a Thread that did not open (`chat_states`), which shows the ways on: the agent's own screen, and a new Thread"),
        ("src/acp/omp_rpc.rs", "replay_failed_words", "a note in a Thread that goes on by itself from what omp remembers: there is nothing to do next"),
        ("src/acp/omp_rpc.rs", "switch_failed_words", "a note in the Thread that stays where it was: the row of the Sessions panel that asked for the switch is still there to press again"),
    ];

    /// The most that `ALLOWED` may hold.
    const ALLOWED_CAP: usize = 3;

    /// The functions that say a first-hour "no" and keep the names they had: each must say its way on through `with_next`. A new one is named by the rule and needs no row.
    const SITES: &[(&str, &str)] = &[
        ("src/workspace/agent_switch.rs", "agent_missing_words"),
        ("src/workspace/update_window.rs", "update_failed_words"),
        ("src/editor.rs", "absent"),
        ("src/editor.rs", "nobody"),
        ("src/editor.rs", "failed"),
        ("src/editor.rs", "not_connected"),
        ("src/chat_ui/side/offer.rs", "folder_missing_words"),
        ("src/workspace/handoff.rs", "session_file_missing_words"),
        ("src/workspace/handoff.rs", "hand_off_failed_words"),
        ("src/chat_ui/thread_refs.rs", "thread_failed_words"),
    ];

    /// Every source file of the crate that is not a test file, with its text.
    fn sources() -> Vec<(String, String)> {
        let tree = crate::testkit::sources::by_path();
        tree.iter().filter(|(rel, _)| !is_test_file(rel) && !rel.ends_with("_test.rs")).map(|(rel, text)| (rel.to_string(), text.to_string())).collect()
    }

    /// Where the `{` that closes the one at `open` is, skipping what is inside strings, characters and comments.
    fn close_of(text: &str, open: usize) -> Option<usize> {
        let bytes = text.as_bytes();
        let (mut depth, mut at) = (0usize, open);
        while at < bytes.len() {
            match bytes[at] {
                b'/' if bytes.get(at + 1) == Some(&b'/') => {
                    while at < bytes.len() && bytes[at] != b'\n' {
                        at += 1;
                    }
                    continue;
                }
                b'/' if bytes.get(at + 1) == Some(&b'*') => {
                    at += 2;
                    while at + 1 < bytes.len() && !(bytes[at] == b'*' && bytes[at + 1] == b'/') {
                        at += 1;
                    }
                    at += 2;
                    continue;
                }
                b'"' => {
                    at += 1;
                    while at < bytes.len() && bytes[at] != b'"' {
                        at += if bytes[at] == b'\\' { 2 } else { 1 };
                    }
                }
                // A character such as '{' or '\n' is skipped whole; a lifetime has no closing quote two places on and is left alone.
                b'\'' if bytes.get(at + 1) == Some(&b'\\') => {
                    at += 2;
                    while at < bytes.len() && bytes[at] != b'\'' {
                        at += 1;
                    }
                }
                b'\'' if bytes.get(at + 2) == Some(&b'\'') => at += 2,
                b'{' => depth += 1,
                b'}' => {
                    depth = depth.checked_sub(1)?;
                    if depth == 0 {
                        return Some(at);
                    }
                }
                _ => {}
            }
            at += 1;
        }
        None
    }

    /// The functions of `source` (test items left out) whose names `keep` takes: the name, the line of its `fn`, and its body.
    fn bodies(source: &str, keep: &dyn Fn(&str) -> bool) -> Vec<(String, usize, String)> {
        let text = without_test_items(source);
        let bytes = text.as_bytes();
        let mut found = Vec::new();
        let mut from = 0;
        while let Some(at) = text[from..].find("fn ") {
            let start = from + at;
            from = start + 3;
            if start > 0 && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_') {
                continue;
            }
            let name: String = text[start + 3..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            if name.is_empty() || !keep(&name) {
                continue;
            }
            // The body opens at the first `{` after the signature; a declaration with no body ends at a `;` first.
            let mut square = 0usize;
            let mut open = None;
            for (ix, byte) in text.bytes().enumerate().skip(start + 3 + name.len()) {
                match byte {
                    b'[' => square += 1,
                    b']' => square = square.saturating_sub(1),
                    b';' if square == 0 => break,
                    b'{' => {
                        open = Some(ix);
                        break;
                    }
                    _ => {}
                }
            }
            let Some(open) = open else { continue };
            let Some(close) = close_of(&text, open) else { continue };
            found.push((name, text[..start].matches('\n').count() + 1, text[open..=close].to_string()));
        }
        found
    }

    fn named_so(name: &str) -> bool {
        name.ends_with("_missing_words") || name.ends_with("_failed_words")
    }

    #[test]
    fn a_function_that_says_something_is_missing_or_failed_has_its_next_step() {
        let mut bad = Vec::new();
        let mut seen = 0;
        let mut used = vec![false; ALLOWED.len()];
        for (file, source) in sources() {
            for (name, line, body) in bodies(&source, &named_so) {
                seen += 1;
                if let Some(row) = ALLOWED.iter().position(|(allowed, function, _)| *allowed == file && *function == name) {
                    used[row] = true;
                    continue;
                }
                if !body.contains("with_next(") {
                    bad.push(format!("{file}:{line}: `{name}` says that something is missing or has failed and has no next step: say it through `io_words::with_next(what, next)`"));
                }
            }
        }
        assert!(bad.is_empty(), "a no with no next step:\n{}", bad.join("\n"));
        assert!(seen >= 6, "the scan found {seen} functions named so: it reads the sources wrong");
        let stale: Vec<String> = ALLOWED.iter().zip(&used).filter(|(_, used)| !**used).map(|((file, function, _), _)| format!("{file}: {function}")).collect();
        assert!(stale.is_empty(), "rows of ALLOWED for functions that are not there any more: take them out\n{}", stale.join("\n"));
        assert!(ALLOWED.len() <= ALLOWED_CAP, "ALLOWED only shrinks: it has {} rows, the cap is {ALLOWED_CAP}", ALLOWED.len());
    }

    #[test]
    fn the_first_hour_nos_that_keep_their_old_names_say_their_next_step_too() {
        let all = sources();
        for (file, name) in SITES {
            let Some((_, source)) = all.iter().find(|(path, _)| path == file) else { panic!("{file} is in SITES and is not there") };
            let found = bodies(source, &|candidate| candidate == *name);
            assert!(!found.is_empty(), "{file}: `{name}` is in SITES and is not there any more: take it out, or say where it went");
            for (_, line, body) in found {
                assert!(body.contains("with_next("), "{file}:{line}: `{name}` says a no and has lost its next step: say it through `io_words::with_next`");
            }
        }
    }

    #[test]
    fn the_scan_finds_a_body_whatever_braces_the_strings_and_comments_hold() {
        let source = r##"
pub fn one_missing_words(what: &str) -> String {
    // a stray { in a comment, and a char '{' and a string with one: "{"
    let open = '{';
    format!("{what} is not there {{ {open} }}")
}
fn two_failed_words() -> String { crate::io_words::with_next("a", "b") }
#[cfg(test)]
fn three_failed_words() -> String { String::new() }
trait Words { fn four_missing_words(&self) -> String; }
fn five() -> String { String::new() }
"##;
        let found = bodies(source, &named_so);
        let names: Vec<&str> = found.iter().map(|(name, _, _)| name.as_str()).collect();
        assert_eq!(names, ["one_missing_words", "two_failed_words"], "a test item and a declaration with no body are left out");
        assert!(!found[0].2.contains("with_next(") && found[1].2.contains("with_next("));
        assert!(found[0].2.trim_end().ends_with('}') && found[0].2.contains("{open}"), "the whole body, to its own closing brace: {}", found[0].2);
        assert_eq!(found[0].1, 2, "the line of its `fn`");
    }
}

/// What keeps the language layer whole (`i18n.rs`), so that a table of another language is never at odds with the code and a screen that has been converted does not slide back:
/// the rows of `i18n/ru.tsv` against the texts the code asks for, the holes of a `tr_f!` and a `tr_n!` against their arguments, the glossary's words in the words of a row, and the
/// English of the window that is not yet asked for through `tr!` (it only falls: a new text of a window file is written through `tr!` from the start).
#[cfg(test)]
mod translations {
    use super::*;
    use crate::i18n::{self, Row};
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::OnceLock;

    /// The words of Russian, as the program reads them.
    const RU: &str = include_str!("../i18n/ru.tsv");

    /// The window's own names and the words that the Russian window says for them (the owner's glossary of the Russian interface, approved on 2026-11-25): the English name, its word in the
    /// nominative, and the stems by which that word is known in every case and number. A word of the name has one entry of the stems (`Рабочее дерево` has two); the stems that a word
    /// has when none of them is in every form stand with a bar between them (`доск|досок`: the board of a sentence and the boards of a count). `Терминал` is the ordinary word and was
    /// never asked. A name in a text is said by the words of its row in this Russian word, in the case and the number that the sentence needs, and never in its English one.
    const GLOSSARY: &[(&str, &str, &[&str])] = &[
        ("Thread", "Тред", &["тред"]),
        ("Terminal", "Терминал", &["терминал"]),
        ("Worktree", "Рабочее дерево", &["рабоч", "дерев"]),
        ("Automation", "Автоматизация", &["автоматизаци"]),
        ("Project", "Проект", &["проект"]),
        ("Session", "Сессия", &["сесси"]),
        ("Manager", "Менеджер", &["менеджер"]),
        ("Board", "Доска", &["доск|досок"]),
        ("Pane", "Панель", &["панел"]),
        ("Computer", "Компьютер", &["компьютер"]),
        ("Task", "Задача", &["задач"]),
        ("Folder", "Папка", &["папк|папок"]),
    ];

    /// The rows of the plan's table (the survey of the window's texts, by area), in the order the plan lists them, and how many English texts of the window each still has outside
    /// `tr!` (`bare_in`). The numbers only go down, and a test fails both ways, as `accent_rules` does: a text that is added to a window file is written through `tr!`, and
    /// a text that has been wrapped, or taken out, lowers its row to what is left. A row that is at 0 stays at 0. The Welcome's main page is the one screen that
    /// has been converted so far.
    /// r286 raised five rows at the merge, by what fifteen workers wrote in the same round before the layer was there (Workspace +15, Settings +36, Thread +58, Other +2,
    /// Rail +7: 118 texts, `b1898` brings them through `tr!` and lowers the rows to 2567, 1883, 1227, 918 and 353 again).
    /// r287 raised two rows at the merge by what the workers of that round wrote in the same way (Workspace +3, Thread +22: `b1898` takes them too) and a text of the
    /// Rail, Manager and Board that was wrapped lowers its row by 8, to 352.
    /// r289 raised three rows at the merge by what the workers of that round wrote before they were told the rule (the Windows login item, shortcut and tray lines
    /// and the cards of the vendors: Workspace +6, Settings +4, Other window files +21, 31 texts (the gate of the mend read 941, one text less than the first count); `b1898` takes them too and lowers the rows again).
    /// The new tab page, drawn from one table of numbers (`design56_new_tab_modern`), leaves two English texts fewer in the Thread's files: its row is lowered by 2, to 1305.
    /// r290 raised two rows at the merge by what the workers of that round wrote before they were told the rule (the git depth pack's stashes, tags and file history in the
    /// Changes panel's `ship_*` files and the file menu: Workspace +50; one text in the Thread's files: Thread +1); `b1898` takes them too and lowers the rows again.
    /// r294 raised the Thread row by 1 at the merge, by what the workers of that round wrote before they were told the rule (the agent tabs of the model menu, `agent_tabs.rs` and
    /// `model_menu/tabs_view.rs`: `Search agents`, `Add an agent`, `More agents`); `b1898` takes it too and lowers the row again.
    /// fix434 put the sentences of the rows `Sidebar swipe` and `Auto-hide the tab list`, and the title of the second, through `tr!`: Settings goes from 1923 to 1916 (the scanner of this file said so).
    /// `design61_sessions_one_column` (his A904, way C) lowered Workspace by one: the funnel's `Show archived` and the group's `Show N more` are written through `tr!`
    /// from the start, and the row `All folders` of the group's foot went with the funnel's two places. It stood at 2583 on its own tree; at the merge it takes that one off the 2640 that r289 and r290 left, so the row reads 2639.
    /// `build314_files_panel_opposite_edge` (his A914e) wrote the sentence of the row `Tab list side` through `tr!` (it now says where Files and Changes go) and lowered Settings by one.
    /// It stood at 1918 on its own tree; at the merge it takes that one off the 1916 that r289 and fix434 left, so the row reads 1915.
    /// `fix459_head_menus_one_meaning` (his A949c) took the line `Keep with project` out of the menu of a tab (`src/workspace/sidebar.rs`): Workspace goes from 2639 to 2638.
    /// `build328_live_line_says_what_it_knows` (his A949a) took the bare `"Thinking"` of the live line's words out of `live_line.rs` (the line now says the words of the thought's own
    /// row, and the one text that stays there is a `tr_const!`): Thread goes from 1300 to 1299 (the scanner of this file said so).
    /// `design62_blocks_cards_look` (his A949e) made the foot of the update list one faint line, `Looked 3 min ago`, written through `tr_f!`; the three bare texts it was made of
    /// (`New models often need the latest version.`, `Looked ... .` and `Settings, About turns the look off.`) are gone: Workspace goes from 2638 to 2635.
    /// The foot of the field as the owner's A959 draws it writes its words through `tr!` and took the bare English of the old bar (the footer's tips, the plus's tip, the way to the end's words
    /// `Latest` and `{n} new`) out of `src/chat_ui`: Thread goes from 1299 to 1295 (it was 1300 to 1296 on the tree that pack was written on; the other two lowerings above are not its own).
    /// `design65_right_panel_files_changes` (his A949j) took the foot of the Files panel away (its hint `Click a file to read it` and the one of the empty folder `Make a file to start` went with it:
    /// the tools are in the head, and an empty folder says `Nothing here yet`) and, with the Changes half of the pack (the head of a group is a row of its own, a clean branch says `No changes`
    /// and its name), three more texts that were bare: on its own tree Workspace goes from 2638 to 2632 (the scanner of this file said so); at the rebase onto the landing of
    /// `design62_blocks_cards_look` it takes those six off the 2635 that that one left, so the row reads 2629.
    /// `build_tab_list_one_row_setting` (his A980b) took the rows `Sidebar swipe` and `Auto-hide the tab list` off the Appearance page and put ONE row, `Tab list`, in their place, its title and its sentences
    /// written through `tr!` from the start: the two bare titles and the texts of the old rows are gone, Settings goes from 1915 to 1909 (the code of this file's scanner, run over the tree, said so).
    /// The words that say where a command of the agent's screen is (`chat_offer::away_words_by`, b2393) are asked for through `tr_f!` now, with the way to the screen that they name:
    /// the one bare sentence that they were is gone and no bare one takes its place: Thread goes from 1295 to 1294 (the scanner of this file said so).
    /// `build_helpers_one_box_no_sign` (his A991c, A991d, A992b) took the sign of a branch off the helpers and said the Manager's count in words through `tr_n!`, and made the
    /// `Open` and `Stop` of a helper's row two pictures with their tips asked for through `tr!`: the bare texts that stood there are gone, Workspace goes from 2629 to 2627 and
    /// Rail, Manager, Board from 356 to 352 (the scanner of this file said so).
    /// `b2160` (the agent's first message goes at once, and only its first request to the window waits for the start's snapshot) took the code that held the message out of
    /// `acp/engine/keep.rs` and `turns.rs` and wrote the one answer it gives to a request given up in `acp/wire.rs`, not in a file of the window: Other window files goes from 941 to 940 (the scanner of this file said so).
    /// The merge of the batch `settle_batch_1118q7` (2026-11-19) brought three things that no one of its workers saw alone, and the scanner of this file found them in the union: the two
    /// sentences under the head of the card of a pane's programs (`workspace/proc_card.rs`, `head_words`, b2647) were bare and are asked for through `tr!` now, and the row of the Workspace
    /// is 2627 to 2626; the three refusals of a hunk that names a place outside the folder (`chat_tools::resolve_hunk_path`, one of them new with cf2295768) were one sentence written
    /// three times and are one function (`outside_the_folder`) now: the Thread is 1294 to 1293; and the sample sentences of five files `hostile_fourth.rs` that stood in the folders of the code
    /// (`chat_ui/turn`, `govern`, `pictures`, `chat_tools`, `osc`) were counted as the window's words (18 texts of the Thread) because the name of a test file is `*_tests.rs`, which `is_test_file`
    /// knows: they are `hostile_fourth_tests.rs`, and no row owes anything for them.
    /// The card of a review that failed says the sentence that the Thread's own failure card says where its table knows the words (`reviewer::run::failed_words`): the bare `it failed` that it said
    /// instead is gone and no bare one takes its place: Thread goes from 1294 to 1293 (the scanner of this file said so).
    /// The row `Empty Thread background` (b2636) makes its five choices from the list of `chat_ui::backdrops`, whose names are asked for through `tr!`, in place of the two bare words
    /// `Glyphs` and `Off` of the old track: Settings goes from 1909 to 1907 (the scanner of this file said so).
    /// The heads of the parts of the `/` menu that the agent's screen has (`Agent`, `In terminal`, `Commits`, `Branches`) and the note of a row that has no screen to go to
    /// (`Not available in a Thread`) are asked for through `tr!` (`chat_offer.rs`, b2593): Thread goes from 1294 to 1289 (the scanner of this file said so).
    /// The words of the commands of the window's own (`/plan`, `/fast`, `/new`: `chat_ui/slash.rs`) and the refusals of the side question (`chat_ui/side/slot.rs`, `workspace/forms.rs`) are
    /// asked for through `tr!` too (b2590): Workspace goes from 2629 to 2627, Thread from 1289 to 1282 (the scanner of this file said so).
    /// b2608 (the page of macOS permissions) raised Other window files by one, from 941 to 942: `macos.rs` asks the runtime for the class `UNUserNotificationCenter`, whose answer
    /// is how macOS stands towards banners. It is the name of an Apple class and no text of the window, so no `tr!` can hold it; the scanner counts the C string of a class
    /// lookup, as it counts the seven that stand in the same file already (`NSGlassEffectView`, `NSData`, `NSSound`, `SMAppService`). The page's own words, and the three addresses
    /// of System Settings that it opens (they stand in `screen.rs` with the two that the screen tools open), add nothing.
    /// The row that says which key sends (b2783) took the three bare texts of the tip of a send button (`Send` and `New line` of the rows that say the keys, and the `New line` of the
    /// row that a send button with nothing at work says) into one `tr_const!` and `tr!` calls in `chat_ui/send_ways.rs`: the Thread goes from 1280 to 1277 where the pack met the batches (it was 1293 to 1290 before) (the scanner of this file said so).
    /// `pack_cards_text_walls_1119` (his A1013d, 2026-11-19) took the bare line out from under the buttons of a browser that was chosen and is not there (`workspace/browser_view.rs`, `NO_BROWSER_CHOSEN`: it said what the
    /// button `Use the one Cursio finds` says), and no bare one takes its place: Workspace goes from 2623 to 2622 (the scanner of this file said so).
    const BARE_ENGLISH: [(&str, usize); 7] = [
        // Lowered by 1 where the four agent cards met the Q8 and Q9 batches (settle_batch_1118q9, the scanner of this file said so): 2624 to 2623; and by 1 more with the line of a browser that is not there
        // (`pack_cards_text_walls_1119`, his A1013d): 2622; and by 1 more with the tip `New Thread` that the plus of the Sessions head wore, gone with the plus (`fix_sessions_head_close_1120`, his A1028,
        // the cross that takes its place has its tip through `tr!`): 2621; and by 2 more with the tips of `Select an element` (`pack_browser_head_picker_m`, his A1039c and A1041a): the two bare lines of
        // the old hints (`Point at an element of the page...` and `Open a Thread in this tab...`) are gone, and what the button, the foot and the `...` say in their place is asked for through `tr_const!`
        // and `tr!`, with no bare English prefix added to tell the foot's lines (they are told by their words in the window's language): 2619.
        // and by 1 more with the line that says a task was archived (`workspace/card/session_rows.rs`, b3077: it is asked for through `tr!` now, and the line that the group of the list says in its place is
        // asked for too): 2618.
        // Lowered by 504 where the first slice of the Workspace files was put behind the language layer (`i18n_workspace_a`, his A1033: 38 files, `app` and `catalogue`, the files, the import, the projects, the quick
        // entry, the shell and its parts, the strips, the view, and the bar and the browser of the workspace): 698 texts were listed, 504 are asked for through `tr!`, `tr_f!`, `tr_n!` and `tr_const!` now, and 194 stay bare
        // on purpose (names that a machine reads, the lines of a log or of a dump, what `cursio project` answers to an agent, the notices of the browser that `is_info_notice` knows by their English): 2619 to 2115 with the 3 texts of the old tab strip left out (the
        // scanner of this file said so).
        // scanner of this file said so). The six slices of his A1033 met as one over main of 2026-11-22 (`dc38edd0c`, `orb_i18n_batch`) and the scanner says 2118: the 3 texts that the slice
        // left out are in the files that main has now, and bare; the row is the true number, 501 under main's 2619.
        // Lowered by 1 with the hover card of an earlier session (`workspace/card/session_facts.rs`, b3371): the bare sentence `In {folder}.` that the row's tip said by itself is one of the facts of
        // the card now, asked for through `tr_f!`, and so are the card's other lines: 2117 to 2116 (the scanner of this file said so).
        // Lowered by 6 where the sheet of Customize View said its tab style in bare words (`Horizontal`, `Vertical` and `Vertical, hides when not in use`, each in the list and in the line of facts, b3181: the
        // four places of the tabs and the rule line are asked for through `tr!` and `tr_f!` now): 2117 to 2111 (counted by the rules of this file's scanner; the new row of `NOT_HEARD` adds none, a name and a
        // reason that the scanner does not read as prose, like the rows beside it).
        // The two lowerings above met in one batch (2117 to 2116 and 2117 to 2111 are 1 and 6 of the same row): 2117 less 7 is 2110, the row as the sum of both (the scanner of this file says the true number
        // when the table is run; the Quick Look row of the keys adds no bare text to this area).
        // Mended to the new fact (the stacked batch of the wave, 2026-11-23): the scanner of this file says 2115, 5 more than the sum above: the packs that met in the batch brought five bare texts of the area
        // (the line of a Task's setup that did not end well, `Worktree removed` and its variant with the words, `Into {base}` among them) that nobody asked for through `tr!`; the row is the true number, 2 under main's 2117.
        // Lowered by 1 more where the row of an agent that has not answered yet lost its word (b3707: a grey bar stands where its words will, and the bare line is gone from the code): 2115 to 2114 (the
        // scanner of this file says the true number when the table is run).
        // Lowered by 2 where a key with a sign in it is no English any more (`is_chord`, b3823): two chords of the files of the Workspace that the scanner took for prose; the scanner of this file said so: 2114 to 2112.
        // Lowered by 8 where the lines of the foot of the Browser got their kinds (b3813): the eight English beginnings that `is_info_notice` read to tell a line of information from a refusal are gone with it,
        // and nothing bare takes their place (whoever says a line says its kind with it): 2112 to 2104 on the stack (counted by the rules of this file's scanner, which says the true number when the table is run).
        // Lowered by 10 where the panel at the left of the panes went (his A1089a): the words of its own rows, foot and menus that no row of the list says; the scanner of this file says the true number: 2104 to 2094.
        // Lowered by 1 where the entry `Open in NAME` of the Files menu is asked for through `tr_f!` as the door's own title is (`workspace/menus.rs`, b4077): 2094 to 2093 (the scanner of this file says the true number).
        // Raised by 4 and lowered by 1 where the packs of the stack came in: three messages of the asserts of the dictation dot's breath (`hud.rs`) and one word of the Mac's table of keys
        // (`keymap/reserved/switches.rs`) are read as prose by the scanner of this file, and a line of the Files menu (`menus.rs`) is gone: 2093 to 2096.
        // Lowered by 1 where the line of the tab's menu that mutes a tab takes its words from the palette's command (Mute tab, b4152) and no longer says them bare: 2094 to 2093 on the stack with the line above (the scanner of this file said so).
        // Lowered by 1 where the notice that a window of another computer gives for the recent paths was a bare constant and is asked for through `tr_f!` now, with the one word for the computer: 2094 to 2093 on the stack with the line above.
        // Lowered by 653 where the second slice of the Workspace files was put behind the language layer (`i18n_workspace_b`, his A1033: 51 files in four groups, the Sessions card and its preview,
        // the ship view and its parts, the cards and bars of the workspace, the Files panel and its choices, the forms, the asks of git and the floating panes): 737 texts were listed, 653 are asked for
        // through `tr!`, `tr_f!`, `tr_n!` and `tr_const!` now, and 84 stay bare on purpose, being no text of a window (the words that an agent is given on its own line, the names of editors and of
        // variables of the environment, the contexts of the keymap, the shell lines that resume or fork an agent, the lines of a dump or a log that a script or a person reads in a file, the code that
        // a plugin's failure is known by): 2104 to 1451 (the scanner of this file said so).
        // On the stack, where the panel at the left of the panes was already gone, 8 of those 653 texts stood in code that went with it and are not lowered a second time: 2093 to 1448 (the scanner of this file said so).
        // Lowered by 1 more where two packs of the stack each took one bare text of the Workspace into `tr_f!` (the Mute tab line and the notice of recent paths of another computer): 1448 to 1447.
        // Raised by 2 where the three stacks of the morning met (the keys of the window, the small polish of the window and the Russian words): the context `Palette > Input` that two keys of the table name,
        // and a line of the HUD, are English that the scanner of this file counts and that no layer asks for; the scanner said so on the sum: 1447 to 1449.
        // Raised by 1 where the stack lands without the pack of the past rows (it took the group Earlier away, and the line of it that stays here is bare English): 1449 to 1450 (the scanner of this file said so).
        // Lowered by 1 where the table of the first worker's stack was one loose (`pack_past_rows_finish_1126`, his A1089a): it said 2096 and the scanner of this file says 2095 on its tip, one bare line
        // of the group `Earlier` having gone with it (the run of the words tests on that tip said so).
        // Lowered by 7 where the rest of the card's old foot and of the group `Running` was taken out (`pack_past_rows_finish_1126`, his A1089a): the table said 2096 and the scanner already said 2095 on the
        // first worker's tip (one bare line of the group `Earlier` had gone with it), and six more went with the code that nothing calls now (among them the dump lines `sessions running group|row|reading|unreadable`
        // and `sessions foot:`, `More sessions (N)`, `Archived (N)` / `Hide archived (N)` and `Archiving is not deleting: ...` of the row `session-hidden`): 2096 to 2089 (the scanner of this file said so).
        // Lowered by 4 where the work panel's head took the two tools of a new file and a new folder into the `...` (his A1089a): the tooltips of the two icons are gone and the lines of the menu
        // are asked for through `tr!`; the scanner of this file says the true number: 2094 to 2090.
        // Lowered by 2 where the pack of the past rows finished the take-out of the group Earlier (his A1089a): the old foot of the panel, its archived row and the words of the fold are gone with their
        // functions, and the stack lands with the one panel at the right: 1450 to 1448 (the scanner of this file said so on the whole sum).
        // Lowered by 1 where the chip `Asleep` of a pane's head went through `tr!` (his A1133a, `pack_cold_card_out_1127`): 1448 to 1447.
        // Lowered by 544 where the third slice of the Workspace files was put behind the language layer (`i18n_workspace_c`, his A1033: 63 files in four groups, the slash line of the git bar and the one search,
        // the hand-off, isolation, the keys, the limits and the looks, the menus and the notices, the overview's parts, the palette and the panes, the park, the peek, the plugins, the pull request loop, the
        // processes, the project's colour, follow and lock, the prompts and the rail's menus): the scanner of this file counted 663 bare texts in them and 119 are left, which stay bare on purpose, being no
        // text of a window (the lines of the dump that a script reads, the names of probes and of variables of the environment, the words that are handed to an agent on its own line, the words that a limit
        // line of an agent is read by, the search words of two rows, the names of the folders of home where projects are looked for): 1448 to 904 (the scanner of this file said so).
        // Lowered by 429 where the fourth and last slice of the Workspace files was put behind the language layer (`i18n_workspace_d`, his A1033: 36 files in three groups, the recent paths, the restart, the ship
        // and its words, the vertical tabs, the parts of a tab, the tasks and their sheet, the notice and the window of an update, the zoom and the worktree of the backend): the scanner of this file counted 510
        // bare texts in them and 82 are left, which stay bare on purpose, being no text of a window (the lines of the dumps that a script reads, the names of variables of the environment and of git, the words
        // that are handed to an agent as its prompt, the words of the config that a refused hook is told by, the reasons of a failed update whose English the code looks for, the lines of the command line of
        // `cursio worktree` and of the log of a setup), and by 1 more with the tip `More` of the head of a group of the Sessions (`workspace/card/session_group_rows.rs`, a file that no slice named): 904 to 475
        // (the scanner of this file said so). Lowered by 2 where the line of the dump that said which form of the Board's header sentence was drawn left with the sentence (the Board's header no longer says
        // what waits, its lane heads and the bar's button do): 475 to 473.
        // Lowered by 17 with `pack_i18n_russian_look_1202` (b1898): what a person read in English in a Russian window and no row covered, found by drawing the window in Russian: the tips `New tab` and `All tabs`
        // of the tab bar (`bar.rs`), the three lines of a worktree being made or stopped (`isolation.rs`), the question of a permission that has no words (`UNNAMED_CALL`), the notices of the Browser that
        // say what was put on the prompt and what is being done (`browser_view.rs`), the line of the refused automations (`schedules_view.rs`) and the two refusals of the Windows update (`update_window.rs`)
        // are asked for through `tr!`, `tr_f!`, `tr_n!` and `tr_const!` now: 473 to 456 where the two met (the scanner of this file said so).
        ("Workspace", 456),
        // Lowered by 56 where the body of the sheet of an agent's settings and the open card of a row of the Agents page left (`agent_page_retire`): what they said in bare English is
        // gone, and what the page of an agent says in their place is asked for through `tr!`, `tr_f!` and `tr_n!`; the row is 1907 to 1851 (the scanner of this file said so).
        // Lowered by 276 where `settings_ui.rs` went behind the language layer (`i18n_settings_a`, group A of the slice: 265 texts by the codemod, 11 by hand): 1851 to 1575 (the scanner of this file said so).
        // Lowered by 392 more where the Computers, Customize and Terminal pages (`settings_ui/computers.rs`, `customize.rs`, `terminal_page.rs`, group B of the slice: 326 texts by the codemod, 66 by hand) went behind it: 1575 to 1183 (the scanner of this file said so); and by 1 more where the six slices met main (2026-11-22, `orb_i18n_batch`: the scanner said 1182): the row is 1182. Lowered by 1 more where the line under the levels of the Tools page (`Cursio adds N tools, about X tokens`, a `format!` that was bare English) went through `tr_f!` with the words that say what the count is of (A1061b item 4): 1181.
        // Raised by 3 to the new fact (the stacked batch of the wave, 2026-11-23, tables of f511): the Browser and Computers pack brought three bare texts into the files of this row, among them the refusals of the
        // rename of a computer (`config_edit/rename.rs`: they name the file's own `[[machine]]` entry and a person reads them under the rename box); the row is the true number (the scanner of this file said so).
        // Raised by 3 with the doors of the palette to the rows of Settings (b3180): the three titles of `settings_ui/rows.rs` (`HAS_ITS_OWN`: `Shape`, `Blink interval`, `Option as Meta`) are the names of
        // the rows that a command of the palette is the door to already, matched against the table `rows.tsv` and never said to a person, so no `tr!` can hold them: 1181 to 1184 on its own, 1184 to 1187 on the stack (the scanner of this file said so).
        // Lowered by 3 where the model, the effort and the mode of the form of a profile became the menus of the page of the agent (b2925): the three placeholders of the boxes they were (`A model, like opus ...`) are gone: 1184 to 1181 (the scanner of this file said so). On the stack with the doors of the palette (b3180) the same three fewer: 1187 to 1184.
        // Lowered by 2 where the row of the agents that run outside Cursio (`settings_ui/rail_page.rs`, his A1107a) says its title and the line under it through `tr!`: the two bare texts of the old row
        // (`Show agents started outside Cursio`, and the line `In iTerm or an editor's terminal, once set up`, which the page said through `system_words` with no `tr!` around it) are gone and no bare one takes
        // their place: 1184 to 1182 (counted by the rules of this file's scanner, which says the true number when the table is run).
        // Lowered by 592 where the second slice of the Settings files (`i18n_settings_b`, his A1033: 34 files, the sheet of an agent and the editor of the config, the pages of the agents,
        // the catalogue, the library, the notifications, the panes, the plugins and the rail, and the About page) was put behind the language layer: 657 texts were listed, 592 are asked for
        // through `tr!`, `tr_f!`, `tr_n!` and `tr_const!` now, and 65 stay bare on purpose (the names of environment variables, a key of a file or of the registry, the words of a dump that
        // a script reads, and the pieces of a line that such a dump is made of): 1184 to 592 (the scanner of this file said so).
        // Lowered by 393 where the third slice of the Settings files (`i18n_settings_c`, his A1033: 29 files, the Automations form and its rhythm, the folders of projects, the rows of the Terminal page that name a
        // scheme, a selection or a command, the pages of the plans and of the tools, what agents are told, the trusted links, the history of visits and the sheet that makes a scheme with the files of looks behind it)
        // was put behind the language layer: 463 texts were listed, 393 are asked for through `tr!`, `tr_f!`, `tr_n!` and `tr_const!` now, and 70 stay bare on purpose (the words of a dump that a script reads, the
        // words that a search finds a row by, the schedule language that a config file holds, the names of agents, menu items and probes, the seed of the colour of a mark, a line of the log, and the tables of
        // measures that the rhythm test reads): 592 to 199 (the scanner of this file said so).
        // Lowered by 1 where the seven names of the kinds that Customize counts (`settings_ui/customize.rs`, `things`) are asked for through `tr!`: one of them was counted bare: 199 to 198 (the scanner of this file said so).
        // Lowered by 3 where the row `Dock badge counts` left (pack_settings_same_thing_twice_1129: it said what the Badge cells of the grid say): its two segment words and its sentence were bare English
        // in `notify_grid.rs`; 198 to 195 (the scanner of this file said so).
        ("Settings", 195),
        // Lowered by 1 where the Q8 batch met main (the scanner of this file said so): 1293 to 1292; and by 5 more with the heads of the menu (b2593): 1287; by 1 more where the cards met the batches: 1280; and by 3 more with the tip of the send button (b2783): 1277.
        // Lowered by 44 where the body of the sheet of an agent's settings (`chat_ui/agent_sheet.rs`, which drew it in a window over the Thread) left (`agent_page_retire`): what it said in bare
        // English is gone, and what the page of an agent says in its place is asked for through `tr!`; the row is 1277 to 1233 (the scanner of this file said so).
        // Lowered by 5 more with the one `webp_size` (b2812): the five byte strings of the duplicate in `chat_ui/pictures.rs` (`RIFF`, `WEBP`, `VP8L`, `VP8 `, `VP8X`) went out with it, and the reader that is
        // left is the image store's, which is no window file: 1233 to 1228 (settle_h_1120 met this row over `agent_page_retire`; the scanner of this file said so).
        // Lowered by 4 with the box that edits a message as the twin of the field (`fix_thread_fields_edge_edit_box_1120`, his A1037b): its `Cancel` pill (the text, the tip and the `Esc` of the tip)
        // and its `Send` pill are gone, and the one row of the field's own controls that stands in their place has its tips through `tr!` (`Attach files`, `Dictate`) or from `send_ways`: 1228 to 1224.
        // Lowered by 177 where the first seven files of the Thread (`chat_checkpoint.rs`, `chat_msgs.rs`, `chat_offer.rs`, `chat_tools.rs`, `chat_ui.rs`, `chat_ui/access.rs`, `chat_ui/agent_list.rs`)
        // were put behind `tr!`, `tr_f!`, `tr_n!` and `tr_const!` (slice 8 of the language layer, group A): 1228 to 1051 (the scanner of this file said so).
        // Lowered by 135 where fifteen more files of the Thread (`chat_ui/agent_tabs.rs` to `chat_ui/carry_summary.rs`, group B of the same slice) were put behind the language; what stays is the words that an agent's offers are matched by, the summary that is handed to the agent, the name of an environment variable and the three words that other files build their lines from (`Continue with`, `Allow this action?`, `Earlier session`): 1051 to 916.
        // Lowered by 129 where sixteen more files (`chat_ui/code_blocks.rs` to `chat_ui/isolation.rs`, group C) were put behind the language; what stays is the context that is handed to the agent, the words that an agent's offers are matched by, the letters of the file types, the alphabet of the glyph field and the three lines that tell how a worktree is made or stopped: 916 to 787.
        // Lowered by 43 where the last nine files (`chat_ui/issue_chip.rs` to `chat_ui/mermaid.rs`, group D) were put behind the language; what stays is the tables of words that the parsers of TeX and of the diagrams read, the kind that a drawing says of itself, the line that a script is told of a run and three error words of the TeX parser that `write!` builds: 787 to 744.
        // Lowered by 154 with group A of the language layer's slice 9 (the Thread's model menu, the sheets of omp's settings, its notes and the room of a new Thread: 14 files of `src/chat_ui`): what
        // they said in bare English is asked for through `tr!`, `tr_f!`, `tr_n!` and `tr_const!` now, and the eight texts that stay bare there are names (environment variables, a key of omp's
        // config, a probe) and words a script is told; the row is 1228 to 1074 (the scanner of this file said so).
        // Lowered by 162 with group B of the same slice (the rest of omp's sheets, the pictures and their menu, the plan door, the paste chip, the reviewer's card and menu: 19 files of `src/chat_ui`):
        // the texts are asked for through `tr!`, `tr_f!`, `tr_n!` and `tr_const!` now; what stays bare there is the key contexts of the keymap, the words of two dumps that scripts read and the
        // brief that the reviewing agent is given (a prompt, not a text of the window); the row is 1074 to 912 (the scanner of this file said so).
        // Lowered by 160 with group C of the same slice (the reviewer's offer and verdicts, the rows and the rich text of the Thread, the selection bar, the ways to send, the side question's cards, the
        // slash commands, the start page, the stops and the strip, the references to another Thread: 21 files of `src/chat_ui`): the texts are asked for through the layer now; what stays bare there
        // is a variable of the environment, the key context of the selection bar, the name a side's pane is known by, the block that goes along with a message and is read back from it, the start
        // of a steering line and the words of a dump that scripts read; the row is 912 to 752 (the scanner of this file said so).
        // Lowered by 107 with group D of the same slice (the end of a turn and its hold, `Undo All`, the Thread that could not be drawn, the methods of the view by zone, the drawings of a fence and the
        // dates of a row: 15 files of `src/chat_ui`): the texts are asked for through the layer now; what stays bare there is the words of the dumps that scripts read, an ARIA key name and the name
        // of an environment variable; the row is 752 to 645 (the scanner of this file said so).
        // Lowered by 7 with `pack_thread_blocks_like_cursor_1129` (his A1161c): the text badge of a changed file's row (`chat_ui/cursor.rs`, `file_badge`: its letters were bare English) and the old well of a
        // command's output went, and what takes their place says nothing bare (the file's own picture, and one box); 161 to 154 (the scanner of this file said so).
        // Lowered by 1 with the one row of a model-menu tab that goes on with an agent (`chat_ui/agent_tabs.rs`, `continue_words`): the bare `Continue with` that the agent's name was put after is the
        // sentence `Continue with {agent}` now, asked for as the limit line's button asks for it; 154 to 153 (the scanner of this file said so).
        // Lowered by 5 with `pack_i18n_russian_look_1202` (b1898): the hairline over the rows of an earlier session (`carry_summary.rs`, `EARLIER_SESSION`, which `notes.rs` knows by its words in the window's own
        // language), the question of a permission that has no words (`ask_card.rs`, `UNNAMED_CALL`) and the three lines of a worktree being made or stopped (`chat_ui/isolation.rs`) were bare English in a Russian
        // window and are `tr_const!` now, asked for where they are said: 153 to 148 (the scanner of this file said so).
        ("Thread", 148),
        // Lowered by 1 where the sheet of an agent's settings left (`agent_page_retire`): one bare text of a window file that is not Settings, Thread or Workspace went with it (the scanner of this file
        // said so); 941 to 940.
        // Lowered by 20 with the group B of `i18n_other_a` (his A1033, the editor's lines and the dictation's `Heard nothing`): 21 texts went behind `tr!`, `tr_f!` and `tr_const!` and one
        // text of the two that a noun was put into (`That {} is not there any more`) is two whole sentences now; what stays bare in those files is the editor table's names, config words and launcher
        // paths, the keys of the system and the JSON of an address (the scanner of this file said so): 940 to 920.
        // Lowered by 19 with the group C of `i18n_other_a` (his A1033, the words of a shortcut, the hint's `Focus pane`, the tip of the jump button and the lines of the far computer's panes): 19 texts
        // went behind `tr!`, `tr_f!` and `tr_const!`; what stays bare in those files is the caps of a PC's keyboard (`Delete`, `Up`, `Ctrl` ...: the same in every language, and words that a button of the
        // window says too), the log lines of the frame watch, the variables of the environment, the key contexts of the key table and the `prefix` words of the tmux set: 920 to 901.
        // Lowered by 140 with the group A of `i18n_other_a` (his A1033, the engine's notes, the design gallery's sheet, how the browser stands and the registry's name): 143 texts went behind `tr!`,
        // `tr_f!` and `tr_const!`, and three nouns that were put into a sentence (`much` and `many`, `effort` and `mode`) are whole sentences now, which is three texts more; what stays bare there is the
        // engine's own words that other code reads back in English (the protocol of the Thread's notes, listed with their readers in `src/editor/language_tests.rs`), the variables of the environment, the
        // keys of the JSON, the names of fonts, libraries and registry values, the names of the browsers and the log line of the backdrop: 901 to 761; and 1 more where the six slices met main (2026-11-22, `orb_i18n_batch`: the scanner said 762, a bare text that main's files gained): the row is 762.
        // Raised by 2 with `font_smoothing.rs` (b2899): the name of the preference that macOS reads for the smoothing of text (`AppleFontSmoothing`) and the one that Cursio leaves behind to say that it set
        // that preference itself (`CursioSetFontSmoothing`) are names for the system's calls and no text of the window, so no `tr!` can hold them, as with the class names of b2608: 762 to 764 (the scanner of this file said so).
        // Raised by 5 with the Quick Look door (b3544): the two names of the environment and the one line of the record that a scripted run writes in place of the panel (`quicklook.rs`), and the title and the
        // reason of the key of the key table and of the Windows table that says it has no key there (`keymap/table.rs`, `keymap/windows.rs`, bare as the rows beside them are): 762 to 767.
        // Raised by 6 to the new fact (b3537, the key that opens the Diagnostics page): `keymap/table.rs` and `keymap/windows.rs` each say the new row's chord twice (the Workspace's context and the Settings' own,
        // as the row of Open settings does) and the key context `Settings` once, and the scanner counts a chord with a comma in it and the name of a key context as bare English, as it counts the ones of every other
        // row of those tables; no `tr!` can hold them (a key is not a text of the window): 762 to 768 on its own, 769 to 775 with the two of the text smoothing and the five of the Quick Look door that the stack already had (the scanner of this file said so).
        // Raised by 2 with the pictures of a Thread (the key table and the key contexts): the chord `cmd-shift-'` of Show the pictures of this Thread (the scanner reads an apostrophe as a sign of prose, not of the
        // name of a key) and the key context `PictureGallery` stand bare, as the chords with a sign and the other key contexts of those files do, and they are no text of the window: 762 to 764 on its own, 775 to 777 on the stack. The two reasons
        // that the Windows table gives for a command with no key there are written in lower case with no sign but the apostrophe, as the older ones of its rows are, and so they add nothing.
        // Raised by 1 with Archive session (b3700): the title of its row of the key table (`keymap/table.rs`, bare as the rows beside it are): 767 to 768 on its own, 777 to 778 on the stack (the scanner of this file said so).
        // Lowered by 37 where a key with a sign in it (`cmd-,`, `alt-shift-[`, `cmd-shift-'`) is no English any more (`is_chord`, b3823): a key is no text of the window, and a comma, an apostrophe or a bracket that
        // is the key is no punctuation of a sentence, so the tables of keys owe nothing for the chords with a sign that the raises above counted, and a row more in them adds none; the scanner of this file said so: 778 to 741.
        // Lowered by 5 more where the reason that a command has no key on Windows stands behind `cfg(test)` (`keymap/windows.rs`, `no_key`, b3832): only the audit in a test reads it, so no build carries it and no row
        // owes it; the scanner of this file said so: 741 to 736.
        // Raised by 8 with the eight looks of Cursio's own (b3359): the names of the looks (`theme/schemes.rs`: Ember, Moss, Graphite, Amethyst, Rosewood, Lagoon, Wisteria, Pebble) stand bare as the twenty-five
        // before them do, and the picker, the cards and the sheet show a look's name as it is and never ask for it through `tr!`: 778 to 786 (the scanner of this file said so).
        // The two raises meet here (the stacked batch of 2026-11-24, the eight looks on a base that had lowered the count): 736 and 8 more.
        // Raised by 19 with the seven editors that the table of `Open in` gained (`editor/table.rs`): the name of each row (`VSCodium`, `Trae`, `Positron`, `Void`, `Lapce`, `BBEdit`, `TextMate`: 7), the path of its program
        // inside the Mac's app folder (7) and the path of its program on Windows (5, as `Lapce/lapce.exe`) are names for the system's calls and no text of the window, so no `tr!` can hold them; the rows beside them stand bare in the
        // same way, and the capitals in them are what make the scanner read them as English: 744 to 763 (the scanner of this file said so).
        // Raised by 12 with the picture on a banner (b3508, `macos/banner.rs`): the names of the twelve things that the system is asked for by name when a banner is handed over with its
        // attachment (the classes of its notification calls and of Foundation, and the one constant that names the type of an attachment's file) are the system's own names and no text of the window,
        // so no `tr!` can hold them, as with the class names of b2608; the reasons that a refusal is logged with are lower case words that the scanner reads as no prose: 763 to 775 (the scanner of this file said so).
        // The two raises meet here (the seven editors of `Open in` on main, +19, and the picture on a banner, +12: the lane's rebase of 2026-11-25): 744 and 31 more.
        // Lowered by 200 with the group A of `i18n_other_b` (his A1033, the key table and what is said of a person's keys: `keymap/chord.rs`, `edit.rs`, `modes.rs`, `presets.rs`, `scripts.rs`, `scripts_run.rs`,
        // `send.rs`, `table.rs`): 283 texts were listed and 83 stay. The titles of the table's rows are `tr_const!` and asked for where the page and the lists say them (`Row::title`, `Group::words`), and every line
        // that names a key, a command, a mode or a program is one whole sentence through `tr_f!` and `tr_n!`; what stays bare is the key contexts, the caps of a PC's keyboard (`Ctrl`, `Up`, `Del` ... the same in
        // every language, and words that a button of the window says too), the names that two terminals are called by in a preset and the debug line of a row: 775 to 575 (the scanner of this file said so).
        // Lowered by 120 with the slice `i18n_other_c` (his A1033, the last of the files of this row: the computers, the runs, the sessions, the speech and the voice, the terminal's notes, the counts of the TSP
        // view, the names of the looks, the system's own word for the computer, the prices and the screen-recording words): the texts that a person reads are asked for through `tr!`, `tr_f!`, `tr_n!`
        // and `tr_const!` (a `const` is asked for where it is said, a line that was two pieces is one sentence with its holes, a number with a format is made first); what stays bare is the names that a machine
        // reads (the variables of the environment, the thread names, the ids of the looks, the classes of Apple and the C strings of the calls), the key contexts of the tables of keys, the terminal's escape
        // bytes, the names of fonts and folders, the caps of a PC's keyboard, and the lines of the dumps and the logs that scripts and people read in English: 575 to 455 (the scanner of this file said so).
        // Raised by 1 with the system's list of shortcuts (b3789, `keymap/reserved/switches.rs`): the name of the dictionary that System Settings keeps its shortcuts in (`AppleSymbolicHotKeys`) is the system's own
        // name and no text of the window, so no `tr!` can hold it, as with the names of b3508; the application that keeps it (`com.apple.symbolichotkeys`) and the words of an entry are lower case and read as no prose:
        // 455 to 456 (the scanner of this file said so).
        // Raised by 16 with `Copy diagnostics` (b2577, `diary.rs`): the report that goes on the clipboard is a text for whoever is sent it (the build, the system, where the keyboard is and the last events), written in
        // English as what `cursio project` answers to an agent is, and no text of the window; the window's own words (the item of the Help menu, the row of the palette and the line that says it was copied) are
        // asked for through `tr!`: 456 to 472 (the scanner of this file said so).
        // Raised by 7 with the Threads that Spotlight finds (b2583, `spotlight/system.rs`): the names of the classes of Apple that are asked for at run time by name (`UTType`, `CSSearchableItem`,
        // `CSSearchableItemAttributeSet`, `CSSearchableIndex`, `NSDate` and the application delegate of GPUI) and the key under which the system hands a press on a result over
        // (`kCSSearchableItemActivityIdentifier`) are the system's own names and no text of the window, so no `tr!` can hold them, as with the names of b3508 and b3789; what a result shows
        // is the Thread's own title and the names of its agent and project, and its keyword `Thread` is asked for through `tr!`: 472 to 479 (the scanner of this file said so).
        // Raised by 1 with the pictures of the Windows chrome (`caption.rs`): the name of the variable that asks a scripted run to be drawn as a Windows window (`CURSIO_PRETEND_WINDOWS`)
        // is a name that a machine reads and no text of the window, so no `tr!` can hold it, as with the other variables of the environment that this row holds: 479 to 480 (the scanner of this file said so).
        // Raised by 3 with the log of the rail's windows (`backdrop.rs`): the name of the variable that asks for the frame of a rail window to be tried (`CURSIO_POPUP_FRAME`) is a name that a machine reads,
        // and the line that the window's log says of a panel window's frame and the facts in it are a log that a person reads in a file: no text of the window, so no `tr!` can hold them, as with the line of `wear` beside it: 480 to 483.
        // Raised by 1 with the quiet lines behind a menu (`keymap/table.rs`, b4778): the name of the key context that the component library gives its menu (`PopupMenu`) is a name that the keymap matches
        // and no text of the window, so no `tr!` can hold it, as with the contexts of `TAB_STAYS_IN` beside it, and the library keeps the name to itself: 483 to 484 (the scanner of this file said so).
        // MENDED to the new fact (the crate cut, item 5: the strips of the TSP cards are a file of the window now, `tsp_cards_view.rs`, so its four bare texts (`Expand`, `Collapse`, `Copy output`, `Stop`) are counted from there, in a file of `tsp_cards.rs` they were not): 484 to 488; and the picture format's signatures of `guess_gpui_format` (item 9: the two that are compared with `==`, `RIFF` and `WEBP`; the scanner does not see through the `b` before a byte string) went from `term_images.rs`, which is no window file, into `picture_cache.rs`, which is one: they are the first bytes of a file and no text of the window, so no `tr!` can hold them, as with the class names of `macos.rs` above (the scanner of this file said so): 488 to 490.
        // Raised by 1 with the Quick Look panel in the window (`quicklook.rs`): the name of the variable that asks for the system's panel in the window's own process (`CURSIO_QUICKLOOK_PANEL`) is a name that a machine
        // reads and no text of the window, so no `tr!` can hold it, as with the other variables of the environment that this row holds; the classes of the panel are named by `class!` and add none: 490 to 491 (the scanner of this file said so).
        ("Other window files", 491),
        ("Palette", 24),
        // MENDED to the new fact (design58_rail_modern_look over b1663): the card's old caption (`hint_of`), the line of facts and the glyph buttons' tips went out with the new head, chips and foot; the eight texts of the old caption that b1663 had moved to the table of keys leave only once, so the row is the pick's own count, 360 to 356, which is 4 above the 352 that stood before it.
        // Lowered by 7 with the one folded row over what stands under an agent (his A991g, 2026-11-18): the block `Agents`, its rows and the line of the subagents that a turn started went out of the card, and what the
        // new row and its list say is asked for through `tr!`, `tr_f!` and `tr_n!`; the row is 356 to 349.
        // Lowered by 4 more with the `Open` and `Stop` of a helper's row as two pictures whose tips are asked for through `tr!` (his A992b, build_helpers_one_box_no_sign), over the 349 above:
        // 349 to 345 (settle_batch_1118q2 added the two lowerings; the scanner of this file says the true number).
        // Lowered by 4 with the inside of the card (`build_rail_card_inside_one_look`, his A992a): the foot's buttons are the quiet pictures of `agent_row::action_button`, so `Open` is said once,
        // through `rail::open_words`, as its tip, the second line of the tip of `Seen` (`Takes it off the rail`) is gone, and the words of `Stop` and `Seen` are given to the button once and
        // not once for a label and once for a tip; the row is 345 to 341.
        // Lowered by 2 with the cut of the `Make this agent a Manager` line from the menu of a pane (`workspace/managers.rs`, `fix_cut_make_agent_manager_menu_line_1119`): 341 to 339 (the scanner of this file said so).
        // Lowered by 119 with the first group of `i18n_rail_a` (the rail, the families and the bar over a field: `family.rs`, `family_bar.rs`, `rail.rs`, `rail/peek.rs`, `rail_ui.rs` and its `chips`, `runs`):
        // 119 of the 185 bare texts of those files are asked for through `tr!`, `tr_f!`, `tr_n!` and `tr_const!` now, and 66 stay English on purpose (the command line's own answers of `helper_worktree.rs` and `railplan.rs`,
        // the words that `refusal_hint` reads a refusal back by, the labels of an agent's own menu, and the lines of a script's dump); the row is 339 to 220 (the scanner of this file said so).
        // Lowered by 129 more with the second group of `i18n_rail_a` (the queue of asks, the managers, the helpers' rows and the Board's cards: `waiting.rs`, `shell/board_answer.rs`, `workspace/card/family_rows.rs`,
        // `workspace/helper_doors.rs`, `workspace/managers.rs`, `workspace/overview/board.rs`, and the page of the keys, `settings_ui/keyboard_page.rs`, which this row has because its name has `board` in it): their texts
        // are asked for through the layer now, and 91 in all stay English on purpose in the eighteen files (the command line's own answers of `helper_worktree.rs`, `railplan.rs` and `railstatus.rs`, the words that
        // `refusal_hint` and `Risk::of` read a refusal and an agent's offers by, the labels of an agent's own menu, and the lines of the dumps that scripts read); the row is 220 to 91 (the scanner of this file said so).
        // One more of those lines: the run that the agent of a Thread keeps (`family_bar::run_line`, `family bar run: ...`, b2778, `cursio workflow`), a line of the dump that `workflow_run_gui.sh` reads; 91 to 92.
        ("Rail, Manager, Board", 92),
        // Lowered with `chat_states::errors_form` (2026-11-16, over the 283 that the words of a provider with no balance left made, A937): the branches and word lists that said the line of a failure left `chat_states.rs` for one table, and its new sentences are asked for through `tr!`; the row is what is left, 283 to 260. Six of the 260 are the leads and ends of `errors_form::OWN`: the sentences of the engine that a line is known by, a pattern and no text that a person reads.
        // Lowered by 2 with the line under the marks of the Welcome (his A979a, 2026-11-17): `plan::ready_line` (one agent, and many) is asked for through `tr_f!` now, as `plan::sign_in_line`
        // and `firstrun::and_list` are, so that the line is Russian in a Russian window; the row is 260 to 258.
        // Lowered by 1 with the head of the helpers' block (`words_running::helpers_head`), which went with the block (his A991g, 2026-11-18): the row is 258 to 257.
        // Lowered by 63 with the i18n slice of the Thread's states, group A (his A1033, 2026-11-20): `chat_states.rs` and `chat_states/ended.rs` ask for their words through `tr!`, `tr_f!`,
        // `tr_n!` and `tr_const!` (a text in a `const` is asked for where it is said), the row is 257 to 194. Twenty of the 194 are there and stay, being no text of the window: the names
        // that JSON-RPC gives its codes (`CODE_NAMES`) and the prefixes and phrases of the engine's own words that a line is known by (`clean_error_words`, `is_session_gone`, `ENDED_WITH`, the
        // two notes of `not_brought_back_events`), and the heads of the lines that `describe_with_command` gives a script (`loading:`, `failed:`, `silent:`, `new:`, `ended:`).
        // Lowered by 110 with group B of the same slice: the words of a failed form, the buttons of the chrome, the controls and the card of the limits, the notifications, the toasts of a plugin,
        // the reasons, the words of what a failed file says and the schedule's words are asked for through the layer (a counted span in `tr_n!`, a sentence with a hole in `tr_f!` with its names
        // given, a text in a `const` in `tr_const!`); the row is 194 to 84. Fifteen of the group's texts are there and stay, being no text of a window: the sentences of the engine that a line is
        // known by (`errors_form::ID_MARKERS` and `OWN`), the variables that the environment holds (`CURSIO_SCRIPT`, `CURSIO_CHROME`, `CURSIO_NOTIFY_LOG`), the key context `Stop`, the modifiers
        // that a PC writes its keys with (`PC_MODIFIERS`), the library's own sentence of a file that is not text (`io_words::NOT_TEXT`) and the bytes of a sound file (`RIFF`, `WAVEfmt `).
        // Lowered by 40 with group C, the last of the slice: the follow-up of an update, the Welcome and its pages, the words of what runs and the standing of an agent are asked for through the
        // layer (the words of a page in `tr_const!` and asked for with `tr!` where it is drawn, the count of the processes in `tr_n!`, the roster in one sentence with its holes); the row is 84 to 44.
        // Nine of the group's texts are there and stay, being no text of a window: the two wire words that a line of the plan is known by (`some {have} {all}`, `trouble {}`), the two marks that the
        // dump of a script has for a button and a tick (` [Sign in]`, ` [ticked]`) and the variables that `widgets` reads (`CURSIO_SCRIPT`, `CURSIO_MOTION` twice, `CURSIO_GOLDEN`, `PATH`).
        // MENDED to the new fact (the crate cut, item 2: the five quoted names of `widgets.rs` that the scan took for English, the variables `CURSIO_MOTION` twice, `CURSIO_SCRIPT`, `CURSIO_GOLDEN` and `PATH`, went with the flags of motion to `motion_flags.rs`, which the scan does not read): 44 to 39.
        ("Thread states, Welcome, Controls, Notifications, Updates, Error words", 39),
    ];
    const WORKSPACE: usize = 0;
    const SETTINGS: usize = 1;
    const THREAD: usize = 2;
    const OTHER: usize = 3;
    const PALETTE: usize = 4;
    const RAIL: usize = 5;
    const STATES: usize = 6;

    /// Which row of the plan's table a file of the window is in, by the first of these rules that names it (the order matters: `src/controls.rs` is Controls, and not what its
    /// stem is the start of). The Board and the Manager are named by a part of the path and are read before all of them (`row_of`). A file that none of them names, the
    /// cards of the vendors, the settings file, the protocol and the rest, is in the row `OTHER`.
    const RULES: &[(usize, &[&str])] = &[
        (STATES, &["src/chat_states"]),
        (THREAD, &["src/chat_ui", "src/chat_offer", "src/chat_msgs", "src/chat_checkpoint", "src/chat_tools", "src/chat_kept", "src/chat_options", "src/chat_restart", "src/compose", "src/field", "src/ask", "src/elicit", "src/answer_files"]),
        (SETTINGS, &["src/settings_ui", "src/settings_search", "src/settings_kit", "src/agent_sheet", "src/theme_editor_ui", "src/theme/custom", "src/customize", "src/config_edit"]),
        (RAIL, &["src/rail"]),
        (PALETTE, &["src/palette", "src/forced_palette", "src/goto", "src/search", "src/fuzzy"]),
        (STATES, &["src/welcome", "src/firstrun", "src/controls", "src/widgets", "src/chrome_buttons"]),
        (STATES, &["src/io_words", "src/os_words", "src/error_line", "src/words_running", "src/schedule_words", "src/reason"]),
        (STATES, &["src/notify", "src/plugin_toast", "src/toast", "src/notices"]),
        (STATES, &["src/update_check", "src/update_version", "src/remote_update", "src/version_info"]),
        (
            WORKSPACE,
            &[
                "src/workspace", "src/sidebar", "src/tabs", "src/shell", "src/files_list", "src/findbar", "src/statusbar", "src/hud", "src/panel", "src/thumb", "src/project", "src/projects",
                "src/region_ui", "src/view", "src/app", "src/menu", "src/quick_entry", "src/import_ui", "src/proc_list", "src/worktree", "src/helper_worktree", "src/catalogue", "src/files",
                "src/library", "src/plugin_", "src/plugins_", "src/schedule_",
            ],
        ),
    ];

    fn row_of(path: &str) -> usize {
        let name = path.rsplit('/').next().unwrap_or(path);
        if name.contains("board") || path.contains("/board") {
            return RAIL;
        }
        if ["/manager", "/family", "/helper", "/orchestr"].iter().any(|part| path.contains(part)) || path == "src/waiting.rs" {
            return RAIL;
        }
        RULES.iter().find(|(_, prefixes)| prefixes.iter().any(|prefix| path.starts_with(prefix))).map_or(OTHER, |(row, _)| *row)
    }

    /// Every source file of the program, as a path from the root of the crate and its text, in the order of their paths.
    fn sources() -> Vec<(String, String)> {
        crate::testkit::sources::by_path().iter().map(|(rel, text)| (rel.to_string(), text.to_string())).collect()
    }

    /// The source files that have a call of one of the macros of the layer, and are not tests: all that the checks about the macros need to read.
    fn files_that_ask() -> &'static [(String, String)] {
        static FILES: OnceLock<Vec<(String, String)>> = OnceLock::new();
        FILES.get_or_init(|| {
            sources().into_iter().filter(|(rel, text)| !is_test_file(rel) && ["tr!(", "tr_f!(", "tr_n!(", "tr_const!("].iter().any(|call| text.contains(call))).collect()
        })
    }

    /// The modules of `src/main.rs` that only a build with a window has, and those that only a test has, by the gate on the line before.
    fn gated_modules() -> (BTreeSet<String>, BTreeSet<String>) {
        let main = std::fs::read_to_string(root().join("src/main.rs")).expect("src/main.rs");
        let (mut window, mut tests) = (BTreeSet::new(), BTreeSet::new());
        let mut gate: Option<String> = None;
        for line in main.lines() {
            let line = line.trim();
            if line.starts_with("#[cfg(") {
                gate = Some(line.to_string());
                continue;
            }
            let declared = line.strip_prefix("pub(crate) ").or_else(|| line.strip_prefix("pub ")).unwrap_or(line).strip_prefix("mod ").and_then(|rest| rest.strip_suffix(';'));
            if let Some(name) = declared.filter(|name| name.chars().all(|c| c.is_alphanumeric() || c == '_')) {
                if let Some(gate) = &gate {
                    let (gui, test) = (gate.contains("feature = \"gui\""), gate.contains("test"));
                    if gui && !test {
                        window.insert(name.to_string());
                    } else if test && !gui {
                        tests.insert(name.to_string());
                    }
                }
                gate = None;
            } else if !line.is_empty() && !line.starts_with("#[") && !line.starts_with("//") {
                gate = None;
            }
        }
        (window, tests)
    }

    /// The files whose texts a person reads in the window: the files of `UI` and every module that only the window has, and not a test or a part of a harness.
    fn window_files() -> Vec<(String, String)> {
        let (window, tests) = gated_modules();
        sources()
            .into_iter()
            .filter(|(rel, _)| {
                let parts: Vec<&str> = rel.split('/').collect();
                let module = parts.get(1).map_or("", |first| first.trim_end_matches(".rs"));
                let test_like = is_test_file(rel)
                    || tests.contains(module)
                    || parts[..parts.len() - 1].iter().any(|part| part.ends_with("_tests") || ["tests", "window_tests", "testkit"].contains(part))
                    || parts.get(1).is_some_and(|first| first.starts_with("harness") || ["probe.rs", "main.rs"].contains(first));
                let in_ui = UI.iter().any(|entry| if entry.ends_with('/') { rel.starts_with(entry) } else { rel == entry });
                !test_like && (in_ui || window.contains(module))
            })
            .collect()
    }

    /// `text` with each span that begins at `open` and ends at the next `close` taken out, a blank in its place, unless a character of `inside_never` stands between.
    fn blank_spans(text: &str, open: char, close: char, inside_never: &str) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some(start) = rest.find(open) {
            let after = &rest[start + open.len_utf8()..];
            match after.find(|c: char| c == close || inside_never.contains(c)) {
                Some(end) if after[end..].starts_with(close) => {
                    out.push_str(&rest[..start]);
                    out.push(' ');
                    rest = &after[end + close.len_utf8()..];
                }
                _ => {
                    out.push_str(&rest[..start + open.len_utf8()]);
                    rest = after;
                }
            }
        }
        out.push_str(rest);
        out
    }

    /// Whether a text has a word of a language in it once what is code is taken out: its holes, what is between backticks, and the braces that stand for a brace.
    fn has_words(text: &str) -> bool {
        let text = text.replace("{{", "").replace("}}", "");
        blank_spans(&blank_spans(&text, '`', '`', ""), '{', '}', "{}").chars().any(char::is_alphabetic)
    }

    /// Why a text that looks like prose stays as it is in every language, or none: markup, a command of a shell, a path or an address, a single letter.
    fn untranslatable(text: &str) -> Option<&'static str> {
        const SHELLS: &[&str] = &["npm", "npx", "pnpm", "yarn", "brew", "pip", "pip3", "pipx", "uv", "uvx", "curl", "wget", "cargo", "git", "sudo", "cd", "ssh", "bash", "sh", "export", "echo", "irm", "iwr", "winget", "scoop", "gh", "go"];
        const FILE_ENDINGS: &[&str] = &["json", "toml", "md", "yml", "yaml", "sh", "rs", "lock", "txt", "log"];
        let t = text.trim();
        if (t.contains('<') && t.contains('>')) || t.contains("=\"") {
            return Some("markup");
        }
        if t.split_once(char::is_whitespace).is_some_and(|(first, _)| SHELLS.contains(&first)) || t.contains(" | sh") {
            return Some("command");
        }
        let bytes = t.as_bytes();
        let drive = bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\';
        let begins_like_a_path = t.starts_with('~') || t.starts_with('/') || t.starts_with("./") || t.starts_with("../") || drive;
        let names_a_file = !t.contains(char::is_whitespace) && t.rsplit_once('.').is_some_and(|(stem, ending)| !stem.is_empty() && FILE_ENDINGS.contains(&ending));
        if (begins_like_a_path || t.contains("://") || names_a_file) && !t.contains(' ') {
            return Some("path");
        }
        if t.chars().filter(|c| c.is_ascii_alphabetic() || ('\u{400}'..='\u{4ff}').contains(c)).count() <= 1 {
            return Some("glyph");
        }
        None
    }

    /// How many texts of a source a person reads and that are not asked for through one of the macros of the layer: a text that is prose with words in it, that is not a
    /// command, a path or markup (`untranslatable`), and that stands in no `tr!`, `tr_f!`, `tr_n!` or `tr_const!`. What a test is made of is left out, as the other lints do.
    fn bare_in(source: &str) -> usize {
        literals(&without_test_items(source)).iter().filter(|lit| lit.wrapped.is_none() && !not_read(lit) && has_words(&lit.text) && untranslatable(&lit.text).is_none()).count()
    }

    /// The English left outside `tr!` in each row of the plan, from the files of the window.
    fn bare_by_row() -> [usize; 7] {
        let mut now = [0; 7];
        for (file, source) in window_files() {
            now[row_of(&file)] += bare_in(&source);
        }
        now
    }

    #[test]
    fn the_english_that_is_not_yet_asked_for_through_tr_only_falls() {
        let now = bare_by_row();
        let mut wrong = Vec::new();
        for ((area, kept), found) in BARE_ENGLISH.iter().zip(now) {
            if found > *kept {
                wrong.push(format!(
                    "{area}: {found} English texts outside `tr!`, and the table allows {kept}. Say the new ones through `tr!(\"...\")` (`tr_f!` for a text with holes, `tr_n!` for a counted noun): the rules are at the top of src/i18n.rs"
                ));
            } else if found < *kept {
                wrong.push(format!("{area}: {found} English texts outside `tr!`, and the table says {kept}: lower the row to {found} (the table only goes down)"));
            }
        }
        assert!(wrong.is_empty(), "BARE_ENGLISH in src/words_test.rs:\n{}\n(all rows now: {now:?})", wrong.join("\n"));
    }

    /// Not a check: the texts that the count above counts, one a line (`row`, `file:line`, the text), for whoever brings some of them through `tr!` and lowers the row by what was
    /// brought. Run it by `CURSIO_LIST_BARE_ENGLISH=1 cargo test list_the_bare_english -- --nocapture`: without the variable it does nothing, and so it needs no `ignore` (the number of those
    /// is held by `win_rules`).
    #[test]
    fn list_the_bare_english() {
        if std::env::var_os("CURSIO_LIST_BARE_ENGLISH").is_none() {
            return;
        }
        for (file, source) in window_files() {
            for lit in literals(&without_test_items(&source)).iter().filter(|lit| lit.wrapped.is_none() && !not_read(lit) && has_words(&lit.text) && untranslatable(&lit.text).is_none()) {
                println!("{}\t{}:{}\t{}", BARE_ENGLISH[row_of(&file)].0, file, lit.line, lit.text.replace('\n', "\\n"));
            }
        }
    }

    #[test]
    fn a_file_of_the_window_is_in_the_row_of_its_area_and_the_two_that_a_part_of_the_path_names_come_first() {
        assert_eq!(row_of("src/workspace/card/files_view.rs"), WORKSPACE);
        assert_eq!(row_of("src/settings_ui/agents_page.rs"), SETTINGS);
        assert_eq!(row_of("src/chat_ui/render.rs"), THREAD);
        assert_eq!(row_of("src/chat_states.rs"), STATES);
        assert_eq!(row_of("src/welcome_ui.rs"), STATES);
        assert_eq!(row_of("src/welcome/plan.rs"), STATES);
        assert_eq!(row_of("src/controls.rs"), STATES, "Controls is read before the protocol's `src/control*`");
        assert_eq!(row_of("src/control.rs"), OTHER);
        assert_eq!(row_of("src/palette/goto.rs"), PALETTE);
        assert_eq!(row_of("src/fuzzy.rs"), PALETTE, "the search of the palette lives in the engine, and its words are still the Palette row's");
        assert_eq!(row_of("src/rail_ui.rs"), RAIL);
        assert_eq!(row_of("src/workspace/board_view.rs"), RAIL, "a Board is a Board wherever it stands");
        assert_eq!(row_of("src/workspace/manager.rs"), RAIL);
        assert_eq!(row_of("src/vendors/claude.rs"), OTHER);
        assert_eq!(row_of("src/tsp_view.rs"), OTHER, "a file that no rule names is in the last row");
        assert_eq!(row_of("src/notify/dock.rs"), STATES);
        assert_eq!(row_of("src/something_new.rs"), OTHER);
    }

    #[test]
    fn what_is_asked_for_through_tr_is_counted_as_asked_and_a_bare_text_as_bare() {
        let source = r#"
fn f(n: usize) {
    a(tr!("Open the folder"), tr_f!("Open {name}", name = x), tr_n!(n, "{n} file", "{n} files"), tr_const!("Kept"));
    b("Open the other folder");
    c("npm install -g thing");
    d("ok");
    e("<b>markup</b>");
    g("{} {}");
    println!("{}", "Never read");
    h("Some words\n");
}
#[cfg(test)]
mod tests { fn t() { let _ = "A text in a test."; } }
"#;
        assert_eq!(bare_in(source), 1, "only `Open the other folder` is a text of the window that is not asked for through `tr!`");
        assert_eq!(bare_in(&source.replace("b(\"Open the other folder\")", "b(tr!(\"Open the other folder\"))")), 0);
    }

    #[test]
    fn a_key_with_a_sign_in_it_is_no_prose_and_a_row_more_in_a_table_of_keys_leaves_the_count_where_it_was() {
        // The keys that the tables write: a comma, an apostrophe or a bracket is the key itself, with whatever modifiers come before it.
        for chord in ["cmd-,", "ctrl-,", "alt-shift-,", "ctrl-shift-,", "cmd-shift-'", "ctrl-;", "ctrl-shift-]", "alt-shift-[", "ctrl-shift-\\", "cmd--", "ctrl-alt-shift-left", "shift-f10"] {
            assert!(is_not_prose(chord), "{chord} is a key and no sentence");
        }
        // What is read stays what is read, a comma and all.
        for text in ["Open the settings, then close them", "Ctrl, Alt and Shift", "cmd, then a key", "Save it, please", "alt-shift-, opens the list of tabs"] {
            assert!(!is_not_prose(text), "{text} is words");
        }
        // A row more in a table of keys, with the keys that have a sign, adds no text of the window to the count of the table.
        let table = "pub static ENTRIES: &[Entry] = &[\n    keys(\"quit\", &[at(ANY, &[\"ctrl-shift-q\"])]),\n];\n";
        let more = "pub static ENTRIES: &[Entry] = &[\n    keys(\"quit\", &[at(ANY, &[\"ctrl-shift-q\"])]),\n    keys(\"open-settings\", &[at(WORKSPACE, &[\"ctrl-,\"]), at(WORKSPACE, &[\"alt-shift-,\", \"cmd-shift-'\"])]),\n];\n";
        assert_eq!(bare_in(more), bare_in(table), "a row of the table of keys is no text of the window: its keys are not counted");
    }

    #[test]
    fn what_only_the_audit_of_the_windows_keys_reads_is_no_text_of_the_window() {
        let (_, source) = sources().into_iter().find(|(rel, _)| rel == "src/keymap/windows.rs").expect("the file of the keys of Windows");
        let counted: Vec<String> = literals(&without_test_items(&source))
            .iter()
            .filter(|lit| lit.chain.iter().any(|name| name == "no_key") && lit.wrapped.is_none() && !not_read(lit) && has_words(&lit.text) && untranslatable(&lit.text).is_none())
            .map(|lit| format!("line {}: {}", lit.line, lit.text))
            .collect();
        assert!(
            counted.is_empty(),
            "the reason that a command has no key on Windows is read by the audit in a test and stands behind `cfg(test)`, so no row of the count owes it: {} of them are counted:\n{}",
            counted.len(),
            counted.join("\n")
        );
    }

    #[test]
    fn the_window_files_are_the_files_of_the_list_and_the_modules_that_only_a_window_has() {
        let files: Vec<String> = window_files().into_iter().map(|(rel, _)| rel).collect();
        assert!(files.len() > 300, "{} files", files.len());
        for kept in ["src/welcome_ui.rs", "src/welcome/plan.rs", "src/workspace.rs", "src/chat_ui/render.rs", "src/settings_ui.rs", "src/controls.rs"] {
            assert!(files.iter().any(|file| file == kept), "{kept} is a file of the window");
        }
        for left in ["src/main.rs", "src/probe.rs", "src/words_test.rs", "src/i18n.rs", "src/welcome_ui/window_tests.rs", "src/settings_ui/tests/agents_heard.rs"] {
            assert!(!files.iter().any(|file| file == left), "{left} is not a file of the window");
        }
    }

    // ---- the table of a language against the code ---------------------------------------------------------------------------

    /// The texts that the code asks the tables for: those of `tr!`, `tr_f!` and `tr_const!`, and the one-forms of the nouns of `tr_n!`, each with where it stands first.
    struct Asked {
        plain: BTreeMap<String, String>,
        counted: BTreeMap<String, String>,
    }

    fn asked() -> &'static Asked {
        static ASKED: OnceLock<Asked> = OnceLock::new();
        ASKED.get_or_init(|| {
            let mut asked = Asked { plain: BTreeMap::new(), counted: BTreeMap::new() };
            for (file, source) in files_that_ask() {
                for lit in literals(&without_test_items(source)) {
                    let place = format!("{file}:{}", lit.line);
                    match lit.wrapped {
                        Some(("tr_n!", 1)) => {
                            asked.counted.entry(lit.text).or_insert(place);
                        }
                        Some(("tr_n!", _)) | None => {}
                        Some(_) => {
                            asked.plain.entry(lit.text).or_insert(place);
                        }
                    }
                }
            }
            asked
        })
    }

    /// The holes of a format text in the order they are written, as what stands between the braces (`` for `{}`, `0`, `name`, `name:?`); `{{` and `}}` are none.
    fn holes(text: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = text;
        while let Some(at) = rest.find(['{', '}']) {
            let tail = &rest[at..];
            if tail.starts_with("{{") || tail.starts_with("}}") {
                rest = &tail[2..];
            } else if let (true, Some(close)) = (tail.starts_with('{'), tail.find('}')) {
                out.push(tail[1..close].to_string());
                rest = &tail[close + 1..];
            } else {
                rest = &tail[1..];
            }
        }
        out
    }

    fn sorted(mut holes: Vec<String>) -> Vec<String> {
        holes.sort();
        holes
    }

    /// Whether a text has `word` as a word of its own, or as its plural. An occurrence that a letter, or one of `-`, `_`, `/`, `\`, `<` and `>`, touches is part of a longer word or of a
    /// name in code (`<project>-worktrees`), and no word of the sentence.
    fn has_word(text: &str, word: &str) -> bool {
        text.match_indices(word).any(|(at, _)| {
            let before = text[..at].chars().next_back();
            let after = text[at + word.len()..].trim_start_matches('s').chars().next();
            let touched = |side: Option<char>| side.is_some_and(|c| c.is_alphanumeric() || "-_/\\<>".contains(c));
            !touched(before) && !touched(after)
        })
    }

    #[test]
    fn every_row_of_the_table_is_two_columns_or_four_with_words_in_each_and_no_text_is_in_it_twice() {
        let mut wrong = Vec::new();
        let mut seen = BTreeSet::new();
        for (line, row) in i18n::rows(RU) {
            match row {
                Row::Bad => wrong.push(format!("i18n/ru.tsv:{line}: a text and its words are two columns (a counted noun has four) with a tab between them, and no column is empty")),
                Row::Words { key, .. } | Row::Counted { key, .. } => {
                    if !seen.insert(key) {
                        wrong.push(format!("i18n/ru.tsv:{line}: {key:?} is in the table twice"));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        assert!(!seen.is_empty(), "the table has rows");
    }

    #[test]
    fn the_words_of_a_row_have_the_holes_of_its_text() {
        let mut wrong = Vec::new();
        for (line, row) in i18n::rows(RU) {
            match row {
                Row::Words { key, words } if sorted(holes(key)) != sorted(holes(words)) => {
                    wrong.push(format!("i18n/ru.tsv:{line}: the text has the holes {:?} and its words {:?}: the same holes, in any order", holes(key), holes(words)));
                }
                // A form of a counted noun may leave the count out (`one file`), and may have no hole the text has not.
                Row::Counted { key, forms } => {
                    for form in forms.iter().filter(|form| !holes(form).iter().all(|hole| holes(key).contains(hole))) {
                        wrong.push(format!("i18n/ru.tsv:{line}: the form {form:?} has a hole that the text {key:?} has not"));
                    }
                }
                _ => {}
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn no_row_of_the_table_stands_for_a_text_that_no_code_asks_for() {
        let asked = asked();
        let mut stale = Vec::new();
        for (line, row) in i18n::rows(RU) {
            match row {
                Row::Words { key, .. } if !asked.plain.contains_key(&i18n::unescape(key)) => {
                    stale.push(format!("i18n/ru.tsv:{line}: {key:?} is no text of a `tr!`, `tr_f!` or `tr_const!` in the code: mend the row to the text as it stands, or take it out"));
                }
                Row::Counted { key, .. } if !asked.counted.contains_key(&i18n::unescape(key)) => {
                    stale.push(format!("i18n/ru.tsv:{line}: {key:?} is no first form of a `tr_n!` in the code: mend the row to it, or take it out"));
                }
                _ => {}
            }
        }
        assert!(stale.is_empty(), "{}", stale.join("\n"));
    }

    /// What a person reads of a text: its holes and the spans between backticks are taken out (the way `has_words` reads it).
    fn read_of(text: &str) -> String {
        blank_spans(&blank_spans(&text.replace("{{", "").replace("}}", ""), '`', '`', ""), '{', '}', "{}")
    }

    /// Whether the words of a row say the Russian word of a name of the glossary: each of its words by one of its stems, in any case and number.
    fn says_in_russian(words: &str, stems: &[&str]) -> bool {
        let words = read_of(words).to_lowercase();
        stems.iter().all(|word| word.split('|').any(|stem| words.contains(stem)))
    }

    /// What is wrong, against the glossary, with the words (each form of a counted noun is one) of the row of a text: a name of the glossary said in English, and a name that the text has
    /// with its capital, which is the window's own name for the thing, and that the words do not say in its Russian word. A name in plain speech (`folder`, `computers`) is not owed
    /// in a sentence that is put in other words, but is never left in English either.
    fn glossary_faults(key: &str, said: &[&str]) -> Vec<String> {
        let (named, mut faults) = (read_of(key), Vec::new());
        for (english, russian, stems) in GLOSSARY {
            for words in said {
                if has_word(&read_of(words).to_lowercase(), &english.to_lowercase()) {
                    faults.push(format!("{words:?} says {english} in English: the Russian window says {russian}, in the case and the number that the sentence needs"));
                } else if has_word(&named, english) && !says_in_russian(words, stems) {
                    faults.push(format!("{key:?} has the name {english} and {words:?} does not say it as {russian}, in the case and the number that the sentence needs"));
                }
            }
        }
        faults
    }

    #[test]
    fn a_name_of_the_glossary_is_said_in_its_russian_word_by_every_row_and_never_in_its_english_one() {
        let mut wrong = Vec::new();
        for (line, row) in i18n::rows(RU) {
            let (key, said): (&str, Vec<&str>) = match row {
                Row::Words { key, words } => (key, vec![words]),
                Row::Counted { key, forms } => (key, forms.to_vec()),
                Row::Bad => continue,
            };
            wrong.extend(glossary_faults(key, &said).into_iter().map(|fault| format!("i18n/ru.tsv:{line}: {fault}")));
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn the_glossary_finds_a_name_that_stays_english_and_a_name_that_the_words_do_not_say_and_lets_the_russian_word_in_every_case_pass() {
        let faults = |key: &str, said: &[&str]| glossary_faults(key, said).len();
        // Thread: the name in the cases that a sentence puts it in, and in the plural.
        assert_eq!(faults("This Thread could not be drawn", &["Этот Тред не удалось отобразить"]), 0);
        assert_eq!(faults("Not available in a Thread", &["Недоступно в Треде"]), 0);
        assert_eq!(faults("The Threads of {names} need it", &["Для {names} нужны Треды"]), 0);
        assert_eq!(faults("{n} Thread", &["{n} Тред", "{n} Треда", "{n} Тредов"]), 0, "each form of a counted noun is read");
        assert_eq!(faults("This Thread could not be drawn", &["Этот Thread не удалось отобразить"]), 1, "the English name is kept");
        assert_eq!(faults("This Thread could not be drawn", &["Этот чат не удалось отобразить"]), 1, "another word stands in its place");
        assert_eq!(faults("{n} Thread", &["{n} Тред", "{n} Threads", "{n} Тредов"]), 1, "one form of three keeps it");
        // A name of two words has both, and a word with a form that has no first stem (the boards, the folders) is told by the bar.
        assert_eq!(faults("Removes the task's Worktree", &["Убирает рабочее дерево задачи"]), 0);
        assert_eq!(faults("Worktrees", &["Рабочие деревья"]), 0);
        assert_eq!(faults("A Worktree", &["Дерево"]), 1, "the first word of the name is missing");
        assert_eq!(faults("Boards", &["Досок"]), 0);
        assert_eq!(faults("Folders", &["Папок"]), 0);
        assert_eq!(faults("Panes", &["Панели"]), 0);
        // A name in plain speech is not owed in a sentence that is put in other words, and is never left in English.
        assert_eq!(faults("Show only online computers", &["Только компьютеры онлайн"]), 0);
        assert_eq!(faults("Show only online computers", &["Только онлайн"]), 0);
        assert_eq!(faults("Show only online computers", &["Только computers онлайн"]), 1);
        // What is a hole or is between backticks is no word of the name: it is a value or code.
        assert_eq!(faults("Open {folder} in `Terminal`", &["Открыть {folder} в `Terminal`"]), 0);
        assert_eq!(faults("A folder of the {project}", &["Папка проекта {project}"]), 0);
        // A word that only holds the letters of a name is another word.
        assert_eq!(faults("A tasking and a threading", &["Tasking и threading"]), 0);
        // A name that code joins to another (the folder that is made beside a project) is no word of the sentence; the same name with spaces round it is one.
        assert_eq!(faults("Next to each project, in <project>-worktrees", &["Рядом с каждым проектом, в <project>-worktrees"]), 0);
        assert_eq!(faults("Next to each project, in <project>-worktrees", &["Рядом с каждым проектом, в worktrees"]), 1);
    }

    /// The texts that the side question (b2426), the ask mode (b2396) and the door of the skills (b2400) put through `tr!` have a row of their own in the table (b2590): they were asked for
    /// from the day they were written, and a window in Russian said them in English beside its Russian words. So have the two that the side said bare (`The side could not be opened`
    /// and `not now`, which the key says) and the words of the commands of the window's own beside them in `slash.rs`, which were bare. A row of the table must be asked for by the code
    /// (`no_row_of_the_table_stands_for_a_text_that_no_code_asks_for`), so the second half of this test is what keeps these from drifting from the code.
    #[test]
    fn the_texts_of_the_side_question_and_of_the_ask_mode_have_a_russian_row() {
        const TEXTS: [&str; 16] = [
            "Ask on the side",
            "Ask on the side: {why}.",
            "Ask on the side: it takes words, not files.",
            "Switch ask mode on or off",
            "{who} has no ask mode to switch.",
            "Ask mode on.",
            "Ask mode off.",
            "Open the skills of this agent",
            "The side could not be opened. Try again in a moment.",
            "not now",
            "Plan mode on.",
            "Plan mode off.",
            "Fast mode on.",
            "Fast mode off.",
            "Say /fast on or /fast off.",
            "The agent is at work. Stop it first, then start a new Thread.",
        ];
        let rows: BTreeSet<String> = i18n::rows(RU)
            .into_iter()
            .filter_map(|(_, row)| match row {
                Row::Words { key, .. } | Row::Counted { key, .. } => Some(i18n::unescape(key).to_string()),
                Row::Bad => None,
            })
            .collect();
        let missing: Vec<&str> = TEXTS.iter().copied().filter(|text| !rows.contains(*text)).collect();
        assert!(missing.is_empty(), "these texts of the window have no row in i18n/ru.tsv: {missing:?}");
        let asked = asked();
        let not_asked: Vec<&str> = TEXTS.iter().copied().filter(|text| !asked.plain.contains_key(*text)).collect();
        assert!(not_asked.is_empty(), "these are no texts of a `tr!`, `tr_f!` or `tr_const!` in the code any more: {not_asked:?}");
    }

    // ---- the holes of a call against its arguments --------------------------------------------------------------------------

    /// A call of `tr_f!` or `tr_n!` in a source: where it is, its texts with the place of their argument, and the names that are given as `name = value`.
    struct Call {
        line: usize,
        name: &'static str,
        texts: Vec<(usize, String)>,
        named: BTreeSet<String>,
    }

    /// The name of an argument that is written `name = value`, and none for any other.
    fn named_argument(argument: &str) -> Option<String> {
        let argument = argument.trim_start();
        let name: String = argument.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        let rest = argument[name.len()..].trim_start();
        (!name.is_empty() && !name.starts_with(|c: char| c.is_ascii_digit()) && rest.starts_with('=') && !rest.starts_with("==")).then_some(name)
    }

    fn calls_of(source: &str) -> Vec<Call> {
        struct Open {
            at: usize,
            name: Option<&'static str>,
            commas: Vec<usize>,
            texts: Vec<(usize, String)>,
        }
        let bytes = source.as_bytes();
        let line_of = |at: usize| bytes[..at.min(bytes.len())].iter().filter(|b| **b == b'\n').count() + 1;
        let mut stack: Vec<Open> = Vec::new();
        let mut calls = Vec::new();
        for token in Walk::new(source) {
            match token {
                Token::Mark { at, ch: ch @ (b'(' | b'[' | b'{') } => {
                    let called = if ch == b'(' { callee(&bytes[..at]) } else { String::new() };
                    let name = ["tr_f!", "tr_n!"].into_iter().find(|name| *name == called);
                    stack.push(Open { at, name, commas: Vec::new(), texts: Vec::new() });
                }
                Token::Mark { at, ch: b')' | b']' | b'}' } => {
                    if let Some(open) = stack.pop().filter(|open| open.name.is_some()) {
                        let cuts: Vec<usize> = std::iter::once(open.at).chain(open.commas.iter().copied()).chain(std::iter::once(at)).collect();
                        let named = cuts.windows(2).filter_map(|cut| named_argument(&source[cut[0] + 1..cut[1]])).collect();
                        calls.push(Call { line: line_of(open.at), name: open.name.unwrap_or(""), texts: open.texts, named });
                    }
                }
                Token::Mark { at, ch: b',' } => {
                    if let Some(open) = stack.last_mut() {
                        open.commas.push(at);
                    }
                }
                Token::Mark { .. } => {}
                Token::Text { text, .. } => {
                    if let Some(open) = stack.last_mut().filter(|open| open.name.is_some()) {
                        let place = open.commas.len();
                        open.texts.push((place, text));
                    }
                }
            }
        }
        calls
    }

    /// What is wrong with the holes of one call: a hole with a format spec cannot be filled in another language, and a hole that is named is given as `name = value` (a macro
    /// cannot see the variable that a string names, so `format!("{name}")'s `name` is written out) except the count of a `tr_n!`, which is `{n}`.
    fn holes_wrong_in(call: &Call) -> Vec<String> {
        let mut wrong = Vec::new();
        for (place, text) in &call.texts {
            let is_text = if call.name == "tr_f!" { *place == 0 } else { (1..=3).contains(place) };
            if !is_text {
                continue;
            }
            for hole in holes(text) {
                let (name, spec) = hole.split_once(':').unwrap_or((hole.as_str(), ""));
                if !spec.is_empty() || hole.contains(':') {
                    wrong.push(format!("{text:?} has the hole {{{hole}}} with a format spec: make the piece first and give it as a hole"));
                } else if !name.is_empty() && !name.chars().all(|c| c.is_ascii_digit()) && !call.named.contains(name) && !(call.name == "tr_n!" && name == "n") {
                    wrong.push(format!("{text:?} has the hole {{{name}}} and no `{name} = {name}` among the arguments"));
                }
            }
        }
        wrong
    }

    #[test]
    fn every_hole_of_a_tr_f_and_a_tr_n_is_given_by_name_and_has_no_format_spec() {
        let mut wrong = Vec::new();
        for (file, source) in files_that_ask() {
            for call in calls_of(&without_test_items(source)) {
                for fault in holes_wrong_in(&call) {
                    wrong.push(format!("{file}:{}: {}: {fault}", call.line, call.name));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn a_hole_with_no_argument_or_with_a_spec_is_found_and_a_given_one_is_not() {
        let faults = |source: &str| calls_of(source).iter().flat_map(holes_wrong_in).collect::<Vec<_>>();
        assert!(faults(r#"fn f() { tr_f!("Open {name} in {folder}", name = a, folder = b); }"#).is_empty());
        assert!(faults(r#"fn f() { tr_f!("Open {} and {1} and {{braces}}", a, b); }"#).is_empty(), "a place is checked by `format!`, and braces are not holes");
        assert!(faults(r#"fn f() { tr_n!(n, "{n} file of {who}", "{n} files of {who}", who = x); }"#).is_empty(), "the count is `n`");
        assert_eq!(faults(r#"fn f() { tr_f!("Open {name}", other = a); }"#).len(), 1, "the name is not given");
        assert_eq!(faults(r#"fn f() { tr_f!("Open {name}"); }"#).len(), 1, "an inline name is not seen by a macro");
        assert_eq!(faults(r#"fn f() { tr_f!("{n:>3} files", n = n); }"#).len(), 1, "a spec");
        assert_eq!(faults(r#"fn f() { tr_f!("{:?} files", n); }"#).len(), 1, "a spec");
        assert_eq!(faults(r#"fn f() { tr_n!(n, "{n} file of {who}", "{n} files of {who}"); }"#).len(), 2, "one for each form");
        assert!(faults(r#"fn f() { tr_f!("{x}", x = f(a, b), y = 1); other(tr_f!("{a}", a = 2)); }"#).is_empty(), "commas inside a value and a call inside a call");
    }

    #[test]
    fn the_names_of_a_call_are_those_written_as_name_equals_value() {
        assert_eq!(named_argument(" name = value").as_deref(), Some("name"));
        assert_eq!(named_argument("n=1").as_deref(), Some("n"));
        assert_eq!(named_argument(" a == b"), None);
        assert_eq!(named_argument(" count"), None);
        assert_eq!(named_argument(" 3 = x"), None);
        assert_eq!(named_argument(" f(x) = y"), None);
    }

    // Every text that the code asks for has a row in the table of Russian, or is listed with its reason as one that stays English (a file of its own: the list only shrinks).
    mod ru_without_row_tests;
    // The script of the Russian column: no word of a row has Cyrillic letters and the look-alike of another script together (a Latin C in the middle of a Russian word).
    mod ru_script_tests;
    // The last mark of a row: a Russian row ends with the mark that its English text ends with.
    mod ru_row_end_tests;
    // A table that the window draws from is written one way: a field that three rows of a file say through `tr_const!` is said so in every row of it, since a bare text is asked for by nobody.
    mod ru_table_fields_tests;
    // The words that the Russian window dropped (a chat, a working copy, a schedule, a workspace) and the spelling of the glossary's names.
    mod ru_ban_tests;
}

// The rule that an `io::Error` is not put bare into a line, and the scanner that holds it.
mod raw_error_tests;
// The scanner reads a thread that a `thread::Builder` starts.
mod thread_spawn_tests;
