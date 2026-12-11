//! Colours for code, with no parser and no crate behind them: a lexer for each of some thirty names of languages, which says
//! of every byte of a text what kind of thing it is (a keyword, a string, a comment ...) and nothing of what the text means.
//!
//! Why a lexer of our own: the library the chat is set in can colour code with tree-sitter, but that is a feature of the
//! library that this build has not got (its grammars are not among the crates that are kept offline). This module is made so
//! that a tree-sitter backend could stand in its place: callers see only `Lang`, `Highlighter`, `spans`, `Growing` and `Kind`.
//!
//! What every lexer keeps to:
//! - the spans of a line tile it: sorted, none empty, none over another, each on a character's edge, and what is not
//!   anything in particular is `Plain`, so that a caller can walk them and lose no byte;
//! - the time is linear in the text (a word is looked for in a short table, a string is scanned once);
//! - a text that is too big (`MAX_BYTES`, `MAX_LINES`) and a line that is too long (`MAX_LINE`) are left plain, and the caller
//!   shows them plain: colouring is for what a person reads, and a log of ten thousand lines is not read as code;
//! - a language never fails: what the lexer does not understand is plain, and a text that is cut or corrupted is coloured as
//!   far as it can be.
//!
//! A line at a time is how it works (`Highlighter::line`), with what has to be remembered from one line to the next (a block
//! comment, a string that goes on, a heredoc, a fence) kept in the `Highlighter`; so a block that is still being said is
//! coloured once for each line (`Growing`), and a viewer of a diff can colour the lines it shows in order, one by one.
//!
//! Who asks: the chat's blocks of code (`Growing`, in `chat_ui::code_plan`) and the lines that a `read` tool printed (a `Highlighter`
//! that goes through them, in `chat_ui::Reading`). `spans` is the call for a whole text at once, left ready for a tool row that shows
//! a file; a diff viewer holds one `Highlighter` of the file's language and gives it the lines of the file in order, after the sign
//! that each line has in the diff.
//!
//! The colours themselves (which kind is which colour, in a theme) are `colors`, the one part that has a window behind it.

use std::collections::{HashMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex};

mod code;
mod data;
mod hunk;
mod ini;
mod markup;
mod tex;
#[cfg(feature = "gui")]
mod colors;
#[cfg(test)]
mod tests;
// What the eleven languages that came after the first twenty-three are read as (b4280).
#[cfg(test)]
mod eleven_tests;
#[cfg(test)]
#[path = "highlight_span_cache_tests.rs"]
mod span_cache_tests;
// A line of odd spaces is read in linear time, in every language.
#[cfg(test)]
mod hostile_tests;
// A removed line that begins with `-- ` is a change in a hunk and no name of a file.
#[cfg(test)]
mod hunk_tests;

#[cfg(feature = "gui")]
pub use colors::{Palette, palette_on};
// The window's Thread of a TSP session names a diff's lines by these; a build with no window has no use for them but the tests.
#[cfg(any(feature = "gui", test))]
pub use hunk::{Line as DiffLine, Reader as DiffReader};

/// A text longer than this is left plain: the lexers are linear, but a block of this size is a log or a dump, and what colour
/// does for it is not worth the lines that it makes.
pub const MAX_BYTES: usize = 300 * 1024;
/// A text of more lines than this is left plain, for the same reason.
pub const MAX_LINES: usize = 6000;
/// A line longer than this is left plain (a minified file is one line of a megabyte): the colour of a line that cannot be read
/// whole is of no use, and its state is not carried on.
pub const MAX_LINE: usize = 4000;

