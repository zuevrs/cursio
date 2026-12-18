//! Links in the output: web addresses written out in the text, and those a
//! program marked as links (the `OSC 8` escape that `ls --hyperlink` and many
//! tools use).
//!
//! Only the web is opened with no question. What a program prints is not to be
//! trusted to pick what starts on the machine, so a link to another program
//! (an application's own scheme: `vscode://`, `slack://`, `ssh://`, and mail)
//! is found here and answered by `apps`: ask first, which is usual, or open at
//! once, or leave as text; and a few schemes are never opened at all. A `file:`
//! link to something that is there on this Mac is shown in Finder and never
//! opened: it may be an app or a script, and opening it would run it.

use crate::lines::{self, Logical};
use crate::search::Match;
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::Point;
use alacritty_terminal::term::Term;
use std::ops::Range;
use std::path::{Path, PathBuf};

pub mod apps;
#[cfg(test)]
mod apps_tests;
#[cfg(test)]
mod drive_address_tests;
#[cfg(test)]
mod why_not_opened_tests;
#[cfg(test)]
mod never_opened_tests;
#[cfg(test)]
mod ends_tests;
#[cfg(test)]
mod emphasis_tests;
#[cfg(test)]
mod odd_names_tests;
#[cfg(test)]
mod file_place_tests;
#[cfg(all(test, windows))]
mod place_tests;
#[cfg(all(test, windows))]
mod backslash_tests;
pub mod paths;
#[cfg(test)]
mod paths_tests;
#[cfg(test)]
mod quoted_tests;
#[cfg(test)]
mod all_written_tests;
#[cfg(test)]
mod bracket_names_tests;
#[cfg(test)]
mod worded_place_tests;
#[cfg(test)]
mod typographic_marks_tests;
#[cfg(test)]
mod ruby_in_tests;
#[cfg(test)]
mod glued_prose_tests;
#[cfg(test)]
mod open_told_tests;
#[cfg(test)]
mod marks_tests;
#[cfg(test)]
mod stream_tests;
pub mod screen;
#[cfg(test)]
mod screen_tests;

/// A link under the pointer: where it goes and the cells it covers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub uri: String,
    pub span: Match,
    /// The file that a path written in the text names (`file_at`): the link is that file, at a line, and not an address, so it is never given to
    /// `open`, which would hand a plain word to the system.
    pub file: Option<FileAt>,
}

/// A file that a path written in the output names and that is there on this Mac: where, and the line and the column that were written after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileAt {
    pub path: PathBuf,
    pub line: Option<usize>,
    pub column: Option<usize>,
}

const SCHEMES: &[&str] = &["https://", "http://", "ftp://", "mailto:"];

/// Whether this address may be opened.
pub fn allowed(uri: &str) -> bool {
    let lower = uri.trim_start().to_ascii_lowercase();
    SCHEMES
        .iter()
        .any(|scheme| lower.starts_with(scheme) && lower.len() > scheme.len())
}

/// The file a `file:` address names, when it is on this Mac and is there. `ls --hyperlink` and `rg --hyperlink-format`
/// print such links to the files they list, and mean them to be found. The host is empty, `localhost` or this Mac's own
/// name; the path is absolute and may be written with `%` escapes.
pub fn local_file(uri: &str) -> Option<PathBuf> {
    let uri = uri.trim_start();
    let there = |uri: &str| {
        let path = PathBuf::from(crate::osc::file_path(uri.as_bytes())?);
        (path.is_absolute() && path.exists()).then_some(path)
    };
    // The place in a file that a link names (`#L12`, `#L12-L20`, `#L12C5`) is no part of its name; a name with a `#` in it that is written as it is, is found whole first.
    there(uri).or_else(|| there(uri.split_once('#')?.0))
}

fn scheme_at(text: &[char], at: usize) -> Option<usize> {
    SCHEMES.iter().find_map(|scheme| {
        let length = scheme.len();
        let candidate = text.get(at..at + length)?;
        candidate
            .iter()
            .zip(scheme.chars())
            .all(|(have, want)| have.to_ascii_lowercase() == want)
            .then_some(length)
    })
}

