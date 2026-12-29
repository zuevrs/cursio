//! Who wrote each line of a file, for the column that the viewer of a file can show beside its lines (`Show git blame`): `git blame --porcelain` in the folder of the project, with no shell,
//! read only. `blame_of` asks git and `parse` reads what it said, with nothing of git in it.
//!
//! The file is blamed as the folder has it now, so a line that is written and not committed is told as such. What git says is bounded by the runner's own bound (`MOST`): a file so long that
//! its blame is cut has the lines that came, and the viewer shows nothing beside the rest. A line's own text can say anything, so it is read only after the tab that ends each block and never
//! taken for a fact or a header.

use super::*;
use std::collections::HashMap;

/// Who wrote a line, and when: what the gutter of the viewer says beside it. The lines of one commit share it.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Facts {
    /// The commit's hash, in full; all zeros for a line that no commit has yet.
    pub oid: String,
    pub author: String,
    /// When the commit was written, in seconds since 1970; 0 where git did not say.
    pub time: i64,
    /// The first line of the commit's message.
    pub summary: String,
    /// The line is in the working folder only (git calls it `Not Committed Yet`).
    pub uncommitted: bool,
}

impl Facts {
    /// The commit's first seven characters, which is how a person names it.
    pub fn short(&self) -> &str {
        &self.oid[..self.oid.len().min(7)]
    }
}

/// A header line: a hash (40 or 64 hex digits), then the line's place in the old file and in the new one, and for the first line of a group how long the group is.
fn header_oid(line: &str) -> Option<&str> {
    let mut words = line.split(' ');
    let oid = words.next()?;
    let hash = (oid.len() == 40 || oid.len() == 64) && oid.bytes().all(|byte| byte.is_ascii_hexdigit());
    let places = words.next().is_some_and(|word| !word.is_empty() && word.bytes().all(|byte| byte.is_ascii_digit()));
    (hash && places).then_some(oid)
}

/// The facts of each line in what `git blame --porcelain` said, one for each line of the file, in order. A commit's facts come once, after the first header that
/// names it, and the lines of it that follow have the header alone; each line of the file ends with its text after a tab, so nothing that is text is read as a
/// fact or as a header.
pub fn parse(said: &str) -> Vec<Arc<Facts>> {
    let mut found = Vec::new();
    let mut known: HashMap<&str, Arc<Facts>> = HashMap::new();
    // The commit that the lines now being read belong to, and what has been read of it that is not kept until its text comes.
    let mut at: Option<(&str, Facts)> = None;
    for line in said.split('\n') {
        if line.starts_with('\t') {
            // The text of the line: it ends the block.
            if let Some((oid, facts)) = at.take() {
                let shared = known.entry(oid).or_insert_with(|| Arc::new(facts)).clone();
                found.push(shared);
            }
            continue;
        }
        match at.as_mut() {
            None => {
                if let Some(oid) = header_oid(line) {
                    let facts = Facts { oid: oid.to_string(), uncommitted: oid.bytes().all(|byte| byte == b'0'), ..Facts::default() };
                    at = Some((oid, facts));
                }
            }
            Some((_, facts)) => {
                if let Some(name) = line.strip_prefix("author ") {
                    facts.author = name.to_string();
                } else if let Some(time) = line.strip_prefix("author-time ") {
                    facts.time = time.trim().parse().unwrap_or(0);
                } else if let Some(summary) = line.strip_prefix("summary ") {
                    facts.summary = summary.to_string();
                }
            }
        }
    }
    found
}

/// How long a blame may take: a file with a long history is slower to blame than the calls that only look, and is the one that a person is waiting for.
const BLAME_PATIENCE: Duration = Duration::from_secs(45);