/// What a stretch of a text is. The names are those of a language's grammar and not of a colour; which colour each has is the
/// palette's to say, and it says the same for several of them (a keyword and a control word, a number and a constant).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// `fn`, `class`, `SELECT`, `export`: a word that the language gives a meaning to.
    Keyword,
    /// `if`, `for`, `return`: the words that move the flow along (told from the others so that a palette can).
    Control,
    String,
    /// A way of writing a character in a string or a word: `\n`, `\u{1F600}`, `&amp;`.
    Escape,
    Number,
    Comment,
    /// A comment that is for the reader of the interface: `///`, `/** */`, a docstring.
    DocComment,
    /// The name of a function where it is called or made, and a macro's.
    Function,
    /// The name of a type, and the words that are types in the language itself (`u32`, `string`).
    Type,
    /// `true`, `null`, `None`, `MAX_SIZE`: a value that is named.
    Constant,
    Operator,
    /// Brackets, commas, semicolons.
    Punct,
    /// `#[derive(Debug)]`, `@Override`, a lifetime `'a`, a CSS pseudo-class: what is said about the thing that comes next.
    Attribute,
    /// A key: of a JSON object, of YAML and TOML, a CSS property, an attribute of an HTML tag.
    Property,
    /// `$HOME`, `@name`: a name that stands for something that was set elsewhere.
    Variable,
    /// An HTML tag's name, a TOML table's head, the `@@` of a diff.
    Tag,
    /// A line of a diff that was added, and one that was taken away.
    Added,
    Removed,
    /// Everything else, and the space between.
    Plain,
}

/// A stretch of a line (or of a text) and what it is. The range is in bytes, on the edges of characters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub range: Range<usize>,
    pub kind: Kind,
}

/// The languages that are told apart. A name that is not one of them (`text`, `log`, `mermaid`) is not a language here, and the
/// block that names it stays plain.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lang {
    Rust,
    JavaScript,
    TypeScript,
    Json,
    Toml,
    Yaml,
    Python,
    Shell,
    /// A terminal session: the lines that begin with a prompt are commands, the others are what they printed.
    Console,
    Go,
    C,
    Cpp,
    Java,
    Kotlin,
    Swift,
    /// HTML, XML and what is written like them (SVG, plists).
    Html,
    /// CSS and SCSS.
    Css,
    Sql,
    Diff,
    Dockerfile,
    Ruby,
    Lua,
    Markdown,
    PowerShell,
    Protobuf,
    Scala,
    Groovy,
    /// A `build.gradle` (the Groovy of Gradle's own DSL): Groovy with the words of Gradle's.
    Gradle,
    CMake,
    /// An INI file, and a `.properties` file (`Properties`): the two have one line lexer, which differs in the signs that begin a comment and end a key.
    Ini,
    Properties,
    R,
    Perl,
    Latex,
}

impl Lang {
    /// The language that the word after the fence names (```` ```rust ````), as people write it: in any case, and with what
    /// some tools put after the name (`rust,ignore`, `python title="x"`, `{.python}`). None where it is not one that is known.
    pub fn from_fence(word: &str) -> Option<Lang> {
        let word = word.trim().trim_start_matches(['{', '.']);
        let end = word.find([',', ' ', '\t', '{', '}', ':', '=']).unwrap_or(word.len());
        let name = word[..end].to_ascii_lowercase();
        Some(match name.as_str() {
            "rust" | "rs" => Lang::Rust,
            "js" | "jsx" | "javascript" | "mjs" | "cjs" | "node" => Lang::JavaScript,
            "ts" | "tsx" | "typescript" | "mts" | "cts" => Lang::TypeScript,
            "json" | "jsonc" | "json5" | "jsonl" => Lang::Json,
            "toml" => Lang::Toml,
            "yaml" | "yml" => Lang::Yaml,
            "py" | "python" | "python3" | "py3" => Lang::Python,
            "sh" | "bash" | "zsh" | "shell" | "ksh" => Lang::Shell,
            "console" | "shellsession" | "shell-session" | "sh-session" | "bash-session" => Lang::Console,
            "go" | "golang" => Lang::Go,
            "c" | "h" => Lang::C,
            "cpp" | "c++" | "cc" | "cxx" | "hpp" | "hh" | "hxx" => Lang::Cpp,
            "java" => Lang::Java,
            "kotlin" | "kt" | "kts" => Lang::Kotlin,
            "swift" => Lang::Swift,
            "html" | "htm" | "xhtml" | "xml" | "svg" | "plist" => Lang::Html,
            "css" | "scss" | "less" => Lang::Css,
            "sql" | "postgres" | "postgresql" | "pgsql" | "mysql" | "sqlite" => Lang::Sql,
            "diff" | "patch" => Lang::Diff,
            "dockerfile" | "docker" => Lang::Dockerfile,
            "ruby" | "rb" => Lang::Ruby,
            "lua" => Lang::Lua,
            "md" | "markdown" => Lang::Markdown,
            "powershell" | "ps1" | "pwsh" | "psm1" => Lang::PowerShell,
            "protobuf" | "proto" | "proto3" => Lang::Protobuf,
            "scala" => Lang::Scala,
            "groovy" | "gvy" => Lang::Groovy,
            "gradle" => Lang::Gradle,
            "cmake" => Lang::CMake,
            "ini" => Lang::Ini,
            "properties" => Lang::Properties,
            "r" => Lang::R,
            "perl" | "pl" | "pm" => Lang::Perl,
            "latex" | "tex" => Lang::Latex,
            _ => return None,
        })
    }

