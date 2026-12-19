//! A file of rows and columns (a CSV, a TSV) as a table, with nothing of a window in it: bytes go in and a `Table` comes out, and what the
//! viewer (`workspace/card/preview/table.rs`) draws is read from that. The file is UNTRUSTED text that a person chose to look at and
//! nothing in it runs: it is read, split and cut, and each bound below is what a hostile file cannot get past (a cell of 5 MB, a line of
//! 100,000 delimiters, a quote that never closes, bytes that are not UTF-8, which come out as the replacement character).
//!
//! The delimiter is a comma, a semicolon or a tab, chosen by the first rows when they say it with certainty (`sniff`) and else the one
//! the name of the file suggests. The quotes are RFC 4180's, read leniently: a quote opens a field only at the start of one, `""` inside
//! is a quote, and a field may hold the delimiter and line breaks. A byte order mark, `\r\n` and a lone `\r` as line breaks, a row that is
//! shorter or longer than the others, and blank lines are all met in files that people really have.
//!
//! Bounds: the first `MOST_ROWS` rows and `MOST_COLUMNS` columns are kept and the rest is counted; no more than `READ_MOST` bytes of a file
//! are read (`read_head`, which also leaves a pipe or a device alone); a cell keeps `CELL_KEEP` characters at most.

use crate::graphemes;
use std::borrow::Cow;
use std::io::Read;
use std::path::{Path, PathBuf};

/// How many rows of a file are kept (its head is not one of them).
pub const MOST_ROWS: usize = 2_000;
/// How many columns of a row are kept.
pub const MOST_COLUMNS: usize = 50;
/// How much of a file is read: a file over this is read by its head only, and says so.
pub const READ_MOST: u64 = 20 << 20;
/// The rows that the width of a column, and whether it is a column of numbers, are taken from.
pub const WIDTH_ROWS: usize = 200;
/// The widest a column is drawn, in cells of the mono font. A cell that is longer is cut with an ellipsis, and what was cut is in its tip.
pub const COLUMN_MOST: usize = 40;
/// The narrowest, so that a column of single digits still has a head that can be read.
pub const COLUMN_LEAST: usize = 3;
/// The most of one cell that is kept, in characters: what its tip shows. A cell of 5 MB is a hostile file's, not a person's.
pub const CELL_KEEP: usize = 1_000;
/// The most of a file that the delimiter is told from, and the most of its rows.
const SNIFF_BYTES: usize = 64 * 1024;
const SNIFF_ROWS: usize = 25;
/// How many of the first rows of a `.txt` must say the same, for it to be a table (`looks_like_table`).
const TEXT_TABLE_ROWS: usize = 3;
/// The ellipsis that ends a cut cell.
pub const ELLIPSIS: char = '\u{2026}';

/// What splits the cells of a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delimiter {
    Comma,
    Semicolon,
    Tab,
}

impl Delimiter {
    /// The delimiter as a byte: all three are ASCII, which is what lets the parser cut a `str` at them.
    pub fn byte(self) -> u8 {
        match self {
            Delimiter::Comma => b',',
            Delimiter::Semicolon => b';',
            Delimiter::Tab => b'\t',
        }
    }

    /// What it is called to a person.
    pub fn word(self) -> &'static str {
        match self {
            Delimiter::Comma => "comma",
            Delimiter::Semicolon => "semicolon",
            Delimiter::Tab => "tab",
        }
    }

    /// The one that a file's name suggests when its rows do not say: a `.tsv` is tabs, anything else commas.
    pub fn by_name(path: &Path) -> Delimiter {
        match path.extension().and_then(|ext| ext.to_str()) {
            Some(ext) if ext.eq_ignore_ascii_case("tsv") || ext.eq_ignore_ascii_case("tab") => Delimiter::Tab,
            _ => Delimiter::Comma,
        }
    }
}

/// Whether the name of a file says it is a table: `.csv` and `.tsv`, in any case. A `.txt` is a table only when its rows say so
/// (`looks_like_table`).
pub fn is_table_name(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("csv") || ext.eq_ignore_ascii_case("tsv"))
}

/// Whether the name of a file is one that is a table only if its first rows are certain to be (`.txt`).
pub fn is_maybe_table_name(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("txt"))
}

/// A file of rows and columns, as far as it is read.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub delimiter: Delimiter,
    /// The first row, when it is a head: no cell of it is a number, and there is a row under it.
    pub head: Option<Vec<String>>,
    /// The rows that are kept, at most `MOST_ROWS`, each with at most `MOST_COLUMNS` cells. A row that is shorter than the table is wide
    /// has fewer cells: the view leaves the rest of it empty.
    pub rows: Vec<Vec<String>>,
    /// How many columns there are to draw: the widest row that is kept.
    pub columns: usize,
    /// How many more columns the widest row has than are kept.
    pub more_columns: usize,
    /// How many more rows the text has than are kept (counted in what was read: see `whole`).
    pub more_rows: usize,
    /// The text is all of the file. When it is not, the counts above are of what was read.
    pub whole: bool,
    /// How wide each column is drawn, in cells of the mono font, from its head and its first `WIDTH_ROWS` rows.
    pub widths: Vec<usize>,
    /// Whether a column is of numbers (and is set at its right edge).
    pub numbers: Vec<bool>,
}