/// Whether a character may be inside an address. The em dash is not: a writer puts it right behind a word with no blank round it (`https://example.com/docs—and`), and no address has one
/// (the en dash is a letter of names, `Paris–Roubaix`, and stays).
fn in_address(ch: char) -> bool {
    !ch.is_whitespace()
        && !ch.is_control()
        && !matches!(ch, '<' | '>' | '"' | '\'' | '`' | '\\' | '^' | '{' | '}' | '|' | '\u{2014}')
        && !ends_a_clause(ch)
}

/// The marks that end a sentence or a clause in Chinese and Japanese text, in the width of an ideograph or of half of one: the ideographic full stop
/// and comma, and the full width forms of the marks of ASCII. No address has one, and the text goes on right behind it with no blank, so the address
/// ends before it, wherever it stands.
fn ends_a_clause(ch: char) -> bool {
    matches!(
        ch,
        '\u{3002}' | '\u{ff0e}' | '\u{ff61}' | '\u{ff0c}' | '\u{3001}' | '\u{ff64}' | '\u{ff1b}' | '\u{ff1a}' | '\u{ff01}' | '\u{ff1f}'
    )
}

/// Whether the full stop at `at` is the dot of a name: a Chinese or a Japanese input method types `。` for the dot, so a name is written with it, and a
/// browser reads it as a dot. Between two letters or digits of ASCII it is that; anywhere else it ends the sentence.
fn is_a_dot_of_a_name(text: &[char], at: usize) -> bool {
    matches!(text[at], '\u{3002}' | '\u{ff0e}' | '\u{ff61}')
        && at > 0
        && text[at - 1].is_ascii_alphanumeric()
        && text.get(at + 1).is_some_and(|next| next.is_ascii_alphanumeric())
}

/// The marks that are cut from the end of an address in a sentence, however many and in whatever order: the full stop, the comma and their kin of
/// ASCII, the ellipsis, the Arabic comma, semicolon, question mark and full stop, the curly quotes that close a quoted address (`“https://example.com/docs”`), and the marks of `ends_a_clause`.
fn is_a_mark_of_the_sentence(ch: char) -> bool {
    matches!(ch, '.' | ',' | ';' | ':' | '!' | '?' | '\u{2026}' | '\u{60c}' | '\u{61b}' | '\u{61f}' | '\u{6d4}' | '\u{2019}' | '\u{201d}') || ends_a_clause(ch)
}

/// The brackets that come in pairs: a closing one with no opening one before it in the address closes something outside it. The guillemets are
/// counted as the round and the square brackets are, each pair on its own, and so are the full width and the corner brackets of Chinese and
/// Japanese text, which close right behind an address with no blank (`（https://example.com/docs）`).
const PAIRS: [(char, char); 12] = [
    ('(', ')'),
    ('[', ']'),
    ('\u{ab}', '\u{bb}'),
    ('\u{2039}', '\u{203a}'),
    ('\u{ff08}', '\u{ff09}'),
    ('\u{ff3b}', '\u{ff3d}'),
    ('\u{300c}', '\u{300d}'),
    ('\u{300e}', '\u{300f}'),
    ('\u{3010}', '\u{3011}'),
    ('\u{300a}', '\u{300b}'),
    ('\u{3008}', '\u{3009}'),
    ('\u{3014}', '\u{3015}'),
];

/// Drops what follows an address in a sentence: its marks (`is_a_mark_of_the_sentence`), and a closing bracket or guillemet that closes something
/// outside it.
fn trim_end(text: &[char], start: usize, mut end: usize) -> usize {
    // The brackets of the address are counted once and kept as the end is cut back, and not counted again for every one that is cut:
    // a line of tens of thousands of closing brackets is cut in a blink.
    let (mut open, mut shut) = ([0usize; PAIRS.len()], [0usize; PAIRS.len()]);
    for ch in &text[start..end] {
        if let Some(at) = PAIRS.iter().position(|(opening, _)| opening == ch) {
            open[at] += 1;
        } else if let Some(at) = PAIRS.iter().position(|(_, closing)| closing == ch) {
            shut[at] += 1;
        }
    }
    while end > start {
        let last = text[end - 1];
        if is_a_mark_of_the_sentence(last) {
            end -= 1;
        } else if let Some(at) = PAIRS.iter().position(|(_, closing)| *closing == last)
            && shut[at] > open[at]
        {
            shut[at] -= 1;
            end -= 1;
        } else {
            break;
        }
    }
    end
}

