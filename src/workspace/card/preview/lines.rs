//! What the reader of a file (`preview`) knows of the lines it shows, with nothing of a window in it, so that it is tested by calling
//! it: how the lines are coloured, which of them are picked by clicking their numbers, whether a Markdown file can be set as a
//! page, and what an agent is told of the lines that are picked.

use crate::ask;
use crate::highlight::{self, Highlighter, Kind, Lang};
use gpui_kit::SharedString;
use std::fmt;
use std::ops::Range;
use std::path::{Path, PathBuf};

/// A line of a file as it is drawn: its text, with the tabs as four spaces, and the parts of it that have a colour of their own.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::workspace) struct Row {
    pub(in crate::workspace) text: SharedString,
    /// What the parts of the text are, by their bytes of `text` (on the edges of characters, in order, none over another). The
    /// stretches that are nothing in particular are not here, and a line that is not coloured has none.
    pub(in crate::workspace) parts: Vec<(Range<usize>, Kind)>,
}

/// The language that colours a file, by its name: none for a file whose language is not known, and for a text that is too big for
/// colour (`highlight::too_big`), which is read and not studied.
pub(in crate::workspace) fn lang_of(path: &Path, text: &str) -> Option<Lang> {
    Lang::from_path(path).filter(|_| !highlight::too_big(text))
}

/// The lines of a text as they are drawn, coloured as `lang` says (`None`: not at all). A lexer is given the lines in order, so
/// that what runs over several (a block comment, a string, a fence) is coloured to its end. The colours are of the line with its tabs
/// already spaces, which is the text the ranges are in.
pub(in crate::workspace) fn rows_of(text: &str, lang: Option<Lang>) -> Vec<Row> {
    let mut lexer = lang.map(Highlighter::new);
    text.lines()
        .map(|line| {
            let text = line.replace('\t', "    ");
            let parts = lexer
                .as_mut()
                .map(|lexer| {
                    lexer.line(&text).into_iter().filter(|span| span.kind != Kind::Plain).map(|span| (span.range, span.kind)).collect()
                })
                .unwrap_or_default();
            Row { text: SharedString::from(text), parts }
        })
        .collect()
}

/// The most of a Markdown file that is set as a page: the library that sets it is made for what is written to be read, and not for
/// a file of this size to be taken as one piece.
const PAGE_MOST: usize = 256 * 1024;

/// The text of a Markdown file, as the page that the library sets, when the file can be one: it is Markdown, it was read to its end,
/// and it is no more than `PAGE_MOST`. The rows of a table that have no pipe at the start have one given them, as in a Thread (the
/// library drops the rows that begin with a mark): the page is only what the library reads, the raw lines of the file are not touched. A line that
/// begins with more marks than a Thread nests (`marks_tamed`) has the rest of them set as plain text, or the library would nest them for minutes. A file that makes the library panic is
/// a page of its lines as they are written (`library_safe`).
/// The front matter of a file (a `SKILL.md`, an `AGENTS.md` with a header) is a quiet block of code at the head of the page: the library
/// has no front matter of its own and reads `---`, a line, `---` as a rule and a big heading (`b434`).
pub(in crate::workspace) fn page_of(path: &Path, text: &str, cut: bool) -> Option<SharedString> {
    let markdown = Lang::from_path(path) == Some(Lang::Markdown);
    (markdown && !cut && text.len() <= PAGE_MOST).then(|| {
        let (header, body) = front_matter(text).map_or((None, text), |(header, body)| (Some(header), body));
        let mut page = header.map(block_of_header).unwrap_or_default();
        page.push_str(&crate::chat_ui::marks_tamed(&crate::chat_ui::with_leading_pipes(body)));
        // A file that the library would panic on is a page of the lines it is written in (`library_safe`), and not a window that closes.
        SharedString::from(crate::chat_ui::library_safe::instead(&page).unwrap_or(page))
    })
}

/// The front matter at the head of a Markdown file and the rest of the file after it: a first line that is only `---`, lines that read as
/// YAML, and the next line that is only `---`. A file that opens with a rule and has words after it, or whose block is never closed, has none.
fn front_matter(text: &str) -> Option<(&str, &str)> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let first = text.split_inclusive('\n').next().filter(|line| line.trim_end() == "---")?;
    let mut at = first.len();
    for line in text[at..].split_inclusive('\n') {
        if line.trim_end() == "---" {
            let header = &text[first.len()..at];
            return header.lines().all(reads_as_yaml).then(|| (header, &text[at + line.len()..]));
        }
        at += line.len();
    }
    None
}

