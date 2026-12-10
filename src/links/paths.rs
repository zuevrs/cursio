//! A file's path written out in a program's output: `src/main.rs`, `./a/b.rs:12`, `crates/x/lib.rs:7:9`, `/home/me/p/x.py:3` (`build100_g3`, t6).
//! ⌘-click on one opens the file in the viewer beside the panes, at its line, when the file is there. The underline and the click are only for what
//! is there (a path under the pointer while ⌘ is held costs one look at the disk), so a word that looks like a path and is not one is just a word.
//!
//! What this file decides is the text and the disk, and nothing about cells or clicks: where a path begins and ends around one character of a line
//! (`written_around`, bounded to `LONGEST` characters on each side, so a line of a million characters is not scanned) and where it is on this Mac
//! (`resolve`: the pane's folder first, then the project's, and never a path that leaves both). `links::file_at` turns that into the cells of a
//! link and the view does the rest. A path with a space in its name is found only in quotes (`written_in_quotes`): where it ends is not told by the text, and the quotes tell it.

use std::ops::Range;
use std::path::{Component, Path, PathBuf};

/// The most characters of one run that are read as a path, on each side of the one that is asked about. A run that is longer (a minified line, a
/// long word of base64) has no path in it that a person means.
pub const LONGEST: usize = 1024;

/// The most digits of a line or a column. A longer number is part of the name, not a place in the file.
const DIGITS: usize = 7;

/// A path as the program wrote it, the line and the column it named, and the characters of the text that it covers (the `:12:5` too, so that the
/// underline is under all of it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub range: Range<usize>,
    pub path: String,
    pub line: Option<u32>,
    pub column: Option<u32>,
}

/// What a path is written with: letters and digits of any script (a folder may be called anything), the few marks that file names have, and `:` for
/// the line. A space, a quote, a bracket, a comma and an emoji end a path, so `(src/a.js:10:5)` is `src/a.js:10:5` and `a.rs, b.rs` is two; the brackets of a folder's or a
/// file's own name are the one exception (`path_marks`). On Windows the `\` that
/// separates the folders is one of them: `src\main.rs:12:5` is one path, and not the path `main.rs` of the pane's own folder.
fn in_path(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.' | '/' | '+' | '@' | '~' | ':') || (cfg!(windows) && ch == '\\')
}

/// Whether `ch` is a letter of a script that is written with no space between words (Chinese, Japanese, Korean). Its prose runs against a path that stands in it
/// (`请看src/main.rs文件`: the terminal shows an inline code with no backticks), and every one of its letters is a letter of a path to `in_path`, so the run takes the words along.
fn is_unspaced_prose(ch: char) -> bool {
    matches!(ch, '\u{3005}'..='\u{3007}' | '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{2fa1f}')
}

/// Whether each character of `text` is a letter of a path: the ones `in_path` names, and the brackets of a folder or a file that is named with them, as the routes of a web
/// framework are (`app/[id]/page.tsx`, `app/(auth)/login/page.tsx`, `routes/[[...slug]]/+page.svelte`, `app/(.)photo/page.tsx`): a `[` or a `(` right after a `/` (or after another
/// bracket of the same name) that its own mate closes before anything that ends a path. Every other bracket still ends one, so `(src/a.js:10:5)` is `src/a.js:10:5`, `[a.rs]` is `a.rs`,
/// `[a](/docs/b.md)` has the path `/docs/b.md` and `app/[id/page.tsx` has no bracket in it.
fn path_marks(text: &[char]) -> Vec<bool> {
    let separator = |ch: char| ch == '/' || (cfg!(windows) && ch == '\\');
    let mut marks: Vec<bool> = text.iter().map(|ch| in_path(*ch)).collect();
    // The openers that wait for their mate, the last one first.
    let mut open: Vec<usize> = Vec::new();
    for (at, ch) in text.iter().enumerate() {
        match *ch {
            '[' | '(' if at > 0 && (separator(text[at - 1]) || open.last() == Some(&(at - 1))) => open.push(at),
            ']' | ')' => {
                let mate = if *ch == ']' { '[' } else { '(' };
                match open.last() {
                    Some(&from) if text[from] == mate => {
                        open.pop();
                        marks[from] = true;
                        marks[at] = true;
                    }
                    _ => open.clear(),
                }
            }
            _ if !marks[at] => open.clear(),
            _ => {}
        }
    }
    marks
}

