//! What a reviewer found, as data. The reviewer is asked to write each thing it finds on a line of its own, `path:line: what` (`brief::INSTRUCTION`); this reads those lines back out of
//! its whole answer, so that each can stand on the line it is about in the review of the changes. The reader is tolerant: a line that it cannot make a file and a line of is left where it
//! was, in the answer, which the card under the turn still shows whole, and a finding about a file that the review does not have goes on being shown there only.
//!
//! It also says which file of a review a path names (`file_of`), which line of a change a finding stands on (`stand_on`), what `Fix with Agent` says to the agent of the Thread
//! (`fix_message`) and how one finding is told from another when a person has put it away or rated it (`Finding::key`).
//!
//! Nothing here touches a window or a disk.

use crate::diff::{Diff, Side};

/// The most findings read from one answer: an answer with more is a log and not a list, and the review would be buried in cards.
pub const MOST_FINDINGS: usize = 60;
/// The most characters of the words of one finding, cut at a whole letter; a finding is a few sentences, never a page.
pub const MOST_TEXT_CHARS: usize = 1_000;
/// The most bytes of a path that is read: a longer one is not a path of a file of a project.
const MOST_PATH_BYTES: usize = 512;
/// A line number past this is not one: the number of a line of any file that a person reviews is far below it.
const MOST_LINE: usize = 10_000_000;
/// The most lines of an answer that are read, and the most characters of each: an answer is cut to a few thousand letters on its way in (`verdicts::MOST_ANSWER_CHARS`); these
/// are the limits of the reader itself, for an answer that came another way.
const MOST_LINES_READ: usize = 4_000;
const MOST_LINE_CHARS: usize = 4_000;
/// The most lines under a finding that go on its words: the lines after it that are written under it, indented.
const MOST_CONTINUATION: usize = 4;
/// How far from a line that the change shows a finding may be and still stand on it: a finding about the line next to a hunk is about that hunk.
pub const NEAR: usize = 6;

/// One thing that a reviewer found: the file as it named it, the line, and what it said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    /// The path as the reviewer wrote it (`file_of` tells which file of the review it is).
    pub path: String,
    /// The line, counted from 1, as it is in the file after the change (or as it was, for a line that the change took away).
    pub line: usize,
    pub text: String,
}