/// Drops the closing marks of Markdown bold or italic that an address stands in, as a program prints them when nothing draws them: `**https://example.com/docs**`, `*https://example.com/docs*`.
/// Two stars or more at the end of an address are no part of one; a single star is cut only when one stands right before the address, since it may be the glob that ends a path
/// (`https://example.com/api/*`). `floor` is the end of the scheme, which is never cut into; what stands before the stars (a full stop, a bracket) is cut as it is in a sentence.
fn trim_emphasis(text: &[char], start: usize, floor: usize, end: usize) -> usize {
    let closing = text[start..end].iter().rev().take_while(|ch| **ch == '*').count();
    let opening = text[..start].iter().rev().take_while(|ch| **ch == '*').count();
    let cut = if opening > 0 { closing.min(opening) } else if closing >= 2 { closing } else { 0 };
    if cut == 0 {
        return end;
    }
    trim_end(text, start, (end - cut).max(floor))
}

/// The addresses written in a line, as ranges of its characters.
pub fn find_addresses(text: &[char]) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let starts_word = at == 0 || !text[at - 1].is_alphanumeric();
        if starts_word
            && let Some(length) = scheme_at(text, at) {
                let mut end = at + length;
                while end < text.len() && (in_address(text[end]) || is_a_dot_of_a_name(text, end)) {
                    end += 1;
                }
                let end = trim_end(text, at, end);
                let end = trim_emphasis(text, at, at + length, end);
                if end > at + length {
                    found.push(at..end);
                    at = end;
                    continue;
                }
            }
        at += 1;
    }
    found
}

/// Whether a click on a link of some Markdown does anything: the same few kinds of address that the terminal opens (`allowed`), and a
/// `file:` address of a file that is there on this Mac, which `open` shows in Finder and never runs. Everything else is left alone: the
/// library's own answer to a click is to hand ANY address to the system, which starts the application that a scheme belongs to
/// (`shortcuts://run-shortcut?name=...`, `smb://`, a `file:` link to an app or a script), so a view of Markdown that an agent, a project's
/// file or a program wrote is given `clicked` and never left to the library (`page_doors_tests` lists the views that lack it).
pub fn click_opens(url: &str) -> bool {
    allowed(url) || local_file(url).is_some()
}

/// Why a click on `url`, which `click_opens` turned down, opens nothing: a `file:` address or a path names no file that is on this Mac, and any other scheme is one that Cursio does not start.
pub fn why_not_opened(url: &str) -> crate::reasons::Reason {
    use crate::reasons::Reason;
    let url = url.trim();
    let lower = url.to_ascii_lowercase();
    // A one-letter scheme is the drive of a path of Windows.
    let scheme = lower.split_once(':').map(|(scheme, _)| scheme).filter(|scheme| scheme.len() > 1);
    match scheme {
        Some(scheme) if scheme != "file" && is_address(url) => Reason::LinkNotOpened,
        _ => Reason::FileNotThere,
    }
}

/// What a click on a link of some Markdown does (`click_opens`): it opens the address as `open` does, or nothing.
pub fn clicked(url: &str, cx: &gpui_kit::App) {
    if click_opens(url) {
        open(url, cx);
    }
}

/// Whether a web link goes to Cursio's own Browser and not to the system's: the setting `Web links` says `Cursio`, and the address is a web address (`apps::is_web`).
/// What a pane's output (`TerminalView::open_link`) and what a Thread says (`ChatView::open_link`) both ask, so that the one setting is one answer.
pub fn goes_to_cursio(setting: crate::config::WebLinks, uri: &str) -> bool {
    setting == crate::config::WebLinks::Cursio && apps::is_web(uri)
}

/// Whether this is a scripted run: it opens nothing and only notes the address (`open`).
fn scripted() -> bool {
    std::env::var_os("CURSIO_SCRIPT").is_some()
}