impl Table {
    /// The rows of the table, its head not counted, as the text has them.
    pub fn rows_total(&self) -> usize {
        self.rows.len() + self.more_rows
    }

    /// The cell at a place, empty where the row is shorter.
    pub fn cell(&self, row: usize, column: usize) -> &str {
        self.rows.get(row).and_then(|cells| cells.get(column)).map_or("", String::as_str)
    }
}

/// What the parser found: the first records, how many there are, how wide the widest is.
struct Records {
    kept: Vec<Vec<String>>,
    total: usize,
    widest: usize,
    /// The text ended inside a quote that was opened and never closed.
    open_quote: bool,
}

/// How a field ended.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stop {
    Delimiter,
    Newline,
    End,
}

/// One field as `field` finds it: where its text is and where the next field or record starts.
struct Field<'a> {
    /// Its text between the quotes, or all of it when it has none.
    raw: &'a str,
    /// What follows a closing quote, up to the delimiter.
    tail: &'a str,
    quoted: bool,
    next: usize,
    stop: Stop,
}

/// Splits `text` into records of cells. At most `keep` records are kept (blank lines are not records), and of each at most
/// `MOST_COLUMNS` cells of at most `CELL_KEEP` characters; the rest is counted and not copied, which is what makes a cell of 5 MB or a line of
/// 100,000 delimiters cost a read and no more. `quotes` says whether `"` opens a field: a file whose quote never closes is read again
/// without them (`table_of`).
fn records(text: &str, delimiter: u8, quotes: bool, keep: usize) -> Records {
    let bytes = text.as_bytes();
    let mut out = Records { kept: Vec::new(), total: 0, widest: 0, open_quote: false };
    let mut at = 0;
    while at < bytes.len() {
        let keeping = out.total < keep;
        let mut row: Vec<String> = Vec::new();
        let mut cells = 0usize;
        let mut blank = false;
        loop {
            let found = field(text, at, delimiter, quotes, &mut out.open_quote);
            // A line with nothing on it is no record.
            if cells == 0 && found.stop != Stop::Delimiter && !found.quoted && found.raw.is_empty() {
                blank = true;
            }
            cells += 1;
            if keeping && cells <= MOST_COLUMNS {
                row.push(cell_text(found.raw, found.tail, found.quoted));
            }
            at = found.next;
            if found.stop != Stop::Delimiter {
                break;
            }
        }
        if blank {
            continue;
        }
        out.total += 1;
        out.widest = out.widest.max(cells);
        if keeping {
            out.kept.push(row);
        }
    }
    out
}

/// The field that starts at `at`, which is before the end of the text. `open` is set when a quote that was opened is not closed before
/// the text ends: the field then runs to the end.
fn field<'a>(text: &'a str, at: usize, delimiter: u8, quotes: bool, open: &mut bool) -> Field<'a> {
    let bytes = text.as_bytes();
    let ends = |byte: &u8| *byte == delimiter || *byte == b'\n' || *byte == b'\r';
    let (raw, tail, quoted, mut stop_at) = if quotes && bytes.get(at) == Some(&b'"') {
        let mut from = at + 1;
        loop {
            match bytes[from..].iter().position(|byte| *byte == b'"') {
                None => {
                    *open = true;
                    break (&text[at + 1..], "", true, bytes.len());
                }
                Some(found) => {
                    let quote = from + found;
                    if bytes.get(quote + 1) == Some(&b'"') {
                        from = quote + 2;
                        continue;
                    }
                    // The closing quote: what is between the delimiter and the next one is kept as it stands, as readers that are not strict do.
                    let stop = bytes[quote + 1..].iter().position(ends).map_or(bytes.len(), |found| quote + 1 + found);
                    break (&text[at + 1..quote], &text[quote + 1..stop], true, stop);
                }
            }
        }
    } else {
        let stop = bytes[at..].iter().position(ends).map_or(bytes.len(), |found| at + found);
        (&text[at..stop], "", false, stop)
    };
    // `stop_at` is on the byte that ended the field, or at the end of the text.
    let stop = match bytes.get(stop_at) {
        None => Stop::End,
        Some(byte) if *byte == delimiter => Stop::Delimiter,
        Some(_) => Stop::Newline,
    };
    match stop {
        Stop::Delimiter => stop_at += 1,
        Stop::Newline => stop_at += if bytes[stop_at] == b'\r' && bytes.get(stop_at + 1) == Some(&b'\n') { 2 } else { 1 },
        Stop::End => {}
    }
    Field { raw, tail, quoted, next: stop_at, stop }
}

/// The text of a cell as it is kept: the doubled quotes of a quoted field made one, the tail after its closing quote added, and no more than
/// `CELL_KEEP` characters of it, the last an ellipsis when something was cut.
fn cell_text(raw: &str, tail: &str, quoted: bool) -> String {
    // The 5 MB cell is looked at for its start only, and the start is twice as long as the cell may be because doubled quotes shrink to half.
    let start = graphemes::head(raw, 2 * CELL_KEEP + 2);
    let mut cut = start.len() < raw.len();
    let mut text = if quoted && start.contains("\"\"") { start.replace("\"\"", "\"") } else { start.to_string() };
    if !tail.is_empty() {
        let kept = graphemes::head(tail, CELL_KEEP + 1);
        cut |= kept.len() < tail.len();
        text.push_str(kept);
    }
    if cut || text.chars().count() > CELL_KEEP {
        let mut kept = graphemes::head(&text, CELL_KEEP - 1).to_string();
        kept.push(ELLIPSIS);
        return kept;
    }
    text
}