/// The path that is written around the character `at` of a line of text, if one is: the run of path characters that holds it, without the full
/// stop or the colon that ends a sentence, split into the path and the `:line` and `:line:column` after it. Nothing when the character is not on a
/// run that looks like a path, or the run is longer than `LONGEST` on either side.
pub fn written_around(text: &[char], at: usize) -> Option<Written> {
    around(text, at, false)
}

/// `written_around` for a path that the words of a language written with no spaces stand against (`请看src/main.rs文件`, `ソースsrc/main.rs`): the same run, with the letters of such a script
/// taken off both ends of it. A caller asks it AFTER `written_around` and only for what the disk does not have, for a folder that is itself named in such a script (`项目/src/main.rs`) is the
/// first one's and is not cut; it is the same as `written_around` where the run has none at its ends, and nothing where the character asked about is itself one of the words.
pub fn written_around_without_prose(text: &[char], at: usize) -> Option<Written> {
    around(text, at, true)
}

fn around(text: &[char], at: usize, without_prose: bool) -> Option<Written> {
    // Only what can be on the run is read: `LONGEST` characters each way, and the one that stops it.
    let from = at.saturating_sub(LONGEST + 1);
    let marks = path_marks(&text[from.min(text.len())..text.len().min(at + LONGEST + 2)]);
    run_around(text, at, |place| place.checked_sub(from).and_then(|inside| marks.get(inside)).copied().unwrap_or(false), without_prose)
}

/// `written_around` for the characters that `is_path` says are the path's, as `path_marks` found them in the line; `without_prose` takes the letters of `is_unspaced_prose` off both ends of the run.
fn run_around(text: &[char], at: usize, is_path: impl Fn(usize) -> bool, without_prose: bool) -> Option<Written> {
    if at >= text.len() || !is_path(at) {
        return None;
    }
    let mut start = at;
    while start > 0 && is_path(start - 1) {
        start -= 1;
        if at - start > LONGEST {
            return None;
        }
    }
    let mut end = at + 1;
    while end < text.len() && is_path(end) {
        end += 1;
        if end - at > LONGEST {
            return None;
        }
    }
    if without_prose {
        while start < end && is_unspaced_prose(text[start]) {
            start += 1;
        }
        while end > start && is_unspaced_prose(text[end - 1]) {
            end -= 1;
        }
    }
    // What ends a sentence is not part of the path, and a colon that begins the run (`::name`) is not either.
    while end > start && matches!(text[end - 1], '.' | ':') {
        end -= 1;
    }
    while start < end && text[start] == ':' {
        start += 1;
    }
    end -= ruby_in(&text[start..end]);
    if !(start..end).contains(&at) {
        return None;
    }
    let token: String = text[start..end].iter().collect();
    let (path, line, column) = split_place(&token);
    if !looks_like_a_path(path, line.is_some()) {
        return None;
    }
    // A program that words the place after its path (`, line 12`) is read when the path has no `:line` of its own, and only for a name that is a path by itself: the words
    // after `main` in `the main line 3` are no place in a file.
    let (line, column) = match line {
        Some(_) => (line, column),
        None if looks_like_a_path(path, false) => worded_place(&text[end..]).map_or((None, None), |(line, column)| (Some(line), column)),
        None => (None, None),
    };
    Some(Written { range: start..end, path: path.to_string(), line, column })
}

/// The quotes that a path with spaces in it may stand in.
const QUOTES: [char; 3] = ['"', '\'', '`'];

