//! `.worktreeinclude`: a file of the project that says which of the files git does not have a new task takes with it. It is
//! written as a `.gitignore` is (`.env*`, `.claude/settings.local.json`, `certs/`, `*.pem`, and a `!` to leave one out again),
//! and it adds to what a task takes by itself (`.env` and the like) and to what `.cursio/worktree.toml` lists. A file that git
//! has is never taken, since the task has it already. A file is copied, by Copy-on-Write where the volume has it; a folder is
//! cloned whole by Copy-on-Write, as the caches are, and is left alone where that cannot be done.
//!
//! What a pattern is looked for among is what git says it does not have (`git ls-files --others`), in which a folder with nothing
//! of git's in it is one entry, so that a `node_modules` is never walked. A pattern with no slash names what it names wherever git
//! lists it; what is inside such a folder is taken by naming the folder (`certs/`) or the files by their path (`certs/*.pem`: the
//! folder is then looked into, for as many entries as a bound allows).
//!
//! The file is the repository's, which may be somebody else's: what it can name is only what is inside the project (the names come
//! from git's list and from the folders there, never from the file), it is read as a plain file of a bounded size, and how much it
//! takes is bounded.

use std::collections::VecDeque;
use std::fs;
use std::io::Read;
use std::path::Path;

/// The file in the project that names what a task takes with it.
pub(super) const FILE: &str = ".worktreeinclude";
/// The most of the file that is read: a list of patterns is short.
const MOST_READ: u64 = 64 * 1024;
/// The most patterns that are kept and the longest one: more of either is left out, and said.
const MOST_RULES: usize = 128;
const MOST_PATTERN: usize = 512;
/// The most files and the most folders that the file takes: the first that it names, and the rest are said to be left.
const MOST_FILES: usize = 128;
const MOST_FOLDERS: usize = 16;
/// The most of what git lists that is looked at, and the most entries of folders that are looked into for the names of files.
const MOST_ENTRIES: usize = 10_000;
const MOST_LOOKED: usize = 4_000;

/// What the file takes, found among what git does not have.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Included {
    /// The files, by their paths from the project.
    pub files: Vec<String>,
    /// The folders, by their paths from the project, with no slash at the end.
    pub folders: Vec<String>,
    /// What is wrong with the file or with what it says, in words.
    pub trouble: Option<String>,
}

/// What `.worktreeinclude` in `top` takes: nothing when the project has no such file, and, when it cannot be used, what is wrong.
/// Git is asked only when the file names something.
pub(super) fn find(top: &Path) -> Included {
    let text = match read(top) {
        Ok(Some(text)) => text,
        Ok(None) => return Included::default(),
        Err(trouble) => return Included { trouble: Some(trouble), ..Included::default() },
    };
    let (rules, left_out) = parse(&text);
    let mut notes: Vec<String> = Vec::new();
    if left_out > 0 {
        notes.push(tr_f!("{FILE} has more than {most} patterns: the rest are not used", FILE = FILE, most = MOST_RULES));
    }
    let mut found = Included::default();
    if rules.iter().any(|rule| !rule.leaves_out) {
        match untracked(top) {
            Ok((listing, cut)) => {
                if cut {
                    notes.push(tr_f!("git lists more than {most} files that are not its own: {FILE} looked at the first", FILE = FILE, most = MOST_ENTRIES));
                }
                found = select(&rules, listing, |folder| inside(top, folder));
                notes.extend(found.trouble.take());
            }
            Err(why) => notes.push(tr_f!("{FILE} is not used: {why}", FILE = FILE, why = why)),
        }
    }
    found.trouble = (!notes.is_empty()).then(|| notes.join("; "));
    found
}

/// The file's words: `None` where the project has none, and why it cannot be used where it is not a plain file of a size that a
/// list of patterns has.
fn read(top: &Path) -> Result<Option<String>, String> {
    let path = top.join(FILE);
    let meta = match fs::symlink_metadata(&path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(tr_f!("{FILE} cannot be read: {words}", FILE = FILE, words = crate::io_words::why(&error))),
    };
    // A link, a folder or a pipe is not opened: a pipe would be waited for for ever, and a link may lead out of the project.
    if !meta.is_file() {
        return Err(tr_f!("{FILE} is not a plain file", FILE = FILE));
    }
    if meta.len() > MOST_READ {
        return Err(tr_f!("{FILE} is too big to be a list of patterns", FILE = FILE));
    }
    let mut text = String::new();
    fs::File::open(&path)
        .and_then(|file| file.take(MOST_READ).read_to_string(&mut text))
        .map_err(|error| tr_f!("{FILE} cannot be read: {words}", FILE = FILE, words = crate::io_words::why(&error)))?;
    Ok(Some(text))
}