/// Whether a cell is a number as a person reads one: a sign, digits that may be grouped by commas, points, thin or plain spaces or
/// apostrophes, a decimal part, an exponent, a percent sign or a currency sign. A date, a phone number and an identifier with letters are not.
pub fn is_number(cell: &str) -> bool {
    let text = cell.trim();
    let text = text.strip_prefix(['+', '-', '\u{2212}']).unwrap_or(text);
    let text = text.strip_prefix(['$', '\u{20ac}', '\u{a3}', '\u{a5}', '\u{20bd}']).unwrap_or(text);
    let text = text.strip_suffix('%').unwrap_or(text);
    let text = text.trim_end_matches(['$', '\u{20ac}', '\u{a3}', '\u{a5}', '\u{20bd}']);
    let (mantissa, exponent) = match text.find(['e', 'E']) {
        Some(at) => (&text[..at], Some(&text[at + 1..])),
        None => (text, None),
    };
    if let Some(exponent) = exponent {
        let digits = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return false;
        }
    }
    let separators = [',', '.', ' ', '\u{202f}', '\u{a0}', '\'', '_'];
    let first = mantissa.chars().next();
    let last = mantissa.chars().next_back();
    mantissa.chars().any(|ch| ch.is_ascii_digit())
        && mantissa.chars().all(|ch| ch.is_ascii_digit() || separators.contains(&ch))
        && first.is_some_and(|ch| ch.is_ascii_digit() || ch == '.' || ch == ',')
        && last.is_some_and(|ch| ch.is_ascii_digit() || ch == '.')
        // Two separators side by side are no number (`1,,2`); a number of one separator and nothing else is none either.
        && !mantissa.as_bytes().windows(2).any(|pair| pair.iter().all(|byte| matches!(byte, b',' | b'.' | b' ' | b'\'' | b'_')))
}

/// How many cells of the mono font a text takes: a wide letter (Chinese, Japanese, Korean, a fullwidth form, an emoji) is two, a mark that
/// sits on the letter before it and a joiner none. The unit of a cut is the grapheme cluster (`graphemes`); this is what a column is
/// measured in.
pub fn width_of(text: &str) -> usize {
    text.chars().map(cells_of).sum()
}

fn cells_of(ch: char) -> usize {
    match ch as u32 {
        0x0300..=0x036f | 0x200b..=0x200f | 0x2060 | 0xfe00..=0xfe0f | 0xfeff | 0x20d0..=0x20ff | 0xe0100..=0xe01ef => 0,
        0x1100..=0x115f
        | 0x2e80..=0x303e
        | 0x3041..=0x33ff
        | 0x3400..=0x4dbf
        | 0x4e00..=0x9fff
        | 0xa000..=0xa4cf
        | 0xac00..=0xd7a3
        | 0xf900..=0xfaff
        | 0xfe30..=0xfe6f
        | 0xff00..=0xff60
        | 0xffe0..=0xffe6
        | 0x1f300..=0x1f64f
        | 0x1f900..=0x1f9ff
        | 0x20000..=0x3fffd => 2,
        _ => 1,
    }
}

/// `text` as it is drawn in a column `width` cells wide: itself when it fits, else its start in whole grapheme clusters and an ellipsis,
/// within the width (`None` says the cell is drawn whole, `Some` that it was cut and its tip has the rest).
pub fn fit(text: &str, width: usize) -> Option<String> {
    if (text.is_ascii() && text.len() <= width) || width_of(text) <= width {
        return None;
    }
    let mut chars = width.saturating_sub(1);
    loop {
        let start = graphemes::head(text, chars);
        if width_of(start) < width || chars == 0 {
            let mut cut = start.to_string();
            cut.push(ELLIPSIS);
            return Some(cut);
        }
        chars -= 1;
    }
}

/// The delimiter that the first rows of `text` say, when they say it with certainty: the same number of cells, two or more, in at least
/// four rows of five (and in every one of a short sample), for ONE of the three. When two say it, the one with more cells wins; when they
/// say it alike, none is chosen. `None` is "not certain": the name of the file decides.
pub fn sniff(text: &str) -> Option<Delimiter> {
    sniffed(text).map(|found| found.delimiter)
}

/// What the rows of a sample say of one delimiter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Sniffed {
    delimiter: Delimiter,
    /// How many cells most of the rows have.
    modal: usize,
    /// How many rows of the sample there are, and how many have that many cells.
    rows: usize,
    agree: usize,
}

