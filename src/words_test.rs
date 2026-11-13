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

use std::path::{Path, PathBuf};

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
    "src/field.rs",
    "src/compose.rs",
    "src/sidebar.rs",
    "src/tabs.rs",
    "src/workspace.rs",
    "src/workspace/",
    "src/files_list.rs",
    "src/findbar.rs",
    "src/import_ui.rs",
    "src/theme_editor_ui.rs",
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
const BUTTONS: &[&str] = &["widgets::button", "button", "destructive_button", "look_button", "button_of", "also", "word", "pill", "Way::new"];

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

/// A string literal of a source, and what surrounds it.
#[derive(Debug)]
pub(crate) struct Literal {
    pub(crate) line: usize,
    pub(crate) text: String,
    /// The names of the calls it is inside of, the innermost first, up to the nearest block.
    pub(crate) chain: Vec<String>,
    /// The code before it on its line, with the blanks cut off at both ends, and the code after it.
    pub(crate) before: String,
    pub(crate) after: String,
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
    for token in Walk::new(source) {
        match token {
            Token::Mark { at, ch } => match ch {
                b'(' | b'[' | b'{' => {
                    let name = if ch == b'(' { callee(&bytes[..at]) } else { String::new() };
                    stack.push((ch, name));
                }
                b')' | b']' | b'}' => {
                    stack.pop();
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
                    .filter(|(ch, name)| *ch == b'(' && !name.is_empty())
                    .map(|(_, name)| name.clone())
                    .collect();
                out.push(Literal { line, text, chain, before, after });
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

/// A text that is a name, a key or a list of search words and not a sentence: no blank and nothing but the characters of a name, or
/// only lowercase words with no punctuation (the words a search is also given; what a person types and does not read).
fn is_not_prose(text: &str) -> bool {
    let t = text.trim();
    if t.is_empty() {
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
const WORDS_ALLOW_CAP: usize = 25;
const WORDS_ALLOW_TAG: &str = "// words-allow:";

/// Extracts the reason after `// words-allow:` on `line`, if present.
fn words_allow_reason(line: &str) -> Option<&str> {
    let idx = line.find(WORDS_ALLOW_TAG)?;
    Some(line[idx + WORDS_ALLOW_TAG.len()..].trim())
}

pub(crate) fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Every source file of `UI`, as a path from the root of the crate (with `/`) and its text.
pub(crate) fn ui_sources() -> Vec<(String, String)> {
    fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                found.push(path);
            }
        }
    }
    let mut paths: Vec<PathBuf> = Vec::new();
    for entry in UI {
        let path = root().join(entry);
        if entry.ends_with('/') {
            walk(&path, &mut paths);
        } else if path.exists() {
            paths.push(path);
        } else {
            panic!("src/words_test.rs lists {entry} as a file of the window, and there is none: take it out of UI");
        }
    }
    paths.sort();
    paths.dedup();
    paths
        .into_iter()
        .map(|path| {
            let rel = path.strip_prefix(root()).unwrap().to_string_lossy().replace('\\', "/");
            let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{rel}: {error}"));
            (rel, text)
        })
        .filter(|(rel, _)| !is_test_file(rel))
        .collect()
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
        fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
            let Ok(entries) = std::fs::read_dir(dir) else { return };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, found);
                } else if path.extension().is_some_and(|ext| ext == "rs") {
                    found.push(path);
                }
            }
        }
        let mut paths = Vec::new();
        walk(&root().join("src"), &mut paths);
        paths.sort();
        paths
            .into_iter()
            .filter_map(|path| {
                let rel = path.strip_prefix(root()).ok()?.to_string_lossy().replace('\\', "/");
                if is_test_file(&rel) || rel.ends_with("_test.rs") {
                    return None;
                }
                Some((rel, std::fs::read_to_string(&path).ok()?))
            })
            .collect()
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