/// Opens an address in the browser. A scripted run (a test) opens nothing:
/// it only appends the address to the file named by `CURSIO_OPENED`, if any.
pub fn open(uri: &str, cx: &gpui_kit::App) {
    if scripted() {
        if let Some(path) = std::env::var_os("CURSIO_OPENED") {
            use std::io::Write as _;
            if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                let _ = writeln!(file, "{uri}");
            }
        }
        return;
    }
    if let Some(path) = local_file(uri) {
        cx.reveal_path(&path);
        return;
    }
    cx.open_url(uri);
}

/// Whether an address can be handed to the system at all (b3397): a scheme (a letter, then letters, digits and `+`, `-`, `.`), a colon and something after it, and no space or control character
/// anywhere in it; a web address (`http` and `https`, in any case) also has a host after its two slashes. The system takes nothing of what fails this, and says nothing of it either.
pub fn is_address(address: &str) -> bool {
    let Some((scheme, rest)) = address.split_once(':') else { return false };
    let mut letters = scheme.chars();
    let scheme_is_one = letters.next().is_some_and(|first| first.is_ascii_alphabetic()) && letters.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.'));
    if !scheme_is_one || rest.is_empty() || address.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
        return false;
    }
    if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") {
        // Two slashes, then a host: what stands up to the next `/`, `?` or `#` is not nothing.
        let Some(after) = rest.strip_prefix("//") else { return false };
        return after.split(['/', '?', '#']).next().is_some_and(|host| !host.is_empty());
    }
    true
}

/// Opens an address as `open` does, and says whether it was handed to the system (b3397): not where `is_address` says that no system takes it, and, in the window that ships on a Mac, not where the
/// system itself answers that it did not open it (`macos::open_address`: GPUI's own call answers nothing). The one who asked says it in words (`Cursio could not open {address}`); a press on a link was
/// answered with nothing before. A test and a scripted run go the way `open` goes: GPUI's test platform keeps the address, and a script notes it.
pub fn open_told(uri: &str, cx: &gpui_kit::App) -> bool {
    let shown_in_finder = local_file(uri).is_some();
    if !shown_in_finder && !is_address(uri) {
        return false;
    }
    #[cfg(target_os = "macos")]
    if !shown_in_finder && asks_the_system() {
        return crate::macos::open_address(uri);
    }
    open(uri, cx);
    true
}

/// Whether the system itself is asked what it did with an address (`open_told`): only in the window that ships on a Mac. A test, a picture and a scripted run go the way of `open`. The call
/// is compiled in every build for a Mac, so that the builds that check the code see it, and only this answer keeps the tests from reaching it.
#[cfg(target_os = "macos")]
fn asks_the_system() -> bool {
    if cfg!(any(test, feature = "offscreen")) {
        return false;
    }
    !scripted()
}

/// What the Thread draws of a file by its name (`png`, `jpg`, `jpeg`, `gif`, `webp`): only such a file is handed to the system as a picture.
pub fn is_picture_file(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|kind| kind.to_str())
        .is_some_and(|kind| ["png", "jpg", "jpeg", "jfif", "jpe", "gif", "webp"].iter().any(|known| kind.eq_ignore_ascii_case(known)))
}

/// Opens the file of a picture in the program that the system keeps for it (`Open in default app` of a picture's menu and of its sheet). Only a
/// file that is there and is named as a picture is handed over, and by `files::open`, the one door for a path of a person's folder: the Mac's own
/// way (`Open::Default`), which never runs a file. A scripted run opens nothing: it appends the file's address to the file named by
/// `CURSIO_OPENED`, as `open` does.
pub fn open_picture(path: &std::path::Path) {
    if !is_picture_file(path) || !path.is_file() {
        return;
    }
    if std::env::var_os("CURSIO_SCRIPT").is_some() {
        if let Some(record) = std::env::var_os("CURSIO_OPENED") {
            use std::io::Write as _;
            if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(record) {
                let _ = writeln!(file, "{}", crate::acp::file_uri(path));
            }
        }
        return;
    }
    crate::files::open(path, crate::files::Open::Default);
}