impl Finding {
    /// A number that tells this finding from another, for a file that keeps what a person did with it: FNV-1a over the path, the line and the words of the text folded to lower case
    /// and joined by one space. The same words on the same line are the same finding, however they were spaced; it is written in a file, so it is not a hash that the next toolchain
    /// changes.
    pub fn key(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |bytes: &[u8]| {
            for byte in bytes {
                hash ^= u64::from(*byte);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        };
        eat(self.path.as_bytes());
        eat(&[0xff]);
        eat(self.line.to_string().as_bytes());
        eat(&[0xff]);
        eat(self.text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase().as_bytes());
        hash
    }
}

/// What a finding says when a person presses `Fix with Agent`: where, and what. It goes to the Thread as the person's own message, so it reads as one.
pub fn fix_message(finding: &Finding) -> String {
    tr_f!("Fix this in {path} at line {line}: {text}", path = finding.path, line = finding.line, text = finding.text)
}

/// The findings in a reviewer's answer, in the order they were written, each once. A line is a finding when it begins (after a list mark, a number, emphasis or a quote) with a file and
/// a line, as `path:line`, `path:line:column`, `path:line-line`, `path#Lline` or `path (line N)`, and has words, on the same line or indented under it. A fenced block is quoted code and
/// holds none, and a line that says `Checked src/a.rs:3` is a sentence, not a finding.
pub fn read(answer: &str) -> Vec<Finding> {
    let lines: Vec<&str> = answer.lines().take(MOST_LINES_READ).collect();
    let mut found: Vec<Finding> = Vec::new();
    let (mut fenced, mut at) = (false, 0usize);
    while at < lines.len() && found.len() < MOST_FINDINGS {
        let raw = lines[at];
        at += 1;
        let marked = raw.trim_start();
        if marked.starts_with("```") || marked.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let Some(head) = read_head(crate::graphemes::head(raw, MOST_LINE_CHARS)) else { continue };
        let mut words = head.words;
        // What is written under it, indented, goes on its words; a line that is a finding itself, a list mark or a blank is not.
        let mut taken = 0;
        while at < lines.len() && taken < MOST_CONTINUATION {
            let next = crate::graphemes::head(lines[at], MOST_LINE_CHARS);
            let plain = next.trim();
            if plain.is_empty() || !next.starts_with(char::is_whitespace) || strip_mark(plain).len() != plain.len() || read_head(next).is_some() {
                break;
            }
            if !words.is_empty() {
                words.push(' ');
            }
            words.push_str(plain);
            at += 1;
            taken += 1;
        }
        let text = tidy(&words);
        if text.is_empty() {
            continue;
        }
        let finding = Finding { path: head.path, line: head.line, text };
        if !found.contains(&finding) {
            found.push(finding);
        }
    }
    found
}

/// The place that a line opens with, and the words after it.
struct Head {
    path: String,
    line: usize,
    words: String,
}

fn read_head(raw: &str) -> Option<Head> {
    let plain = strip_mark(raw.trim());
    let bare = plain.trim_start_matches(['*', '_', '`']);
    // How many marks of emphasis or code opened the place: as many close it, and no more of them are its.
    let opened = plain.len() - bare.len();
    let start = bare.trim_start();
    let end = start.find(|letter: char| letter.is_whitespace() || letter == '`' || letter == '*').unwrap_or(start.len());
    if let Some((path, line)) = place_in(&start[..end]) {
        return Some(Head { path: path.to_string(), line, words: words_after(&start[end..], opened).to_string() });
    }
    spelt_place(start, end, opened)
}

/// What follows a place: the marks that close it (as many as opened it, `**src/a.rs:3**`) and the ones that join it to the words (a colon, a dash, a closing bracket) are not the words. A
/// mark that opens the words is one of them: a sentence may begin with a code span.
fn words_after(after: &str, opened: usize) -> &str {
    let rest = unmarked(after, opened);
    rest.trim_start_matches(|letter: char| letter.is_whitespace() || matches!(letter, ')' | ']' | ':' | '-' | '\u{2013}' | '\u{2014}' | ',' | '.' | ';')).trim()
}

/// `text` without the first `count` marks of emphasis or code that it begins with: the ones that close a place.
fn unmarked(text: &str, count: usize) -> &str {
    let mut rest = text;
    for _ in 0..count {
        match rest.strip_prefix(|letter: char| matches!(letter, '`' | '*' | '_')) {
            Some(more) => rest = more,
            None => break,
        }
    }
    rest
}

/// A finding's words with the marks of its code spans taken out, as they are drawn, and where each span is in them (byte ranges). A mark that has no mate, or a pair with nothing between
/// the two, is letters of the words and stays.
pub fn code_spans(text: &str) -> (String, Vec<std::ops::Range<usize>>) {
    let mut shown = String::with_capacity(text.len());
    let mut spans = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('`') {
        let after = &rest[open + 1..];
        match after.find('`') {
            Some(0) => {
                shown.push_str(&rest[..open + 2]);
                rest = &after[1..];
            }
            Some(close) => {
                shown.push_str(&rest[..open]);
                let from = shown.len();
                shown.push_str(&after[..close]);
                spans.push(from..shown.len());
                rest = &after[close + 1..];
            }
            None => {
                shown.push_str(&rest[..=open]);
                rest = after;
            }
        }
    }
    shown.push_str(rest);
    (shown, spans)
}

/// `path:line` in one word: the path and the line, where what is left of the word after them is only marks of the place (`:5`, `-9`, `]`, `.`).
fn place_in(word: &str) -> Option<(&str, usize)> {
    // `path#L12`, `path#L12-L20`
    if let Some(at) = word.find("#L").filter(|at| *at > 0) {
        let digits = word[at + 2..].bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            let line: usize = word[at + 2..at + 2 + digits].parse().ok()?;
            let path = unwrap_path(&word[..at]);
            return (usable_path(path) && usable_line(line) && tail_is_marks(&word[at + 2 + digits..])).then_some((path, line));
        }
    }
    for (at, _) in word.match_indices(':') {
        let after = &word[at + 1..];
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 || at == 0 {
            continue;
        }
        let Ok(line) = after[..digits].parse::<usize>() else { continue };
        let path = unwrap_path(&word[..at]);
        if usable_path(path) && usable_line(line) && tail_is_marks(&after[digits..]) {
            return Some((path, line));
        }
    }
    None
}