/// The path that stands in quotes round the character `at`, spaces and all (b2463): the text between the nearest quotes of one kind on each side of it, split into the path and the `:line:column`
/// in it as `written_around` does. A quote tells where a path with a space in its name begins and ends, which the text alone does not, so what is between the quotes is the path and the
/// quotes are not (the underline leaves them out). The left quote has to be one that opens (not right after a letter or a digit: the apostrophe of `don't` is no quote) and the right one a
/// quote that closes (not right before one), the words between them have to have a space in them (without one `written_around` has the path already, a quote ending a path there) and
/// none at either end (a run that has is the words between two quoted things), and they have to look like a path (`looks_like_a_path`). Where quotes stand in quotes the nearest pair is the
/// path. Nothing where there is no such pair, or a quote is further than `LONGEST` letters off.
pub fn written_in_quotes(text: &[char], at: usize) -> Option<Written> {
    if at >= text.len() {
        return None;
    }
    let before = &text[at.saturating_sub(LONGEST)..at];
    let after = &text[at + 1..text.len().min(at + 1 + LONGEST)];
    QUOTES
        .into_iter()
        .filter_map(|quote| {
            let left = at - before.iter().rev().position(|ch| *ch == quote)? - 1;
            let right = at + 1 + after.iter().position(|ch| *ch == quote)?;
            let opens = left == 0 || !text[left - 1].is_alphanumeric();
            let closes = right + 1 == text.len() || !text[right + 1].is_alphanumeric();
            if !opens || !closes {
                return None;
            }
            written_between(text, left + 1..right)
        })
        .min_by_key(|written| written.range.len())
}

/// Every path that a line of text writes, in the order it stands: each run of path characters that looks like a path (`written_around`) and each pair of quotes that holds one with
/// spaces in it (`written_in_quotes`), each once. It is what a whole screen is asked for at once (Quick Look of the links on the screen), where `written_around` is asked about the
/// one cell under the pointer. A run longer than `LONGEST` has no path, as there.
pub fn all_written(text: &[char]) -> Vec<Written> {
    let mut found: Vec<Written> = Vec::new();
    let marks = path_marks(text);
    let is_path = |place: usize| marks.get(place).copied().unwrap_or(false);
    let mut at = 0;
    while at < text.len() {
        if is_path(at) {
            let start = at;
            while at < text.len() && is_path(at) {
                at += 1;
            }
            // A colon that begins the run (`::name`) is not the path's, and `written_around` asks for a character that is.
            if let Some(first) = (start..at).find(|&place| text[place] != ':')
                && let Some(written) = run_around(text, first, is_path, false)
            {
                found.push(written);
            }
            // And the same run with the words of a language written with no spaces taken off its ends (`written_around_without_prose`): a caller asks the disk about the first one, and
            // about this only when that one is not a file there (`taken` in `links::screen`), so a folder named in such a script is not cut.
            if let Some(first) = (start..at).find(|&place| text[place] != ':' && !is_unspaced_prose(text[place]))
                && let Some(written) = run_around(text, first, is_path, true)
                && found.last() != Some(&written)
            {
                found.push(written);
            }
        } else {
            if QUOTES.contains(&text[at])
                && let Some(written) = written_in_quotes(text, at + 1)
            {
                found.push(written);
            }
            at += 1;
        }
    }
    found.sort_by_key(|written| written.range.start);
    found.dedup_by(|later, earlier| later.range == earlier.range);
    found
}

/// The path that is all of `run`, which stands between two quotes: it has a space in it, none at either end, and it looks like a path.
fn written_between(text: &[char], run: Range<usize>) -> Option<Written> {
    let words = &text[run.clone()];
    let space = |ch: &char| ch.is_whitespace();
    if !words.iter().any(space) || words.first().is_some_and(space) || words.last().is_some_and(space) {
        return None;
    }
    let token: String = words.iter().collect();
    let (path, line, column) = split_place(&token);
    looks_like_a_path(path, line.is_some()).then(|| Written { range: run, path: path.to_string(), line, column })
}

/// How many characters at the end of a run are the `:in` that Ruby writes after the line of a place (`a.rb:12:in 'run'`, `from /app/a.rb:12:in `each'`): 3 when the run ends in `:in` right after
/// a colon and a number of one to `DIGITS` digits, else 0. The `:in` is the next word and no part of the path (the quote and the name that follow it are past the run).
fn ruby_in(run: &[char]) -> usize {
    let [rest @ .., ':', 'i', 'n'] = run else { return 0 };
    let digits = rest.iter().rev().take_while(|ch| ch.is_ascii_digit()).count();
    if (1..=DIGITS).contains(&digits) && rest.len() > digits && rest[rest.len() - digits - 1] == ':' { 3 } else { 0 }
}