fn sniffed(text: &str) -> Option<Sniffed> {
    let mut end = text.len().min(SNIFF_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    // A sample that is not all of the text ends in the middle of a row: that row says nothing.
    let mut sample = &text[..end];
    if end < text.len() && let Some(at) = sample.rfind('\n') {
        sample = &sample[..at + 1];
    }
    let mut says = Vec::new();
    for delimiter in [Delimiter::Comma, Delimiter::Semicolon, Delimiter::Tab] {
        let found = records(sample, delimiter.byte(), true, SNIFF_ROWS);
        let counts: Vec<usize> = found.kept.iter().map(Vec::len).collect();
        if counts.is_empty() {
            continue;
        }
        let modal = counts.iter().copied().max_by_key(|count| (counts.iter().filter(|other| *other == count).count(), *count)).unwrap_or(0);
        let agree = counts.iter().filter(|count| **count == modal).count();
        // Four of five rows say it, and a sample of fewer than five rows must all say it.
        if modal >= 2 && agree * 5 >= counts.len() * 4 && (counts.len() >= 5 || agree == counts.len()) {
            says.push(Sniffed { delimiter, modal, rows: counts.len(), agree });
        }
    }
    says.sort_by_key(|said| std::cmp::Reverse(said.modal));
    match says.as_slice() {
        [] => None,
        [only] => Some(*only),
        [best, next, ..] => (best.modal > next.modal).then_some(*best),
    }
}

/// Whether the first rows of a `.txt` are certain to be a table of tabs: at least three rows that all have the same number of cells, two or
/// more, and no column that is empty in all of them (a list indented with a tab is no table).
pub fn looks_like_table(text: &str) -> bool {
    let Some(found) = sniffed(text) else { return false };
    if found.delimiter != Delimiter::Tab || found.rows < TEXT_TABLE_ROWS || found.agree != found.rows {
        return false;
    }
    let sample = records(text, b'\t', true, SNIFF_ROWS);
    (0..found.modal).all(|column| sample.kept.iter().any(|row| row.get(column).is_some_and(|cell| !cell.trim().is_empty())))
}

/// A table out of the text of a file: `whole` says the text is all of it, `by_name` is the delimiter its name suggests, used when its rows do not say.
pub fn table_of(text: &str, whole: bool, by_name: Delimiter) -> Table {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let delimiter = sniff(text).unwrap_or(by_name);
    let mut found = records(text, delimiter.byte(), true, MOST_ROWS + 1);
    // A quote that is opened and never closed would take the rest of the file for one cell; a file that is read to its end is read again
    // with the quotes as plain letters, which is what the person who wrote the file most likely meant. A file that was cut is not: its end is a
    // cut, and the row that it ended in is dropped.
    if found.open_quote && whole {
        found = records(text, delimiter.byte(), false, MOST_ROWS + 1);
    } else if found.open_quote {
        // The last row is the one that holds the quote, and it is in `kept` only when there are no more rows than are kept.
        if found.kept.len() == found.total {
            found.kept.pop();
        }
        found.total = found.total.saturating_sub(1);
    }
    let Records { mut kept, total, widest, .. } = found;
    let head = match kept.first() {
        Some(first) if kept.len() > 1 && first.iter().any(|cell| !cell.trim().is_empty()) && !first.iter().any(|cell| is_number(cell)) => {
            Some(kept.remove(0))
        }
        _ => None,
    };
    kept.truncate(MOST_ROWS);
    let more_rows = (total - usize::from(head.is_some())).saturating_sub(kept.len());
    let columns = kept.iter().chain(head.iter()).map(Vec::len).max().unwrap_or(0);
    let mut widths = vec![COLUMN_LEAST; columns];
    let mut numbers = vec![false; columns];
    for (column, width) in widths.iter_mut().enumerate() {
        let head_cell = head.as_ref().and_then(|cells| cells.get(column)).map_or("", String::as_str);
        let sample = || kept.iter().take(WIDTH_ROWS).filter_map(|row| row.get(column)).map(String::as_str);
        *width = sample().chain(std::iter::once(head_cell)).map(width_of).max().unwrap_or(0).clamp(COLUMN_LEAST, COLUMN_MOST);
        let filled = sample().filter(|cell| !cell.trim().is_empty()).count();
        let of_numbers = sample().filter(|cell| is_number(cell)).count();
        numbers[column] = filled > 0 && of_numbers * 5 >= filled * 4;
    }
    Table { delimiter, head, rows: kept, columns, more_columns: widest.saturating_sub(MOST_COLUMNS), more_rows, whole, widths, numbers }
}

/// The first `most` bytes of a file, and how big it is: none of the bytes for a file that is not text (a zero byte in its first 8,000, unless the file
/// begins with the byte order mark of UTF-16, which is text whose letters have zeros: `table_of_bytes` reads it as the text search does).
pub fn read_head(root: &Path, rel: &str, most: u64) -> Result<(u64, Option<Vec<u8>>), String> {
    let (size, bytes) = read_bytes(root, rel, most)?;
    if bytes.iter().take(8000).any(|byte| *byte == 0) && !crate::project::begins_utf16(&bytes) {
        return Ok((size, None));
    }
    Ok((size, Some(bytes)))
}

/// The first `most` bytes of a file, whatever they are, and how big the file is (the PDF viewer reads a file by this too).
/// The file is opened so that a pipe that nobody writes to does not hold the reader for ever, and what is not a plain file is not read.
/// `rel` is a path down from `root`, as `disk::glance` has it; nothing that goes up or out of the folder is read.
pub fn read_bytes(root: &Path, rel: &str, most: u64) -> Result<(u64, Vec<u8>), String> {
    use crate::os_fs::OpenOptionsExt;
    const NOT_A_FILE: &str = "It is not a file.";
    let path: PathBuf = {
        use std::path::Component;
        let rel = Path::new(rel);
        if rel.as_os_str().is_empty() || !rel.components().all(|part| matches!(part, Component::Normal(_) | Component::CurDir)) {
            return Err("That is not a file of the project.".to_string());
        }
        root.join(rel)
    };
    let said = |why: &std::io::Error| format!("It cannot be read: {}.", crate::io_words::why(why));
    // A Unix opens a folder and finds that it is no file; Windows will not open it (access denied), which is the same matter.
    let file = std::fs::OpenOptions::new().read(true).custom_flags(crate::os_fs::O_NONBLOCK).open(&path).map_err(|why| {
        if why.kind() == std::io::ErrorKind::PermissionDenied && path.is_dir() { NOT_A_FILE.to_string() } else { said(&why) }
    })?;
    let meta = file.metadata().map_err(|why| said(&why))?;
    if !meta.is_file() {
        return Err(NOT_A_FILE.to_string());
    }
    let mut bytes = Vec::new();
    file.take(most).read_to_end(&mut bytes).map_err(|why| said(&why))?;
    Ok((meta.len(), bytes))
}

/// A table out of the bytes of a file that was read with `read_head`: bytes that are not UTF-8 are shown as the replacement character, a file that
/// begins with the byte order mark of UTF-16 is read as that (`project::utf16_of`, which the text search reads by too), and a file of more bytes than
/// were read is a head, whose last row (which may be cut in two) is let go.
pub fn table_of_bytes(bytes: &[u8], size: u64, by_name: Delimiter) -> Table {
    let whole = bytes.len() as u64 >= size;
    let mut text: Cow<str> = match crate::project::utf16_of(bytes) {
        Some(utf16) => Cow::Owned(utf16),
        None => String::from_utf8_lossy(bytes),
    };
    if !whole && let Some(at) = text.rfind('\n') {
        // The head of a file ends in the middle of a row: the row is let go, as `disk::glance` lets go of the line.
        text = match text {
            Cow::Borrowed(whole) => Cow::Borrowed(&whole[..at + 1]),
            Cow::Owned(mut owned) => {
                owned.truncate(at + 1);
                Cow::Owned(owned)
            }
        };
    }
    table_of(&text, whole, by_name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::hostile;

    fn table(text: &str) -> Table {
        table_of(text, true, Delimiter::Comma)
    }

    fn rows(table: &Table) -> Vec<Vec<&str>> {
        table.rows.iter().map(|row| row.iter().map(String::as_str).collect()).collect()
    }

    #[test]
    fn a_plain_file_is_a_head_and_rows() {
        let found = table("name,count,price\napple,3,0.5\npear,12,0.75\n");
        assert_eq!(found.head.as_deref(), Some(&["name".to_string(), "count".to_string(), "price".to_string()][..]));
        assert_eq!(rows(&found), vec![vec!["apple", "3", "0.5"], vec!["pear", "12", "0.75"]]);
        assert_eq!((found.columns, found.more_columns, found.more_rows, found.whole), (3, 0, 0, true));
        assert_eq!(found.delimiter, Delimiter::Comma);
        assert_eq!(found.numbers, vec![false, true, true], "the columns of numbers are set at their right edge");
        assert_eq!(found.widths, vec![5, 5, 5], "a column is as wide as its widest cell, the head's included, and no narrower than three");
    }

    #[test]
    fn the_first_row_is_a_head_only_when_no_cell_of_it_is_a_number() {
        assert!(table("a,b\n1,2\n").head.is_some());
        assert!(table("1,b\n3,4\n").head.is_none(), "one number makes it a row of data");
        assert!(table("2024,2025\n3,4\n").head.is_none());
        assert!(table("a,b\n").head.is_none(), "one row alone is a row");
        assert!(table(",\n1,2\n").head.is_none(), "a row of nothing is no head");
        assert_eq!(table("a,b\n").rows.len(), 1);
        assert!(table("name,count\nx,y\n").head.is_some(), "a table of words has a head too");
    }

    #[test]
    fn what_is_a_number() {
        for number in ["0", "12", "-3", "+4", "3.14", ".5", "1,234", "1,234.56", "1.234,56", "1 234,5", "12%", "$9.99", "9.99$", "1e5", "1.5E-3", "\u{2212}7", "1'000"] {
            assert!(is_number(number), "{number}");
        }
        for word in ["", " ", "abc", "1a", "a1", "-", "1,,2", "2024-01-05", "555-1234", "0x1F", "1e", "e5", ".", ",", "1.2.3a", "12:30", "\u{1f600}"] {
            assert!(!is_number(word), "{word:?}");
        }
        assert!(is_number("  42  "), "the spaces round a number are not part of it");
    }

    #[test]
    fn quotes_hold_the_delimiter_doubled_quotes_and_line_breaks() {
        let found = table("a,b\n\"x,y\",\"say \"\"hi\"\"\"\n\"two\nlines\",z\n");
        assert_eq!(rows(&found), vec![vec!["x,y", "say \"hi\""], vec!["two\nlines", "z"]]);
        assert_eq!(found.more_rows, 0);
        // A quote that is not at the start of a field is a letter; what follows a closing quote is kept.
        let found = table("a,b\n5\" pipe,\"ab\"cd\n");
        assert_eq!(rows(&found), vec![vec!["5\" pipe", "abcd"]]);
        // An empty quoted field is a cell, and a line break inside it does not end the row.
        let found = table("a,b,c\n\"\",\"\",x\n");
        assert_eq!(rows(&found), vec![vec!["", "", "x"]]);
    }

    #[test]
    fn a_byte_order_mark_and_every_kind_of_line_break_are_read() {
        let unix = table("\u{feff}a,b\n1,2\n3,4\n");
        assert_eq!(unix.head.as_ref().map(|head| head[0].as_str()), Some("a"), "the mark is not part of the first cell");
        let windows = table("a,b\r\n1,2\r\n3,4\r\n");
        let mac = table("a,b\r1,2\r3,4\r");
        let bare = table("a,b\n1,2\n3,4");
        for found in [&windows, &mac, &bare] {
            assert_eq!((found.head.clone(), rows(found)), (unix.head.clone(), rows(&unix)));
        }
        // A line break inside quotes is the field's own, whatever kind it is.
        assert_eq!(rows(&table("a,b\n\"x\r\ny\",1\n")), vec![vec!["x\r\ny", "1"]]);
    }

    #[test]
    fn blank_lines_are_no_rows_and_a_ragged_row_is_as_long_as_it_is() {
        let found = table("a,b,c\n\n1,2\n\n\n3,4,5,6\n7\n");
        assert_eq!(rows(&found), vec![vec!["1", "2"], vec!["3", "4", "5", "6"], vec!["7"]]);
        assert_eq!(found.columns, 4, "the table is as wide as its widest row");
        assert_eq!(found.cell(0, 2), "", "a cell that the row has not is empty");
        assert_eq!(found.cell(9, 9), "");
        // A last row with a trailing delimiter has an empty last cell.
        assert_eq!(rows(&table("a,b\n1,\n")), vec![vec!["1", ""]]);
    }

    #[test]
    fn the_delimiter_is_sniffed_from_the_first_rows_when_they_are_certain() {
        assert_eq!(sniff("a,b,c\n1,2,3\n4,5,6\n"), Some(Delimiter::Comma));
        assert_eq!(sniff("a;b;c\n1,5;2,5;3\n4,5;5,5;6\n"), Some(Delimiter::Semicolon), "decimal commas are not the delimiter");
        assert_eq!(sniff("a\tb\tc\n1\t2\t3\n4\t5\t6\n"), Some(Delimiter::Tab));
        assert_eq!(sniff("one column\nonly\nhere\n"), None, "nothing to split is not certain");
        assert_eq!(sniff("a,b\nc;d\ne\n"), None, "rows that do not agree are not certain");
        assert_eq!(sniff(""), None);
        // Two that say it alike are not certain; the one with more cells beats the other.
        assert_eq!(sniff("a,b;c\n1,2;3\n4,5;6\n"), None);
        assert_eq!(sniff("a,b\tc\td\n1,2\t3\t4\n5,6\t7\t8\n"), Some(Delimiter::Tab));
        // A quoted field with the other delimiter in it does not count for it.
        assert_eq!(sniff("a;b\n\"x,y,z\";1\n\"p,q,r\";2\n"), Some(Delimiter::Semicolon));
        // The name decides when the rows do not say.
        assert_eq!(table_of("only\nwords\n", true, Delimiter::Tab).delimiter, Delimiter::Tab);
        assert_eq!(Delimiter::by_name(Path::new("x/data.TSV")), Delimiter::Tab);
        assert_eq!(Delimiter::by_name(Path::new("data.csv")), Delimiter::Comma);
        assert_eq!(Delimiter::by_name(Path::new("data")), Delimiter::Comma);
    }

    #[test]
    fn a_txt_is_a_table_only_when_its_tabs_are_certain() {
        assert!(looks_like_table("id\tname\n1\tann\n2\tbob\n3\tcy\n"));
        assert!(!looks_like_table("id\tname\n1\tann\n"), "two rows are too few to be certain");
        assert!(!looks_like_table("a,b,c\n1,2,3\n4,5,6\n7,8,9\n"), "commas in a .txt are prose until it is named .csv");
        assert!(!looks_like_table("\tone\n\ttwo\n\tthree\n"), "a list that is indented with a tab has an empty column");
        assert!(!looks_like_table("Dear all,\nthe meeting is at noon, bring coffee,\nthanks, bye\n"));
        assert!(!looks_like_table("a\tb\nc\td\ne\tf\tg\nh\n"), "rows that differ are not certain");
        assert!(!looks_like_table(""));
        assert!(is_table_name(Path::new("a.CSV")) && is_table_name(Path::new("a.tsv")) && !is_table_name(Path::new("a.txt")));
        assert!(is_maybe_table_name(Path::new("a.TXT")) && !is_maybe_table_name(Path::new("a.md")));
    }

    #[test]
    fn the_bounds_keep_the_first_rows_and_columns_and_count_the_rest() {
        let mut text = String::from("n,v\n");
        for row in 0..43_213 {
            text.push_str(&format!("{row},x\n"));
        }
        let found = table(&text);
        assert_eq!(found.rows.len(), MOST_ROWS);
        assert_eq!(found.more_rows, 43_213 - MOST_ROWS, "`and 41,213 more rows`");
        assert_eq!(found.rows_total(), 43_213);
        assert_eq!(found.cell(MOST_ROWS - 1, 0), "1999");
        let wide: String = (0..60).map(|column| format!("c{column}")).collect::<Vec<_>>().join(",");
        let found = table(&format!("{wide}\n{}\n", vec!["1"; 60].join(",")));
        assert_eq!((found.columns, found.more_columns), (MOST_COLUMNS, 10));
        assert_eq!(found.head.as_ref().map(Vec::len), Some(MOST_COLUMNS));
        assert_eq!(found.widths.len(), MOST_COLUMNS);
    }

    #[test]
    fn a_column_is_as_wide_as_its_widest_cell_of_the_first_rows_up_to_a_bound() {
        let mut text = String::from("a,b\n");
        for _ in 0..WIDTH_ROWS {
            text.push_str("x,y\n");
        }
        text.push_str(&format!("{},y\n", "w".repeat(300)));
        let found = table(&text);
        assert_eq!(found.widths[0], 3, "a cell after the first rows does not widen the column");
        let found = table(&format!("a,b\n{},y\n12,z\n", "w".repeat(300)));
        assert_eq!(found.widths[0], COLUMN_MOST, "the bound");
        assert_eq!(found.widths[1], COLUMN_LEAST);
        // Wide letters take two cells.
        let found = table("a\n\u{65e5}\u{672c}\u{8a9e}\u{306e}\n");
        assert_eq!(found.widths, vec![8]);
    }

    #[test]
    fn a_long_cell_is_cut_with_an_ellipsis_and_its_whole_text_is_kept_for_the_tip() {
        assert_eq!(fit("short", 10), None);
        assert_eq!(fit("exactly10!", 10), None);
        assert_eq!(fit("a longer cell than ten", 10).as_deref(), Some("a longer \u{2026}"));
        assert_eq!(fit("\u{65e5}\u{672c}\u{8a9e}\u{306e}\u{540d}\u{524d}", 6).as_deref(), Some("\u{65e5}\u{672c}\u{2026}"), "a wide letter is two cells");
        let found = table(&format!("a\n{}\n", "z".repeat(900)));
        assert_eq!(found.cell(0, 0).len(), 900, "the tip has all of what is under the bound");
        assert_eq!(fit(found.cell(0, 0), found.widths[0]).map(|cut| cut.chars().count()), Some(COLUMN_MOST));
    }

    #[test]
    fn a_cut_never_tears_a_letter_whatever_text_it_is_given() {
        hostile::each_cut(12, |text, width| {
            if let Some(cut) = fit(text, width) {
                assert!(cut.ends_with(ELLIPSIS), "{cut:?}");
                assert!(width_of(&cut) <= width.max(1), "{cut:?} in {width}");
                assert!(text.starts_with(cut.trim_end_matches(ELLIPSIS)), "a cut is the start of the text: {cut:?}");
            }
            let csv = format!("h,{}\n{text},\"{text}\"\n{text}\n", text.replace('"', "'"));
            let _ = table(&csv);
        });
    }

    #[test]
    fn a_cell_of_five_megabytes_is_cut_where_it_is_read_and_costs_a_read() {
        let giant = "x".repeat(5 << 20);
        let started = std::time::Instant::now();
        let found = table(&format!("a,b\n{giant},1\n2,3\n"));
        assert!(started.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(5)), "{:?}", started.elapsed());
        assert_eq!(rows(&found)[1], vec!["2", "3"], "the row after it is where it should be");
        let cell = found.cell(0, 0);
        assert_eq!(cell.chars().count(), CELL_KEEP);
        assert!(cell.ends_with(ELLIPSIS));
        // The same inside quotes, with doubled quotes in it.
        let quoted = format!("\"{}\"", "q\"\"".repeat(2 << 20));
        let found = table(&format!("a,b\n{quoted},1\n2,3\n"));
        assert_eq!(found.rows.len(), 2);
        assert_eq!(found.cell(0, 0).chars().count(), CELL_KEEP);
        assert!(found.cell(0, 0).starts_with("q\"q\""), "{:?}", &found.cell(0, 0)[..8]);
    }

    #[test]
    fn a_line_of_a_hundred_thousand_delimiters_keeps_fifty_cells_and_counts_the_rest() {
        let line = ",".repeat(100_000);
        let found = table(&format!("a,b\n{line}\n1,2\n"));
        assert_eq!(found.rows[0].len(), MOST_COLUMNS);
        assert_eq!((found.columns, found.more_columns), (MOST_COLUMNS, 100_001 - MOST_COLUMNS));
        assert_eq!(found.rows.len(), 2);
        let tabs = "\t".repeat(100_000);
        let found = table_of(&format!("a\tb\n{tabs}\n"), true, Delimiter::Tab);
        assert_eq!(found.more_columns, 100_001 - MOST_COLUMNS);
    }

    #[test]
    fn a_quote_that_never_closes_is_a_letter_in_a_file_that_is_whole_and_a_cut_row_in_one_that_is_not() {
        let text = "a,b\n\"unclosed,1\nnext,2\nlast,3\n";
        let found = table(text);
        assert_eq!(found.rows.len(), 3, "read again with the quote as a letter, every row is there");
        assert_eq!(found.cell(0, 0), "\"unclosed");
        let found = table_of(text, false, Delimiter::Comma);
        assert_eq!(rows(&found), vec![vec!["a", "b"]], "a cut file lets go of the row that ended inside a quote, and what is left is one row");
        let found = table_of("a,b\n1,2\n\"cut", false, Delimiter::Comma);
        assert_eq!(rows(&found), vec![vec!["1", "2"]]);
        // A file of only a quote is not a panic.
        for tiny in ["\"", "\"\"", "\"\"\"", ",\"", "\"\n", "a,\"b", "\r", "\n\n", ""] {
            let _ = table(tiny);
            let _ = table_of(tiny, false, Delimiter::Tab);
        }
    }

    #[test]
    fn bytes_that_are_not_utf8_are_shown_with_the_replacement_character() {
        let mut bytes = b"name,note\nann,caf".to_vec();
        bytes.extend_from_slice(&[0xe9, 0xff, 0xfe]);
        bytes.extend_from_slice(b"\nbob,ok\n");
        let found = table_of_bytes(&bytes, bytes.len() as u64, Delimiter::Comma);
        assert_eq!(found.cell(0, 1), "caf\u{fffd}\u{fffd}\u{fffd}");
        assert_eq!(found.cell(1, 1), "ok");
        assert!(found.whole);
        // Every byte value, in every place of a file: no panic.
        let all: Vec<u8> = (1..=255u8).collect();
        let _ = table_of_bytes(&all, 255, Delimiter::Comma);
        let _ = table_of_bytes(&[b'"', 0xff, b'"', b',', 0xc3], 5, Delimiter::Tab);
    }

    #[test]
    fn the_head_of_a_big_file_lets_go_of_the_row_it_ends_in_and_says_it_is_not_whole() {
        let bytes = b"a,b\n1,2\n3,4\n5,";
        let found = table_of_bytes(bytes, 100, Delimiter::Comma);
        assert!(!found.whole);
        assert_eq!(rows(&found), vec![vec!["1", "2"], vec!["3", "4"]]);
        let whole = table_of_bytes(bytes, bytes.len() as u64, Delimiter::Comma);
        assert!(whole.whole);
        assert_eq!(whole.rows.len(), 3);
    }

    #[test]
    fn a_file_is_read_by_its_head_and_a_pipe_a_folder_and_a_path_out_of_the_folder_are_not_read() {
        let dir = std::env::temp_dir().join(format!("cursio-table-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.csv"), "x,y\n1,2\n").unwrap();
        std::fs::write(dir.join("bin.csv"), b"x,y\n\0\0\n").unwrap();
        let (size, bytes) = read_head(&dir, "a.csv", READ_MOST).unwrap();
        assert_eq!((size, bytes.as_deref()), (8, Some(&b"x,y\n1,2\n"[..])));
        let (size, bytes) = read_head(&dir, "a.csv", 3).unwrap();
        assert_eq!((size, bytes.as_deref()), (8, Some(&b"x,y"[..])), "no more than asked is read");
        assert_eq!(read_head(&dir, "bin.csv", READ_MOST).unwrap().1, None, "a zero byte makes it not text");
        assert_eq!(read_head(&dir, "sub", READ_MOST).unwrap_err(), "It is not a file.");
        assert!(read_head(&dir, "../a.csv", READ_MOST).is_err());
        assert!(read_head(&dir, "/etc/hosts", READ_MOST).is_err());
        assert!(read_head(&dir, "", READ_MOST).is_err());
        assert!(read_head(&dir, "missing.csv", READ_MOST).unwrap_err().starts_with("It cannot be read: "));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_bytes_of_a_file_are_read_whatever_they_are_and_by_the_same_rules() {
        let dir = std::env::temp_dir().join(format!("cursio-table-bytes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.pdf"), b"%PDF-1.4\n\0\0\x01\xff").unwrap();
        let (size, bytes) = read_bytes(&dir, "a.pdf", 1 << 20).unwrap();
        assert_eq!((size, bytes), (13, b"%PDF-1.4\n\0\0\x01\xff".to_vec()), "zero bytes and bytes that are not UTF-8 are kept");
        let (size, bytes) = read_bytes(&dir, "a.pdf", 5).unwrap();
        assert_eq!((size, bytes), (13, b"%PDF-".to_vec()), "no more than asked is read, and the size is the file's");
        assert_eq!(read_bytes(&dir, "sub", 10).unwrap_err(), "It is not a file.");
        assert_eq!(read_bytes(&dir, "../a.pdf", 10).unwrap_err(), "That is not a file of the project.");
        assert!(read_bytes(&dir, "missing.pdf", 10).unwrap_err().starts_with("It cannot be read: "));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

// A table that Windows wrote in UTF-16 is read as the text search reads it.
#[cfg(test)]
#[path = "table_file_utf16_tests.rs"]
mod table_file_utf16_tests;