/// `path (line 12)` and `path line 12`: the path is the word that was cut, the line is in the words that follow.
fn spelt_place(start: &str, end: usize, opened: usize) -> Option<Head> {
    let path = unwrap_path(start[..end].trim_end_matches([',', ':']));
    if !usable_path(path) {
        return None;
    }
    let rest = unmarked(&start[end..], opened).trim_start().trim_start_matches(['(', ',']).trim_start();
    let skip = if rest.get(..5).is_some_and(|word| word.eq_ignore_ascii_case("line ")) {
        5
    } else if rest.get(..6).is_some_and(|word| word.eq_ignore_ascii_case("lines ")) {
        6
    } else {
        return None;
    };
    let after = &rest[skip..];
    let digits = after.bytes().take_while(u8::is_ascii_digit).count();
    let line: usize = after[..digits].parse().ok().filter(|line| usable_line(*line))?;
    // A range (`lines 12-20`) stands at its first line.
    let words = after[digits..].trim_start_matches(|letter: char| letter.is_ascii_digit() || letter.is_whitespace() || matches!(letter, '-' | '\u{2013}' | '\u{2014}' | ')' | ':' | '.' | ','));
    Some(Head { path: path.to_string(), line, words: words.to_string() })
}

/// A path as it stands in a word that began with a mark: the quote or the bracket that opens the place is not the path's own, and one that is (`[id]/page.tsx`) is kept.
fn unwrap_path(path: &str) -> &str {
    let mut path = path.trim_start_matches(['"', '\'', '<', '(']);
    if path.starts_with('[') && path.matches('[').count() != path.matches(']').count() {
        path = &path[1..];
    }
    path
}

fn usable_path(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= MOST_PATH_BYTES
        && !path.chars().any(char::is_control)
        && path.chars().any(char::is_alphanumeric)
        && (path.contains(['.', '/', '\\']) || path.chars().next().is_some_and(char::is_uppercase))
}

fn usable_line(line: usize) -> bool {
    (1..=MOST_LINE).contains(&line)
}

/// What may stand between the line number and the words: a column (`:5`, or the `C5` of `#L12C5`), the end of a range, a bracket that closes the place, a mark of the sentence.
fn tail_is_marks(tail: &str) -> bool {
    tail.chars().all(|letter| letter.is_ascii_digit() || matches!(letter, ':' | '-' | ',' | '.' | ';' | ')' | ']' | '"' | '\'' | '>' | '\u{2013}' | '\u{2014}' | '#' | 'L' | 'C'))
}