/// Whether a line can be a line of a YAML header: empty, a comment, a line that goes on with the one before, an item of a list, or `key:`
/// with its value after a space. A line of plain words is not, and a file that has one between two rules is not given a header.
fn reads_as_yaml(line: &str) -> bool {
    let line = line.trim_end();
    line.is_empty()
        || line.starts_with(['#', ' ', '\t'])
        || line == "-"
        || line.starts_with("- ")
        || line.split_once(':').is_some_and(|(key, rest)| !key.is_empty() && (rest.is_empty() || rest.starts_with(' ')))
}

/// The front matter as the page holds it: a block of YAML code, in a fence longer than any run of backticks inside it. Nothing for a header
/// with nothing in it.
fn block_of_header(header: &str) -> String {
    let header = header.replace("\r\n", "\n");
    let header = header.trim_matches('\n');
    if header.trim().is_empty() {
        return String::new();
    }
    let longest = header.split(|letter| letter != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat((longest + 1).max(3));
    format!("{fence}yaml\n{header}\n{fence}\n")
}

/// How a Markdown file is shown: as the text it is written in, which has the numbers of its lines and can be picked from, or as
/// the page it makes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::workspace) enum Page {
    #[default]
    Raw,
    Rendered,
}

impl Page {
    pub(in crate::workspace) fn flipped(self) -> Page {
        match self {
            Page::Raw => Page::Rendered,
            Page::Rendered => Page::Raw,
        }
    }
}

/// Some lines of a file, by their numbers (the first line is 1), both ends of them in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct LineRange {
    pub(in crate::workspace) first: usize,
    pub(in crate::workspace) last: usize,
}

impl LineRange {
    pub(in crate::workspace) fn contains(self, line: usize) -> bool {
        (self.first..=self.last).contains(&line)
    }

    /// The same lines as far as a file of `count` lines has them: none when it has not the first of them.
    fn within(self, count: usize) -> Option<LineRange> {
        (self.first >= 1 && self.first <= count && self.first <= self.last).then(|| LineRange { first: self.first, last: self.last.min(count) })
    }
}

/// `L10-25` for a run of lines and `L10` for one, as an agent is told of them.
impl fmt::Display for LineRange {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.first == self.last { write!(out, "L{}", self.first) } else { write!(out, "L{}-{}", self.first, self.last) }
    }
}

/// The lines that are picked by clicking their numbers: the line where the picking began, which stays where it is while a click with
/// Shift takes the other end to another line, and the line of the last click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct Picked {
    anchor: usize,
    head: usize,
}

impl Picked {
    pub(in crate::workspace) fn range(self) -> LineRange {
        LineRange { first: self.anchor.min(self.head), last: self.anchor.max(self.head) }
    }

    /// What a click on the number of `line` makes of what was picked. A click picks that line alone, and a click on the one line
    /// that is picked lets it go. With Shift it picks the lines from where the picking began to that one (or that line alone, when
    /// nothing was picked).
    pub(in crate::workspace) fn click(now: Option<Picked>, line: usize, shift: bool) -> Option<Picked> {
        match now {
            Some(picked) if shift => Some(Picked { anchor: picked.anchor, head: line }),
            Some(Picked { anchor, head }) if anchor == line && head == line => None,
            _ => Some(Picked { anchor: line, head: line }),
        }
    }

    /// Every line of a text of `count` lines, as a click on the first number and a click with Shift on the last one pick them: none for a text that has no line.
    pub(in crate::workspace) fn all(count: usize) -> Option<Picked> {
        (count >= 1).then_some(Picked { anchor: 1, head: count })
    }
}

/// How a file, and the lines of it, are named to an agent: `@src/a.rs`, `@src/a.rs:L10-25`. The path goes as the name of a file does
/// from the folder the agent is in (`files::mention`), and a name with a space in it is put in quotes after the `@` with the lines inside.
pub(in crate::workspace) fn reference(path: &Path, base: &Path, lines: Option<LineRange>) -> String {
    let named = match lines {
        Some(lines) => PathBuf::from(format!("{}:{lines}", path.to_string_lossy())),
        None => path.to_path_buf(),
    };
    crate::files::mention(&named, base, true)
}

