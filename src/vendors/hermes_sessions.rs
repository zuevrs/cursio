//! The sessions that Hermes's own screen began, read off the table that `hermes sessions list --source cli` prints.
//!
//! `session/list` of its protocol lists only the sessions that a protocol run began (SEEN on 0.23.2, `FACTS_2.md` points 4 and 5), so the Sessions panel left out every session that a person had in
//! its screen. The program prints those as a table, `Title  Workspace  Last Active  ID`: the title is a dash until Hermes has made one (a few seconds after the first reply), the Workspace is the BASENAME of
//! the folder and not its path, the Last Active is words (`just now`, `6h ago`) and the ID is the whole `local-<64 hex>` that `hermes --resume` and a Thread's `session/load` both take (both SEEN to go back
//! to such a session). The table is read by COLUMN: the places where the words of the header begin say where each cell begins, because a title has spaces, arrows and bars in it and a folder has spaces
//! too. A line that does not read cleanly (a cell that ran over its column, an id that is cut, a footer) is left out and counted, and the rows that do are shown: nothing here is guessed.
//!
//! Only the folder's NAME is known, so a session is the project's when its Workspace is the name of the project's folder. Two folders of one name are not told apart by what Hermes prints.

use crate::asked::Said;
use std::io::Read;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

/// How long the program has to print its table, at most. It is run in the background, after the protocol's own list was asked, and a start of it is a second or two on a warm home.
/// The asker's own time is not to be run over by it: what is left of that time is what the program has when that is less (`room_for_the_table`).
const WITHIN: Duration = Duration::from_secs(8);

/// How long a program that did not end in its time is given to end by the request before it is killed (`run`).
const ENDING: Duration = Duration::from_secs(2);

/// The least time that is worth a start of the program: its start alone is a second or two, so a table that is asked for less than this is not asked for.
const LEAST: Duration = Duration::from_secs(1);

/// How many sessions of one folder are asked for (`--limit`).
const MOST_ROWS: &str = "60";

/// The most that is read of what the program prints.
const MOST_PRINTED: u64 = 1 << 20;

/// The most of a title that is kept.
const MOST_TITLE: usize = 200;

// ---- the table ------------------------------------------------------------------------------------------------------------------------

/// One session of the table, as it was printed.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Row {
    pub id: String,
    /// None for a dash: the title is not made yet.
    pub title: Option<String>,
    pub workspace: String,
    /// Seconds since 1970 of the last thing in it, from the words of the Last Active column; none for words that are not read as a time.
    pub at: Option<u64>,
}

/// What a table came to: the rows that read cleanly, and how many lines were left out because they did not.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Table {
    pub rows: Vec<Row>,
    pub left_out: usize,
}

/// Where the cells begin, counted in characters (Hermes pads by characters, and a title has wide letters in it), from the line of the header.
struct Columns {
    title: usize,
    workspace: usize,
    active: usize,
    id: usize,
}

fn columns_of(line: &str) -> Option<Columns> {
    let chars: Vec<char> = line.chars().collect();
    let find = |word: &str, from: usize| -> Option<usize> {
        let word: Vec<char> = word.chars().collect();
        (from..chars.len()).find(|&at| chars.get(at..at + word.len()).is_some_and(|window| window == word.as_slice()))
    };
    let title = chars.iter().position(|ch| !ch.is_whitespace())?;
    if chars.get(title..title + 5)? != ['T', 'i', 't', 'l', 'e'] {
        return None;
    }
    let workspace = find("Workspace", title + 5)?;
    let active = find("Last Active", workspace + "Workspace".len())?;
    let id = find("ID", active + "Last Active".len())?;
    Some(Columns { title, workspace, active, id })
}

/// Whether a line is the rule under the header: nothing but dashes and the like.
fn is_rule(line: &str) -> bool {
    let marks = line.chars().filter(|ch| !ch.is_whitespace()).count();
    marks >= 3 && line.chars().all(|ch| ch.is_whitespace() || matches!(ch, '\u{2500}' | '\u{2501}' | '\u{2550}' | '\u{2504}' | '-' | '=' | '_' | '+'))
}

