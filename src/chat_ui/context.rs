//! What an `@` mention reads for a message, and the pill over the field that stands for it: the changes in git, the last lines of the
//! nearest terminal, a folder, a page of the web, a function or a type. Each is read once, when it is chosen, into a private file
//! (`keep_file` in `chat_ui.rs`) and goes along with the message as a file that was attached does: no agent has to learn another kind of
//! input, and what it was told is a file that can be looked at afterwards.
//!
//! What is decided (where a function ends, what a page says, what a patch weighs) is a plain function with a test; what touches a disk
//! or a program is at the end.

use crate::assets;
use crate::chat_offer::{GitKind, GitRef, Skill, Symbol};
use crate::gitops::{self, Scope};
use gpui_kit::App;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::SystemTime;

/// What a pill stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Diff,
    Terminal,
    Folder,
    Url,
    Symbol,
    /// An element that was picked on a page in the browser (`element_chip`): it is not asked for with an `@`, the browser puts it there.
    Element,
    /// A long text that was pasted into the field (`paste_chip`): it is not asked for with an `@` either, the paste puts it there.
    Paste,
    /// An earlier Thread of the project (`thread_refs`): it is chosen from the list of an `@` and no word of it stays in the field.
    Thread,
    /// An element that was picked on a page with the Annotate button of the browser (`annotation_chip`): the browser puts it there, numbered, and the
    /// agent is told it as data in one block after the person's words.
    Annotation,
    /// A commit or a branch of the clone (`@git:`): what git says of it goes along as a file, and its name stays in the field.
    Git,
    /// The comments that were put on lines of a change (`review_chip`): the change over the panes puts them there, as ONE chip, and the agent is told the
    /// very words that it always was, in one block after the person's own.
    Review,
    /// The window that a key took the picture of (`window_chip`, b2604): its app, its title and, where that was switched on, the words that it shows, as ONE chip beside the picture.
    Window,
    /// A passage that was chosen from an earlier Thread (`thread_refs::quote`): one chip for each, with its words and nothing else of the Thread; where it came from is kept beside it.
    Quote,
    /// A passage of the Thread that is open, picked with the bar over a selection and commented on (`thread_refs::cite`, `crate::cited`): one chip for each, with the person's own comment in
    /// it; the agent is told them all in ONE block of words after the person's own.
    Citation,
    /// Words that were selected in a Terminal (`view_excerpt`, `crate::excerpt`): one chip for each quote, with the words as they were selected and nothing around them; where in which command they
    /// were is kept apart from the file, on this computer, and is never sent.
    Excerpt,
}

impl Kind {
    /// Every kind: where the kinds are listed, so that a new one is not missed in one of the lists.
    pub const ALL: [Kind; 15] =
        [Kind::Diff, Kind::Terminal, Kind::Folder, Kind::Url, Kind::Symbol, Kind::Element, Kind::Paste, Kind::Thread, Kind::Annotation, Kind::Git, Kind::Review, Kind::Window, Kind::Quote, Kind::Citation, Kind::Excerpt];

    /// The word after the `@` that names it (and the first word of the name of the file that it is kept in: an element and a paste have
    /// no `@`, the browser and the paste put them there, so their word is only that).
    pub fn word(self) -> &'static str {
        match self {
            Kind::Diff => "diff",
            Kind::Terminal => "terminal",
            Kind::Folder => "folder",
            Kind::Url => "url",
            Kind::Symbol => "symbol",
            Kind::Element => "element",
            Kind::Paste => "paste",
            Kind::Thread => "thread",
            Kind::Annotation => "annotation",
            Kind::Git => "git",
            Kind::Review => "review",
            Kind::Window => "window",
            Kind::Quote => "quote",
            Kind::Citation => crate::cited::WORD,
            Kind::Excerpt => crate::excerpt::WORD,
        }
    }

    /// How a line of the Thread names it when it could not be kept or does not fit: by its `@` where an `@` names it (`@diff`), and by what
    /// it is where it has none (`The element`, `The pasted text`).
    pub fn lead(self) -> String {
        match self {
            Kind::Element => tr!("The element").to_string(),
            Kind::Paste => tr!("The pasted text").to_string(),
            Kind::Thread => tr!("The earlier Thread").to_string(),
            Kind::Annotation => tr!("The annotation").to_string(),
            Kind::Review => tr!("The review").to_string(),
            Kind::Window => tr!("The window").to_string(),
            Kind::Quote => tr!("The quote").to_string(),
            Kind::Citation => tr!("The citation").to_string(),
            Kind::Excerpt => tr!("The excerpt").to_string(),
            Kind::Diff | Kind::Terminal | Kind::Folder | Kind::Url | Kind::Symbol | Kind::Git => format!("@{}", self.word()),
        }
    }

    /// What its pill says it is, under its name.
    pub fn title(self) -> &'static str {
        match self {
            Kind::Diff => tr!("Changes"),
            Kind::Terminal => tr!("Terminal"),
            Kind::Folder => tr!("Folder"),
            Kind::Url => tr!("Page"),
            Kind::Symbol => tr!("Symbol"),
            Kind::Element => tr!("Element"),
            Kind::Paste => tr!("Pasted text"),
            Kind::Thread => tr!("Earlier Thread"),
            Kind::Annotation => tr!("Annotation"),
            Kind::Git => tr!("Git"),
            Kind::Review => tr!("Review"),
            Kind::Window => tr!("Window"),
            Kind::Quote => tr!("Quote"),
            Kind::Citation => tr!("Citation"),
            Kind::Excerpt => tr!("Excerpt"),
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Kind::Diff => assets::GIT_BRANCH,
            // What was read of a Terminal, and what was selected in one, wear the prompt's mark.
            Kind::Terminal | Kind::Excerpt => assets::PROMPT,
            Kind::Folder => assets::FOLDER,
            Kind::Url => assets::GLOBE,
            Kind::Symbol => assets::FILE_CODE,
            // The glyph that the Inspect button wears in the card of the browser: the chip is what that button picked.
            Kind::Element => assets::SCAN,
            // A page with lines of text on it: what a long paste is, and no file of code.
            Kind::Paste => assets::FILE_TEXT,
            // The picture of a conversation: what the Thread of the Sessions card and of the pane's switch wear.
            Kind::Thread => assets::CHAT,
            // The glyph that the Annotate button wears in the card of the browser: the chip is what that button picked.
            Kind::Annotation => assets::ANNOTATE,
            Kind::Git => assets::GIT_BRANCH,
            // The picture of a conversation, as the earlier Thread's: the words of a review are said to the agent in the Thread.
            Kind::Review => assets::CHAT,
            // The picture's own glyph: the chip stands beside the picture of the window.
            Kind::Window => assets::FILE_IMAGE,
            // The mark of a quotation, as the bar over a selection wears it.
            Kind::Quote | Kind::Citation => assets::QUOTE,
        }
    }

    /// What the file that it is kept in ends with.
    pub fn extension(self) -> &'static str {
        match self {
            Kind::Diff | Kind::Git => "diff",
            Kind::Url | Kind::Element | Kind::Thread | Kind::Review | Kind::Window | Kind::Quote => "md",
            Kind::Terminal | Kind::Folder | Kind::Symbol | Kind::Paste | Kind::Excerpt => "txt",
            // The element as data: `browser::annotate::Annotation` written as JSON, which the agent is given as one block of words. A citation is JSON too: the passage, the comment and the place.
            Kind::Annotation | Kind::Citation => "json",
        }
    }

    /// What its pill says when it is rested on, from the words that go along: none where the place of its file is the most there is
    /// to say (the pill then says that).
    pub fn tip(self, words: &str) -> Option<String> {
        match self {
            Kind::Element => super::element_chip::tip(words),
            Kind::Paste => super::paste_chip::tip(words),
            Kind::Thread => super::thread_refs::tip_in(words),
            Kind::Annotation => super::annotation_chip::tip(words),
            Kind::Review => super::review_chip::tip_of(words),
            Kind::Window => super::window_chip::tip_of(words),
            // Its chip says where the words came from, which the file does not (`thread_refs::quote::sent_words`, `view_excerpt::sent_words`).
            Kind::Diff | Kind::Terminal | Kind::Folder | Kind::Url | Kind::Symbol | Kind::Git | Kind::Quote | Kind::Excerpt => None,
            // Its chip says the passage and the comment, which the file keeps with the place.
            Kind::Citation => super::thread_refs::cite::made_of(words).map(|made| made.words().tip),
        }
    }
}

/// The kind of pill that a file is the words of, when it is one that was kept for a message in `dir` (by its name: `diff-3fa2.diff`).
pub fn kind_of_file(path: &str, dir: &Path) -> Option<Kind> {
    let path = Path::new(path);
    if path.parent() != Some(dir) {
        return None;
    }
    let word = path.file_stem()?.to_str()?.split('-').next()?;
    Kind::ALL.into_iter().find(|kind| kind.word() == word)
}

/// What is to be read when a mention is chosen (the terminal is not here: the window has it already).
#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    Diff { branch: bool },
    Folder(String),
    Url(String),
    Symbol(Symbol),
    /// An earlier Thread of the project, and whether the Thread in front has Cursio's tools (the block names `thread_read` only then).
    Thread(Box<super::thread_refs::Thread>, bool),
    /// A commit or a branch of the clone (`@git:`).
    Git(GitRef),
    /// What the branch changed since it left the branch that a person picked as its base in the branch view, in place of the usual one: `@branch` read as that view reads it.
    DiffAgainst(String),
}