    /// The language of a file, by its name and then by its extension: what a tool that read the file would show it as.
    pub fn from_path(path: &Path) -> Option<Lang> {
        let name = path.file_name()?.to_str()?.to_ascii_lowercase();
        match name.as_str() {
            "dockerfile" | "containerfile" => return Some(Lang::Dockerfile),
            "cargo.lock" | "pipfile" | "poetry.lock" => return Some(Lang::Toml),
            ".bashrc" | ".zshrc" | ".profile" | ".zprofile" | ".bash_profile" | ".zshenv" => return Some(Lang::Shell),
            "rakefile" | "gemfile" | "podfile" | "vagrantfile" => return Some(Lang::Ruby),
            _ if name.starts_with("dockerfile.") => return Some(Lang::Dockerfile),
            _ => {}
        }
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        Some(match extension.as_str() {
            "rs" => Lang::Rust,
            "js" | "jsx" | "mjs" | "cjs" => Lang::JavaScript,
            "ts" | "tsx" | "mts" | "cts" => Lang::TypeScript,
            "json" | "jsonc" | "json5" | "jsonl" => Lang::Json,
            "toml" => Lang::Toml,
            "yaml" | "yml" => Lang::Yaml,
            "py" | "pyi" | "pyw" => Lang::Python,
            "sh" | "bash" | "zsh" | "ksh" => Lang::Shell,
            "go" => Lang::Go,
            "c" | "h" => Lang::C,
            "cc" | "cpp" | "cxx" | "hpp" | "hh" | "hxx" => Lang::Cpp,
            "java" => Lang::Java,
            "kt" | "kts" => Lang::Kotlin,
            "swift" => Lang::Swift,
            "html" | "htm" | "xhtml" | "xml" | "svg" | "plist" => Lang::Html,
            "css" | "scss" | "less" => Lang::Css,
            "sql" => Lang::Sql,
            "diff" | "patch" => Lang::Diff,
            "rb" | "rake" | "gemspec" => Lang::Ruby,
            "lua" => Lang::Lua,
            "md" | "markdown" => Lang::Markdown,
            _ => return None,
        })
    }
}

/// What a lexer remembers from one line to the next. A language that is read a line at a time needs little: the inside of a
/// comment or a string that has not ended, the heredoc that is being read, and for the languages of whole lines (YAML, a
/// fence) where in them the line stands.
#[derive(Clone, Debug, Default)]
pub(crate) enum State {
    #[default]
    Code,
    /// In a block comment, this many deep (they nest in some languages); 0 is Ruby's `=begin` to `=end`.
    Comment { depth: u32, doc: bool },
    /// In a string, or a comment that is written like one, that did not end on its line.
    Str(code::Open),
    /// In the lines of a heredoc, up to the line that is its tag.
    Heredoc(code::Heredoc),
    Yaml(data::Yaml),
    Toml(data::Toml),
    /// The line before ended with a backslash, so this one goes on (a Dockerfile's instruction, a console's command).
    Docker(bool),
    Markup(markup::Markup),
    Css(markup::Css),
    /// In a fence of a Markdown text, and the lexer of what is in it.
    Md(Option<Box<data::Fence>>),
    /// In a hunk of a diff, which still holds lines on each side (`hunk`).
    Hunk(hunk::Reader),
}

