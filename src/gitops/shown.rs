//! What a window is shown of a diff: the bytes that git wrote, as text.
//!
//! Nearly every file is UTF-8, and then the text is the bytes. A file that is not (GBK, Shift-JIS, Windows-1251 and Latin-1 are what old PCs left) has lines that are not, and read as UTF-8 each byte of a
//! letter in them is U+FFFD: the letters are lost. The lines of such a file are read here by the encoding that a detector (`chardetng`) finds the lines of that file to be in, and only where they say enough to
//! tell. A few letters can be in more than one encoding, and a wrong guess shows other letters in the place of the ones that are there, which is worse than the replacement character: a file whose lines do not
//! say enough is shown as it always was.
//!
//! This is the text that is shown, and never what is applied. A patch is made of git's own bytes (`patch_bytes_for`) and finds its hunk by its head, which is read as UTF-8 here as everywhere. So is every other
//! line of git's own (the names of the files, the numbers of a hunk, what git says of the end of a file), a line that has a NUL in it, and a line that is UTF-8 apart from a stray byte. A file that git takes
//! for binary has no lines in a diff at all.

use chardetng::EncodingDetector;
use encoding_rs::{Encoding, ISO_2022_JP, UTF_8, WINDOWS_1252};
use std::collections::HashSet;

/// The most bytes of the lines of one file that the detector is given. What it needs to tell is in the first of them, and a file that is all in one encoding costs no more to read than a part of it.
const MOST_FED: usize = 64 * 1024;

/// The fewest bytes beyond ASCII that the lines of a file have for a guess of Western text (Windows-1252: Latin-1 and what Windows put in its place). What the detector guesses of lines that say little is
/// mostly Western, and a Chinese, Japanese or Cyrillic word that stands alone is guessed so too. The letters of Western text come single or in pairs between plain ones, and a word of another script has
/// three or more in a row: these two numbers, with the three bytes in all, are what tells them apart.
const LEAST_WESTERN: usize = 3;

/// The most bytes beyond ASCII that follow one another in Western text (`ção`, `üß`).
const MOST_WESTERN_IN_A_ROW: usize = 2;

/// The fewest bytes beyond ASCII for a guess of any other encoding (Chinese, Japanese, Korean, Cyrillic, or another single-byte one). Of the pieces of lines of source text that were tried, in fifteen encodings,
/// a guess from one or two bytes was wrong one time in four, from five or six one in six, from nine to twelve one in thirty, and from thirteen on about one in two hundred.
const LEAST_OTHER: usize = 12;

/// How a line of the diff is read.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    /// As UTF-8, with U+FFFD for what is not: a line of git's own, and a line of a hunk that is UTF-8 or that the rules of this module leave alone.
    Utf8,
    /// A line of a hunk that is not UTF-8: its first byte is its sign, and the rest is the text of the file, in the encoding that the lines of its file say.
    Legacy,
}

/// One line of the diff, with its end in it.
struct Row<'a> {
    bytes: &'a [u8],
    part: Part,
    /// Which file's part of the diff it is in: the count of the lines that begin a file, up to it.
    file: usize,
}

/// The text of a diff, from the bytes that git wrote: the same as `String::from_utf8_lossy` says of them, but for the lines of a file that is not UTF-8, where they say which encoding it is.
pub(super) fn diff(bytes: &[u8]) -> String {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_string();
    }
    let rows = rows(bytes);
    let mut out = String::with_capacity(bytes.len());
    for file in rows.chunk_by(|one, other| one.file == other.file) {
        let encoding = reader(file);
        for row in file {
            match encoding {
                Some(encoding) if row.part == Part::Legacy => push_read(&mut out, row.bytes, encoding),
                _ => out.push_str(&String::from_utf8_lossy(row.bytes)),
            }
        }
    }
    out
}

/// The lines of the diff, and what each is. A line of a hunk is told by where it is: after the head of a hunk (`@@ -1,2 +1,2 @@`), by its sign, and before the `diff --git` of the next file. The names in the header
/// of a file begin with `+` and `-` too, and come before its first hunk.
fn rows(bytes: &[u8]) -> Vec<Row<'_>> {
    let mut rows = Vec::new();
    let (mut file, mut inside) = (0, false);
    for line in bytes.split_inclusive(|byte| *byte == b'\n') {
        let mut part = Part::Utf8;
        if line.starts_with(b"diff --") {
            file += 1;
            inside = false;
        } else if line.starts_with(b"@@ ") {
            inside = true;
        } else if inside && matches!(line.first(), Some(b' ' | b'+' | b'-')) {
            // Git ends every line it writes: the one that has no end is where a read of its words was cut (`MOST`), and may be cut inside a letter.
            if line.ends_with(b"\n") && is_legacy(text_of(line)) {
                part = Part::Legacy;
            }
        }
        rows.push(Row { bytes: line, part, file });
    }
    rows
}