impl Want {
    pub fn kind(&self) -> Kind {
        match self {
            Want::Diff { .. } => Kind::Diff,
            Want::Folder(_) => Kind::Folder,
            Want::Url(_) => Kind::Url,
            Want::Symbol(_) => Kind::Symbol,
            Want::Thread(..) => Kind::Thread,
            Want::Git(_) => Kind::Git,
            Want::DiffAgainst(_) => Kind::Diff,
        }
    }

    /// What it is, in the words that name it: to tell a reading that was asked for from another of the same kind.
    pub fn words(&self) -> String {
        match self {
            Want::Diff { branch: false } => "diff".to_string(),
            Want::Diff { branch: true } => "diff:branch".to_string(),
            Want::Folder(path) => path.clone(),
            Want::Url(url) => url.clone(),
            Want::Symbol(symbol) => symbol.name.clone(),
            Want::Thread(thread, _) => thread.id.clone(),
            // A commit by its whole hash, a branch by its name: told apart from the others of its kind.
            Want::Git(git) => git.rev.clone(),
            Want::DiffAgainst(base) => format!("diff:branch:{base}"),
        }
    }
}

/// What was read: the pill's name and the words that go along as a file.
pub struct Snapshot {
    pub kind: Kind,
    pub label: String,
    pub text: String,
}

/// The pill that a file stands under, when it is not a file of the project: what it is, what it is called, and what it says when it is
/// rested on (none: where its file is kept, which is what the pills of the `@` mentions say).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pill {
    pub kind: Kind,
    pub label: String,
    pub tip: Option<String>,
}

/// What the window tells of the terminal that is nearest to the chat, when it is asked for that many of its last lines: its name and them.
pub type TerminalSource = Rc<dyn Fn(&App, usize) -> Option<(String, String)>>;

/// What the composer has learnt for its mentions: the folders, the symbols and the skills are read once, away from the keys, when they
/// are first asked for; the readings that are under way are the pills that are waited for.
#[derive(Default)]
pub struct Mentions {
    /// The folders of the project, from the files of its index.
    pub folders: Option<Arc<Vec<String>>>,
    /// The functions and types of its source, and where they were read, and where they are being read.
    pub symbols: Option<Arc<Vec<Symbol>>>,
    pub symbols_for: Option<PathBuf>,
    pub symbolling: Option<PathBuf>,
    /// The skills and commands that the agents keep in their folders, and whether they are being looked for.
    pub skills: Option<Arc<Vec<Skill>>>,
    pub skilling: bool,
    /// The folder and the agent that the skills were looked for, so that they are looked for again when either is another (b4844); none for skills that were put in by hand.
    pub skills_for: Option<(Option<PathBuf>, String)>,
    /// What is being read for a pill: the kind and the words that name it.
    pub reading: Vec<(Kind, String)>,
    /// Whether the folder of the agent is a clone, by the folder it was looked at for.
    pub repo: Option<(PathBuf, bool)>,
    /// What `@terminal` reads: the window gives it.
    pub terminal: Option<TerminalSource>,
    /// The earlier Threads of the project, as they were read, for which folder, and when; whether they are being read now.
    pub threads: Option<(PathBuf, Arc<Vec<super::thread_refs::Thread>>)>,
    pub threads_at: Option<std::time::Instant>,
    pub threading: bool,
    /// Where the earlier Threads are read from, when it is not the agents' own folders: a test gives it.
    pub threads_source: Option<ThreadsSource>,
    /// The commits and the branches of the clone, as they were read, for which folder, and when; whether they are being read now.
    pub history: Option<(PathBuf, Arc<Vec<GitRef>>)>,
    pub history_at: Option<std::time::Instant>,
    pub historying: bool,
    /// Where they are read from, when it is not git: a test gives it.
    pub history_source: Option<HistorySource>,
    /// The subagents that the agent keeps as files (`@agent-`), for which folder and which agent they were read; whether they are being read.
    pub agents: Option<AgentsRead>,
    pub agenting: bool,
    /// Where they are read from, when it is not the agent's own folders: a test gives it.
    pub subagents_source: Option<SubagentsSource>,
    /// What an `@` names at a root that is too wide to be walked: the entries of the one folder that the typed path has reached, kept for the next key.
    pub wide: Option<WideEntries>,
    /// The files of the folders that the agent has besides its own (`more_files`), as they were walked.
    pub elsewhere: super::more_files::Elsewhere,
}

/// The entries of one folder of a root that is too wide to be walked (`disk::entries_one_level`), and for which root and which folder of it they were read, and when.
pub struct WideEntries {
    pub root: PathBuf,
    pub folder: String,
    pub files: Arc<Vec<String>>,
    pub folders: Arc<Vec<String>>,
    pub read_at: std::time::Instant,
}

/// What a read of the subagents that an agent keeps as files was for (the folder and the agent) and the skills it found there.
pub type AgentsRead = ((PathBuf, String), Arc<Vec<Skill>>);

/// What a test gives in place of the agents' folders: the sessions of a project, by its root.
pub type ThreadsSource = Arc<dyn Fn(&Path) -> Vec<crate::sessions::Past> + Send + Sync>;

/// What a test gives in place of git: the commits and the branches of a project, by its root.
pub type HistorySource = Arc<dyn Fn(&Path) -> Vec<GitRef> + Send + Sync>;

/// What a test gives in place of the agent's folders: the subagents of a project, by its root.
pub type SubagentsSource = Arc<dyn Fn(&Path) -> Vec<Skill> + Send + Sync>;

// ---- the terminal ----------------------------------------------------------------------------------------------------------

/// How many lines of the terminal `@terminal` takes.
pub const TERMINAL_LINES: usize = 80;

/// The last lines of a terminal, as the words that go along: the blank lines at its end are not a part of it.
pub fn terminal_snapshot(title: &str, tail: &str) -> Result<Snapshot, String> {
    let lines: Vec<&str> = tail.lines().map(str::trim_end).collect();
    let end = lines.iter().rposition(|line| !line.is_empty()).map_or(0, |at| at + 1);
    if end == 0 {
        return Err("the terminal has nothing on it".to_string());
    }
    let start = end.saturating_sub(TERMINAL_LINES);
    let text = format!("# Terminal: {title}\n# The last {} lines of its screen\n\n{}\n", end - start, lines[start..end].join("\n"));
    Ok(Snapshot { kind: Kind::Terminal, label: title.to_string(), text })
}

// ---- the changes -----------------------------------------------------------------------------------------------------------

/// The most of a patch that goes along: more than this is a change to look at in the Changes panel, and the rest is said.
pub const MOST_PATCH: usize = 200 * 1024;

/// How many files, added lines and removed lines a patch has: only the lines of hunks are counted, so that the header of a file
/// (`--- a/x`) is not taken for a removed line.
pub fn diff_counts(patch: &str) -> (usize, usize, usize) {
    let (mut files, mut added, mut removed, mut in_hunk) = (0, 0, 0, false);
    for line in patch.lines() {
        if line.starts_with("diff --git ") {
            files += 1;
            in_hunk = false;
        } else if line.starts_with("@@") {
            in_hunk = true;
        } else if in_hunk {
            match line.as_bytes().first() {
                Some(b'+') => added += 1,
                Some(b'-') => removed += 1,
                _ => {}
            }
        }
    }
    (files, added, removed)
}

/// What the pill of a patch is called. A count from a thousand up has its commas, as the rest of the window writes it (b215).
pub fn diff_label(files: usize, added: usize, removed: usize, branch: bool) -> String {
    let files = tr_n!(files, "{shown} file", "{shown} files", shown = crate::diff::thousands(files));
    let (added, removed) = (crate::diff::thousands(added), crate::diff::thousands(removed));
    if branch {
        tr_f!("Branch: {files} +{added} -{removed}", files = files, added = added, removed = removed)
    } else {
        tr_f!("{files} +{added} -{removed}", files = files, added = added, removed = removed)
    }
}

/// A patch that is cut at the end of a line before `limit`, with a line that says that it goes on.
pub fn clip_patch(patch: &str, limit: usize) -> String {
    if patch.len() <= limit {
        return patch.to_string();
    }
    let mut cut = limit;
    while !patch.is_char_boundary(cut) {
        cut -= 1;
    }
    let cut = patch[..cut].rfind('\n').map_or(cut, |at| at + 1);
    format!("{}\n... the patch goes on: it was cut at {} KB, and the Changes panel has all of it\n", &patch[..cut], limit / 1024)
}

// ---- a folder --------------------------------------------------------------------------------------------------------------

/// How many files of a folder are listed.
pub const MOST_LISTED: usize = 300;

/// A folder as the words that go along: its files, each with its size. `more` files were left out.
pub fn folder_text(folder: &str, entries: &[(String, u64)], more: usize) -> String {
    let mut out = format!("# Folder: {}/\n# {}\n\n", folder.trim_end_matches('/'), files_said(entries.len() + more));
    for (path, size) in entries {
        out.push_str(&format!("{path}  ({})\n", crate::figures::size_words(*size)));
    }
    if more > 0 {
        let noun = if more == 1 { "file" } else { "files" };
        out.push_str(&format!("... and {more} more {noun}\n"));
    }
    out
}

// ---- the symbols -----------------------------------------------------------------------------------------------------------