/// The words of a session's id as Hermes prints them: whole, one word, and no shorter than a cut id would be (the banner shows eight characters, and an id that is eight is not one to go back by).
fn valid_id(id: &str) -> bool {
    id.len() >= 16 && id.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | ':'))
}

/// The title that a cell says: none for a dash or for nothing; the characters that a line cannot hold and the ones that turn it round are left out, a line or paragraph separator is a blank
/// (as `wire::tidy` makes it), and a long one is cut at a whole character cluster.
fn title_of(cell: &str) -> Option<String> {
    let cleaned: String = cell
        .chars()
        .filter(|ch| !ch.is_control() && !crate::wire::is_turning(*ch))
        .map(|ch| if matches!(ch, '\u{2028}' | '\u{2029}') { ' ' } else { ch })
        .collect();
    let cleaned = cleaned.trim();
    if cleaned.is_empty() || cleaned.chars().all(|ch| matches!(ch, '\u{2014}' | '\u{2013}' | '-')) {
        return None;
    }
    Some(crate::graphemes::head(cleaned, MOST_TITLE).to_string())
}

/// Seconds since 1970 for the words of the Last Active column, at `now`: `just now`, `5m ago`, `6h ago`, `3d ago`, `2w ago`, `3 days ago`, `yesterday` and a day (`2026-11-01`). None for other words.
fn time_of(words: &str, now: u64) -> Option<u64> {
    let words = words.trim();
    let ago = |secs: u64| Some(now.saturating_sub(secs));
    if words.eq_ignore_ascii_case("just now") {
        return ago(0);
    }
    if words.eq_ignore_ascii_case("yesterday") {
        // Between one and two days ago: the middle of it.
        return ago(36 * 3600);
    }
    if let Some(rest) = words.strip_suffix(" ago") {
        let digits = rest.find(|ch: char| !ch.is_ascii_digit()).filter(|at| *at > 0)?;
        let (count, unit) = rest.split_at(digits);
        let unit_secs: u64 = match unit.trim().to_ascii_lowercase().as_str() {
            "s" | "sec" | "secs" | "second" | "seconds" => 1,
            "m" | "min" | "mins" | "minute" | "minutes" => 60,
            "h" | "hr" | "hrs" | "hour" | "hours" => 3600,
            "d" | "day" | "days" => 86_400,
            "w" | "wk" | "wks" | "week" | "weeks" => 604_800,
            "mo" | "month" | "months" => 2_592_000,
            "y" | "yr" | "yrs" | "year" | "years" => 31_536_000,
            _ => return None,
        };
        return ago(count.parse::<u64>().ok()?.checked_mul(unit_secs)?);
    }
    let is_day = words.len() == 10 && words.bytes().enumerate().all(|(at, byte)| if matches!(at, 4 | 7) { byte == b'-' } else { byte.is_ascii_digit() });
    if is_day {
        return crate::acp::seconds_of(words).and_then(|secs| u64::try_from(secs).ok());
    }
    None
}

