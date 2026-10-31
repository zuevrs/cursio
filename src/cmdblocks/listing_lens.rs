//! The listing lens (`OutputLens::Listing`): what `ls -l`, `ls -m`, `eza -l --git` and `lsd -l` printed, read as the table it is, with a
//! name, a size, a date and, where the program said it, a git status, each in a column of its own. It reads the TEXT of the block and
//! nothing else (no program is run again), and it reads a shape only when every line of the text is that shape: a text that has one line
//! it does not know is no listing, and the window says `not a listing I know` and shows nothing (`parse` says `None`).
//!
//! The three long forms differ in where the date stands and what the words before it are, so a line is read from its date: the date is
//! the first run of words, after the permissions and the first column, that is a date in one of the forms the programs print; the size is
//! then the word before it (`ls`, `lsd`), or the one after the permissions (`eza`, whose date has the day first), and the name is all that
//! follows, blanks and all.

use unicode_width::UnicodeWidthStr as _;

/// What the window says when the block is none of the listings.
pub const NOT_A_LISTING: &str = "not a listing I know";

/// The most rows that are read. A listing of more is not read at all.
pub const MOST_ROWS: usize = 20_000;

/// The most bytes of text that are read.
pub const MOST_BYTES: usize = 4 << 20;

/// A name of more chars than this is shown with its middle left out (`graphemes::middle`): the table keeps its columns.
pub const MOST_NAME: usize = 48;

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const SIZE_UNITS: [&str; 10] = ["B", "KB", "MB", "GB", "TB", "KiB", "MiB", "GiB", "TiB", "PiB"];

/// One line of a listing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    /// The name as the program wrote it (a link keeps its ` -> target`).
    pub name: String,
    /// The size as the program wrote it (`1234`, `1.2K`, `1.2 KB`, `-`), or nothing where the shape has none.
    pub size: String,
    /// The date as the program wrote it (`Oct 30 12:01`, `30 Oct 12:01`, `2025-10-30 12:01`), or nothing.
    pub date: String,
    /// The two letters of the git status that `eza --git` puts before the name (`-M`: not staged, modified), or nothing.
    pub git: String,
    /// The permissions begin with `d`.
    pub dir: bool,
}

/// The rows of a block, in the order the program wrote them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    pub rows: Vec<Row>,
}

fn all_digits(word: &str) -> bool {
    !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit())
}

fn is_day(word: &str) -> bool {
    (1..=2).contains(&word.len()) && all_digits(word)
}

fn is_year(word: &str) -> bool {
    word.len() == 4 && all_digits(word)
}

/// `12:01` or `12:01:11`: hours below 24, minutes below 60, seconds below 61.
fn is_clock(word: &str) -> bool {
    let parts: Vec<&str> = word.split(':').collect();
    (parts.len() == 2 || parts.len() == 3)
        && parts.iter().zip([24, 60, 61]).all(|(part, limit)| part.len() == 2 && all_digits(part) && part.parse::<u32>().is_ok_and(|n| n < limit))
}

/// `2025-10-30`.
fn is_iso_day(word: &str) -> bool {
    let parts: Vec<&str> = word.split('-').collect();
    parts.len() == 3 && parts[0].len() == 4 && parts[1].len() == 2 && parts[2].len() == 2 && parts.iter().all(|part| all_digits(part))
}

/// The permissions of `ls` (`-rw-r--r--`, `drwxr-xr-x@`) or of `eza` and `lsd` (`.rw-r--r--`): a kind, nine of `rwx-` and the like, and
/// the mark of an extended attribute or an access list after them, which `ls` and `eza` write.
fn is_perms(word: &str) -> bool {
    let bytes = word.as_bytes();
    if !word.is_ascii() || !(bytes.len() == 10 || bytes.len() == 11) {
        return false;
    }
    b"-.dlcbps".contains(&bytes[0]) && bytes[1..10].iter().all(|b| b"rwxsStT-".contains(b)) && bytes.get(10).is_none_or(|b| b"@+.".contains(b))
}

/// The two letters of a git status of `eza --git`: `-` for nothing and `N` new, `M` modified, `D` deleted, `R` renamed, `T` its type changed,
/// `I` ignored, `U` in conflict, one for the index and one for the folder.
fn is_git(word: &str) -> bool {
    word.chars().count() == 2 && word.chars().all(|c| "-NMDRTIU".contains(c))
}