/// The characters of a name.
fn ident(text: &str) -> &str {
    let end = text.find(|ch: char| !(ch.is_alphanumeric() || ch == '_' || ch == '$')).unwrap_or(text.len());
    &text[..end]
}

fn extension(path: &str) -> &str {
    path.rsplit_once('.').map_or("", |(_, ext)| ext)
}

/// The declaration that a line of Rust begins, if it begins one: what it is and its name.
fn rust_symbol(line: &str) -> Option<(&'static str, &str)> {
    let mut rest = line.trim_start();
    if rest.starts_with('/') || rest.starts_with('#') || rest.starts_with('*') {
        return None;
    }
    if let Some(after) = rest.strip_prefix("pub") {
        rest = match after.strip_prefix('(') {
            Some(inner) => inner.split_once(')')?.1.trim_start(),
            None if after.starts_with(char::is_whitespace) => after.trim_start(),
            None => return None,
        };
    }
    loop {
        let before = rest.len();
        for qualifier in ["async ", "unsafe ", "default "] {
            if let Some(after) = rest.strip_prefix(qualifier) {
                rest = after.trim_start();
            }
        }
        if let Some(after) = rest.strip_prefix("const ").filter(|after| ["fn ", "unsafe ", "async ", "extern "].iter().any(|next| after.starts_with(next))) {
            rest = after.trim_start();
        }
        if let Some(after) = rest.strip_prefix("extern ") {
            let after = after.trim_start();
            let after = match after.strip_prefix('"') {
                Some(quoted) => quoted.split_once('"').map_or(after, |(_, tail)| tail.trim_start()),
                None => after,
            };
            if after.starts_with("fn ") {
                rest = after;
            }
        }
        if rest.len() == before {
            break;
        }
    }
    for (word, kind) in [("fn ", "fn"), ("struct ", "struct"), ("enum ", "enum"), ("trait ", "trait"), ("type ", "type"), ("const ", "const"), ("static ", "static"), ("union ", "union")] {
        if let Some(after) = rest.strip_prefix(word) {
            let name = ident(after.trim_start());
            return (!name.is_empty() && name != "_" && name != "mut").then_some((kind, name));
        }
    }
    None
}

/// The same for a line of TypeScript or JavaScript. Only what begins at the left edge counts: what is indented is a method or a local.
fn script_symbol(line: &str) -> Option<(&'static str, &str)> {
    if line.starts_with(char::is_whitespace) {
        return None;
    }
    let mut rest = line;
    loop {
        let before = rest.len();
        for qualifier in ["export ", "default ", "declare ", "abstract ", "async "] {
            if let Some(after) = rest.strip_prefix(qualifier) {
                rest = after.trim_start();
            }
        }
        if rest.len() == before {
            break;
        }
    }
    for (word, kind) in [("function* ", "fn"), ("function ", "fn"), ("class ", "class"), ("interface ", "interface"), ("enum ", "enum"), ("const enum ", "enum")] {
        if let Some(after) = rest.strip_prefix(word) {
            let name = ident(after.trim_start());
            return (!name.is_empty()).then_some((kind, name));
        }
    }
    if let Some(after) = rest.strip_prefix("type ") {
        let name = ident(after.trim_start());
        let tail = after.trim_start()[name.len()..].trim_start();
        return (!name.is_empty() && (tail.starts_with('=') || tail.starts_with('<'))).then_some(("type", name));
    }
    for word in ["const ", "let ", "var "] {
        if let Some(after) = rest.strip_prefix(word) {
            let name = ident(after.trim_start());
            let tail = after.trim_start()[name.len()..].trim_start();
            return (!name.is_empty() && (tail.starts_with('=') || tail.starts_with(':'))).then_some(("const", name));
        }
    }
    None
}

/// The same for a line of Python: a function or a class, at the left edge or one level in (a method).
fn python_symbol(line: &str) -> Option<(&'static str, &str)> {
    let indent = line.len() - line.trim_start().len();
    if indent > 4 {
        return None;
    }
    let rest = line.trim_start();
    let rest = rest.strip_prefix("async ").map_or(rest, str::trim_start);
    for (word, kind) in [("def ", "fn"), ("class ", "class")] {
        if let Some(after) = rest.strip_prefix(word) {
            let name = ident(after.trim_start());
            return (!name.is_empty()).then_some((kind, name));
        }
    }
    None
}

/// The functions, types and constants that a source file declares, one for each line that begins one (Rust, TypeScript, JavaScript and
/// Python; a file of another language declares none). A test is not one: nobody names it to an agent.
pub fn symbols_in(path: &str, text: &str) -> Vec<Symbol> {
    let ext = extension(path).to_ascii_lowercase();
    let mut out = Vec::new();
    let mut test = false;
    for (at, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        let found = match ext.as_str() {
            "rs" => {
                if trimmed.starts_with("#[") {
                    test |= trimmed.starts_with("#[test") || trimmed.contains("::test]") || trimmed.contains("::test(");
                    continue;
                }
                if trimmed.starts_with("//") {
                    continue;
                }
                let skip = std::mem::take(&mut test);
                if skip { None } else { rust_symbol(line) }
            }
            "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" => script_symbol(line),
            "py" => python_symbol(line),
            _ => return out,
        };
        if let Some((kind, name)) = found {
            out.push(Symbol { name: name.to_string(), kind, path: path.to_string(), line: at + 1 });
        }
    }
    out
}

/// How many lines of an item are read at most, and how many lines above it can be its own comments.
const MOST_BLOCK: usize = 300;
const MOST_ABOVE: usize = 40;

/// Whether a line is a comment or an attribute that belongs to what follows it.
fn leads(line: &str, ext: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("//") || line.starts_with("#[") || line.starts_with('@') || line.starts_with("/*") || line.starts_with("* ") || line == "*" || line.starts_with("*/") || (ext == "py" && line.starts_with('#'))
}

/// Where a quote that begins at `at` ends: the place after its closing quote, or the end of the line.
fn skip_quoted(chars: &[char], at: usize, quote: char) -> usize {
    let mut i = at + 1;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 2,
            ch if ch == quote => return i + 1,
            _ => i += 1,
        }
    }
    chars.len()
}

/// Where the end of an item is that begins at line `from` (from 0) of a language of braces: where its braces close, or its first `;`
/// when it has none. What is in a string or a comment is not a brace. When the end is not found in `MOST_BLOCK` lines, that is the end.
fn braced_end(lines: &[&str], from: usize, single_quotes: bool) -> usize {
    let (mut depth, mut opened, mut comment) = (0i32, false, false);
    let last = lines.len().saturating_sub(1).min(from + MOST_BLOCK - 1);
    for (at, line) in lines.iter().enumerate().take(last + 1).skip(from) {
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let ch = chars[i];
            if comment {
                if ch == '*' && chars.get(i + 1) == Some(&'/') {
                    comment = false;
                    i += 1;
                }
                i += 1;
                continue;
            }
            match ch {
                '/' if chars.get(i + 1) == Some(&'/') => break,
                '/' if chars.get(i + 1) == Some(&'*') => {
                    comment = true;
                    i += 1;
                }
                '"' | '`' => {
                    i = skip_quoted(&chars, i, ch);
                    continue;
                }
                '\'' if single_quotes => {
                    i = skip_quoted(&chars, i, ch);
                    continue;
                }
                // In Rust a quote is a character (`'x'`, `'\n'`) or a lifetime; a lifetime has no closing quote and is left alone.
                '\'' => {
                    if chars.get(i + 1) == Some(&'\\') {
                        i = chars.iter().skip(i + 2).take(8).position(|&c| c == '\'').map_or(i + 1, |close| i + 2 + close + 1);
                    } else if chars.get(i + 2) == Some(&'\'') {
                        i += 3;
                    } else {
                        i += 1;
                    }
                    continue;
                }
                '(' | '[' => depth += 1,
                '{' => {
                    depth += 1;
                    opened = true;
                }
                ')' | ']' | '}' => depth -= 1,
                ';' if depth <= 0 => return at,
                _ => {}
            }
            i += 1;
        }
        if opened && depth <= 0 {
            return at;
        }
    }
    last
}

/// Where a function or a class of Python ends that begins at line `from`: before the first line that is not in it.
fn python_end(lines: &[&str], from: usize) -> usize {
    let indent = |line: &str| line.len() - line.trim_start().len();
    let base = indent(lines[from]);
    let mut end = from;
    let mut head_done = lines[from].trim_end().ends_with(':');
    for (at, line) in lines.iter().enumerate().skip(from + 1).take(MOST_BLOCK) {
        if line.trim().is_empty() {
            continue;
        }
        if !head_done {
            end = at;
            head_done = line.trim_end().ends_with(':');
            continue;
        }
        if indent(line) <= base {
            break;
        }
        end = at;
    }
    end
}

/// The lines (from 1, both ends in) of the item that begins at `line` of a file: the comments and attributes right above it, and
/// everything down to its end.
pub fn block_at(text: &str, path: &str, line: usize) -> Option<(usize, usize)> {
    let lines: Vec<&str> = text.lines().collect();
    if line == 0 || line > lines.len() {
        return None;
    }
    let ext = extension(path).to_ascii_lowercase();
    let mut start = line - 1;
    while start > 0 && line - start <= MOST_ABOVE && leads(lines[start - 1], &ext) {
        start -= 1;
    }
    let end = if ext == "py" { python_end(&lines, line - 1) } else { braced_end(&lines, line - 1, matches!(ext.as_str(), "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs")) };
    Some((start + 1, end + 1))
}