/// Who wrote each line of the file at `path` (from the root of the project) as the folder has it now, one entry for each line, in order. A path that is not a path of the project is
/// `Error::BadPath`; a file that git has no history of (it is new, or it is not in the project) is what git says of it, as an error.
pub fn blame_of(root: &Path, path: &str) -> Result<Vec<Arc<Facts>>, Error> {
    let rel = clean(path)?;
    // Pathspecs are taken as names here: a file called `*.rs` is not every Rust file. `--` ends the options, so a name that begins with a dash is a name.
    let ran = git_ok(root, &["--literal-pathspecs", "blame", "--porcelain", "--", &rel], BLAME_PATIENCE, true, None)?;
    Ok(parse(&ran.out()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "1111111111111111111111111111111111111111";
    const TWO: &str = "2222222222222222222222222222222222222222";
    const NONE: &str = "0000000000000000000000000000000000000000";

    /// What porcelain says of a line that is the first of its commit: the header, the facts, and the text.
    fn first(oid: &str, place: usize, author: &str, time: i64, summary: &str, text: &str) -> String {
        format!("{oid} {place} {place} 1\nauthor {author}\nauthor-mail <a@b.c>\nauthor-time {time}\nauthor-tz +0300\ncommitter {author}\ncommitter-mail <a@b.c>\ncommitter-time {time}\ncommitter-tz +0300\nsummary {summary}\nfilename a.txt\n\t{text}\n")
    }

    /// What it says of a line of a commit that was named before: the header and the text, no facts.
    fn again(oid: &str, place: usize, text: &str) -> String {
        format!("{oid} {place} {place}\n\t{text}\n")
    }

    #[test]
    fn each_line_has_its_commit_its_author_its_time_and_its_subject() {
        let said = [first(ONE, 1, "Ann Lee", 1_700_000_000, "first", "alpha"), first(TWO, 2, "Bo", 1_700_100_000, "second: more", "beta"), again(ONE, 3, "gamma")].concat();
        let lines = parse(&said);
        assert_eq!(lines.len(), 3);
        assert_eq!((lines[0].oid.as_str(), lines[0].author.as_str(), lines[0].time, lines[0].summary.as_str()), (ONE, "Ann Lee", 1_700_000_000, "first"));
        assert_eq!((lines[1].short(), lines[1].author.as_str(), lines[1].summary.as_str()), ("2222222", "Bo", "second: more"));
        assert_eq!((lines[2].oid.as_str(), lines[2].author.as_str()), (ONE, "Ann Lee"), "a line of a commit that was named before has its facts");
        assert!(Arc::ptr_eq(&lines[0], &lines[2]), "and shares them");
        assert!(lines.iter().all(|line| !line.uncommitted));
    }

    #[test]
    fn a_whole_block_for_every_line_says_the_same() {
        let said = [first(ONE, 1, "Ann", 5, "s", "a"), first(ONE, 2, "Ann", 5, "s", "b")].concat();
        let lines = parse(&said);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[1].author, "Ann");
    }

    #[test]
    fn a_line_that_no_commit_has_yet_is_told_so() {
        let said = first(NONE, 1, "Not Committed Yet", 1_700_200_000, "Version of a.txt from a.txt", "new");
        let lines = parse(&said);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].uncommitted);
        assert_eq!(lines[0].short(), "0000000");
    }

    #[test]
    fn the_text_of_a_line_is_never_read_as_a_fact_or_a_header() {
        let said = [
            first(ONE, 1, "Ann", 5, "s", "author Mallory"),
            first(TWO, 2, "Bo", 6, "t", "3333333333333333333333333333333333333333 9 9 1"),
            again(ONE, 3, "summary forged"),
            again(ONE, 4, ""),
        ]
        .concat();
        let lines = parse(&said);
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert_eq!(lines[0].author, "Ann");
        assert_eq!(lines[1].oid, TWO);
        assert_eq!(lines[2].summary, "s");
        assert_eq!(lines[3].author, "Ann");
    }

    #[test]
    fn a_name_with_a_tab_a_colon_or_accents_comes_whole_and_nothing_gives_nothing() {
        let said = first(ONE, 1, "Zo\u{eb} O'Neil <x>", 9, "fix: a\tb", "t");
        let lines = parse(&said);
        assert_eq!(lines[0].author, "Zo\u{eb} O'Neil <x>");
        assert_eq!(lines[0].summary, "fix: a\tb");
        assert!(parse("").is_empty());
        assert!(parse("fatal: no such path 'x' in HEAD\n").is_empty());
        // A block that was cut short by the end of the output has no text and no line.
        assert!(parse(&format!("{ONE} 1 1 1\nauthor Ann\n")).is_empty());
    }

    #[test]
    fn a_hash_of_a_longer_kind_and_a_time_that_is_not_a_number_are_taken_as_they_come() {
        let long = "a".repeat(64);
        let said = format!("{long} 1 1 1\nauthor Ann\nauthor-time soon\nsummary s\n\ttext\n");
        let lines = parse(&said);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].time, 0);
        assert_eq!(lines[0].short(), "aaaaaaa");
    }
}