/// `path:line:column`, `path:line` or only the path. A number of more than `DIGITS` digits is a part of the name.
fn split_place(token: &str) -> (&str, Option<u32>, Option<u32>) {
    let number = |part: &str| -> Option<u32> {
        if part.is_empty() || part.len() > DIGITS || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        part.parse().ok()
    };
    if let Some((rest, last)) = token.rsplit_once(':')
        && let Some(last) = number(last)
    {
        if let Some((path, middle)) = rest.rsplit_once(':')
            && let Some(line) = number(middle)
        {
            return (path, Some(line), Some(last));
        }
        return (rest, Some(last), None);
    }
    (token, None, None)
}

/// The place that the text right after a path gives where it is worded and not written as `:line`: `File "p.py", line 12, in <module>` (Python, OCaml), `./x.sh: line 5: ...` (bash),
/// `in /p.php on line 7` (PHP), `at p.pl line 9.` (Perl), `Build file 'b.gradle' line: 12` (Gradle), `src/app.ts(12,5): error` (TypeScript, C#) and `Foo.java:[12,5] error` (Maven). `rest`
/// is what follows the path; the words are read only where they stand straight after it (a closing quote, a comma or a colon and spaces first), never further along the line.
/// The line, and the column where one is written.
fn worded_place(rest: &[char]) -> Option<(u32, Option<u32>)> {
    // The number that begins at `from`, and where it ends: of one to `DIGITS` digits, and not the front of a word.
    let number = |from: usize| -> Option<(u32, usize)> {
        let digits = rest.get(from..)?.iter().take_while(|ch| ch.is_ascii_digit()).count();
        let end = from + digits;
        if digits == 0 || digits > DIGITS || rest.get(end).is_some_and(|ch| ch.is_alphanumeric()) {
            return None;
        }
        Some((rest[from..end].iter().collect::<String>().parse::<u32>().ok()?, end))
    };
    // `(12,5)` and `(12)` straight after the path, and `:[12,5]` as Maven writes it.
    let bracket = match rest {
        ['(', ..] => Some((1, ')')),
        [':', '[', ..] => Some((2, ']')),
        _ => None,
    };
    if let Some((from, close)) = bracket {
        let (line, mut at) = number(from)?;
        let mut column = None;
        if rest.get(at) == Some(&',') {
            let (value, next) = number(at + 1)?;
            column = Some(value);
            at = next;
        }
        return (rest.get(at) == Some(&close)).then_some((line, column));
    }
    // The word `word` at `at`, and the place after the spaces that follow it (and a colon, for `line:`).
    let after = |at: usize, word: &str, colon: bool| -> Option<usize> {
        let end = at + word.len();
        if !rest.get(at..end)?.iter().zip(word.chars()).all(|(ch, want)| ch.eq_ignore_ascii_case(&want)) {
            return None;
        }
        let next = if colon && rest.get(end) == Some(&':') { end + 1 } else { end };
        let spaces = rest.get(next..)?.iter().take_while(|ch| **ch == ' ').count();
        (spaces > 0).then_some(next + spaces)
    };
    let spaces = |from: usize| from + rest.get(from..).map_or(0, |tail| tail.iter().take_while(|ch| **ch == ' ').count());
    let mut at = 0;
    if rest.first().is_some_and(|ch| QUOTES.contains(ch)) {
        at += 1;
    }
    if matches!(rest.get(at), Some(',' | ':')) {
        at += 1;
    }
    at = spaces(at);
    if let Some(next) = after(at, "on", false) {
        at = next;
    }
    number(after(at, "line", true)?).map(|(line, _)| (line, None))
}

/// What follows the drive of a Windows path (`C:` with a separator after it), or all of it where it has none: the colon of a drive is no colon of a line.
fn after_the_drive(path: &str) -> &str {
    match path.as_bytes() {
        [drive, b':', b'/' | b'\\', ..] if cfg!(windows) && drive.is_ascii_alphabetic() => &path[2..],
        _ => path,
    }
}