/// Lays spans end to end: whatever a lexer puts, in order, comes out as a tiling of the line, with the gaps `Plain` and
/// neighbours of one kind joined. A lexer may put what it likes (an empty range, a range that starts behind where the last
/// ended): what is out of order is cut, so that the tiling cannot be broken.
#[derive(Default)]
pub(crate) struct Tiler {
    spans: Vec<Span>,
    at: usize,
}

impl Tiler {
    pub(crate) fn put(&mut self, start: usize, end: usize, kind: Kind) {
        let start = start.max(self.at);
        if end <= start {
            return;
        }
        if start > self.at {
            self.push(self.at, start, Kind::Plain);
        }
        self.push(start, end, kind);
        self.at = end;
    }

    fn push(&mut self, start: usize, end: usize, kind: Kind) {
        if let Some(last) = self.spans.last_mut()
            && last.kind == kind
            && last.range.end == start
        {
            last.range.end = end;
            return;
        }
        self.spans.push(Span { range: start..end, kind });
    }

    pub(crate) fn finish(mut self, len: usize) -> Vec<Span> {
        if self.at < len {
            self.push(self.at, len, Kind::Plain);
        }
        self.spans
    }
}

/// A line that is left plain: all of it, one span (none for an empty line).
fn plain(len: usize) -> Vec<Span> {
    if len == 0 { Vec::new() } else { vec![Span { range: 0..len, kind: Kind::Plain }] }
}

/// Whether a text is too big to be coloured: more bytes than `MAX_BYTES` or more lines than `MAX_LINES`.
pub fn too_big(text: &str) -> bool {
    text.len() > MAX_BYTES || text.bytes().filter(|byte| *byte == b'\n').count() >= MAX_LINES
}

/// Maximum number of lines retained in the streaming highlight span cache.
pub const SPAN_CACHE_CAP: usize = 4096;

#[derive(Clone, Debug)]
struct CacheEntry {
    text: Box<str>,
    spans: Arc<[Span]>,
    stamp: u64,
}

/// Bounded LRU cache of highlighted spans keyed by `(Lang, content_hash, byte_len)`.
pub struct SpanCache {
    cap: usize,
    clock: u64,
    map: HashMap<(Lang, u64, usize), CacheEntry>,
    order: VecDeque<((Lang, u64, usize), u64)>,
    hits: usize,
    misses: usize,
}