/// A symbol as the words that go along: where it is, and all of it. The line that it was found at may have moved since: it is the
/// declaration of its name and kind that is nearest to that line.
pub fn symbol_text(text: &str, symbol: &Symbol) -> Option<String> {
    let found = symbols_in(&symbol.path, text).into_iter().filter(|other| other.name == symbol.name && other.kind == symbol.kind).min_by_key(|other| other.line.abs_diff(symbol.line))?;
    let (from, to) = block_at(text, &symbol.path, found.line)?;
    let body: Vec<&str> = text.lines().skip(from - 1).take(to - from + 1).collect();
    let mut body = body.join("\n");
    if body.len() > MOST_SYMBOL_BYTES {
        let mut cut = MOST_SYMBOL_BYTES;
        while !body.is_char_boundary(cut) {
            cut -= 1;
        }
        body.truncate(cut);
        body.push_str("\n... cut");
    }
    Some(format!("// {}:{from}-{to}  ({} {})\n{body}\n", symbol.path, symbol.kind, symbol.name))
}

/// The most that a symbol's words weigh.
const MOST_SYMBOL_BYTES: usize = 64 * 1024;

/// Whether the source of a path is read for symbols: a language that is known, and not what is built or fetched.
pub fn scannable(path: &str) -> bool {
    matches!(extension(path).to_ascii_lowercase().as_str(), "rs" | "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "py")
        && !path.ends_with(".d.ts")
        && !path.contains(".min.")
        && !path.split('/').any(|part| matches!(part, "node_modules" | "target" | "vendor" | "dist" | "build" | ".git"))
}

// ---- a page ----------------------------------------------------------------------------------------------------------------

/// What a page of the web says, as words.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Page {
    pub title: String,
    pub description: String,
    pub text: String,
}

/// Whether what a server sent is a page, rather than words: the first of it says so.
pub fn is_html(text: &str) -> bool {
    let head: String = text.trim_start().chars().take(1024).collect::<String>().to_ascii_lowercase();
    head.starts_with("<!doctype html") || head.starts_with("<html") || head.contains("<head") || head.contains("<body") || head.contains("<title")
}

/// The characters that an entity (`&amp;`, `&#39;`, `&#x27;`) stands for, when it is one that is known.
fn entity(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "mdash" => '\u{2014}',
        "ndash" => '\u{2013}',
        "hellip" => '\u{2026}',
        "lsquo" | "rsquo" => '\'',
        "ldquo" | "rdquo" => '"',
        "copy" => '\u{a9}',
        "middot" => '\u{b7}',
        "bull" => '\u{2022}',
        "rarr" => '\u{2192}',
        "larr" => '\u{2190}',
        _ => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => number.parse().ok()?,
            };
            char::from_u32(code)?
        }
    })
}