// ---- the patterns ------------------------------------------------------------------------------------------------------

/// A letter of a name in a pattern, as it is matched.
#[derive(Debug, PartialEq, Eq)]
enum Tok {
    /// A letter that is itself (a backslash makes a `*`, a `?` or a `[` one).
    Lit(char),
    /// `?`: one letter, any.
    One,
    /// `*`: any letters, none too.
    Run,
    /// `[a-z]`, or `[!a-z]` for the letters that are not in it.
    Set { negate: bool, ranges: Vec<(char, char)> },
}

/// What a pattern says between two of its slashes.
#[derive(Debug, PartialEq, Eq)]
enum Piece {
    /// `**` on its own: any number of folders, none too.
    Any,
    /// A name, with `*`, `?` and `[a-z]` in it.
    Name(Vec<Tok>),
}

/// One line of the file, read.
#[derive(Debug, PartialEq, Eq)]
struct Rule {
    parts: Vec<Piece>,
    /// It begins at the top of the project (it has a slash that is not its last, or a `**`); one that has none names what it names
    /// wherever that stands.
    anchored: bool,
    /// It ended in a slash: it names folders only.
    folders_only: bool,
    /// It began with a `!`: it leaves out what an earlier rule took.
    leaves_out: bool,
}

impl Rule {
    /// Whether the rule names this path of the project (its names from the top) when it is a folder or when it is not.
    fn names(&self, path: &[&str], folder: bool) -> bool {
        if self.folders_only && !folder {
            return false;
        }
        if self.anchored {
            return fits_with(&self.parts, path, |piece| matches!(piece, Piece::Any), |piece, name| {
                matches!(piece, Piece::Name(toks) if fits(toks, name))
            });
        }
        let [Piece::Name(toks)] = self.parts.as_slice() else { return false };
        path.last().is_some_and(|name| fits(toks, name))
    }

    /// Whether the rule may name something inside this folder: what it says for the first names of the path fits the folder's, and
    /// then it says more, or leaves it to a `**`. Only a rule that begins at the top can: one by name is not looked for in a
    /// folder that git lists whole.
    fn may_name_inside(&self, folder: &[&str]) -> bool {
        if self.leaves_out || !self.anchored {
            return false;
        }
        for (at, piece) in self.parts.iter().enumerate() {
            match (piece, folder.get(at)) {
                (Piece::Any, _) | (Piece::Name(_), None) => return true,
                (Piece::Name(toks), Some(name)) if !fits(toks, name) => return false,
                (Piece::Name(_), Some(_)) => {}
            }
        }
        false
    }
}

/// The rules of the file, and how many were left out for being more than are kept. A line that is blank or a comment, that is too
/// long, or that no name can follow is no rule.
fn parse(text: &str) -> (Vec<Rule>, usize) {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let (mut rules, mut left_out) = (Vec::new(), 0);
    for line in text.lines() {
        let Some(rule) = rule_of(line) else { continue };
        if rules.len() == MOST_RULES {
            left_out += 1;
        } else {
            rules.push(rule);
        }
    }
    (rules, left_out)
}

/// A line without its trailing spaces, which do not count unless a backslash quotes the first of them. This is git's own reading (`trim_trailing_spaces`): a backslash quotes the
/// letter after it, so a pair of them is one backslash and the space after the pair is trailing, and a third quotes the space (b3063: the count of three was read as two).
fn trimmed(line: &str) -> &str {
    let bytes = line.as_bytes();
    let (mut at, mut last_space) = (0, None);
    while at < bytes.len() {
        match bytes[at] {
            b' ' => {
                last_space.get_or_insert(at);
            }
            b'\\' => {
                at += 1;
                // A backslash that ends the line quotes nothing, and the spaces before it are not trailing.
                if at >= bytes.len() {
                    return line;
                }
                last_space = None;
            }
            _ => last_space = None,
        }
        at += 1;
    }
    &line[..last_space.unwrap_or(line.len())]
}