/// The characters of a line, and where each run of characters with no space in it begins and ends.
fn tokens_of(chars: &[char]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut start = None;
    for (at, ch) in chars.iter().enumerate() {
        match (ch.is_whitespace(), start) {
            (false, None) => start = Some(at),
            (true, Some(from)) => {
                found.push((from, at));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(from) = start {
        found.push((from, chars.len()));
    }
    found
}

/// What lies in the characters `from` to `to` of a line, without the space around it.
fn cell(chars: &[char], from: usize, to: usize) -> String {
    let to = to.min(chars.len());
    if from >= to { String::new() } else { chars[from..to].iter().collect::<String>().trim().to_string() }
}

/// Whether a cell can begin at the character `at`: the one before it is a gap, or there is none. A cell that ran over its column has no gap before the next one.
fn on_gap(chars: &[char], at: usize) -> bool {
    at == 0 || chars.get(at - 1).is_none_or(|ch| ch.is_whitespace())
}

/// One row of the table, or none for a line that does not read cleanly. Two ways to read a line, in this order. First the cells are where the header puts them; that read is kept when the words of its
/// Last Active column are a time that is known. Then, for a cell that ran over its column (a long folder name pushes the rest to the right): the id is the last word and the time is the words before
/// it that read as one; the title is where the header put it, and the workspace is what lies between the title's column and the time. A title that ran over its own column cannot be told from the
/// workspace, so such a line is left out when it shows (the workspace it makes is not the folder's name). A line with a time in words that are not known is kept by the first way, with no time.
fn row_of(line: &str, columns: &Columns, now: u64) -> Option<Row> {
    let chars: Vec<char> = line.chars().collect();
    let (workspace, active, id) = (columns.workspace, columns.active, columns.id);
    let in_columns = (on_gap(&chars, workspace) && on_gap(&chars, active) && on_gap(&chars, id))
        .then(|| cell(&chars, id, usize::MAX))
        .filter(|identifier| valid_id(identifier))
        .map(|identifier| Row {
            id: identifier,
            title: title_of(&cell(&chars, columns.title, workspace)),
            workspace: cell(&chars, workspace, active),
            at: time_of(&cell(&chars, active, id), now),
        });
    if in_columns.as_ref().is_some_and(|row| row.at.is_some()) {
        return in_columns;
    }
    from_the_right(&chars, columns, now).or(in_columns)
}

/// The second way to read a line (`row_of`).
fn from_the_right(chars: &[char], columns: &Columns, now: u64) -> Option<Row> {
    let workspace = columns.workspace;
    let tokens = tokens_of(chars);
    let &(last, _) = tokens.last()?;
    let identifier = cell(chars, last, usize::MAX);
    if !valid_id(&identifier) || !on_gap(chars, workspace) {
        return None;
    }
    for take in (1..=3).rev() {
        let Some(&(first, _)) = tokens.len().checked_sub(take + 1).and_then(|at| tokens.get(at)) else { continue };
        let Some(at) = time_of(&cell(chars, first, last), now) else { continue };
        if first <= workspace {
            return None;
        }
        return Some(Row { id: identifier, title: title_of(&cell(chars, columns.title, workspace)), workspace: cell(chars, workspace, first), at: Some(at) });
    }
    None
}

/// The characters of the colour that a program may put in what it prints, taken out.
fn without_escapes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// What the table says. An error in words when the text is no table of sessions: no header that has the four names in their order. A program that has no sessions says so in a line
/// (or in nothing), and that is a table of none.
pub(crate) fn parse(text: &str, now: u64) -> Result<Table, String> {
    let text = without_escapes(text);
    let lines: Vec<&str> = text.lines().collect();
    let Some(head) = lines.iter().position(|line| columns_of(line).is_some()) else {
        let said = text.trim();
        return if said.is_empty() || said.to_lowercase().contains("no sessions") {
            Ok(Table { rows: Vec::new(), left_out: 0 })
        } else {
            Err("what it printed is not a table of sessions".to_string())
        };
    };
    let Some(columns) = columns_of(lines[head]) else { return Err("what it printed is not a table of sessions".to_string()) };
    let mut table = Table { rows: Vec::new(), left_out: 0 };
    for line in &lines[head + 1..] {
        if line.trim().is_empty() || is_rule(line) {
            continue;
        }
        match row_of(line, &columns, now) {
            Some(row) => table.rows.push(row),
            None => table.left_out += 1,
        }
    }
    Ok(table)
}

// ---- asking ---------------------------------------------------------------------------------------------------------------------------

/// Runs the program and gives what it printed as text, or why it did not: it has `within` to end, and what is still there after that is ended with what it started.
fn run(program: &Path, args: &[&str], within: Duration) -> Result<String, String> {
    let mut command = crate::os_exec::command(program);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    // The program is looked for where a terminal would, and the agent is given that PATH too: a window that was opened from the Dock does not have it.
    if let Ok(path) = std::env::join_paths(crate::agents::search_dirs()) {
        command.env("PATH", path);
    }
    crate::os_process::own_group(&mut command);
    let mut child = command.spawn().map_err(|error| crate::io_words::why(&error))?;
    let pid = child.id() as crate::os_process::Pid;
    let pipe = child.stdout.take();
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(pipe) = pipe {
            let _ = pipe.take(MOST_PRINTED).read_to_end(&mut bytes);
        }
        bytes
    });
    let began = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {}
            Err(_) => break None,
        }
        if began.elapsed() >= within {
            let _ = crate::os_process::terminate(pid);
            let until = Instant::now() + ENDING;
            while Instant::now() < until && matches!(child.try_wait(), Ok(None)) {
                std::thread::sleep(Duration::from_millis(20));
            }
            let _ = crate::os_process::kill_hard_group(pid);
            #[cfg(windows)]
            let _ = child.kill();
            let _ = child.wait();
            let _ = reader.join();
            return Err("it did not answer in time".to_string());
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    let bytes = reader.join().unwrap_or_default();
    if status.and_then(|status| status.code()) != Some(0) {
        return Err("it did not end well".to_string());
    }
    Ok(crate::acp::program_text(&bytes))
}

/// The sessions of the folder `root` that Hermes's screen began, as the program `program` prints them at `now`: the rows whose Workspace is the name of the folder. Nothing for a folder with no name,
/// for a program that cannot be run, that does not answer in `within`, that ends badly, or whose words are no table; a line that does not read is left out and the rest stand.
pub(crate) fn screen_sessions_in(program: &Path, root: &Path, now: u64, within: Duration) -> Vec<Said> {
    let Some(name) = root.file_name().and_then(|name| name.to_str()).filter(|name| !name.is_empty()) else { return Vec::new() };
    let Ok(printed) = run(program, &["sessions", "list", "--source", "cli", "--limit", MOST_ROWS, "--workspace", name], within) else { return Vec::new() };
    let Ok(table) = parse(&printed, now) else { return Vec::new() };
    let mut found: Vec<Said> = Vec::new();
    for row in table.rows.into_iter().filter(|row| row.workspace == name) {
        if found.iter().any(|known| known.id == row.id) {
            continue;
        }
        found.push(Said { agent: String::new(), id: row.id, cwd: root.to_string_lossy().into_owned(), title: row.title, at: row.at });
    }
    found
}

/// How long the table may take when `left` of the time that the asker was given is still there: `WITHIN` at most, and less the time that the program is given to end after its
/// own (`ENDING`), so that the table ends with the asker's time and not after it. None when that is under `LEAST`: a start that cannot print anything is not made. The table comes
/// after the protocol's own list, which may have used all of the asker's time, and before this a screen of Hermes could hold its pane for `WITHIN` and the end of the program on top.
pub(crate) fn room_for_the_table(left: Duration) -> Option<Duration> {
    let within = left.checked_sub(ENDING)?.min(WITHIN);
    (within >= LEAST).then_some(within)
}

/// What an answer of `session/list` for the folder `root` leaves out, put into it: the sessions that Hermes's screen began. `argv` is the command line that the asker runs for the agent; only Hermes's
/// own program with `acp` after it is asked this (a wrapper, an alias or a package runner that stands in its place is not asked a question of Hermes's), and a session that the protocol listed is not added twice.
/// `left` is what remains of the time that the asker was given once the protocol had answered: the table has no more of it than `room_for_the_table` says, and none when that is not enough.
pub(crate) fn add_screen_sessions(said: &mut Vec<Said>, argv: &[String], root: &Path, left: Duration) {
    let [program, acp, ..] = argv else { return };
    if acp != "acp" || !matches!(crate::os_paths::last_part(program), "hermes" | "hermes.exe") {
        return;
    }
    let Some(within) = room_for_the_table(left) else { return };
    let Some(found) = crate::agents::way_to(program, &crate::agents::search_dirs()) else { return };
    for session in screen_sessions_in(&found, root, crate::asked::unix_now(), within) {
        if !said.iter().any(|known| known.id == session.id) {
            said.push(session);
        }
    }
}

#[cfg(test)]
mod text_folding_tests;