fn decode(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        // An entity ends within ten bytes of its `&`, so the `;` is looked for no further: a text of `&` run together was read to its end from each of them, the square of its size.
        match rest.bytes().take(11).position(|byte| byte == b';').and_then(|semi| entity(&rest[1..semi]).map(|ch| (ch, semi))) {
            Some((ch, semi)) => {
                out.push(ch);
                rest = &rest[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Words of a page put on its text, with their whitespace made one space: what was between two tags and had a space at its edge
/// keeps it, so that `a <b>b</b> c` is not `ab c`.
fn push_text(out: &mut String, raw: &str) {
    let decoded = decode(raw);
    let words: Vec<&str> = decoded.split_whitespace().collect();
    let space = |out: &mut String| {
        if !out.is_empty() && !out.ends_with(char::is_whitespace) {
            out.push(' ');
        }
    };
    if words.is_empty() {
        if !raw.is_empty() {
            space(out);
        }
        return;
    }
    if decoded.starts_with(char::is_whitespace) {
        space(out);
    }
    out.push_str(&words.join(" "));
    if decoded.ends_with(char::is_whitespace) {
        out.push(' ');
    }
}

/// Where the tag that begins at `at` ends (at its `>`), when it is one: it begins with a letter, a `/` or a `!`, and a `>` inside the
/// quotes of an attribute is not its end.
fn tag_end(bytes: &[u8], at: usize) -> Option<usize> {
    let next = *bytes.get(at + 1)?;
    if !(next.is_ascii_alphabetic() || next == b'/' || next == b'!') {
        return None;
    }
    let mut quote = 0u8;
    for (i, &byte) in bytes.iter().enumerate().skip(at + 1).take(4096) {
        match (quote, byte) {
            (0, b'"' | b'\'') => quote = byte,
            (q, b) if q != 0 && q == b => quote = 0,
            (0, b'>') => return Some(i),
            _ => {}
        }
    }
    None
}

/// The value of an attribute of a tag, in any case of its name.
fn attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(found) = lower[from..].find(name) {
        let at = from + found;
        let rest = tag[at + name.len()..].trim_start();
        if (at == 0 || lower.as_bytes()[at - 1].is_ascii_whitespace())
            && let Some(value) = rest.strip_prefix('=')
        {
            let value = value.trim_start();
            return Some(match value.chars().next()? {
                quote @ ('"' | '\'') => value[1..].split(quote).next()?.to_string(),
                _ => value.split(|ch: char| ch.is_whitespace() || ch == '>').next()?.to_string(),
            });
        }
        from = at + name.len();
    }
    None
}

/// Lines trimmed, no more than one blank line in a row, no blank at either end.
fn tidy(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut blank = true;
    for line in text.lines().map(str::trim) {
        if line.is_empty() {
            if !blank {
                out.push('\n');
            }
            blank = true;
        } else {
            out.push_str(line);
            out.push('\n');
            blank = false;
        }
    }
    out.trim_end().to_string()
}

/// A page of HTML as words: its title and description, and its text with the headings (`#`), the list items (`-`) and the paragraphs
/// kept as lines, and none of its scripts, styles, menus and pictures. This is not a browser: a page that is made by its scripts says
/// next to nothing here, and is said to.
pub fn page_text(html: &str) -> Page {
    let lower = html.to_ascii_lowercase();
    let bytes = html.as_bytes();
    let (mut title, mut description) = (String::new(), String::new());
    let mut out = String::new();
    let mut i = 0;
    while i < html.len() {
        if bytes[i] != b'<' {
            let next = html[i..].find('<').map_or(html.len(), |at| i + at);
            push_text(&mut out, &html[i..next]);
            i = next;
            continue;
        }
        if html[i..].starts_with("<!--") {
            i = html[i..].find("-->").map_or(html.len(), |at| i + at + 3);
            continue;
        }
        let Some(end) = tag_end(bytes, i) else {
            push_text(&mut out, "<");
            i += 1;
            continue;
        };
        let tag = &html[i + 1..end];
        let closing = tag.starts_with('/');
        let name = tag.trim_start_matches('/').chars().take_while(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
        i = end + 1;
        match name.as_str() {
            "script" | "style" | "noscript" | "svg" | "template" | "iframe" | "object" | "select" | "canvas" | "nav" if !closing => {
                let close = format!("</{name}");
                i = lower[i..].find(&close).and_then(|at| lower[i + at..].find('>').map(|gt| i + at + gt + 1)).unwrap_or(html.len());
            }
            "title" if !closing => {
                let stop = lower[i..].find("</title").map_or(html.len(), |at| i + at);
                title = decode(&html[i..stop]).split_whitespace().collect::<Vec<_>>().join(" ");
                i = stop;
            }
            "meta" if description.is_empty() => {
                let key = attr(tag, "name").or_else(|| attr(tag, "property")).unwrap_or_default().to_ascii_lowercase();
                if key == "description" || key == "og:description" {
                    description = decode(&attr(tag, "content").unwrap_or_default()).split_whitespace().collect::<Vec<_>>().join(" ");
                }
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                if closing {
                    out.push('\n');
                } else {
                    out.push_str("\n\n");
                    out.push_str(&"#".repeat(name[1..].parse().unwrap_or(1)));
                    out.push(' ');
                }
            }
            "li" if !closing => out.push_str("\n- "),
            "br" | "hr" | "tr" | "p" | "div" | "section" | "article" | "header" | "footer" | "main" | "aside" | "ul" | "ol" | "table" | "pre" | "blockquote" | "form" | "dl"
            | "dt" | "dd" | "figure" | "figcaption" | "details" | "summary" => out.push('\n'),
            "td" | "th" if !closing => out.push_str(" | "),
            _ => {}
        }
    }
    Page { title, description, text: tidy(&out) }
}

/// How much of a page goes along, in characters.
pub const MOST_PAGE_TEXT: usize = 12_000;

/// The host of an address: what is between the `//` and the next `/`, `?` or `#`.
pub fn host_of(url: &str) -> &str {
    url.split_once("://").map_or(url, |(_, rest)| rest).split(['/', '?', '#']).next().unwrap_or(url)
}

/// What a server sent for an address, as the words that go along: for a page its title, description and text, for anything else the
/// words themselves, in both cases cut to what is worth sending.
pub fn url_snapshot(url: &str, body: &[u8]) -> Result<Snapshot, String> {
    let raw = String::from_utf8_lossy(body);
    let page = if is_html(&raw) { page_text(&raw) } else { Page { text: raw.trim().to_string(), ..Page::default() } };
    if page.text.is_empty() && page.title.is_empty() && page.description.is_empty() {
        return Err(tr!("the page has no words in it (it may be one that its scripts make)").to_string());
    }
    // Cut between whole clusters, so that a flag or a family of emoji at the cut is kept whole or left out.
    let kept = crate::graphemes::head(&page.text, MOST_PAGE_TEXT);
    let mut text = kept.to_string();
    if kept.len() < page.text.len() {
        text.push_str("\n\n... the page goes on: it was cut here");
    }
    let name = if page.title.is_empty() { host_of(url).to_string() } else { page.title.clone() };
    let mut out = format!("# {name}\n\nSource: {url}\n");
    if !page.description.is_empty() {
        out.push_str(&format!("\n{}\n", page.description));
    }
    if !text.is_empty() {
        out.push_str(&format!("\n{text}\n"));
    }
    Ok(Snapshot { kind: Kind::Url, label: name, text: out })
}

// ---- git: a commit or a branch ---------------------------------------------------------------------------------------------

/// How many commits and how many branches the list of `@git:` is made from.
const MOST_COMMITS_READ: usize = 30;
const MOST_BRANCHES_READ: usize = 20;

/// The longest that a subject or a name is kept in a row of the list.
const MOST_ROW_CHARS: usize = 120;

/// What git said, as one line of a row: the whitespace runs are one space, and what no line can show (control characters, the marks that turn the direction of
/// the text round) is left out; cut at the end of a whole grapheme.
fn row_line(text: &str) -> String {
    let clean: String = text.chars().map(|ch| if ch.is_whitespace() { ' ' } else { ch }).filter(|ch| !ch.is_control() && !matches!(ch, '\u{200e}' | '\u{200f}' | '\u{61c}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')).collect();
    crate::graphemes::head(clean.split_whitespace().collect::<Vec<_>>().join(" ").as_str(), MOST_ROW_CHARS).to_string()
}

/// The rows of `@git:` from what git said: the commits as they came (the newest first), then the branches, the one that the clone is on first. A branch whose name
/// has a space or a control character in it is not a name that can be typed, so it is no row. `now` is the moment that "how long ago" is told at.
pub fn git_refs_of(commits: &[gitops::Commit], branches: &[gitops::BranchRef], now: SystemTime) -> Vec<GitRef> {
    // A date that git has from a commit's author is a number that no clock need hold (`UNIX_EPOCH` plus a hundred thousand years panics on Windows): it is a date in the future, "just now".
    let ago = |time: i64| (time > 0).then(|| crate::elapsed::ago_at(now, crate::asked::time_of_secs(time as u64).unwrap_or(now)));
    let mut out: Vec<GitRef> = commits
        .iter()
        .filter(|commit| !commit.oid.is_empty() && !commit.short.is_empty())
        .take(MOST_COMMITS_READ)
        .map(|commit| {
            let who = row_line(&commit.author);
            let about = match ago(commit.time) {
                Some(ago) if !who.is_empty() => format!("{who} \u{b7} {ago}"),
                Some(ago) => ago,
                None => who,
            };
            GitRef { kind: GitKind::Commit, rev: commit.oid.clone(), name: commit.short.clone(), subject: row_line(&commit.subject), about, current: false }
        })
        .collect();
    let mut named: Vec<&gitops::BranchRef> = branches.iter().filter(|branch| !branch.name.is_empty() && !branch.name.chars().any(|ch| ch.is_whitespace() || ch.is_control())).collect();
    // Stable: the others stay in the order that git gave them (the project's own, newest first, then the remote's).
    named.sort_by_key(|branch| !branch.current);
    out.extend(named.into_iter().take(MOST_BRANCHES_READ).map(|branch| GitRef {
        kind: GitKind::Branch,
        rev: branch.name.clone(),
        name: branch.name.clone(),
        subject: row_line(&branch.subject),
        about: ago(branch.time).unwrap_or_default(),
        current: branch.current,
    }));
    out
}

/// The rows of `@git:` for a clone: read away from the keys, where git may be waited for. A clone that git cannot read has none.
pub fn history_of(root: &Path, now: SystemTime) -> Vec<GitRef> {
    let commits = gitops::log(root, MOST_COMMITS_READ).unwrap_or_default();
    let branches = gitops::branches(root).unwrap_or_default();
    git_refs_of(&commits, &branches, now)
}

/// `1 file` or `3 files`.
fn files_said(files: usize) -> String {
    if files == 1 { "1 file".to_string() } else { format!("{files} files") }
}

/// A commit as the words that go along: what `git show` said of it, under a line that names it and one that counts what it changed.
pub fn commit_snapshot(git: &GitRef, shown: &str) -> Result<Snapshot, String> {
    if shown.trim().is_empty() {
        return Err(tr_f!("the commit {} has nothing to show", git.name));
    }
    let (files, added, removed) = diff_counts(shown);
    let text = format!("# Commit {}: {}\n# {}, +{added} -{removed}\n\n{}", git.name, git.subject, files_said(files), clip_patch(shown, MOST_PATCH));
    Ok(Snapshot { kind: Kind::Git, label: git.name.clone(), text })
}

/// A branch as the words that go along: the commits that it has beyond the trunk, and the change that they make. Where the project has no trunk of the usual
/// names, or the branch is the trunk, the newest of its commits and no change.
pub fn branch_snapshot(git: &GitRef, beyond: &gitops::Beyond) -> Result<Snapshot, String> {
    let name = &git.name;
    let changes = !beyond.patch.trim().is_empty();
    let mut text = match &beyond.base {
        Some(base) if beyond.commits.is_empty() && !changes => return Err(tr_f!("the branch {name} has nothing that {base} has not", name = name, base = base)),
        Some(base) => format!("# Branch {name}: what it has that {base} has not\n"),
        None if beyond.commits.is_empty() => return Err(tr_f!("the branch {name} has no commits", name = name)),
        None => format!("# Branch {name}: its newest commits\n"),
    };
    if changes {
        let (files, added, removed) = diff_counts(&beyond.patch);
        text.push_str(&format!("# {}, +{added} -{removed}\n", files_said(files)));
    }
    text.push_str("\n## Commits, newest first\n\n");
    for line in &beyond.commits {
        text.push_str(line);
        text.push('\n');
    }
    if beyond.commits.len() >= gitops::MOST_BRANCH_COMMITS {
        text.push_str("... and perhaps more: only the newest are listed\n");
    }
    if changes {
        text.push_str("\n## Changes\n\n");
        text.push_str(&clip_patch(&beyond.patch, MOST_PATCH));
    }
    Ok(Snapshot { kind: Kind::Git, label: name.clone(), text })
}

fn read_git(root: &Path, git: &GitRef) -> Result<Snapshot, String> {
    match git.kind {
        GitKind::Commit => commit_snapshot(git, &gitops::commit_text(root, &git.rev).map_err(|why| why.to_string())?),
        GitKind::Branch => branch_snapshot(git, &gitops::branch_beyond(root, &git.name).map_err(|why| why.to_string())?),
    }
}

// ---- reading ---------------------------------------------------------------------------------------------------------------

/// How many source files are read for symbols, how big one can be, and how many symbols are kept.
const MOST_SCANNED: usize = 6000;
const MOST_SOURCE_BYTES: u64 = 1 << 20;
const MOST_SYMBOLS: usize = 80_000;

/// The functions and types of a project's source: read away from the keys, once.
pub fn scan_symbols(root: &Path, files: &[String]) -> Vec<Symbol> {
    let mut out = Vec::new();
    for path in files.iter().filter(|path| scannable(path)).take(MOST_SCANNED) {
        let full = root.join(path);
        if std::fs::metadata(&full).map_or(true, |meta| !meta.is_file() || meta.len() > MOST_SOURCE_BYTES) {
            continue;
        }
        if let Ok(text) = std::fs::read_to_string(&full) {
            out.extend(symbols_in(path, &text));
        }
        if out.len() >= MOST_SYMBOLS {
            break;
        }
    }
    out
}

/// What is to be read, read: away from the keys, where a program may be waited for.
pub fn read(root: &Path, want: &Want, files: &[String]) -> Result<Snapshot, String> {
    match want {
        Want::Diff { branch } => read_diff(root, *branch, None),
        Want::DiffAgainst(base) => read_diff(root, true, Some(base)),
        Want::Folder(path) => read_folder(root, path, files),
        Want::Url(url) => url_snapshot(url, &fetch(url)?),
        Want::Symbol(symbol) => {
            let text = std::fs::read_to_string(root.join(&symbol.path)).map_err(|why| tr_f!("{} could not be read: {}", symbol.path, crate::io_words::why(&why)))?;
            let text = symbol_text(&text, symbol).ok_or_else(|| tr_f!("{} is not in {} any more", symbol.name, symbol.path))?;
            Ok(Snapshot { kind: Kind::Symbol, label: symbol.name.clone(), text })
        }
        Want::Thread(thread, tools) => Ok(Snapshot { kind: Kind::Thread, label: super::thread_refs::label_of(thread), text: super::thread_refs::read(thread, root, *tools)? }),
        Want::Git(git) => read_git(root, git),
    }
}

/// The changes of the project as a block of words: the branch's, against the base that a person picked where there is one (`base`), and the usual one where not, or what is not committed.
fn read_diff(root: &Path, branch: bool, base: Option<&str>) -> Result<Snapshot, String> {
    let name = root.file_name().and_then(|name| name.to_str()).unwrap_or("the project");
    let (about, patch) = if branch {
        match base {
            Some(base) => (["everything that this branch changed since it left", base].join(" "), gitops::diff_against(root, None, base, gitops::context::USUAL).map_err(|why| why.to_string())?),
            None => ("everything that this branch changed since it left the trunk".to_string(), gitops::diff_all(root, None, Scope::BranchBase).map_err(|why| why.to_string())?),
        }
    } else {
        let staged = gitops::diff_all(root, None, Scope::Staged).map_err(|why| why.to_string())?;
        let loose = gitops::diff_all(root, None, Scope::Unstaged).map_err(|why| why.to_string())?;
        let mut both = String::new();
        if !staged.trim().is_empty() {
            both.push_str("## Staged\n\n");
            both.push_str(&staged);
        }
        if !loose.trim().is_empty() {
            if !both.is_empty() {
                both.push('\n');
            }
            both.push_str("## Not staged\n\n");
            both.push_str(&loose);
        }
        ("what changed and is not committed".to_string(), both)
    };
    if patch.trim().is_empty() {
        return Err("nothing has changed".to_string());
    }
    let (files, added, removed) = diff_counts(&patch);
    let text = format!("# Changes in {name}: {about}\n# {}, +{added} -{removed}\n\n{}", files_said(files), clip_patch(&patch, MOST_PATCH));
    Ok(Snapshot { kind: Kind::Diff, label: diff_label(files, added, removed, branch), text })
}

fn read_folder(root: &Path, folder: &str, files: &[String]) -> Result<Snapshot, String> {
    let folder = folder.trim_end_matches('/');
    let prefix = format!("{folder}/");
    let mut inside: Vec<&String> = files.iter().filter(|path| path.starts_with(&prefix)).collect();
    if inside.is_empty() {
        return Err(tr_f!("{folder}/ has no files that are listed", folder = folder));
    }
    inside.sort();
    let more = inside.len().saturating_sub(MOST_LISTED);
    let entries: Vec<(String, u64)> = inside.into_iter().take(MOST_LISTED).map(|path| (path.clone(), std::fs::metadata(root.join(path)).map_or(0, |meta| meta.len()))).collect();
    Ok(Snapshot { kind: Kind::Folder, label: format!("{folder}/"), text: folder_text(folder, &entries, more) })
}

/// How much of a page is read from the program that fetches it, and how long it may take.
const MOST_PAGE_BYTES: u64 = 2_000_000;

/// A page of the web, by `curl` (there is no client of its own in Cursio): http and https only, also after a redirect, and the
/// address is an argument, never a part of a command line that a shell reads. An error page (a 404, a 503) and half a page (a time that ran out, a link that
/// dropped) are no page: the person is told that it could not be fetched, and the agent is not given an error page as if it were the one that was asked for.
fn fetch(url: &str) -> Result<Vec<u8>, String> {
    fetch_with(crate::agents::on_path("curl").as_os_str(), url)
}

/// The words of the command line before the address: `-q` first, so that the person's own `.curlrc` is not read (it turns the config file off
/// only as the FIRST word; a `user`, a `header` or a `cookie` in it would go to the host of whatever address an agent's text led to). `--fail` makes a status of 400 or more end
/// curl with 22 and no body, so that the page that says `Not Found` is not read as the page.
const FETCH_WORDS: [&str; 15] =
    ["-q", "--silent", "--show-error", "--fail", "--location", "--max-redirs", "5", "--max-time", "15", "--proto", "=http,https", "--proto-redir", "=http,https", "--user-agent", "Cursio"];

/// `fetch` with the program given, so that a test stands in for it.
fn fetch_with(program: &std::ffi::OsStr, url: &str) -> Result<Vec<u8>, String> {
    use std::io::Read as _;
    use std::process::Stdio;
    if !crate::chat_offer::looks_like_url(url) {
        return Err("that is not an address that can be fetched".to_string());
    }
    let mut child = crate::os_exec::command(program)
        .args(FETCH_WORDS)
        .arg("--")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|why| format!("curl could not be run: {}", crate::io_words::why(&why)))?;
    let mut body = Vec::new();
    if let Some(out) = child.stdout.take() {
        let _ = out.take(MOST_PAGE_BYTES + 1).read_to_end(&mut body);
    }
    // A page of more than the most is ended here and cut: that is a page, whatever curl says of an end that it did not choose.
    let cut = body.len() as u64 > MOST_PAGE_BYTES;
    if cut {
        let _ = child.kill();
        body.truncate(MOST_PAGE_BYTES as usize);
    }
    let status = child.wait().map_err(|why| format!("curl did not end: {}", crate::io_words::why(&why)))?;
    // Any other end that is not a success has no page: what came before it is half of one (a time that ran out, a link that dropped).
    if !status.success() && !cut {
        let mut why = String::new();
        if let Some(err) = child.stderr.take() {
            let _ = err.take(2048).read_to_string(&mut why);
        }
        return Err(tr_f!("the page could not be fetched: {}", why_it_could_not_fetch(&why)));
    }
    Ok(body)
}

/// What the program that fetches a page said of why it could not, as the one line that a person reads: its first line that has words in it,
/// without the head that names the program and the number of its answer (`curl: (6) Could not resolve host: x`), which is nothing to read.
fn why_it_could_not_fetch(said: &str) -> String {
    let line = said.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("");
    let line = line.strip_prefix("curl:").map_or(line, str::trim_start);
    let line = line
        .strip_prefix('(')
        .and_then(|rest| rest.split_once(')'))
        .filter(|(number, _)| !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()))
        .map_or(line, |(_, rest)| rest.trim_start());
    if line.is_empty() { "it did not answer".to_string() } else { line.to_string() }
}

#[cfg(test)]
mod fetch_words_tests;

#[cfg(test)]
mod curlrc_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod hostile_times_tests;
#[cfg(test)]
mod tests {
    use super::*;

    fn symbol(name: &str, kind: &'static str, path: &str, line: usize) -> Symbol {
        Symbol { name: name.into(), kind, path: path.into(), line }
    }

    #[test]
    fn what_a_terminal_says_is_its_last_lines_without_the_blank_ones_at_the_end() {
        let tail = "$ cargo test\nrunning 3 tests   \n\nok\n\n\n";
        let snapshot = terminal_snapshot("zsh", tail).unwrap();
        assert_eq!(snapshot.kind, Kind::Terminal);
        assert_eq!(snapshot.label, "zsh");
        assert!(snapshot.text.starts_with("# Terminal: zsh\n# The last 4 lines of its screen\n\n$ cargo test\nrunning 3 tests\n\nok\n"), "{}", snapshot.text);
        assert!(terminal_snapshot("zsh", "\n  \n").is_err());
        assert!(terminal_snapshot("zsh", "").is_err());
        // More than the most is cut from the top.
        let long: String = (0..200).map(|n| format!("line {n}\n")).collect();
        let cut = terminal_snapshot("zsh", &long).unwrap();
        assert!(cut.text.contains("line 199") && cut.text.contains("line 120") && !cut.text.contains("line 119\n"), "{}", cut.text);
        assert!(cut.text.contains(&format!("The last {TERMINAL_LINES} lines")));
    }

    #[test]
    fn a_patch_is_counted_by_its_hunks_and_not_by_its_headers() {
        let patch = "diff --git a/a.rs b/a.rs\nindex 1..2 100644\n--- a/a.rs\n+++ b/a.rs\n@@ -1,3 +1,3 @@\n keep\n-old\n+new\n+newer\ndiff --git a/b.sql b/b.sql\n--- a/b.sql\n+++ b/b.sql\n@@ -1 +1 @@\n--- a comment that was removed\n+-- a comment\n";
        assert_eq!(diff_counts(patch), (2, 3, 2));
        assert_eq!(diff_counts(""), (0, 0, 0));
        assert_eq!(diff_label(2, 3, 2, false), "2 files +3 -2");
        assert_eq!(diff_label(1, 0, 4, true), "Branch: 1 file +0 -4");
    }

    #[test]
    fn a_patch_that_is_too_long_is_cut_at_a_line_and_says_so() {
        let patch: String = (0..100).map(|n| format!("+line {n:03}\n")).collect();
        assert_eq!(clip_patch(&patch, patch.len()), patch);
        let cut = clip_patch(&patch, 50);
        assert!(cut.starts_with("+line 000\n+line 001\n"));
        assert!(!cut.contains("+line 010"), "{cut}");
        assert!(cut.contains("the patch goes on"));
        // A cut in the middle of a letter is moved back to where a letter begins.
        let wide = "é".repeat(100);
        assert!(clip_patch(&wide, 51).contains("the patch goes on"));
    }

    #[test]
    fn a_folder_is_its_files_with_their_sizes_and_how_many_were_left_out() {
        let entries = vec![("src/a.rs".to_string(), 120), ("src/b.rs".to_string(), 4096)];
        let text = folder_text("src/", &entries, 0);
        assert_eq!(text, "# Folder: src/\n# 2 files\n\nsrc/a.rs  (120 B)\nsrc/b.rs  (4.0 KB)\n");
        assert!(folder_text("src", &entries, 7).ends_with("... and 7 more files\n"));
        assert!(folder_text("src", &entries, 7).contains("# 9 files"));
    }

    #[test]
    fn a_folder_of_one_file_and_one_left_out_say_file_and_not_files() {
        let one = vec![("src/a.rs".to_string(), 120)];
        assert!(folder_text("src", &one, 0).starts_with("# Folder: src/\n# 1 file\n"));
        assert!(folder_text("src", &one, 1).contains("# 2 files\n"));
        assert!(folder_text("src", &one, 1).ends_with("... and 1 more file\n"));
        assert!(folder_text("src", &one, 2).ends_with("... and 2 more files\n"));
    }

    #[test]
    fn rust_declarations_are_found_with_their_names() {
        let source = "\
//! A module.
use std::fmt;

/// A thing.
pub struct Thing {
    a: u8,
}

pub(crate) enum Kind { A, B }

impl Thing {
    pub fn new() -> Thing { Thing { a: 1 } }
    pub(super) async fn load(&self) {}
    const fn size() -> usize { 1 }
    unsafe fn raw() {}
}

pub trait Speak {
    fn say(&self);
}

pub const MOST: usize = 3;
static NAME: &str = \"x\";
type Alias = u8;
pub extern \"C\" fn hook() {}
fn _hidden() {}
const _: () = ();

#[test]
fn a_test_is_not_named() {}

#[gpui_kit::test]
fn nor_is_a_window_test() {}

fn after_the_tests() {}
";
        let found: Vec<(String, &str, usize)> = symbols_in("src/a.rs", source).into_iter().map(|s| (s.name, s.kind, s.line)).collect();
        let want = |name: &str, kind: &str, line: usize| (name.to_string(), kind.to_string(), line);
        let found: Vec<(String, String, usize)> = found.into_iter().map(|(n, k, l)| (n, k.to_string(), l)).collect();
        assert_eq!(
            found,
            vec![
                want("Thing", "struct", 5),
                want("Kind", "enum", 9),
                want("new", "fn", 12),
                want("load", "fn", 13),
                want("size", "fn", 14),
                want("raw", "fn", 15),
                want("Speak", "trait", 18),
                want("say", "fn", 19),
                want("MOST", "const", 22),
                want("NAME", "static", 23),
                want("Alias", "type", 24),
                want("hook", "fn", 25),
                want("_hidden", "fn", 26),
                want("after_the_tests", "fn", 35),
            ]
        );
        // Comments, uses and what is not a declaration are not.
        assert!(symbols_in("a.rs", "// fn in_a_comment() {}\n/// pub struct Doc;\nlet x = fn_like();\n").is_empty());
        assert!(symbols_in("a.rs", "pubfn x() {}\n").is_empty());
    }

    #[test]
    fn typescript_javascript_and_python_declarations_are_found_at_the_left_edge() {
        let ts = "\
import x from 'y';
export function load(a: number) {
  const inner = 1;
}
export default class Store extends Base {
  method() {}
}
export interface Row { a: number }
type Id = string;
declare type Pair<T> = [T, T];
export const MAX = 3;
const handler = async (e) => {};
export async function* stream() {}
enum Color { Red }
let plain;
";
        let names: Vec<(String, &str)> = symbols_in("web/a.ts", ts).into_iter().map(|s| (s.name, s.kind)).collect();
        let names: Vec<(&str, &str)> = names.iter().map(|(n, k)| (n.as_str(), *k)).collect();
        assert_eq!(names, [("load", "fn"), ("Store", "class"), ("Row", "interface"), ("Id", "type"), ("Pair", "type"), ("MAX", "const"), ("handler", "const"), ("stream", "fn"), ("Color", "enum")]);
        let py = "import os\ndef main():\n    pass\nclass Tool:\n    def run(self):\n        def inner():\n            pass\n    async def go(self): pass\n";
        let names: Vec<(String, &str)> = symbols_in("a.py", py).into_iter().map(|s| (s.name, s.kind)).collect();
        let names: Vec<(&str, &str)> = names.iter().map(|(n, k)| (n.as_str(), *k)).collect();
        assert_eq!(names, [("main", "fn"), ("Tool", "class"), ("run", "fn"), ("go", "fn")]);
        assert!(symbols_in("notes.md", "fn x() {}").is_empty());
    }

    #[test]
    fn an_item_is_found_with_its_comments_and_to_where_its_braces_close() {
        let source = "\
use a;

/// Does it.
/// Twice.
#[inline]
pub fn run(a: &str) -> usize {
    let s = \"} not a brace\"; // } nor this
    let c = '}';
    let l: &'static str = \"\";
    /* } */
    if a.is_empty() { 0 } else { 1 }
}

pub struct Unit;

pub const LIST: [u8; 3] = [1, 2, 3];

enum E {
    A,
}
";
        assert_eq!(block_at(source, "a.rs", 6), Some((3, 12)), "doc comment and attribute above, closing brace at the end");
        assert_eq!(block_at(source, "a.rs", 14), Some((14, 14)), "no braces: its `;`");
        assert_eq!(block_at(source, "a.rs", 16), Some((16, 16)), "a `;` inside brackets is not its end");
        assert_eq!(block_at(source, "a.rs", 18), Some((18, 20)));
        assert_eq!(block_at(source, "a.rs", 0), None);
        assert_eq!(block_at(source, "a.rs", 99), None);
    }

    #[test]
    fn a_python_item_ends_where_the_indent_comes_back() {
        let source = "import x\n\n@decorator\ndef run(a,\n        b):\n    if a:\n        return 1\n\n    return b\n\nclass Next:\n    pass\n";
        assert_eq!(block_at(source, "a.py", 4), Some((3, 9)));
        assert_eq!(block_at(source, "a.py", 11), Some((11, 12)));
    }

    #[test]
    fn a_script_item_knows_a_quote_of_its_own_from_a_brace() {
        let source = "export function f() {\n  const s = '{';\n  return `}${s}`;\n}\nexport const next = 1;\n";
        assert_eq!(block_at(source, "a.ts", 1), Some((1, 4)));
        assert_eq!(block_at(source, "a.ts", 5), Some((5, 5)));
    }

    #[test]
    fn a_symbol_is_read_where_it_is_now_and_not_where_it_was_found() {
        let was = symbol("run", "fn", "src/a.rs", 3);
        let now = "// moved down\n\n\n\n/// Docs.\nfn run() {\n    body();\n}\n\nfn other() {}\n";
        let text = symbol_text(now, &was).unwrap();
        assert_eq!(text, "// src/a.rs:5-8  (fn run)\n/// Docs.\nfn run() {\n    body();\n}\n");
        assert!(symbol_text("fn other() {}\n", &was).is_none());
        // Of two of one name, the one that is nearest to where it was.
        let two = "fn run() { 1 }\n\n\n\nfn run() { 2 }\n";
        assert!(symbol_text(two, &symbol("run", "fn", "a.rs", 6)).unwrap().contains("{ 2 }"));
        assert!(symbol_text(two, &symbol("run", "fn", "a.rs", 1)).unwrap().contains("{ 1 }"));
        // A symbol whose item is too long is cut.
        let long = format!("fn run() {{\n{}}}\n", "    let x = 1;\n".repeat(280));
        let cut = symbol_text(&long, &symbol("run", "fn", "a.rs", 1)).unwrap();
        assert!(cut.len() < long.len() + 64);
    }

    #[test]
    fn only_the_source_that_is_written_is_scanned() {
        assert!(scannable("src/main.rs") && scannable("web/app.tsx") && scannable("tools/run.py"));
        for out in ["README.md", "web/types.d.ts", "dist/app.js", "web/node_modules/x/index.js", "target/debug/build.rs", "vendor/a/b.rs", "web/app.min.js", "Cargo.toml"] {
            assert!(!scannable(out), "{out}");
        }
    }

    #[test]
    fn a_page_is_its_title_its_description_and_its_text_by_the_line() {
        let html = "<!DOCTYPE html><html><head><title> The  Docs &amp; More </title>
<meta name=\"description\" content=\"What it is &quot;for&quot;\"><style>body { color: red } p > a {}</style>
<script>if (a < b && c > d) { alert('<p>no</p>') }</script></head>
<body><nav><a href=\"/\">Home</a><a href=\"/x\">Menu</a></nav>
<h1>Start</h1><p>Some <b>bold</b> and <a href=\"/a>b\">a link</a>, then&nbsp;more. 1 &lt; 2 &#38; &#x41;.</p>
<!-- a comment <p>hidden</p> -->
<ul><li>one</li><li>two</li></ul>
<h2 class=\"x\">Next</h2><pre>code
  here</pre><svg><text>no</text></svg><table><tr><td>a</td><td>b</td></tr></table>
<p>The end</body></html>";
        let page = page_text(html);
        assert_eq!(page.title, "The Docs & More");
        assert_eq!(page.description, "What it is \"for\"");
        assert!(!page.text.contains("Home") && !page.text.contains("alert") && !page.text.contains("color") && !page.text.contains("hidden") && !page.text.contains("no\n"), "{}", page.text);
        assert!(page.text.starts_with("# Start\n\nSome bold and a link, then more. 1 < 2 & A.\n"), "{}", page.text);
        assert!(page.text.contains("\n- one\n- two\n"), "{}", page.text);
        assert!(page.text.contains("\n## Next\n"), "{}", page.text);
        assert!(page.text.contains("code here") || page.text.contains("code\nhere"), "{}", page.text);
        assert!(page.text.contains("a | b") && page.text.ends_with("The end"), "{}", page.text);
        // A `<` that is not a tag is a letter of the text.
        assert_eq!(page_text("<p>a < b and c > d</p>").text, "a < b and c > d");
    }

    #[test]
    fn a_page_cut_off_in_a_tag_or_with_nothing_in_it_does_not_stop_the_reading() {
        assert_eq!(page_text("<p>one<br").text, "one<br");
        assert_eq!(page_text("<p>x</p><script>never closed").text, "x");
        assert_eq!(page_text("").text, "");
        assert_eq!(page_text("<p>é — ü</p>").text, "é — ü");
        assert_eq!(page_text("<p>&bogus; &#xZZ; &amp</p>").text, "&bogus; &#xZZ; &amp");
    }

    #[test]
    fn what_a_server_sent_is_a_page_when_it_says_so() {
        assert!(is_html("<!DOCTYPE html><html>"));
        assert!(is_html("  \n<html lang=en>"));
        assert!(is_html("<?xml?><head><title>x</title>"));
        assert!(!is_html("# A markdown file\n\nwith words"));
        assert!(!is_html("{\"a\": 1}"));
        assert_eq!(host_of("https://docs.rs/serde/latest?x=1#top"), "docs.rs");
        assert_eq!(host_of("http://localhost:3000"), "localhost:3000");
    }

    #[test]
    fn a_page_goes_along_as_its_source_and_its_words_and_a_page_with_none_is_said_to_have_none() {
        let page = url_snapshot("https://example.com/a", b"<html><head><title>Example</title></head><body><p>Hello</p></body></html>").unwrap();
        assert_eq!((page.kind, page.label.as_str()), (Kind::Url, "Example"));
        assert_eq!(page.text, "# Example\n\nSource: https://example.com/a\n\nHello\n");
        // Words that are not a page go along as they are, named by their host.
        let plain = url_snapshot("https://example.com/notes.md", b"  # Notes\n\nA line\n").unwrap();
        assert_eq!(plain.label, "example.com");
        assert!(plain.text.ends_with("\n# Notes\n\nA line\n"), "{}", plain.text);
        // A page that its scripts make.
        let empty = url_snapshot("https://example.com", b"<html><body><div id=app></div><script>render()</script></body></html>");
        assert!(empty.is_err(), "{:?}", empty.map(|page| page.text));
        assert!(url_snapshot("https://example.com", b"").is_err());
        // A long page is cut, and says so.
        let long = format!("<html><body><p>{}</p></body></html>", "word ".repeat(5000));
        let cut = url_snapshot("https://example.com", long.as_bytes()).unwrap();
        assert!(cut.text.contains("it was cut here") && cut.text.len() < 13_000);
    }

    #[test]
    fn a_file_that_was_kept_for_a_mention_is_known_again_by_its_name() {
        let dir = Path::new("/tmp/cursio-context");
        assert_eq!(kind_of_file("/tmp/cursio-context/diff-3fa2b1c4d5e6.diff", dir), Some(Kind::Diff));
        assert_eq!(kind_of_file("/tmp/cursio-context/url-3fa2.md", dir), Some(Kind::Url));
        assert_eq!(kind_of_file("/tmp/cursio-context/terminal-3fa2.txt", dir), Some(Kind::Terminal));
        // Another folder, another word, a folder deeper, and no name at all are not.
        assert_eq!(kind_of_file("/tmp/other/diff-3fa2.diff", dir), None);
        assert_eq!(kind_of_file("/tmp/cursio-context/pasted-3fa2.png", dir), None);
        assert_eq!(kind_of_file("/tmp/cursio-context/sub/diff-3fa2.diff", dir), None);
        assert_eq!(kind_of_file("", dir), None);
    }

    #[test]
    fn what_a_mention_is_of_is_told_by_its_words() {
        assert_eq!(Want::Diff { branch: true }.words(), "diff:branch");
        assert_eq!(Want::Diff { branch: false }.kind(), Kind::Diff);
        assert_eq!(Want::Folder("src".into()).words(), "src");
        assert_eq!(Want::Symbol(symbol("run", "fn", "a.rs", 1)).kind(), Kind::Symbol);
        assert_eq!(Want::Url("https://x.y".into()).kind().word(), "url");
        for kind in Kind::ALL {
            assert!(!kind.title().is_empty() && !kind.icon().is_empty() && !kind.extension().is_empty());
        }
    }

    #[test]
    fn a_folder_that_is_listed_is_read_with_its_sizes_and_one_that_is_not_is_said_to_be_empty() {
        let dir = crate::testkit::scratch::fresh("context-folder");
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/a.rs"), "12345").unwrap();
        std::fs::write(dir.join("src/b.rs"), "").unwrap();
        let files: Vec<String> = ["src/b.rs", "src/a.rs", "lib/c.rs"].iter().map(|path| path.to_string()).collect();
        let read = read(&dir, &Want::Folder("src".into()), &files).unwrap();
        assert_eq!((read.kind, read.label.as_str()), (Kind::Folder, "src/"));
        assert_eq!(read.text, "# Folder: src/\n# 2 files\n\nsrc/a.rs  (5 B)\nsrc/b.rs  (0 B)\n");
        assert!(super::read(&dir, &Want::Folder("docs".into()), &files).is_err());
        // A symbol is read from the file that it is in.
        std::fs::write(dir.join("src/a.rs"), "/// Hi.\nfn run() {\n}\n").unwrap();
        let read = super::read(&dir, &Want::Symbol(symbol("run", "fn", "src/a.rs", 2)), &files).unwrap();
        assert_eq!(read.text, "// src/a.rs:1-3  (fn run)\n/// Hi.\nfn run() {\n}\n");
        assert!(super::read(&dir, &Want::Symbol(symbol("gone", "fn", "src/a.rs", 2)), &files).is_err());
        assert!(super::read(&dir, &Want::Symbol(symbol("run", "fn", "src/none.rs", 2)), &files).is_err());
        assert_eq!(scan_symbols(&dir, &files).iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["run"]);
    }

    /// Runs `git` in `dir` with a name and an address of its own, for a test that commits: a runner has no account to guess them from, and a commit with none fails there.
    fn git_in(dir: &std::path::Path, args: &[&str]) {
        let ran = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(dir)
            .output()
            .expect("git runs");
        assert!(ran.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ran.stderr));
    }

    #[test]
    fn the_changes_are_what_is_staged_and_what_is_not_with_their_counts_and_nothing_once_it_is_committed() {
        let dir = crate::testkit::scratch::fresh("context-diff");
        let git = |args: &[&str]| git_in(&dir, args);
        git(&["init", "-q"]);
        std::fs::write(dir.join("a.txt"), "one\ntwo\n").unwrap();
        std::fs::write(dir.join("b.txt"), "x\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "first"]);
        assert_eq!(read(&dir, &Want::Diff { branch: false }, &[]).err().as_deref(), Some("nothing has changed"));
        // One change is staged, the other is not.
        std::fs::write(dir.join("b.txt"), "x\ny\n").unwrap();
        git(&["add", "b.txt"]);
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        let read = read(&dir, &Want::Diff { branch: false }, &[]).unwrap();
        assert_eq!((read.kind, read.label.as_str()), (Kind::Diff, "2 files +1 -1"));
        let staged = read.text.find("## Staged").expect("the staged half");
        let loose = read.text.find("## Not staged").expect("the other half");
        assert!(staged < loose && read.text.contains("+y") && read.text.contains("-two"), "{}", read.text);
        assert!(read.text.starts_with("# Changes in cursio-context-diff-"), "{}", read.text);
    }

    #[test]
    fn the_changes_of_the_branch_are_read_against_the_base_that_was_picked_in_the_branch_view_and_say_which() {
        let dir = crate::testkit::scratch::fresh("context-base");
        let git = |args: &[&str]| git_in(&dir, args);
        // `develop` is made from `main` with `d.txt`; `feature` is made from `develop` with `f.txt` and is checked out: against `main` the branch changed both files, against `develop` one.
        git(&["init", "-q"]);
        git(&["symbolic-ref", "HEAD", "refs/heads/main"]);
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "first"]);
        git(&["switch", "-q", "-c", "develop"]);
        std::fs::write(dir.join("d.txt"), "d\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "on develop"]);
        git(&["switch", "-q", "-c", "feature"]);
        std::fs::write(dir.join("f.txt"), "f\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "on feature"]);

        let usual = read(&dir, &Want::Diff { branch: true }, &[]).unwrap();
        assert!(usual.text.contains("+++ b/d.txt") && usual.text.contains("+++ b/f.txt"), "against the usual base the branch has both files: {}", usual.text);
        assert!(!usual.text.contains("develop"), "and the words do not name a base that was not picked: {}", usual.text);

        let picked = read(&dir, &Want::DiffAgainst("develop".into()), &[]).unwrap();
        assert!(picked.text.contains("+++ b/f.txt") && !picked.text.contains("d.txt"), "against the base that was picked the branch has the one file, as the view lists it: {}", picked.text);
        assert!(picked.text.contains("develop"), "and the words say which base they were read against: {}", picked.text);
        assert_eq!(picked.kind, Kind::Diff);
        assert_ne!(Want::DiffAgainst("develop".into()).words(), Want::Diff { branch: true }.words(), "a reading against another base is not the one that was asked for before");
        assert!(read(&dir, &Want::DiffAgainst("no-such-branch".into()), &[]).is_err(), "a base that is no branch is told and not read as the usual one");
    }

    #[test]
    fn only_an_address_that_is_whole_is_fetched() {
        // Nothing here reaches the network: the address is refused first.
        for bad in ["file:///etc/passwd", "ftp://x", "https://a b", "-o /tmp/x", ""] {
            assert!(fetch(bad).is_err(), "{bad:?}");
        }
    }
}