impl SpanCache {
    pub fn new(cap: usize) -> Self {
        let cap = cap.max(1);
        SpanCache {
            cap,
            clock: 0,
            map: HashMap::with_capacity(cap.min(1024)),
            order: VecDeque::with_capacity(cap.min(1024)),
            hits: 0,
            misses: 0,
        }
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.map.len()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    #[cfg(test)]
    pub fn stats(&self) -> (usize, usize) {
        (self.hits, self.misses)
    }

    fn get(&mut self, key: (Lang, u64, usize), line: &str) -> Option<Arc<[Span]>> {
        let entry = self.map.get_mut(&key)?;
        if entry.text.as_ref() != line {
            return None;
        }
        self.clock += 1;
        entry.stamp = self.clock;
        let spans = Arc::clone(&entry.spans);
        self.order.push_back((key, self.clock));
        if self.order.len() > self.cap.saturating_mul(2) {
            self.order.retain(|(k, s)| self.map.get(k).is_some_and(|e| e.stamp == *s));
        }
        self.hits += 1;
        Some(spans)
    }

    fn insert(&mut self, key: (Lang, u64, usize), line: &str, spans: Arc<[Span]>) {
        self.misses += 1;
        self.clock += 1;
        let stamp = self.clock;
        if self.map.contains_key(&key) {
            self.order.retain(|(k, _)| *k != key);
        } else {
            while self.map.len() >= self.cap {
                let Some((old_key, old_stamp)) = self.order.pop_front() else {
                    self.map.clear();
                    break;
                };
                if self.map.get(&old_key).is_some_and(|e| e.stamp == old_stamp) {
                    self.map.remove(&old_key);
                }
            }
        }
        self.map.insert(
            key,
            CacheEntry {
                text: line.into(),
                spans,
                stamp,
            },
        );
        self.order.push_back((key, stamp));
        if self.order.len() > self.cap.saturating_mul(2) {
            self.order.retain(|(k, s)| self.map.get(k).is_some_and(|e| e.stamp == *s));
        }
    }

    /// Looks up or computes the highlighted spans for a single stateless line of `lang`.
    pub fn spans_for_line(&mut self, lang: Lang, line: &str) -> Arc<[Span]> {
        if line.len() > MAX_LINE {
            return Arc::from(plain(line.len()));
        }
        let key = (lang, hash_line(line), line.len());
        if let Some(found) = self.get(key, line) {
            return found;
        }
        let mut h = Highlighter::new(lang);
        let computed: Arc<[Span]> = Arc::from(h.lex_line_uncached(line));
        // `Highlighter::line` reads this cache as well, and takes a hit for a line that leaves the lexer in code: a line that ends inside a comment or a string is not kept,
        // or the lines after it would be read as code.
        if matches!(h.state, State::Code) {
            self.insert(key, line, Arc::clone(&computed));
        }
        computed
    }
}

fn hash_line(line: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    line.hash(&mut hasher);
    hasher.finish()
}

static SPAN_CACHE: LazyLock<Mutex<SpanCache>> = LazyLock::new(|| Mutex::new(SpanCache::new(SPAN_CACHE_CAP)));

/// Returns cached syntax spans for `text` (a single line or short snippet in `lang`), computing and caching on a miss.
pub fn cached_spans(lang: Lang, text: &str) -> Arc<[Span]> {
    if too_big(text) {
        return Arc::from(plain(text.len()));
    }
    if !text.contains('\n')
        && text.len() <= MAX_LINE
        && let Ok(mut cache) = SPAN_CACHE.lock()
    {
        return cache.spans_for_line(lang, text);
    }
    Arc::from(spans(lang, text))
}

/// A lexer that is fed the lines of a text in order, and remembers what it has to between them.
#[derive(Clone, Debug)]
pub struct Highlighter {
    lang: Lang,
    state: State,
}

impl Highlighter {
    pub fn new(lang: Lang) -> Highlighter {
        Highlighter { lang, state: State::Code }
    }

    /// The spans of the next line, which is given without its newline: they tile it, and their ranges are in the line. A line
    /// that is too long (`MAX_LINE`) is one `Plain` span, and what was remembered is left as it was.
    pub fn line(&mut self, line: &str) -> Vec<Span> {
        if line.len() > MAX_LINE {
            return plain(line.len());
        }
        let can_cache = matches!(self.state, State::Code)
            && !matches!(self.lang, Lang::Yaml | Lang::Toml | Lang::Markdown | Lang::Html | Lang::Css);
        let key = can_cache.then(|| (self.lang, hash_line(line), line.len()));
        if let Some(key) = key
            && let Ok(mut cache) = SPAN_CACHE.lock()
        {
            if let Some(found) = cache.get(key, line) {
                return found.to_vec();
            }
            let out = self.lex_line_uncached(line);
            if matches!(self.state, State::Code) {
                cache.insert(key, line, Arc::from(out.as_slice()));
            }
            return out;
        }
        self.lex_line_uncached(line)
    }