/// The link at a cell, if there is one.
pub fn link_at<T: EventListener>(term: &Term<T>, point: Point) -> Option<Link> {
    let grid = term.grid();
    if grid.columns() == 0
        || point.line < grid.topmost_line()
        || point.line > grid.bottommost_line()
        || point.column.0 >= grid.columns()
    {
        return None;
    }

    let mut logical = Logical::default();
    lines::read_line(term, lines::line_start(term, point.line), &mut logical);
    let index = logical.index_of(point)?;

    // A link the program marked: the cells around that carry the same one.
    if let Some(marked) = grid[logical.glyphs[index].first].hyperlink() {
        // The web, a file that is there, and a link to another program (which `view` answers by the setting `app_links`: `apps::door`).
        if !allowed(marked.uri()) && local_file(marked.uri()).is_none() && !apps::is_link(marked.uri()) {
            return None;
        }
        let same = |at: usize| {
            grid[logical.glyphs[at].first]
                .hyperlink()
                .is_some_and(|other| other.id() == marked.id() && other.uri() == marked.uri())
        };
        let mut first = index;
        while first > 0 && same(first - 1) {
            first -= 1;
        }
        let mut last = index;
        while last + 1 < logical.glyphs.len() && same(last + 1) {
            last += 1;
        }
        return Some(Link {
            uri: marked.uri().to_string(),
            span: Match {
                start: logical.glyphs[first].first,
                end: logical.glyphs[last].last,
            },
            file: None,
        });
    }

    // An address written out.
    let text = logical.chars();
    find_addresses(&text)
        .into_iter()
        .find(|range| range.contains(&index))
        .map(|range| Link {
            uri: text[range.clone()].iter().collect(),
            span: Match {
                start: logical.glyphs[range.start].first,
                end: logical.glyphs[range.end - 1].last,
            },
            file: None,
        })
}