/// How many words from `at` are a date in one of the forms the programs print, and none when they are not one.
/// `Oct 30 12:01` and `Oct  3  2025` (`ls`), `30 Oct 12:01` (`eza`), `2025-10-30 12:01` (`--time-style=long-iso`), and
/// `Thu Oct 30 12:01:11 2025` (`lsd`).
fn date_len(words: &[&str], at: usize) -> usize {
    let word = |k: usize| words.get(at + k).copied().unwrap_or("");
    // A month and a day, in either order (`Oct 30`, `30 Oct`), and then a clock or a year.
    let month_and_day = (MONTHS.contains(&word(0)) && is_day(word(1))) || (is_day(word(0)) && MONTHS.contains(&word(1)));
    if month_and_day && (is_clock(word(2)) || is_year(word(2))) {
        3
    } else if is_iso_day(word(0)) && is_clock(word(1)) {
        2
    } else if WEEKDAYS.contains(&word(0)) && MONTHS.contains(&word(1)) && is_day(word(2)) && is_clock(word(3)) && is_year(word(4)) {
        5
    } else {
        0
    }
}

/// The first `count` words of `line`, and the rest of it from the next word on, its own blanks kept: the name of a file may have some.
fn split_words(line: &str, count: usize) -> Option<(Vec<&str>, &str)> {
    let mut words = Vec::with_capacity(count);
    let mut rest = line.trim_start();
    for _ in 0..count {
        let end = rest.find(char::is_whitespace)?;
        words.push(&rest[..end]);
        rest = rest[end..].trim_start();
    }
    (!rest.is_empty()).then_some((words, rest))
}

/// A name with the picture that `eza --icons` and `lsd` put before it taken off: a char of the private use area, and a blank.
fn without_icon(name: &str) -> &str {
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(c), Some(' ')) if ('\u{e000}'..='\u{f8ff}').contains(&c) || u32::from(c) >= 0xf0000 => &name[c.len_utf8() + 1..],
        _ => name,
    }
}

/// A line of a long listing, or `None` when it is none of the three forms.
fn long_row(line: &str) -> Option<Row> {
    let words: Vec<&str> = line.split_whitespace().take(12).collect();
    let perms = words.first().copied().filter(|word| is_perms(word))?;
    // After the permissions and one column more, the first place that a date begins at.
    let at = (2..=8).find(|&at| date_len(&words, at) > 0)?;
    let count = date_len(&words, at);
    let day_first = is_day(words[at]) && count == 3;
    let size = if day_first {
        // `eza`: the size is the column after the permissions.
        words[1].to_string()
    } else if at >= 4 && SIZE_UNITS.contains(&words[at - 1]) {
        // `lsd`: a number and its unit.
        format!("{} {}", words[at - 2], words[at - 1])
    } else {
        words[at - 1].to_string()
    };
    let (fields, rest) = split_words(line, at + count)?;
    let date = fields[at..].join(" ");
    // `eza --git` puts two letters before the name, in every row.
    let (git, name) = match rest.split_once(char::is_whitespace) {
        Some((first, after)) if day_first && is_git(first) && !after.trim_start().is_empty() => (first.to_string(), after.trim_start()),
        _ => (String::new(), rest),
    };
    Some(Row { name: without_icon(name).to_string(), size, date, git, dir: perms.starts_with('d') })
}

/// `total 24` of `ls -l`, which says how many blocks the folder takes and is no row.
fn is_total(line: &str) -> bool {
    line.strip_prefix("total ").is_some_and(|rest| rest.trim().chars().next().is_some_and(|c| c.is_ascii_digit()))
}

/// The rows of a long listing: every line is one, but for the blank ones, the `total N` of `ls` and the heading of `eza --header`.
fn long_rows(text: &str) -> Option<Vec<Row>> {
    let mut rows = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("Permissions ") || is_total(line) {
            continue;
        }
        rows.push(long_row(line)?);
        if rows.len() > MOST_ROWS {
            return None;
        }
    }
    (!rows.is_empty()).then_some(rows)
}