    fn lex_line_uncached(&mut self, line: &str) -> Vec<Span> {
        if line.len() > MAX_LINE {
            return plain(line.len());
        }
        let mut tiler = Tiler::default();
        let state = &mut self.state;
        match self.lang {
            Lang::Rust => code::run(&code::RUST, line, state, &mut tiler),
            Lang::JavaScript => code::run(&code::JAVASCRIPT, line, state, &mut tiler),
            Lang::TypeScript => code::run(&code::TYPESCRIPT, line, state, &mut tiler),
            Lang::Json => code::run(&code::JSON, line, state, &mut tiler),
            Lang::Python => code::run(&code::PYTHON, line, state, &mut tiler),
            Lang::Shell => code::run(&code::SHELL, line, state, &mut tiler),
            Lang::Go => code::run(&code::GO, line, state, &mut tiler),
            Lang::C => code::run(&code::C, line, state, &mut tiler),
            Lang::Cpp => code::run(&code::CPP, line, state, &mut tiler),
            Lang::Java => code::run(&code::JAVA, line, state, &mut tiler),
            Lang::Kotlin => code::run(&code::KOTLIN, line, state, &mut tiler),
            Lang::Swift => code::run(&code::SWIFT, line, state, &mut tiler),
            Lang::Ruby => code::run(&code::RUBY, line, state, &mut tiler),
            Lang::Lua => code::run(&code::LUA, line, state, &mut tiler),
            Lang::Sql => code::run(&code::SQL, line, state, &mut tiler),
            Lang::Yaml => data::yaml(line, state, &mut tiler),
            Lang::Toml => data::toml(line, state, &mut tiler),
            Lang::Console => data::console(line, state, &mut tiler),
            Lang::Dockerfile => data::dockerfile(line, state, &mut tiler),
            Lang::Diff => data::diff(line, state, &mut tiler),
            Lang::Markdown => data::markdown(line, state, &mut tiler),
            Lang::Html => markup::html(line, state, &mut tiler),
            Lang::Css => markup::css(line, state, &mut tiler),
            Lang::PowerShell => code::run(&code::POWERSHELL, line, state, &mut tiler),
            Lang::Protobuf => code::run(&code::PROTOBUF, line, state, &mut tiler),
            Lang::Scala => code::run(&code::SCALA, line, state, &mut tiler),
            Lang::Groovy => code::run(&code::GROOVY, line, state, &mut tiler),
            Lang::Gradle => code::run(&code::GRADLE, line, state, &mut tiler),
            Lang::CMake => code::run(&code::CMAKE, line, state, &mut tiler),
            Lang::R => code::run(&code::R, line, state, &mut tiler),
            Lang::Perl => code::run(&code::PERL, line, state, &mut tiler),
            // These three keep nothing from one line to the next: the state stays `Code`.
            Lang::Ini => ini::run(false, line, &mut tiler),
            Lang::Properties => ini::run(true, line, &mut tiler),
            Lang::Latex => tex::run(line, &mut tiler),
        }
        tiler.finish(line.len())
    }
}

/// The spans of a whole text, with the offsets of the text. They tile it: the newlines are `Plain` between the lines'
/// spans, and no span that is not `Plain` crosses one. A text that is too big (`too_big`) is one `Plain` span.
pub fn spans(lang: Lang, text: &str) -> Vec<Span> {
    if too_big(text) {
        return plain(text.len());
    }
    let mut highlighter = Highlighter::new(lang);
    let mut tiler = Tiler::default();
    let mut start = 0;
    for piece in text.split_inclusive('\n') {
        let line = piece.strip_suffix('\n').unwrap_or(piece);
        let line = line.strip_suffix('\r').unwrap_or(line);
        for span in highlighter.line(line) {
            tiler.put(start + span.range.start, start + span.range.end, span.kind);
        }
        start += piece.len();
    }
    tiler.finish(text.len())
}

/// A line of a `Growing` text: where it is in the text, and its spans, which are in the line. No spans is plain.
#[derive(Clone, Debug)]
struct Row {
    start: usize,
    end: usize,
    spans: Vec<Span>,
}

/// The colours of a text that is still being said, as the lines of a block of code come while an agent writes them: the lines
/// that are finished are lexed once and kept, and each time there is more of the text only what was added is read (and the
/// line that was not finished, which may be a different line now). So the cost of a block that arrives in a thousand pieces is
/// that of reading it once, and a line that is coloured never changes its colours for what comes after it, since a lexer
/// remembers only forwards: nothing flickers.
///
/// A text that is not the one before with something added at its end is read again from its start.
#[derive(Clone, Debug)]
pub struct Growing {
    lang: Lang,
    text: String,
    rows: Vec<Row>,
    /// Where the line that is not finished begins, how many of the rows are finished lines, and what the lexer knew there.
    at: usize,
    finished: usize,
    base: Highlighter,
    plain: bool,
    /// Plain whatever its size: the block names no language that is known (`Growing::unlit`).
    unlit: bool,
    /// How many of the first rows are what they were before the last `update`: what a caller made of each row (a line ready to be
    /// drawn) it may keep for them, and make again for the rest.
    kept: usize,
    /// How many lines the lexer was given since the text was last begun again (a test says by it that the cost is linear).
    lexed: usize,
}

impl Growing {
    pub fn new(lang: Lang) -> Growing {
        Growing { lang, text: String::new(), rows: Vec::new(), at: 0, finished: 0, base: Highlighter::new(lang), plain: false, unlit: false, kept: 0, lexed: 0 }
    }