/// The file that a path written in the text at a cell names, if it is there (`paths::resolve` in the pane's `folder` and the project that holds it): a
/// link whose `file` says which, and whose cells are the path and the `:line:column` after it. The scan is of the run of path characters that holds the
/// cell, and of the words in quotes that hold it (`paths::LONGEST` each way, both), and the disk is asked only for what looks like a path. An address or a link that the program
/// marked is `link_at`'s, which is asked first.
pub fn file_at<T: EventListener>(term: &Term<T>, point: Point, folder: &Path) -> Option<Link> {
    let grid = term.grid();
    if grid.columns() == 0 || point.line < grid.topmost_line() || point.line > grid.bottommost_line() || point.column.0 >= grid.columns() {
        return None;
    }
    let mut logical = Logical::default();
    lines::read_line(term, lines::line_start(term, point.line), &mut logical);
    let index = logical.index_of(point)?;
    let text = logical.chars();
    // The quotes tell where a path with spaces in it ends, so the words in quotes are asked first (b2463); where they are no file, the run of path characters under the cell is
    // read as it always was.
    // The words of a language that is written with no spaces, which stand against a path with none either (`请看src/main.rs文件`), come last: a folder named in such a script is a file there first.
    let around = paths::written_around(&text, index);
    let without_prose = paths::written_around_without_prose(&text, index).filter(|trimmed| Some(trimmed) != around.as_ref());
    let candidates = [paths::written_in_quotes(&text, index), around, without_prose];
    if candidates.iter().all(Option::is_none) {
        return None;
    }
    let project = paths::project_of(folder);
    let (written, path) = candidates
        .into_iter()
        .flatten()
        .find_map(|written| paths::resolve(&written.path, Some(folder), project.as_deref()).map(|path| (written, path)))?;
    let place = |number: Option<u32>| number.map(|number| number as usize);
    let (line, column) = (place(written.line), place(written.column));
    let uri = match line {
        Some(line) => format!("{}:{line}", path.display()),
        None => path.display().to_string(),
    };
    Some(Link {
        uri,
        span: Match { start: logical.glyphs[written.range.start].first, end: logical.glyphs[written.range.end - 1].last },
        file: Some(FileAt { path, line, column }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lines::testing::{feed, terminal};
    use alacritty_terminal::index::{Column, Line};

    fn addresses(text: &str) -> Vec<String> {
        let chars: Vec<char> = text.chars().collect();
        find_addresses(&chars)
            .into_iter()
            .map(|range| chars[range].iter().collect())
            .collect()
    }

    fn at(line: i32, column: usize) -> Point {
        Point::new(Line(line), Column(column))
    }

    #[test]
    fn a_photo_saved_as_jfif_or_jpe_is_a_picture_like_one_saved_as_jpg() {
        for name in ["a.png", "b.JPG", "c.jpeg", "d.jfif", "E.JPE", "f.webp", "g.GIF"] {
            assert!(is_picture_file(std::path::Path::new(name)), "{name}");
        }
        assert!(!is_picture_file(std::path::Path::new("notes.md")) && !is_picture_file(std::path::Path::new("jfif")));
    }

    #[test]
    fn addresses_end_where_the_sentence_does() {
        assert_eq!(addresses("see https://example.com/a?b=1&c=2#top."), ["https://example.com/a?b=1&c=2#top"]);
        assert_eq!(addresses("(https://example.com/x)"), ["https://example.com/x"]);
        assert_eq!(
            addresses("https://en.wikipedia.org/wiki/Rust_(language) is"),
            ["https://en.wikipedia.org/wiki/Rust_(language)"]
        );
        assert_eq!(addresses("[a](http://a.io/b), and <https://c.d>"), ["http://a.io/b", "https://c.d"]);
        assert_eq!(addresses("\"https://quoted.example\" ok"), ["https://quoted.example"]);
        assert_eq!(addresses("mail mailto:me@example.com now"), ["mailto:me@example.com"]);
        assert_eq!(addresses("HTTPS://UPPER.example/Path"), ["HTTPS://UPPER.example/Path"]);
        assert_eq!(addresses("https://пример.рф/страница"), ["https://пример.рф/страница"]);
    }

    #[test]
    fn an_address_in_the_brackets_of_chinese_and_japanese_text_does_not_take_the_closing_one() {
        for (opening, closing) in [('（', '）'), ('「', '」'), ('『', '』'), ('【', '】'), ('《', '》'), ('〈', '〉'), ('〔', '〕'), ('［', '］')] {
            let said = format!("详见{opening}https://example.com/docs{closing}，谢谢");
            assert_eq!(addresses(&said), ["https://example.com/docs"], "{said}");
        }
        // A pair that is the address's own stays whole.
        assert_eq!(addresses("see https://example.com/a（b） now"), ["https://example.com/a（b）"]);
    }

    #[test]
    fn what_is_not_an_address_is_left_alone() {
        assert!(addresses("nothing here").is_empty());
        assert!(addresses("https:// alone").is_empty());
        assert!(addresses("xhttps://glued.example").is_empty());
        // Not opened at all, though written the same way.
        assert!(addresses("file:///etc/passwd and ssh://host and x-app://go").is_empty());
        assert!(allowed("https://a.b"));
        assert!(allowed("MAILTO:a@b.c"));
        assert!(!allowed("file:///Applications/Some.app"));
        assert!(!allowed("javascript:alert(1)"));
        assert!(!allowed("https://"));
    }

    #[test]
    fn a_written_address_is_found_under_any_of_its_cells() {
        let mut term = terminal(60, 3);
        feed(&mut term, "go to https://example.com/docs, then back\r\n");
        let link = link_at(&term, at(0, 8)).expect("inside");
        assert_eq!(link.uri, "https://example.com/docs");
        assert_eq!(link.span.start, at(0, 6));
        assert_eq!(link.span.end, at(0, 29));
        assert!(link_at(&term, at(0, 6)).is_some());
        assert!(link_at(&term, at(0, 29)).is_some());
        // The comma, the words around it, and empty cells are not links.
        assert!(link_at(&term, at(0, 30)).is_none());
        assert!(link_at(&term, at(0, 2)).is_none());
        assert!(link_at(&term, at(0, 50)).is_none());
        assert!(link_at(&term, at(2, 0)).is_none());
    }

    #[test]
    fn an_address_that_wrapped_is_one_link_from_either_row() {
        let mut term = terminal(20, 4);
        feed(&mut term, "https://example.com/a/long/path/indeed\r\n");
        let first = link_at(&term, at(0, 3)).unwrap();
        let second = link_at(&term, at(1, 3)).unwrap();
        assert_eq!(first, second);
        assert_eq!(first.uri, "https://example.com/a/long/path/indeed");
        assert_eq!(first.span.start, at(0, 0));
        assert_eq!(first.span.end, at(1, 17));
        assert_eq!(first.span.columns_on(Line(0), 20), Some(0..20));
        assert_eq!(first.span.columns_on(Line(1), 20), Some(0..18));
    }

    #[test]
    fn a_link_the_program_marked_covers_its_text_only() {
        let mut term = terminal(60, 3);
        feed(
            &mut term,
            "before \x1b]8;;https://example.org/page\x1b\\the docs\x1b]8;;\x1b\\ after\r\n",
        );
        let link = link_at(&term, at(0, 10)).expect("marked");
        assert_eq!(link.uri, "https://example.org/page");
        assert_eq!(link.span.start, at(0, 7));
        assert_eq!(link.span.end, at(0, 14));
        assert!(link_at(&term, at(0, 3)).is_none());
        assert!(link_at(&term, at(0, 16)).is_none());
    }

    // MENDED to the new fact (build186, l1): a marked link to another program is FOUND now (`x-evil://go`), and the pane answers it by the setting
    // `App links` (`apps::door`: it asks first); what stays no link is a file that is not there and the schemes that are never opened.
    #[test]
    fn a_marked_link_to_a_file_that_is_gone_or_a_scheme_never_opened_is_not_clickable_and_one_to_a_program_is_found() {
        let mut term = terminal(60, 3);
        feed(
            &mut term,
            "\x1b]8;;file:///no/such/Calculator.app\x1b\\open me\x1b]8;;\x1b\\ \
             \x1b]8;;x-evil://go\x1b\\or me\x1b]8;;\x1b\\ \
             \x1b]8;;javascript:alert(1)\x1b\\not me\x1b]8;;\x1b\\\r\n",
        );
        assert!(link_at(&term, at(0, 2)).is_none(), "a file that is not there");
        assert_eq!(link_at(&term, at(0, 12)).map(|link| link.uri), Some("x-evil://go".to_string()), "another program's scheme is found, to be asked about");
        assert!(link_at(&term, at(0, 16)).is_none(), "javascript: is never a link");
    }

    #[test]
    fn a_file_link_is_for_a_file_that_is_there_on_this_mac() {
        let dir = std::env::temp_dir().join(format!("cursio-links-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a file.txt");
        std::fs::write(&file, "x").unwrap();
        // The path of the address: the path itself on a Unix, and on Windows the path with `/` between the folders after a slash (`/C:/Users/me/a file.txt`).
        let address = crate::testkit::file_address(&file);
        let escaped = address.strip_prefix("file://").unwrap().replace(' ', "%20");

        assert_eq!(local_file(&format!("file://{escaped}")), Some(file.clone()));
        assert_eq!(local_file(&format!("FILE://localhost{escaped}")), Some(file.clone()));
        assert_eq!(local_file(&format!("file://{}{escaped}", crate::machines::this_mac())), Some(file.clone()));
        assert_eq!(local_file(&format!("file://{}.local{escaped}", crate::machines::this_mac())), Some(file.clone()));
        // The folder it is in is there too: Finder shows it.
        assert_eq!(local_file(&crate::testkit::file_address(&dir)), Some(dir.clone()));
        // Not there, on another machine, not absolute, not a file address, or not a path that can be written.
        assert_eq!(local_file(&format!("file://{escaped}.gone")), None);
        assert_eq!(local_file(&format!("file://elsewhere.example{escaped}")), None);
        assert_eq!(local_file("file://relative/path"), None);
        assert_eq!(local_file("file://"), None);
        assert_eq!(local_file(&format!("https://{escaped}")), None);
        assert_eq!(local_file(&format!("file://{escaped}%00")), None);
        assert_eq!(local_file(&format!("file://{escaped}%zz")), None);
        assert_eq!(local_file(&format!("file://{escaped}%f")), None);

        // And it is a link in the output, under its text.
        let mut term = terminal(60, 3);
        feed(&mut term, &format!("\x1b]8;;file://{escaped}\x1b\\open me\x1b]8;;\x1b\\ \x1b]8;;file://{escaped}.gone\x1b\\not me\x1b]8;;\x1b\\\r\n"));
        let link = link_at(&term, at(0, 2)).expect("the file is there");
        assert_eq!(link.uri, format!("file://{escaped}"));
        assert!(link_at(&term, at(0, 12)).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn two_marked_links_side_by_side_stay_two() {
        let mut term = terminal(60, 3);
        feed(
            &mut term,
            "\x1b]8;;https://a.example\x1b\\aaa\x1b]8;;\x1b\\\x1b]8;;https://b.example\x1b\\bbb\x1b]8;;\x1b\\\r\n",
        );
        let a = link_at(&term, at(0, 1)).unwrap();
        let b = link_at(&term, at(0, 4)).unwrap();
        assert_eq!(a.uri, "https://a.example");
        assert_eq!(b.uri, "https://b.example");
        assert_eq!(a.span.end, at(0, 2));
        assert_eq!(b.span.start, at(0, 3));
    }

    use crate::testkit::mutate::thread_cpu_time;
    use std::time::Duration;

    /// `trim_end` as it was, when every bracket that was cut counted the brackets of the whole address again: the reference that the
    /// one that counts them once must agree with, on every input.
    fn trim_end_the_old_way(text: &[char], start: usize, mut end: usize) -> usize {
        while end > start {
            match text[end - 1] {
                '.' | ',' | ';' | ':' | '!' | '?' => end -= 1,
                closing @ (')' | ']') => {
                    let opening = if closing == ')' { '(' } else { '[' };
                    let opens = text[start..end].iter().filter(|ch| **ch == opening).count();
                    let closes = text[start..end].iter().filter(|ch| **ch == closing).count();
                    if closes > opens {
                        end -= 1;
                    } else {
                        break;
                    }
                }
                _ => break,
            }
        }
        end
    }

    #[test]
    fn an_address_followed_by_a_very_long_run_of_closing_brackets_is_cut_back_in_a_blink() {
        let plain: Vec<char> = "see https://".chars().chain(std::iter::repeat_n('a', 200_000)).collect();
        for closing in [')', ']'] {
            let line: Vec<char> = "see https://a".chars().chain(std::iter::repeat_n(closing, 200_000)).collect();
            // Compare trimming 200,000 closing brackets against scanning a 200,000-character plain address on the same thread.
            // A linear `trim_end` is within a small multiple of `plain`; the quadratic `trim_end_the_old_way` is ~100,000x slower.
            // Both are read on the thread's own CPU clock: on a loaded machine the wall time of one of them takes the slices that the
            // scheduler gave to others (a bound of 30x was passed at 40.9x for the linear trim, at a load of 20 on ten cores).
            let mut best_ratio = f64::INFINITY;
            let mut found = Vec::new();
            for _ in 0..3 {
                let plain_began = thread_cpu_time();
                let plain_found = find_addresses(&plain);
                let plain_took = thread_cpu_time().saturating_sub(plain_began).max(Duration::from_nanos(1));
                assert_eq!(plain_found.len(), 1);

                let began = thread_cpu_time();
                found = find_addresses(&line);
                let took = thread_cpu_time().saturating_sub(began);
                best_ratio = best_ratio.min(took.as_secs_f64() / plain_took.as_secs_f64());
            }
            assert!(
                best_ratio < 30.0,
                "{closing}: trimming 200,000 brackets was {best_ratio:.1}x slower than a plain 200,000-char address"
            );
            // None of the brackets was opened in the address, so none of them is part of it.
            assert_eq!(found.len(), 1, "{closing}");
            assert_eq!(found.first().cloned(), Some(4..13), "{closing}");
        }
    }

    #[test]
    fn what_is_cut_from_the_end_of_an_address_has_not_changed_for_any_short_run_of_its_marks() {
        let alphabet = ['a', '.', ')', '(', ']', '[', '!'];
        fn each(alphabet: &[char], most: usize, text: &mut Vec<char>, check: &mut impl FnMut(&[char])) {
            check(text);
            if text.len() < most {
                for &ch in alphabet {
                    text.push(ch);
                    each(alphabet, most, text, check);
                    text.pop();
                }
            }
        }
        let mut checked = 0;
        each(&alphabet, 7, &mut Vec::new(), &mut |text| {
            for start in [0, text.len().min(1)] {
                assert_eq!(trim_end(text, start, text.len()), trim_end_the_old_way(text, start, text.len()), "{text:?} from {start}");
            }
            checked += 1;
        });
        assert!(checked > 100_000, "{checked}");
    }
}