/// The rows of `ls -m`: the names, one after the other, divided by a comma and a blank, a line that is full ending in the comma. A text
/// with one name has nothing to be told from a word, so it is none.
fn comma_rows(text: &str) -> Option<Vec<Row>> {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    let (last, full) = lines.split_last()?;
    if full.iter().any(|line| !line.ends_with(',')) {
        return None;
    }
    let mut joined = full.join(" ");
    if !joined.is_empty() {
        joined.push(' ');
    }
    joined.push_str(last);
    let names: Vec<&str> = joined.split(", ").map(|name| name.trim().trim_end_matches(',')).collect();
    if names.len() < 2 || names.len() > MOST_ROWS || names.iter().any(|name| name.is_empty()) {
        return None;
    }
    Some(names.into_iter().map(|name| Row { name: name.to_string(), ..Row::default() }).collect())
}

/// The table that the text of a block makes, or `None` when it is no listing the lens knows: a line that is none of the long forms and a
/// text that is not names with commas between them, more rows than `MOST_ROWS`, or more bytes than `MOST_BYTES`.
pub fn parse(text: &str) -> Option<Table> {
    if text.len() > MOST_BYTES {
        return None;
    }
    let rows = long_rows(text).or_else(|| comma_rows(text))?;
    Some(Table { rows })
}

/// `text` in `width` cells, put to the left or to the right: by cells, as a wide letter takes two, and not by `char`s.
fn padded(text: &str, width: usize, right: bool) -> String {
    let room = width.saturating_sub(text.width());
    if right { format!("{}{text}", " ".repeat(room)) } else { format!("{text}{}", " ".repeat(room)) }
}

/// The widest of the cells and of the heading over them, in cells.
fn widest<'a>(heading: &str, cells: impl Iterator<Item = &'a str>) -> usize {
    cells.map(|cell| cell.width()).chain(std::iter::once(heading.width())).max().unwrap_or(0)
}

impl Table {
    /// The name of a row as it is shown: a folder has a slash after it, and a name that is long has its middle left out.
    fn shown_name(row: &Row) -> String {
        let name = if row.dir && !row.name.ends_with('/') { format!("{}/", row.name) } else { row.name.clone() };
        crate::graphemes::middle(&name, MOST_NAME)
    }

    /// The table as text: a line of headings and a line for each row, the name first, the size at the right of its column, then the date and
    /// the git status. A column that no row says anything in is not there.
    pub fn text(&self) -> String {
        let size = self.rows.iter().any(|row| !row.size.is_empty());
        let date = self.rows.iter().any(|row| !row.date.is_empty());
        let git = self.rows.iter().any(|row| !row.git.is_empty());
        let names: Vec<String> = self.rows.iter().map(Self::shown_name).collect();
        let name_width = widest("NAME", names.iter().map(String::as_str));
        let size_width = widest("SIZE", self.rows.iter().map(|row| row.size.as_str()));
        let date_width = widest("MODIFIED", self.rows.iter().map(|row| row.date.as_str()));
        let mut lines = Vec::with_capacity(self.rows.len() + 1);
        let line = |name: &str, row_size: &str, row_date: &str, row_git: &str| {
            let mut line = padded(name, name_width, false);
            if size {
                line.push_str("  ");
                line.push_str(&padded(row_size, size_width, true));
            }
            if date {
                line.push_str("  ");
                line.push_str(&padded(row_date, date_width, false));
            }
            if git {
                line.push_str("  ");
                line.push_str(row_git);
            }
            line.trim_end().to_string()
        };
        lines.push(line("NAME", "SIZE", "MODIFIED", "GIT"));
        for (row, name) in self.rows.iter().zip(&names) {
            lines.push(line(name, &row.size, &row.date, &row.git));
        }
        lines.join("\n")
    }
}

/// `table` (what `Table::text` made) as it is laid over a block of `block_rows` rows. A table is a heading and a line for each file, and a
/// listing with no line of its own over its files (`lsd` and `eza` without `--header` print none; `ls -l` has its `total` line) is one line
/// shorter than its table: that table gives up its heading, so that it ends where its block does and covers no line under it. A table of any
/// other length is laid whole.
pub fn fitted(table: &str, block_rows: usize) -> &str {
    match table.split_once('\n') {
        Some((_, files)) if table.lines().count() == block_rows + 1 => files,
        _ => table,
    }
}