/// Whether the words can be a file's path at all, which is what makes the disk worth asking: no colon in the path itself (what is after one is a line, and
/// `https://`, `mailto:` and `std::vec` are not files; on Windows the colon after a drive's letter is the drive's), not only dots and slashes, not a folder written with its
/// slash at the end; a `/` in it (a `\` on Windows), or an extension, or a line after it and a name that begins with a letter (`Makefile:12`).
fn looks_like_a_path(path: &str, with_line: bool) -> bool {
    let separator = |ch: char| ch == '/' || (cfg!(windows) && ch == '\\');
    if path.is_empty() || after_the_drive(path).contains(':') || path.chars().all(|ch| matches!(ch, '.' | '~') || separator(ch)) {
        return false;
    }
    let name = crate::os_paths::last_part(path);
    if name.is_empty() {
        return false;
    }
    let extension = name.trim_start_matches('.').contains('.') || (name.starts_with('.') && name.chars().count() > 1);
    path.contains(separator) || extension || (with_line && name.starts_with(|ch: char| ch.is_alphabetic() || ch == '_'))
}

/// The path with its `.` taken out and its `..` taken in, by its words alone, with nothing asked of the disk.
fn normal(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Where a written path is on this Mac, as a FILE that is there, or none. A relative path is looked for in the pane's folder first (where the program
/// that wrote it was run) and then in the project's; an absolute one is itself. What goes out of both (a `..` that climbs out of them, an absolute path
/// elsewhere, a link that leads out) is not found: what a program prints does not pick a file of the person's that is not in the project. A `~` is not
/// opened out to the home folder, so `~/notes.md` is a name in the folder like any other.
pub fn resolve(written: &str, folder: Option<&Path>, project: Option<&Path>) -> Option<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    for root in [folder, project].into_iter().flatten() {
        let root = normal(root);
        if root.is_absolute() && !roots.contains(&root) {
            roots.push(root);
        }
    }
    if roots.is_empty() || written.is_empty() || written.contains('\0') {
        return None;
    }
    let asked = Path::new(written);
    let candidates: Vec<PathBuf> = if asked.is_absolute() { vec![normal(asked)] } else { roots.iter().map(|root| normal(&root.join(asked))).collect() };
    // In a folder by the words of the place (`os_fs::is_within`): on Windows a letter of either case, a `/` and a `\` are the same place, so a pane that is in `c:\users\me\app` has the
    // file that a program wrote as `C:\Users\Me\App\a.rs`.
    let found = candidates.into_iter().filter(|candidate| roots.iter().any(|root| crate::os_fs::is_within(candidate, root))).find(|candidate| candidate.is_file())?;
    // By its words the file is in the project; a link in it may lead out, and the real place is looked at once: spelled differently (`/tmp` for
    // `/private/tmp`) it is still in, led out it is not.
    let real = crate::os_fs::canonical(&found).ok()?;
    roots.iter().any(|root| crate::os_fs::canonical(root).is_ok_and(|real_root| crate::os_fs::is_within(&real, &real_root))).then_some(found)
}

/// The root of the project that a folder is in, by the nearest `.git` above it (a folder, or the file that a worktree has), looking at no more than
/// `LEVELS` folders. None for a folder that is in no repository, and the pane's own folder is then the only place a relative path is looked for in.
pub fn project_of(folder: &Path) -> Option<PathBuf> {
    const LEVELS: usize = 64;
    folder.ancestors().take(LEVELS).find(|dir| dir.join(".git").exists()).map(Path::to_path_buf)
}

/// Whether what runs in the pane is a way to another computer: the paths its screen shows are that computer's, and a file of the same name here
/// is not the one they mean.
pub fn is_a_way_to_another_computer(program: &str) -> bool {
    let name = crate::os_paths::last_part(program);
    matches!(name, "ssh" | "mosh" | "mosh-client" | "et" | "telnet" | "rlogin" | "sshpass" | "autossh")
}