/// What is after the sign of a line of a hunk and before its end.
fn text_of(line: &[u8]) -> &[u8] {
    let line = line.strip_suffix(b"\n").unwrap_or(line);
    line.get(1..).unwrap_or_default()
}

/// Whether the text of a line of a hunk is in an encoding that is not UTF-8. Not a line with a NUL in it, which is no text of a person's, and not one that is UTF-8 with a byte of it damaged or a letter cut:
/// there the bytes that make letters of UTF-8 are at least four for each of the others. In the text of another encoding a pair of bytes is a letter of UTF-8 by chance now and then, but not so often: of
/// the lines of source text that were tried, in fifteen encodings, no whole line had that many, and one piece of a line in two thousand four hundred (of sixty thousand).
fn is_legacy(text: &[u8]) -> bool {
    if std::str::from_utf8(text).is_ok() || text.contains(&0) {
        return false;
    }
    let (mut letters, mut stray) = (0, 0);
    for chunk in text.utf8_chunks() {
        letters += beyond_ascii(chunk.valid().as_bytes());
        stray += chunk.invalid().len();
    }
    letters < 4 * stray
}

fn beyond_ascii(text: &[u8]) -> usize {
    text.iter().filter(|byte| **byte >= 0x80).count()
}

/// The bytes beyond ASCII in the words of `text` that no line before it in the file had (a word is what stands between two bytes of white space), and the words are taken as seen. A change that takes out a
/// line and puts one in (a number or a name is what differs) has the same words in both, and the same letters say what they say once: counted twice, two bytes of Cyrillic pass for the three that a guess
/// of Western text needs and six bytes for the twelve of any other encoding, and the numbers above were measured on pieces of lines, each counted once.
fn new_beyond<'a>(text: &'a [u8], seen: &mut HashSet<&'a [u8]>) -> usize {
    text.split(u8::is_ascii_whitespace).filter(|word| word.iter().any(|byte| *byte >= 0x80) && seen.insert(*word)).map(beyond_ascii).sum()
}

/// The most bytes beyond ASCII that follow one another in the text.
fn in_a_row(text: &[u8]) -> usize {
    let (mut most, mut now) = (0, 0);
    for byte in text {
        now = if *byte >= 0x80 { now + 1 } else { 0 };
        most = most.max(now);
    }
    most
}

/// The encoding that the lines of one file are in, where they say enough to tell (the numbers above, with each word of them counted once); none for a file that has no line that is not UTF-8.
fn reader(rows: &[Row]) -> Option<&'static Encoding> {
    let mut legacy = rows.iter().filter(|row| row.part == Part::Legacy).peekable();
    legacy.peek()?;
    let mut detector = EncodingDetector::new();
    let (mut fed, mut beyond, mut longest) = (0, 0, 0);
    // No guess needs more than the larger of the two numbers: a file that has that many stops being counted, and `seen` stays as small as the count.
    let (enough, mut seen) = (LEAST_WESTERN.max(LEAST_OTHER), HashSet::new());
    for row in legacy {
        let text = text_of(row.bytes);
        if beyond < enough {
            beyond += new_beyond(text, &mut seen);
        }
        longest = longest.max(in_a_row(text));
        if fed < MOST_FED {
            detector.feed(text, false);
            detector.feed(b"\n", false);
            fed += text.len() + 1;
        }
    }
    detector.feed(b"", true);
    let guess = detector.guess(None, false);
    // The lines are not UTF-8, and ISO-2022-JP has no byte beyond ASCII: a guess of either says that the detector has nothing to say.
    if guess == UTF_8 || guess == ISO_2022_JP {
        return None;
    }
    let says_enough = if guess == WINDOWS_1252 {
        beyond >= LEAST_WESTERN && longest <= MOST_WESTERN_IN_A_ROW
    } else {
        beyond >= LEAST_OTHER
    };
    says_enough.then_some(guess)
}

/// A line of a hunk, read as `encoding` says. A line that the encoding cannot read (a pair that is cut, a letter it has no place for), or that comes out with a control character of C1 (what a wrong guess of
/// a single-byte encoding makes of bytes that have no letter), is left as UTF-8 reads it: it is one of the lines that say little, in a file whose others say enough.
fn push_read(out: &mut String, line: &[u8], encoding: &'static Encoding) {
    let (text, wrong) = encoding.decode_without_bom_handling(&line[1..]);
    if wrong || text.chars().any(|letter| ('\u{80}'..='\u{9f}').contains(&letter)) {
        out.push_str(&String::from_utf8_lossy(line));
        return;
    }
    out.push(char::from(line[0]));
    out.push_str(&text);
}