fn rule_of(line: &str) -> Option<Rule> {
    let line = trimmed(line);
    if line.is_empty() || line.starts_with('#') || line.len() > MOST_PATTERN || line.contains('\0') {
        return None;
    }
    let (leaves_out, line) = line.strip_prefix('!').map_or((false, line), |rest| (true, rest));
    let (folders_only, line) = line.strip_suffix('/').map_or((false, line), |rest| (true, rest));
    let (rooted, line) = line.strip_prefix('/').map_or((false, line), |rest| (true, rest));
    let mut parts: Vec<Piece> = Vec::new();
    for piece in line.split('/') {
        // The empty name between two slashes is no name of a path, and git matches nothing for such a line (`foo//bar` is no `foo/bar`): it is no rule (b3063).
        if piece.is_empty() {
            return None;
        }
        if piece != "**" {
            parts.push(Piece::Name(tokens(piece)));
        } else if !matches!(parts.last(), Some(Piece::Any)) {
            parts.push(Piece::Any);
        }
    }
    if parts.is_empty() {
        return None;
    }
    let anchored = rooted || parts.len() > 1 || matches!(parts.first(), Some(Piece::Any));
    // `abc/**` names what is inside `abc`, and not `abc`: it is `abc/**/*`.
    if matches!(parts.last(), Some(Piece::Any)) {
        parts.push(Piece::Name(vec![Tok::Run]));
    }
    Some(Rule { parts, anchored, folders_only, leaves_out })
}

/// The letters of a name in a pattern.
fn tokens(name: &str) -> Vec<Tok> {
    let letters: Vec<char> = name.chars().collect();
    let mut toks = Vec::new();
    let mut at = 0;
    while at < letters.len() {
        match letters[at] {
            '*' => {
                // Two stars in a name are one.
                if toks.last() != Some(&Tok::Run) {
                    toks.push(Tok::Run);
                }
                at += 1;
            }
            '?' => {
                toks.push(Tok::One);
                at += 1;
            }
            '\\' => match letters.get(at + 1) {
                Some(next) => {
                    toks.push(Tok::Lit(*next));
                    at += 2;
                }
                None => {
                    toks.push(Tok::Lit('\\'));
                    at += 1;
                }
            },
            '[' => match set_at(&letters, at) {
                Some((set, end)) => {
                    toks.push(set);
                    at = end;
                }
                // A bracket that is never closed is a letter.
                None => {
                    toks.push(Tok::Lit('['));
                    at += 1;
                }
            },
            letter => {
                toks.push(Tok::Lit(letter));
                at += 1;
            }
        }
    }
    toks
}

/// The set that begins with the `[` at `start`, and where it ends; none when it is not closed.
fn set_at(letters: &[char], start: usize) -> Option<(Tok, usize)> {
    let mut at = start + 1;
    let negate = matches!(letters.get(at), Some('!' | '^'));
    if negate {
        at += 1;
    }
    let (mut ranges, mut first) = (Vec::new(), true);
    loop {
        let letter = *letters.get(at)?;
        // A `]` that comes first is a member, and not the end.
        if letter == ']' && !first {
            return Some((Tok::Set { negate, ranges }, at + 1));
        }
        first = false;
        let low = if letter == '\\' {
            at += 1;
            *letters.get(at)?
        } else {
            letter
        };
        at += 1;
        if letters.get(at) == Some(&'-') && letters.get(at + 1).is_some_and(|next| *next != ']') {
            let high = if letters[at + 1] == '\\' { *letters.get(at + 2)? } else { letters[at + 1] };
            at += if letters[at + 1] == '\\' { 3 } else { 2 };
            ranges.push((low, high));
        } else {
            ranges.push((low, low));
        }
    }
}

/// Whether a name is matched without regard to the case of its letters, as git does where `core.ignorecase` is set: Windows sets it in every repository it makes (a Unix does not), and
/// git then names `.env` by `.ENV` and a folder `certs` by `CERTS/` (b3063). Only the letters of ASCII are folded, as git folds them.
const FOLDS_CASE: bool = cfg!(windows);

fn fits_one(tok: &Tok, letter: &char) -> bool {
    match tok {
        Tok::Lit(own) => own == letter || (FOLDS_CASE && own.eq_ignore_ascii_case(letter)),
        Tok::One => true,
        Tok::Set { negate, ranges } => {
            // As git reads a set with the case folded: the letter is made lower; a member that is one letter is compared as it was written (`[A]` names no letter, and `[!A]` any), and a
            // range is looked at with the letter as it is and as its capital.
            let (letter, capital) = if FOLDS_CASE { (letter.to_ascii_lowercase(), letter.to_ascii_uppercase()) } else { (*letter, *letter) };
            let held = |(low, high): &(char, char)| {
                if FOLDS_CASE && low == high {
                    *low == letter
                } else {
                    (*low..=*high).contains(&letter) || (FOLDS_CASE && letter.is_ascii_lowercase() && (*low..=*high).contains(&capital))
                }
            };
            ranges.iter().any(held) != *negate
        }
        Tok::Run => false,
    }
}