/// The line without the list mark in front of it: `- `, `* `, `+ `, a bullet, a number with `.` or `)`, a quote's `> `.
fn strip_mark(line: &str) -> &str {
    let line = line.trim_start();
    for mark in ["- ", "* ", "+ ", "\u{2022} ", "\u{25cf} ", "> "] {
        if let Some(rest) = line.strip_prefix(mark) {
            return rest.trim_start();
        }
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    if (1..=3).contains(&digits) && matches!(line.as_bytes().get(digits), Some(b'.' | b')')) && line[digits + 1..].starts_with(' ') {
        return line[digits + 1..].trim_start();
    }
    line
}

/// The words of a finding as they are shown: the spaces of a line's ends and inside it as one, no control letters, no bold marks, and cut at a whole letter within `MOST_TEXT_CHARS`.
fn tidy(words: &str) -> String {
    let clean: String = words.chars().map(|letter| if letter.is_control() || is_bidi_mark(letter) { ' ' } else { letter }).collect();
    let one = clean.replace("**", "").split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > MOST_TEXT_CHARS { format!("{}\u{2026}", crate::graphemes::head(&one, MOST_TEXT_CHARS).trim_end()) } else { one }
}

/// The marks that turn the direction of the text that stands after them: a finding is words of a stranger's, and they are not let into a line of the window.
fn is_bidi_mark(letter: char) -> bool {
    matches!(letter, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// Which file of a review a finding's path names, as the number of its place among `files` (paths from the root of the project, as the review lists them): the path as it stands, with the
/// folder of the project taken off, with a `./`, `a/` or `b/` taken off (the prefixes of a diff), and last by its ending when exactly one file of the review ends so. None where no file,
/// or more than one, is named.
pub fn file_of(files: &[String], path: &str, root: &str) -> Option<usize> {
    let path = slashes(path);
    let mut plain: &str = &path;
    while let Some(rest) = plain.strip_prefix("./") {
        plain = rest;
    }
    let mut tries: Vec<&str> = vec![&*path, plain];
    let root = slashes(root);
    let folder = root.trim_end_matches('/');
    if !folder.is_empty()
        && let Some(rest) = plain.strip_prefix(folder).and_then(|rest| rest.strip_prefix('/'))
    {
        tries.push(rest);
    }
    for prefix in ["a/", "b/"] {
        if let Some(rest) = plain.strip_prefix(prefix) {
            tries.push(rest);
        }
    }
    let files: Vec<std::borrow::Cow<'_, str>> = files.iter().map(|file| slashes(file)).collect();
    for candidate in tries {
        if let Some(at) = files.iter().position(|file| *file == candidate) {
            return Some(at);
        }
    }
    let ending = plain.trim_start_matches('/');
    if ending.is_empty() {
        return None;
    }
    // A file that ends as the path does comes first (`guide/README.md` is `docs/guide/README.md`, not the README of the root); a path with a folder above the project's own
    // (`app/src/lexer.rs` for `src/lexer.rs`) is the second try.
    let tail = format!("/{ending}");
    let ends: Vec<usize> = files.iter().enumerate().filter(|(_, file)| file.ends_with(&tail)).map(|(at, _)| at).collect();
    if !ends.is_empty() {
        return (ends.len() == 1).then(|| ends[0]);
    }
    let above: Vec<usize> = files.iter().enumerate().filter(|(_, file)| ending.strip_suffix(&***file).is_some_and(|rest| rest.ends_with('/'))).map(|(at, _)| at).collect();
    (above.len() == 1).then(|| above[0])
}

/// A path with the slashes that Windows writes made the ones of the other systems; one that has none is not copied.
fn slashes(text: &str) -> std::borrow::Cow<'_, str> {
    if text.contains('\\') { std::borrow::Cow::Owned(text.replace('\\', "/")) } else { std::borrow::Cow::Borrowed(text) }
}

/// Where in a file's change a finding about a line stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    /// On this line of this hunk: the card stands under it.
    On { hunk: usize, line: usize },
    /// At the head of the file: no line of the change is the line it names or is near it (a file that only moved, a line in a stretch that did not change).
    Head,
}

/// The line of `diff` that a finding about `line` of the file stands on: the line that has that number after the change (put in, or the same), else the line that had it before (taken
/// away), else the nearest numbered line within `NEAR` lines, else the head of the file. Of two that are as near the first wins.
pub fn stand_on(diff: &Diff, line: usize) -> Stand {
    let mut taken_away: Option<Stand> = None;
    let mut nearest: Option<(usize, Stand)> = None;
    for (hunk, one) in diff.hunks.iter().enumerate() {
        for (at, row) in one.lines.iter().enumerate() {
            if row.side == Side::Note {
                continue;
            }
            if row.side != Side::Removed && row.new == Some(line) {
                return Stand::On { hunk, line: at };
            }
            if row.side == Side::Removed && row.old == Some(line) && taken_away.is_none() {
                taken_away = Some(Stand::On { hunk, line: at });
            }
            let number = if row.side == Side::Removed { row.old } else { row.new };
            if let Some(number) = number {
                let apart = number.abs_diff(line);
                if apart <= NEAR && nearest.is_none_or(|(best, _)| apart < best) {
                    nearest = Some((apart, Stand::On { hunk, line: at }));
                }
            }
        }
    }
    taken_away.or(nearest.map(|(_, stand)| stand)).unwrap_or(Stand::Head)
}