    /// A text that is cut into lines and never coloured, for a block of code whose fence names no language that is known: the viewer
    /// has the one way of showing every block, and a block that says `text` is as cheap as one that says `rust`.
    pub fn unlit() -> Growing {
        Growing { plain: true, unlit: true, ..Growing::new(Lang::Markdown) }
    }

    /// How many of the first rows are the same, with the same spans, as before the last `update`.
    pub fn kept(&self) -> usize {
        self.kept
    }

    /// How many lines the lexer has read for this text, the unfinished one each time it was read again included.
    #[cfg(test)]
    pub fn lexed(&self) -> usize {
        self.lexed
    }

    /// The text that is coloured now.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether the text is left plain, as too big (`too_big`).
    #[cfg(test)]
    pub fn is_plain(&self) -> bool {
        self.plain
    }

    /// Brings the colours up to `text`. Cheap when it is the text of the last call, and when it is that text with more at the end.
    pub fn update(&mut self, text: &str) {
        if text == self.text {
            self.kept = self.rows.len();
            return;
        }
        let mut kept = self.finished;
        if text.len() < self.at || !text.is_char_boundary(self.at) || !text.as_bytes().starts_with(&self.text.as_bytes()[..self.at]) {
            *self = if self.unlit { Growing::unlit() } else { Growing::new(self.lang) };
            kept = 0;
        }
        self.text.truncate(self.at);
        self.text.push_str(&text[self.at..]);
        self.rows.truncate(self.finished);
        // Only the part that is new is counted (the lines before it were counted when they arrived), so that a block that comes in
        // a thousand pieces is not read a thousand times over.
        let newlines = self.finished + self.text.as_bytes()[self.at..].iter().filter(|byte| **byte == b'\n').count();
        if !self.plain && (self.text.len() > MAX_BYTES || newlines >= MAX_LINES) {
            self.plain = true;
            // Everything is plain from here: what was lexed is dropped, and the lines are cut again.
            self.rows.clear();
            self.at = 0;
            self.finished = 0;
            kept = 0;
        }
        let mut start = self.at;
        let mut base = self.base.clone();
        let mut finished = self.finished;
        let mut at = self.at;
        let mut rows = Vec::new();
        for piece in self.text[start..].split_inclusive('\n') {
            let complete = piece.ends_with('\n');
            let line = piece.strip_suffix('\n').unwrap_or(piece);
            let line = line.strip_suffix('\r').unwrap_or(line);
            if !self.plain {
                self.lexed += 1;
            }
            let spans = if self.plain {
                Vec::new()
            } else if complete {
                base.line(line)
            } else {
                // The line that is not finished is read by a copy, so that the lexer's memory is that of the last finished line.
                base.clone().line(line)
            };
            rows.push(Row { start, end: start + line.len(), spans });
            start += piece.len();
            if complete {
                finished += 1;
                at = start;
            }
        }
        self.rows.extend(rows);
        self.finished = finished;
        self.at = at;
        self.base = base;
        self.kept = kept;
    }

    /// How many lines there are (the last may be unfinished: a text that ends with a newline has no empty line after it).
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The line at `ix`, without its newline, and its spans, which are in the line (none: it is plain).
    pub fn line(&self, ix: usize) -> Option<(&str, &[Span])> {
        let row = self.rows.get(ix)?;
        Some((&self.text[row.start..row.end], &row.spans))
    }
}