/// Whether a name fits the letters of a pattern.
fn fits(toks: &[Tok], name: &str) -> bool {
    let letters: Vec<char> = name.chars().collect();
    fits_with(toks, &letters, |tok| matches!(tok, Tok::Run), fits_one)
}

/// Whether `text` fits `pattern`, where some of the pattern's elements are stars that fit any run of the text (none too) and the
/// others fit one element each. The text is gone through once, and what is gone back to is the last star.
fn fits_with<P, T>(pattern: &[P], text: &[T], star: impl Fn(&P) -> bool, one: impl Fn(&P, &T) -> bool) -> bool {
    let (mut p, mut t) = (0, 0);
    let mut back: Option<(usize, usize)> = None;
    while t < text.len() {
        if pattern.get(p).is_some_and(&star) {
            back = Some((p + 1, t));
            p += 1;
        } else if pattern.get(p).is_some_and(|piece| one(piece, &text[t])) {
            p += 1;
            t += 1;
        } else if let Some((after, from)) = back {
            back = Some((after, from + 1));
            (p, t) = (after, from + 1);
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(&star)
}

/// What the last rule that names a path says of it: that it is taken, and not when that rule leaves it out or none names it.
fn verdict(rules: &[Rule], path: &[&str], folder: bool) -> bool {
    rules.iter().rev().find(|rule| rule.names(path, folder)).is_some_and(|rule| !rule.leaves_out)
}

/// Whether the rules take a path (its names from the top). What is in a folder that is taken is taken with it: as in a
/// `.gitignore`, a file cannot be left out of a folder that is named.
fn taken(rules: &[Rule], path: &[&str], folder: bool) -> bool {
    (1..path.len()).any(|end| verdict(rules, &path[..end], true)) || verdict(rules, path, folder)
}

// ---- what is there -----------------------------------------------------------------------------------------------------

/// What `git ls-files -z` said, as names: a list that was cut off ends in the middle of a name, which is left out; a list of more
/// than `most` names is cut there, and it is said so.
fn listing_of(out: &str, most: usize) -> (Vec<String>, bool) {
    let mut names: Vec<&str> = out.split('\0').collect();
    // What follows the last NUL: nothing, when the list is whole.
    names.pop();
    names.retain(|name| !name.is_empty());
    let cut = names.len() > most;
    (names.into_iter().take(most).map(str::to_string).collect(), cut)
}

/// What git does not have of the project, by path: the files that are not in it, and the folders that have nothing of git's in
/// them, each with a slash at its end; whether the list was cut.
fn untracked(top: &Path) -> Result<(Vec<String>, bool), String> {
    let said = super::run(top, &["ls-files", "-z", "--others", "--directory", "--no-empty-directory"], super::GIT_QUICK)?;
    if !said.ok {
        return Err(said.complaint());
    }
    Ok(listing_of(&said.out, MOST_ENTRIES))
}

/// The entries of a folder of the project, by name, a folder with a slash at its end, in order. A folder that is another
/// repository (it has a `.git` of its own) or cannot be read has none: it is not the project's to look through. A link is no folder. A name that is not text is left out, for what a
/// lossy reading makes of it is no name of any file, and two such names would be one; at most `MOST_LOOKED` entries and one more are read, which is how `select` knows that a folder holds more.
fn inside(top: &Path, folder: &str) -> Vec<String> {
    let Ok(read) = fs::read_dir(top.join(folder)) else { return Vec::new() };
    let mut names = Vec::new();
    for entry in read.flatten().take(MOST_LOOKED + 1) {
        let Ok(name) = entry.file_name().into_string() else { continue };
        if name == ".git" {
            return Vec::new();
        }
        let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        names.push(if is_folder { format!("{name}/") } else { name });
    }
    names.sort();
    names
}

/// A path of the listing that is inside the project and nothing else.
fn is_inside(path: &str) -> bool {
    path.split('/').all(|name| !matches!(name, "" | "." | ".." | ".git"))
}

/// What the rules take of a listing of what git does not have: the files and the folders that are named, and nothing of what git has.
/// A folder that is not named is looked into (`inside` says what is in it) only where a rule names a path that may be in it, and only
/// for as many entries as are allowed.
fn select(rules: &[Rule], listing: Vec<String>, mut inside: impl FnMut(&str) -> Vec<String>) -> Included {
    let mut found = Included::default();
    let (mut queue, mut looked) = (VecDeque::from(listing), 0usize);
    let (mut files_over, mut folders_over, mut looked_over) = (false, false, false);
    while let Some(entry) = queue.pop_front() {
        let (path, folder) = match entry.strip_suffix('/') {
            Some(path) => (path, true),
            None => (entry.as_str(), false),
        };
        if !is_inside(path) {
            continue;
        }
        let names: Vec<&str> = path.split('/').collect();
        if taken(rules, &names, folder) {
            let (list, most, over) = if folder {
                (&mut found.folders, MOST_FOLDERS, &mut folders_over)
            } else {
                (&mut found.files, MOST_FILES, &mut files_over)
            };
            if list.len() < most {
                list.push(path.to_string());
            } else {
                *over = true;
            }
        } else if folder && rules.iter().any(|rule| rule.may_name_inside(&names)) {
            if looked >= MOST_LOOKED {
                looked_over = true;
                continue;
            }
            let mut below = inside(path);
            // A folder that holds more than is looked at is looked through for as many as that, and the file says so.
            if below.len() > MOST_LOOKED {
                below.truncate(MOST_LOOKED);
                looked_over = true;
            }
            // An empty folder is looked into too, and counts: it is a read of the disk.
            looked += below.len().max(1);
            queue.extend(below.into_iter().map(|name| format!("{path}/{name}")));
        }
    }
    let mut notes: Vec<String> = Vec::new();
    if files_over {
        notes.push(tr_f!("{FILE} names more than {most} files: the first are taken", FILE = FILE, most = MOST_FILES));
    }
    if folders_over {
        notes.push(tr_f!("{FILE} names more than {most} folders: the first are taken", FILE = FILE, most = MOST_FOLDERS));
    }
    if looked_over {
        notes.push(tr_f!("{FILE} names files in folders that hold too many entries to be looked through: name the folder", FILE = FILE));
    }
    found.trouble = (!notes.is_empty()).then(|| notes.join("; "));
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;

    /// Whether the rules that these lines say take a path.
    fn takes(lines: &str, path: &str, folder: bool) -> bool {
        let names: Vec<&str> = path.split('/').collect();
        taken(&parse(lines).0, &names, folder)
    }

    /// A folder of its own for a test, empty.
    #[cfg(unix)]
    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-include-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_line_is_a_pattern_unless_it_is_blank_or_a_comment_or_cannot_be_one() {
        assert!(parse("").0.is_empty());
        assert!(parse("\n   \n# a comment\n").0.is_empty());
        assert!(parse("/\n//\n!\n!/\n").0.is_empty(), "no name can follow");
        assert!(parse(&"a".repeat(MOST_PATTERN + 1)).0.is_empty(), "a line of a book is no pattern");
        assert!(parse("a\0b").0.is_empty());
        // A backslash makes a hash and a bang part of the name.
        assert!(takes("\\#hash", "#hash", false));
        assert!(takes("\\!bang", "!bang", false));
        // A line ends as a line does, on any system, and a mark at the start of the file is not a letter of the first.
        assert!(takes("a\r\nb\r\n", "b", false));
        assert!(takes("\u{feff}.env*\n", ".env", false));
        // Trailing spaces are not part of a name, unless a backslash quotes the last.
        assert!(takes("name   \n", "name", false));
        assert!(takes("name\\ \n", "name ", false));
        assert!(!takes("name\\ \n", "name", false));
        // More lines than are kept: the rest are counted.
        let (rules, left_out) = parse(&"x\n".repeat(MOST_RULES + 3));
        assert_eq!((rules.len(), left_out), (MOST_RULES, 3));
    }

    #[test]
    fn a_name_fits_a_pattern_as_in_a_gitignore() {
        let fits_all = |pattern: &str, name: &str| {
            let rule = rule_of(pattern).unwrap();
            let [Piece::Name(toks)] = rule.parts.as_slice() else { panic!("{pattern}: one name") };
            fits(toks, name)
        };
        for (pattern, name) in [
            (".env*", ".env"),
            (".env*", ".envrc"),
            ("*.pem", "a.pem"),
            ("*.pem", ".pem"),
            ("a?c", "abc"),
            ("a*b*c", "aXXbYc"),
            ("*a", "ba"),
            ("[abc]x", "bx"),
            ("[a-c]x", "cx"),
            ("[!a-c]x", "dx"),
            ("[^a]x", "bx"),
            ("[]]x", "]x"),
            ("\\*", "*"),
            ("[", "["),
            ("[a", "[a"),
            ("a**b", "aXb"),
            ("\u{e9}?", "\u{e9}a"),
        ] {
            assert!(fits_all(pattern, name), "{pattern} should name {name}");
        }
        for (pattern, name) in [
            (".env*", "env"),
            ("*.pem", "a.pem.bak"),
            ("a?c", "ac"),
            ("a*b*c", "aXXbY"),
            ("*a", "ab"),
            ("[abc]x", "dx"),
            ("[a-c]x", "dx"),
            ("[!a-c]x", "bx"),
            ("\\*", "a"),
        ] {
            assert!(!fits_all(pattern, name), "{pattern} should not name {name}");
        }
    }

    #[test]
    fn a_pattern_with_a_slash_begins_at_the_top_and_one_without_is_by_name_wherever_it_stands() {
        // By name.
        assert!(takes(".env*", ".env", false));
        assert!(takes(".env*", "web/.env.local", false));
        assert!(takes(".env*", "a/b/.envrc", false));
        assert!(!takes(".env*", "env", false));
        // A slash at the front, or between names: from the top.
        assert!(takes("/.env*", ".env", false));
        assert!(!takes("/.env*", "web/.env", false));
        assert!(takes("web/.env", "web/.env", false));
        assert!(!takes("web/.env", ".env", false));
        assert!(!takes("web/.env", "x/web/.env", false));
        assert!(takes(".claude/settings.local.json", ".claude/settings.local.json", false));
        // A slash at the end is for folders, and takes what is in them.
        assert!(takes("certs/", "certs", true));
        assert!(takes("certs/", "a/certs", true));
        assert!(!takes("certs/", "certs", false), "a file of that name is not a folder");
        assert!(takes("certs/", "certs/ca.pem", false));
        assert!(takes("certs/", "certs/old/ca.pem", false));
        // Two stars.
        assert!(takes("**/secret.json", "secret.json", false));
        assert!(takes("**/secret.json", "a/b/secret.json", false));
        assert!(takes("a/**/c", "a/c", false));
        assert!(takes("a/**/c", "a/b/b/c", false));
        assert!(!takes("a/**/c", "b/c", false));
        assert!(takes("abc/**", "abc/x", false));
        assert!(takes("abc/**", "abc/x/y", false));
        assert!(!takes("abc/**", "abc", false), "`abc/**` is what is in abc");
        assert!(takes("**", "anything/at/all", false));
        // A star does not go over a slash.
        assert!(!takes("web/*.env", "web/a/b.env", false));
        assert!(takes("web/*.env", "web/b.env", false));
    }

    #[test]
    fn the_last_rule_that_names_a_path_has_the_word_and_what_is_in_a_named_folder_cannot_be_left_out() {
        let lines = ".env*\n!.env.example\n";
        assert!(takes(lines, ".env", false));
        assert!(takes(lines, ".env.local", false));
        assert!(!takes(lines, ".env.example", false));
        assert!(!takes(lines, "web/.env.example", false));
        assert!(!takes("*.pem\n!public.pem\n", "a/public.pem", false));
        assert!(takes("*.pem\n!public.pem\n", "a/private.pem", false));
        // Later is last: a rule that takes it back comes after the one that left it out.
        assert!(takes("!x\nx\n", "x", false));
        assert!(!takes("x\n!x\n", "x", false));
        // A folder that is named takes all that is in it, as a `.gitignore` ignores it; unless it was left out itself.
        assert!(takes("certs/\n!certs/ca.key\n", "certs/ca.key", false));
        assert!(!takes("certs/\n!certs/\n", "certs/ca.pem", false));
        assert!(!takes("certs/\n!certs/\n", "certs", true));
        // A rule that only leaves out takes nothing.
        assert!(!takes("!.env\n", ".env", false));
    }

    #[test]
    fn a_rule_may_name_inside_a_folder_only_when_it_begins_at_the_top_and_its_first_names_fit() {
        let may = |line: &str, folder: &str| {
            let names: Vec<&str> = folder.split('/').collect();
            rule_of(line).unwrap().may_name_inside(&names)
        };
        assert!(may("certs/*.pem", "certs"));
        assert!(!may("certs/*.pem", "other"));
        assert!(!may("certs/*.pem", "certs/old"), "its second name does not fit `old`");
        assert!(may("a/b/c.pem", "a/b"));
        assert!(!may("a/b/c.pem", "a/b/c.pem"), "a rule that ends in the folder names the folder, not what is in it");
        assert!(may("**/x.pem", "any/folder/at/all"));
        assert!(may("a/**/x.pem", "a/b"));
        assert!(!may("a/**/x.pem", "b"));
        assert!(!may(".env*", "certs"), "a rule by name is not looked for in a folder that git lists whole");
        assert!(!may("!certs/*.pem", "certs"), "a rule that leaves out takes nothing");
    }

    /// The listing and the folders of a project as a test says them: what is in each folder that may be looked into.
    fn picked(lines: &str, listing: &[&str], folders: &[(&str, &[&str])]) -> (Included, Vec<String>) {
        let known: HashMap<&str, Vec<String>> =
            folders.iter().map(|(folder, names)| (*folder, names.iter().map(|name| name.to_string()).collect())).collect();
        let asked = RefCell::new(Vec::new());
        let found = select(&parse(lines).0, listing.iter().map(|path| path.to_string()).collect(), |folder| {
            asked.borrow_mut().push(folder.to_string());
            known.get(folder).cloned().unwrap_or_default()
        });
        (found, asked.into_inner())
    }

    #[test]
    fn a_listing_gives_the_files_and_the_folders_that_are_named_and_looks_into_a_folder_only_for_a_path_that_may_be_in_it() {
        let lines = "# what a task needs\n.env*\n!.env.example\ncerts/*.pem\n.claude/settings.local.json\nvendor-keys/\n";
        let listing = [
            ".claude/",
            ".env",
            ".env.example",
            ".env.production",
            "certs/",
            "node_modules/",
            "notes.txt",
            "secrets/",
            "vendor-keys/",
            "web/.env.local",
        ];
        let (found, asked) = picked(
            lines,
            &listing,
            &[
                ("certs", &["ca.pem", "old/", "readme.txt"]),
                (".claude", &["commands/", "settings.local.json"]),
                ("secrets", &[".env"]),
            ],
        );
        // What the listing names comes first, and then what was found in the folders, in the order they were looked into.
        assert_eq!(found.files, [".env", ".env.production", "web/.env.local", ".claude/settings.local.json", "certs/ca.pem"]);
        assert_eq!(found.folders, ["vendor-keys"]);
        assert_eq!(found.trouble, None);
        // Only the two folders that a path of a rule may be in; a rule by name does not look into `secrets`, nor `node_modules`.
        assert_eq!(asked, [".claude", "certs"]);
        // A heavy folder is taken whole when the file says so, and then it is not looked into.
        let (found, asked) = picked("node_modules/\n", &["node_modules/", "src/"], &[]);
        assert_eq!(found.folders, ["node_modules"]);
        assert!(asked.is_empty());
        // Nothing named: nothing taken.
        assert_eq!(picked("", &[".env"], &[]).0, Included::default());
        assert_eq!(picked("# only a note\n!.env\n", &[".env"], &[]).0, Included::default());
    }

    #[test]
    fn nothing_is_taken_that_is_outside_the_project_or_git_s_own_whatever_the_listing_says() {
        let (found, asked) =
            picked("*\n**\n", &["../x", "/etc/passwd", "a/../b", ".git/", ".git/config", "./c", "d//e", "ok.txt"], &[]);
        assert_eq!(found.files, ["ok.txt"]);
        assert!(found.folders.is_empty() && asked.is_empty());
    }

    #[test]
    fn how_much_is_taken_and_how_much_is_looked_through_is_bounded_and_said() {
        let many: Vec<String> = (0..MOST_FILES + 5).map(|n| format!("k{n:04}.pem")).collect();
        let names: Vec<&str> = many.iter().map(String::as_str).collect();
        let (found, _) = picked("*.pem\n", &names, &[]);
        assert_eq!(found.files.len(), MOST_FILES);
        assert_eq!(found.files[0], "k0000.pem", "the first that are named are the ones that are taken");
        assert!(found.trouble.as_deref().unwrap().contains(&format!("more than {MOST_FILES} files")));
        let many: Vec<String> = (0..MOST_FOLDERS + 2).map(|n| format!("f{n:02}/")).collect();
        let names: Vec<&str> = many.iter().map(String::as_str).collect();
        let (found, _) = picked("f*/\n", &names, &[]);
        assert_eq!(found.folders.len(), MOST_FOLDERS);
        assert!(found.trouble.as_deref().unwrap().contains("folders"));
        // A folder in a folder in a folder, a thousand at each: the reading stops after the entries that are allowed.
        let reads = Cell::new(0);
        let found = select(&parse("d/**/x.pem\n").0, vec!["d/".to_string()], |_| {
            reads.set(reads.get() + 1);
            (0..1000).map(|n| format!("f{n}/")).collect()
        });
        assert!(reads.get() <= MOST_LOOKED / 1000 + 1, "{} folders were read", reads.get());
        assert!(found.trouble.as_deref().unwrap().contains("too many entries"));
        assert!(found.files.is_empty());
    }

    #[test]
    fn what_git_says_is_made_names_and_a_list_that_was_cut_loses_the_name_it_was_cut_in() {
        assert_eq!(listing_of("a\0b/\0web/c\0", 10), (vec!["a".to_string(), "b/".to_string(), "web/c".to_string()], false));
        assert_eq!(listing_of("", 10), (Vec::new(), false));
        assert_eq!(listing_of("\0\0", 10), (Vec::new(), false), "a name is never empty");
        assert_eq!(listing_of("a\0b", 10), (vec!["a".to_string()], false), "`b` may be the start of a longer name");
        assert_eq!(listing_of("a\0b\0c\0", 2), (vec!["a".to_string(), "b".to_string()], true));
    }

    #[cfg(unix)]
    #[test]
    fn the_file_is_read_only_as_a_plain_file_of_the_size_of_a_list() {
        let dir = scratch("read");
        assert_eq!(read(&dir), Ok(None), "no file, nothing asked");
        fs::write(dir.join(FILE), ".env*\n").unwrap();
        assert_eq!(read(&dir), Ok(Some(".env*\n".to_string())));
        // A link, even to a good file, is not followed: it may lead out of the project, or to a pipe.
        fs::remove_file(dir.join(FILE)).unwrap();
        fs::write(dir.join("elsewhere"), ".env*\n").unwrap();
        crate::os_fs::symlink("elsewhere", dir.join(FILE)).unwrap();
        assert!(read(&dir).unwrap_err().contains("not a plain file"));
        fs::remove_file(dir.join(FILE)).unwrap();
        fs::create_dir(dir.join(FILE)).unwrap();
        assert!(read(&dir).unwrap_err().contains("not a plain file"));
        fs::remove_dir(dir.join(FILE)).unwrap();
        fs::write(dir.join(FILE), "x".repeat(MOST_READ as usize + 1)).unwrap();
        assert!(read(&dir).unwrap_err().contains("too big"));
        fs::write(dir.join(FILE), [0xff, 0xfe, b'\n']).unwrap();
        assert!(read(&dir).unwrap_err().contains("cannot be read"));
        // What cannot be used is told as trouble and takes nothing, and git is not asked.
        let found = find(&dir);
        assert_eq!((found.files.is_empty(), found.folders.is_empty()), (true, true));
        assert!(found.trouble.unwrap().starts_with(".worktreeinclude cannot be read"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_is_looked_into_by_name_in_order_a_link_is_no_folder_and_another_repository_is_not_looked_into() {
        let dir = scratch("inside");
        fs::create_dir_all(dir.join("certs/old")).unwrap();
        fs::write(dir.join("certs/b.pem"), "b").unwrap();
        fs::write(dir.join("certs/a.pem"), "a").unwrap();
        crate::os_fs::symlink("old", dir.join("certs/link-to-folder")).unwrap();
        assert_eq!(inside(&dir, "certs"), ["a.pem", "b.pem", "link-to-folder", "old/"]);
        fs::create_dir_all(dir.join("vendor/lib/.git")).unwrap();
        fs::write(dir.join("vendor/lib/x.pem"), "x").unwrap();
        assert!(inside(&dir, "vendor/lib").is_empty(), "it has a git of its own");
        assert_eq!(inside(&dir, "vendor"), ["lib/"]);
        assert!(inside(&dir, "missing").is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod git_tests;
#[cfg(test)]
mod leftover_tests;
#[cfg(test)]
mod words_tests;