/// What an agent is told of a file: its name, and when lines of it are picked, the name with their numbers and the lines themselves
/// in a fence, ending on a line of its own, for the question to be typed after. The lines are those of `rows`; picked lines that the file
/// has not are left out of it.
pub(in crate::workspace) fn message(path: &Path, base: &Path, rows: &[Row], picked: Option<LineRange>) -> String {
    let Some(lines) = picked.and_then(|picked| picked.within(rows.len())) else {
        return reference(path, base, None);
    };
    let texts: Vec<&str> = rows[lines.first - 1..lines.last].iter().map(|row| row.text.as_ref()).collect();
    format!("{}\n{}", reference(path, base, Some(lines)), snippet(&texts, &fence_word(path)))
}

/// The word after the opening fence that names the language of a file as people write it: its extension, when that is a plain one.
fn fence_word(path: &Path) -> String {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|ext| !ext.is_empty() && ext.len() <= 10 && ext.chars().all(|ch| ch.is_ascii_alphanumeric()))
        .unwrap_or_default()
}

/// Lines in a fence for an agent. Nothing in them can act as a command (a control character is not kept, as a pasted line is
/// cleaned in `ask::for_agent`), the fence is longer than any run of backticks inside so that the text cannot end it, and what is
/// more than an agent is handed in one paste (`ask::LIMIT`) is cut at a line, with a line that says how many were left out.
fn snippet(lines: &[&str], word: &str) -> String {
    let mut kept: Vec<String> = Vec::new();
    let mut total = 0;
    for (at, line) in lines.iter().enumerate() {
        let mut clean: String = line.chars().filter(|ch| !ch.is_control()).collect();
        clean.truncate(clean.trim_end().len());
        if !kept.is_empty() && total + clean.chars().count() + 1 > ask::LIMIT {
            let left = lines.len() - at;
            kept.push(format!("[\u{2026} {left} more line{} left out]", if left == 1 { "" } else { "s" }));
            break;
        }
        // One line that is more than the limit by itself is cut where it is.
        if clean.chars().count() + 1 > ask::LIMIT {
            clean = crate::graphemes::head(&clean, ask::LIMIT).to_string() + "\u{2026}";
        }
        total += clean.chars().count() + 1;
        kept.push(clean);
    }
    let body = kept.join("\n");
    let longest = body.split(|ch| ch != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat((longest + 1).max(3));
    format!("{fence}{word}\n{body}\n{fence}\n")
}

#[cfg(test)]
mod hostile_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// What the parts of a row are, as the text of each and its kind.
    fn parts(row: &Row) -> Vec<(&str, Kind)> {
        row.parts.iter().map(|(range, kind)| (&row.text[range.clone()], *kind)).collect()
    }

    fn rows(lines: &[&str]) -> Vec<Row> {
        lines.iter().map(|line| Row { text: SharedString::from(line.to_string()), parts: Vec::new() }).collect()
    }

    #[test]
    fn files_preview_colours_each_line_by_the_language_of_its_file_and_a_comment_goes_on_over_lines() {
        let text = "fn main() {\n    /* one\n       two */ let x = 1;\n}\n";
        let lang = lang_of(Path::new("/p/src/main.rs"), text);
        assert_eq!(lang, Some(Lang::Rust));
        let rows = rows_of(text, lang);
        assert_eq!(rows.iter().map(|row| row.text.to_string()).collect::<Vec<_>>(), ["fn main() {", "    /* one", "       two */ let x = 1;", "}"]);
        assert!(parts(&rows[0]).contains(&("fn", Kind::Keyword)), "{:?}", parts(&rows[0]));
        // The comment is begun on one line and ended on the next: both are coloured as one.
        assert!(parts(&rows[1]).iter().any(|(text, kind)| *kind == Kind::Comment && text.starts_with("/* one")), "{:?}", parts(&rows[1]));
        assert!(parts(&rows[2]).iter().any(|(text, kind)| *kind == Kind::Comment && text.trim() == "two */"), "{:?}", parts(&rows[2]));
        // And what comes after it on that line is code again.
        assert!(parts(&rows[2]).contains(&("let", Kind::Keyword)), "{:?}", parts(&rows[2]));
        assert!(parts(&rows[2]).contains(&("1", Kind::Number)), "{:?}", parts(&rows[2]));
    }

    #[test]
    fn files_preview_spaces_tabs_before_colouring_so_that_the_colours_are_on_the_text_that_is_drawn() {
        let rows = rows_of("\t\tlet a = 1;\r\n", Some(Lang::Rust));
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].text.as_ref(), "        let a = 1;");
        assert!(parts(&rows[0]).contains(&("let", Kind::Keyword)), "{:?}", parts(&rows[0]));
        assert!(parts(&rows[0]).contains(&("1", Kind::Number)), "{:?}", parts(&rows[0]));
        // The parts are in order and none is over another, on the edges of characters.
        let row = &rows[0];
        let mut end = 0;
        for (range, kind) in &row.parts {
            assert!(range.start >= end && range.end > range.start && row.text.is_char_boundary(range.start) && row.text.is_char_boundary(range.end));
            assert_ne!(*kind, Kind::Plain);
            end = range.end;
        }
    }

    #[test]
    fn files_preview_leaves_plain_a_file_of_no_known_language_and_a_text_too_big_for_colour() {
        assert_eq!(lang_of(Path::new("notes.txt"), "hello"), None);
        assert_eq!(lang_of(Path::new("Makefile"), "all:"), None);
        assert_eq!(lang_of(Path::new("Dockerfile"), "FROM x"), Some(Lang::Dockerfile));
        let big = "let a = 1;\n".repeat(highlight::MAX_LINES + 1);
        assert_eq!(lang_of(Path::new("big.rs"), &big), None);
        let plain = rows_of("let a = 1;", None);
        assert_eq!(plain, vec![Row { text: SharedString::from("let a = 1;"), parts: Vec::new() }]);
        assert!(rows_of("", Some(Lang::Rust)).is_empty());
    }

    #[test]
    fn files_preview_sets_a_markdown_file_as_a_page_only_when_it_was_read_whole_and_is_not_big() {
        assert!(page_of(Path::new("/p/README.md"), "# Title\n", false).is_some());
        assert!(page_of(Path::new("/p/docs/Guide.MARKDOWN"), "text", false).is_some());
        assert_eq!(page_of(Path::new("/p/src/main.rs"), "# not markdown", false), None);
        assert_eq!(page_of(Path::new("/p/README.md"), "# Title\n", true), None, "a file that was cut is not a page");
        let big = "x".repeat(PAGE_MOST + 1);
        assert_eq!(page_of(Path::new("/p/README.md"), &big, false), None);
        assert!(page_of(Path::new("/p/README.md"), &big[..PAGE_MOST], false).is_some());
        // The page is the text, as it was read: tabs and all.
        assert_eq!(page_of(Path::new("a.md"), "a\tb\n", false).as_deref(), Some("a\tb\n"));
    }

    #[test]
    fn files_preview_shows_a_file_as_its_text_first_and_flips_between_that_and_the_page() {
        assert_eq!(Page::default(), Page::Raw);
        assert_eq!(Page::Raw.flipped(), Page::Rendered);
        assert_eq!(Page::Rendered.flipped(), Page::Raw);
    }

    #[test]
    fn files_preview_picks_a_line_by_its_number_and_the_lines_to_it_with_shift() {
        let range = |picked: Option<Picked>| picked.map(|picked| picked.range().to_string());
        // A click picks one line; another click picks that one instead.
        let ten = Picked::click(None, 10, false);
        assert_eq!(range(ten), Some("L10".to_string()));
        assert_eq!(range(Picked::click(ten, 12, false)), Some("L12".to_string()));
        // A click on the one line that is picked lets it go.
        assert_eq!(Picked::click(ten, 10, false), None);
        // Shift takes the picking from where it began to the line, and it can go back over where it began.
        let to_25 = Picked::click(ten, 25, true);
        assert_eq!(range(to_25), Some("L10-25".to_string()));
        assert_eq!(range(Picked::click(to_25, 5, true)), Some("L5-10".to_string()));
        assert_eq!(range(Picked::click(Picked::click(to_25, 5, true), 30, true)), Some("L10-30".to_string()));
        // A plain click on one of several lines picks that one alone, and does not let it go.
        assert_eq!(range(Picked::click(to_25, 10, false)), Some("L10".to_string()));
        // Shift with nothing picked is the line alone.
        assert_eq!(range(Picked::click(None, 7, true)), Some("L7".to_string()));
    }

    #[test]
    fn files_preview_says_which_lines_are_in_the_range() {
        let lines = Picked::click(Picked::click(None, 10, false), 12, true).unwrap().range();
        assert_eq!((lines.first, lines.last), (10, 12));
        assert!(!lines.contains(9) && lines.contains(10) && lines.contains(11) && lines.contains(12) && !lines.contains(13));
        assert_eq!(lines.within(11), Some(LineRange { first: 10, last: 11 }));
        assert_eq!(lines.within(9), None);
        assert_eq!(LineRange { first: 0, last: 3 }.within(9), None);
    }

    #[test]
    fn files_preview_names_the_lines_for_an_agent_as_at_path_and_the_numbers() {
        let base = Path::new("/p");
        let path = Path::new("/p/src/a.rs");
        assert_eq!(reference(path, base, None), "@src/a.rs");
        assert_eq!(reference(path, base, Some(LineRange { first: 10, last: 25 })), "@src/a.rs:L10-25");
        assert_eq!(reference(path, base, Some(LineRange { first: 7, last: 7 })), "@src/a.rs:L7");
        // From the folder the agent is in, as a file is named to it.
        assert_eq!(reference(path, Path::new("/p/src"), Some(LineRange { first: 1, last: 2 })), "@a.rs:L1-2");
        // A name with a space is in quotes after the @, with the lines inside.
        assert_eq!(reference(Path::new("/p/my notes.md"), base, Some(LineRange { first: 3, last: 4 })), "@\"my notes.md:L3-4\"");
        // A control character in a name never reaches a pane as a key.
        let named = reference(Path::new("/p/a\u{1b}[2J.rs"), base, Some(LineRange { first: 1, last: 1 }));
        assert!(!named.chars().any(char::is_control), "{named:?}");
    }

    #[test]
    fn files_preview_tells_an_agent_the_picked_lines_in_a_fence_that_ends_on_a_line_of_its_own() {
        let file = rows(&["fn a() {", "    b();", "}", "", "fn c() {}"]);
        let path = Path::new("/p/src/a.rs");
        let told = message(path, Path::new("/p"), &file, Some(LineRange { first: 2, last: 3 }));
        assert_eq!(told, "@src/a.rs:L2-3\n```rs\n    b();\n}\n```\n");
        assert!(told.ends_with("```\n"), "the question is typed after the fence");
        // One line is a block as well, with its number.
        assert_eq!(message(path, Path::new("/p"), &file, Some(LineRange { first: 5, last: 5 })), "@src/a.rs:L5\n```rs\nfn c() {}\n```\n");
        // Nothing picked is the file, by its name.
        assert_eq!(message(path, Path::new("/p"), &file, None), "@src/a.rs");
        // Lines that the file has not are not asked of it: past its end they are cut, and none at all is the name alone.
        assert_eq!(message(path, Path::new("/p"), &file, Some(LineRange { first: 5, last: 99 })), "@src/a.rs:L5\n```rs\nfn c() {}\n```\n");
        assert_eq!(message(path, Path::new("/p"), &file, Some(LineRange { first: 6, last: 9 })), "@src/a.rs");
        // A file with no extension has a fence with no word.
        assert!(message(Path::new("/p/Makefile"), Path::new("/p"), &file, Some(LineRange { first: 1, last: 1 })).contains("\n```\nfn a() {\n```\n"));
    }

    #[test]
    fn files_preview_cannot_be_made_to_end_its_fence_or_to_run_a_command_by_what_the_lines_hold() {
        let file = rows(&["a ``` b", "end\u{1b}[201~ now\u{7}", "```"]);
        let told = message(Path::new("/p/x.md"), Path::new("/p"), &file, Some(LineRange { first: 1, last: 3 }));
        // The fence is longer than the longest run of backticks inside.
        assert!(told.contains("\n````md\n") && told.ends_with("\n````\n"), "{told:?}");
        // No control character is left but the line breaks that are the lines'.
        assert!(!told.chars().any(|ch| ch.is_control() && ch != '\n'), "{told:?}");
        assert!(told.contains("end[201~ now\n"), "{told:?}");
    }

    #[test]
    fn files_preview_hands_an_agent_no_more_than_a_paste_is_and_says_how_much_it_left_out() {
        let many: Vec<String> = (0..2000).map(|n| format!("line number {n}")).collect();
        let file = rows(&many.iter().map(String::as_str).collect::<Vec<_>>());
        let told = message(Path::new("/p/log.txt"), Path::new("/p"), &file, Some(LineRange { first: 1, last: 2000 }));
        assert!(told.chars().count() < ask::LIMIT + 200, "{}", told.chars().count());
        assert!(told.starts_with("@log.txt:L1-2000\n```txt\nline number 0\n"));
        assert!(!told.contains("line number 1999\n"));
        assert!(told.contains(" more lines left out]\n```\n"), "{}", &told[told.len() - 60..]);
        // One line that is more than the limit by itself is cut where it is.
        let long = rows(&[&"x".repeat(ask::LIMIT * 2)]);
        let told = message(Path::new("/p/min.js"), Path::new("/p"), &long, Some(LineRange { first: 1, last: 1 }));
        assert!(told.chars().count() <= ask::LIMIT + 40 && told.contains('\u{2026}'), "{}", told.chars().count());
    }
}
