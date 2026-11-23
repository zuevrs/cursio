//! A long command that is still being written or run is followed, as an editor keeps the head of the block it is in at the top of its window: the card of the
//! command shows the line that is being written, the last one, with the loops and conditions that enclose it pinned over it (the `for`, `while`, `until`, `select`,
//! `if` or `case` that its `done`, `fi` or `esac` has not closed yet, and a `{` that no `}` has), so that a person who looks at the middle of a script of fifty lines
//! knows which loop the line is in. The first lines of a script are known to the person by then; a command that is over is cut at its head as it always was.

use std::cell::RefCell;

/// How many of the enclosing lines are pinned over the line that is followed, at the most. Where a script nests deeper the nearest ones are kept.
const MOST_PINNED: usize = 2;
/// A command at work of this many bytes or more is read once for as long as its words stay as they are (`rows`). Its card is set on every frame, and to find the blocks that the last
/// line of a script of ten thousand lines stands in all of them are read: 3 ms of a frame of 16 for a script that nobody changes while it runs. Under this the read takes a tenth of a
/// millisecond and is let be.
const MEMO_FROM: usize = 8 * 1024;
/// A command of more bytes than this is read on every frame as it was: a copy of it would be the biggest thing that the window keeps for the sake of one card.
const MEMO_TO: usize = 2 * 1024 * 1024;
/// How many commands are kept, the ones whose cards were set last: the commands at work in the Thread that are in sight together.
const MEMO_KEPT: usize = 4;

/// What was read of one command: its words as they were (the card is set again from the same words until they change), the room it was read for, and its rows.
struct Memo {
    raw: String,
    most: usize,
    rows: Vec<Row>,
}

thread_local! {
    /// The commands read last, newest first. A window is one thread, so the list is the window's own.
    static MEMO: RefCell<Vec<Memo>> = const { RefCell::new(Vec::new()) };
    /// How many times a command was read to its end, for the test that says it is read once.
    #[cfg(test)]
    static READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// One row of what the card shows of a command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Row {
    /// A line of the command as it was written: its place among the lines (the first is 0) and its words.
    Line(usize, String),
    /// Lines that are left out.
    Gap,
}

/// The rows that the card of a command shows: all of its lines when there are no more than `most`; else, for a command that is over, the first `most` lines and a
/// gap, and, for one that is at work (`following`), the last line that has words with the lines it stands in pinned over it, in no more than `most` rows.
pub(super) fn rows(raw: &str, most: usize, following: bool) -> Vec<Row> {
    if !following || !(MEMO_FROM..=MEMO_TO).contains(&raw.len()) {
        return read(raw, most, following);
    }
    // The rows are the words' and the room's alone, so rows that were read for the same words are the same rows: the compare of two texts is a copy of memory (13 microseconds for a
    // script of ten thousand lines), the read of the blocks in them is not.
    if let Some(kept) = MEMO.with_borrow_mut(|kept| {
        let at = kept.iter().position(|memo| memo.most == most && memo.raw == raw)?;
        let memo = kept.remove(at);
        let rows = memo.rows.clone();
        kept.insert(0, memo);
        Some(rows)
    }) {
        return kept;
    }
    let rows = read(raw, most, following);
    MEMO.with_borrow_mut(|kept| {
        kept.insert(0, Memo { raw: raw.to_string(), most, rows: rows.clone() });
        kept.truncate(MEMO_KEPT);
    });
    rows
}

/// `rows`, read from the words, with no memory of what was read before.
fn read(raw: &str, most: usize, following: bool) -> Vec<Row> {
    #[cfg(test)]
    READS.with(|reads| reads.set(reads.get() + 1));
    let lines: Vec<&str> = raw.lines().map(str::trim_end).skip_while(|line| line.trim().is_empty()).collect();
    let line = |at: usize| Row::Line(at, lines[at].to_string());
    if lines.len() <= most {
        return (0..lines.len()).map(line).collect();
    }
    if !following {
        let mut head: Vec<Row> = (0..most).map(line).collect();
        head.push(Row::Gap);
        return head;
    }
    follow(&lines, most)
}

/// The lines of the card as they are drawn: the command's first line after the prompt `$ ` where it is shown, and a lone ellipsis for lines that are left out.
pub(super) fn card_lines(raw: &str, most: usize, following: bool) -> Vec<String> {
    rows(raw, most, following)
        .into_iter()
        .map(|row| match row {
            Row::Line(0, text) => format!("$ {text}"),
            Row::Line(_, text) => text,
            Row::Gap => "\u{2026}".to_string(),
        })
        .collect()
}

/// The last line that has words, in the longest window of lines that fits with the pinned lines over it: the nearest blocks that stand open at that line and whose
/// head is not among the lines of the window already. A gap marks the lines that are left out between the pinned ones (or the top) and the window.
fn follow(lines: &[&str], most: usize) -> Vec<Row> {
    let end = lines.iter().rposition(|line| !line.trim().is_empty()).map_or(lines.len(), |last| last + 1);
    let Some(current) = end.checked_sub(1) else { return Vec::new() };
    let mut pins = open_blocks(&lines[..current]);
    let dropped = pins.len().saturating_sub(MOST_PINNED);
    pins.drain(..dropped);
    for window in (1..=most).rev() {
        let start = end.saturating_sub(window);
        let pinned: Vec<usize> = pins.iter().copied().filter(|at| *at < start).collect();
        let gap = start > pinned.last().map_or(0, |at| at + 1);
        if pinned.len() + usize::from(gap) + (end - start) <= most {
            let mut shown: Vec<Row> = pinned.iter().map(|at| Row::Line(*at, lines[*at].to_string())).collect();
            if gap {
                shown.push(Row::Gap);
            }
            shown.extend((start..end).map(|at| Row::Line(at, lines[at].to_string())));
            return shown;
        }
    }
    vec![Row::Line(current, lines[current].to_string())]
}

/// The places of the lines whose blocks are still open at the end of `lines`, outermost first: a `for`, `while`, `until`, `select`, `if` or `case` that no `done`, `fi` or
/// `esac` has closed, and a `{` that no `}` has. A word counts only where a command may begin (the start of a line, after `;`, `|`, `&`, `(` or `)`, and after the words
/// `if`, `while`, `until`, `then`, `do`, `else` and `elif`), so `echo done` is no end of a loop; what is in quotes, in a comment or in the body of a here-document is not read.
fn open_blocks(lines: &[&str]) -> Vec<usize> {
    let mut open: Vec<usize> = Vec::new();
    let mut quote: Option<char> = None;
    let mut heredoc: Option<Heredoc> = None;
    for (at, line) in lines.iter().enumerate() {
        let line: &str = if at == 0 { script_head(line) } else { line };
        if let Some((end, tabs)) = heredoc.clone() {
            let said: &str = if tabs { line.trim_start_matches('\t') } else { line };
            if said == end.as_str() {
                heredoc = None;
            }
            continue;
        }
        let (words, body) = words_of(line, &mut quote);
        for (word, begins) in words {
            match word.as_str() {
                "if" | "for" | "while" | "until" | "select" | "case" if begins => open.push(at),
                "fi" | "done" | "esac" if begins => {
                    open.pop();
                }
                "{" => open.push(at),
                "}" if begins => {
                    open.pop();
                }
                _ => {}
            }
        }
        heredoc = body;
    }
    open
}

/// The first line of a command with the shell that it hands its script to taken off its head (`/bin/zsh -lc '` and the quote), so that the script is read and not the quote
/// round all of it. A line that does not begin so is as it is.
fn script_head(line: &str) -> &str {
    let Some((program, after)) = line.trim_start().split_once(char::is_whitespace) else { return line };
    if !matches!(crate::os_paths::last_part(program), "sh" | "bash" | "zsh" | "dash" | "ksh") {
        return line;
    }
    let Some((flags, script)) = after.trim_start().split_once(char::is_whitespace) else { return line };
    if !flags.starts_with('-') || !flags.contains('c') {
        return line;
    }
    script.trim_start().strip_prefix(['\'', '"']).unwrap_or(line)
}

/// A word of a line of shell with whether a command may begin at it.
type Word = (String, bool);

/// The here-document that a line opens: the word that ends it, and whether tabs may come before that word (`<<-`).
type Heredoc = (String, bool);

/// A word that ended: it goes into `words` with whether a command may begin at it, and where a command may begin after it depends on what it is. A word that had a quote
/// or a backslash in it is marked, so that it is never the keyword that it spells.
fn end_word(words: &mut Vec<Word>, word: &mut String, quoted: &mut bool, begins: &mut bool) {
    if word.is_empty() && !*quoted {
        return;
    }
    let said = if *quoted { format!("\u{0}{word}") } else { word.clone() };
    word.clear();
    let next = !*quoted && matches!(said.as_str(), "if" | "while" | "until" | "elif" | "then" | "do" | "else" | "!" | "{" | "time");
    words.push((said, *begins));
    *begins = next;
    *quoted = false;
}

/// The words of one line of shell, each with whether a command may begin at it, and the here-document that the line opens (its end word, and whether tabs may
/// come before that word: `<<-`). `quote` is the quote that is open at the start of the line and is left as it is open at its end, for a string may run over lines.
fn words_of(line: &str, quote: &mut Option<char>) -> (Vec<Word>, Option<Heredoc>) {
    let mut words: Vec<Word> = Vec::new();
    let mut body = None;
    let (mut word, mut quoted, mut begins) = (String::new(), false, true);
    let chars: Vec<char> = line.chars().collect();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if let Some(open) = *quote {
            if c == '\\' && open == '"' {
                at += 2;
                continue;
            }
            if c == open {
                *quote = None;
            }
            at += 1;
            continue;
        }
        match c {
            '\\' => {
                quoted = true;
                at += 2;
                continue;
            }
            '\'' | '"' => {
                quoted = true;
                *quote = Some(c);
            }
            '#' if word.is_empty() && !quoted => break,
            ' ' | '\t' => end_word(&mut words, &mut word, &mut quoted, &mut begins),
            ';' | '|' | '&' | '(' | ')' => {
                end_word(&mut words, &mut word, &mut quoted, &mut begins);
                begins = true;
            }
            // `<<<` is a string handed to a program, and no here-document.
            '<' if chars.get(at + 1) == Some(&'<') && chars.get(at + 2) == Some(&'<') => {
                at += 3;
                continue;
            }
            '<' if chars.get(at + 1) == Some(&'<') => {
                end_word(&mut words, &mut word, &mut quoted, &mut begins);
                let mut next = at + 2;
                let tabs = chars.get(next) == Some(&'-');
                if tabs {
                    next += 1;
                }
                while chars.get(next).is_some_and(|c| *c == ' ' || *c == '\t') {
                    next += 1;
                }
                // The end word begins like a name or is quoted: `1 << 3` is a shift of a number, and no here-document.
                if chars.get(next).is_some_and(|c| c.is_alphabetic() || matches!(*c, '_' | '\'' | '"' | '\\')) {
                    let end: String = chars[next..]
                        .iter()
                        .take_while(|c| !c.is_whitespace() && !matches!(**c, ';' | '|' | '&' | '(' | ')' | '<' | '>'))
                        .filter(|c| !matches!(**c, '\'' | '"' | '\\'))
                        .collect();
                    if !end.is_empty() {
                        body = Some((end, tabs));
                    }
                }
                at += 2;
                continue;
            }
            _ => word.push(c),
        }
        at += 1;
    }
    end_word(&mut words, &mut word, &mut quoted, &mut begins);
    (words, body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(lines: usize) -> String {
        (0..lines).map(|at| format!("echo line {at}")).collect::<Vec<_>>().join("\n")
    }

    fn texts(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|row| match row {
                Row::Line(_, text) => text.clone(),
                Row::Gap => "...".to_string(),
            })
            .collect()
    }

    #[test]
    fn a_command_that_is_over_is_cut_at_its_head_and_one_that_is_short_is_whole() {
        let long = script(40);
        let shown = rows(&long, 6, false);
        assert_eq!(shown.len(), 7, "six lines and the gap: {shown:?}");
        assert_eq!(shown[0], Row::Line(0, "echo line 0".to_string()));
        assert_eq!(shown[5], Row::Line(5, "echo line 5".to_string()));
        assert_eq!(shown[6], Row::Gap);
        assert_eq!(rows(&script(6), 6, false).len(), 6, "six lines are no more than six");
        assert_eq!(rows(&script(6), 6, true), rows(&script(6), 6, false), "and a short command is the same followed or not");
        assert_eq!(card_lines(&script(2), 6, false), ["$ echo line 0", "echo line 1"], "the first line has the prompt");
    }

    #[test]
    fn a_command_at_work_shows_the_line_that_is_being_written_with_the_lines_before_it() {
        let long = script(40);
        let shown = rows(&long, 6, true);
        assert!(shown.len() <= 6, "no more than the card holds: {shown:?}");
        assert_eq!(shown.last(), Some(&Row::Line(39, "echo line 39".to_string())), "the last line is on the bottom");
        assert_eq!(shown[0], Row::Gap, "lines are left out above it");
        // The line that is being written moves the window as the command grows.
        let grown = rows(&script(41), 6, true);
        assert_eq!(grown.last(), Some(&Row::Line(40, "echo line 40".to_string())));
        // Blank lines at the end are no line that is being written.
        let trailing = format!("{long}\n\n   \n");
        assert_eq!(rows(&trailing, 6, true), shown);
        // The prompt is the first line's, and it is not on a window that does not hold it.
        assert!(card_lines(&long, 6, true).iter().all(|line| !line.starts_with("$ ")));
    }

    #[test]
    fn the_loops_and_conditions_that_enclose_the_line_are_pinned_over_it() {
        let mut lines = vec!["set -e".to_string(), "for f in *.rs; do".to_string(), "  if [ -s \"$f\" ]; then".to_string()];
        lines.extend((0..30).map(|at| format!("    echo step {at}")));
        let text = lines.join("\n");
        let shown = rows(&text, 6, true);
        let said = texts(&shown);
        assert_eq!(said[0], "for f in *.rs; do", "the loop is pinned first: {said:?}");
        assert_eq!(said[1], "  if [ -s \"$f\" ]; then", "and the condition inside it second: {said:?}");
        assert_eq!(said[2], "...", "with a gap before the lines that follow");
        assert_eq!(said.last().unwrap(), "    echo step 29");
        assert!(shown.len() <= 6);
        // A block that is closed before the line is not pinned.
        let closed = format!("{}\n  fi\ndone\n{}", lines.join("\n"), script(20));
        let said = texts(&rows(&closed, 6, true));
        assert!(said.iter().all(|line| !line.contains("for f in") && !line.contains("if [")), "{said:?}");
        // Where the head of the block is in the window already it is not pinned again.
        let near = ["echo a", "echo b", "echo c", "for i in 1 2 3; do", "  echo d", "  echo e", "  echo f", "  echo g"].join("\n");
        let said = texts(&rows(&near, 6, true));
        assert_eq!(said.iter().filter(|line| line.contains("for i in")).count(), 1, "the head that is in the window is not pinned over it again: {said:?}");
        assert_eq!(said.last().unwrap(), "  echo g");
    }

    #[test]
    fn the_nearest_two_blocks_are_pinned_where_a_script_nests_deeper() {
        let mut lines = vec!["for a in 1; do".to_string(), "while true; do".to_string(), "case $x in".to_string(), "if true; then".to_string()];
        lines.extend((0..20).map(|at| format!("echo {at}")));
        let said = texts(&rows(&lines.join("\n"), 6, true));
        assert_eq!(said[..2], ["case $x in", "if true; then"], "{said:?}");
    }

    #[test]
    fn blocks_are_found_by_their_words_where_a_command_may_begin_and_not_in_quotes_comments_or_here_documents() {
        let open = |text: &str| open_blocks(&text.lines().collect::<Vec<_>>());
        assert_eq!(open("for x in a b; do\n  echo $x"), [0]);
        assert_eq!(open("for x in a b; do\n  echo $x\ndone"), Vec::<usize>::new());
        assert_eq!(open("if true; then echo yes; fi"), Vec::<usize>::new(), "opened and closed on the line");
        assert_eq!(open("while read -r line; do\n  if [ -z \"$line\" ]; then\n    continue\n  fi"), [0], "the `if` is closed, the `while` is not");
        assert_eq!(open("case $1 in\n  a) echo a ;;\n  b) echo b ;;"), [0]);
        assert_eq!(open("case $1 in\n  a) echo a ;;\nesac"), Vec::<usize>::new());
        assert_eq!(open("build() {\n  cargo build"), [0], "a function's brace");
        assert_eq!(open("build() {\n  cargo build\n}"), Vec::<usize>::new());
        assert_eq!(open("until false; do\n  sleep 1\n  echo done"), [0], "`done` after `echo` is a word to print");
        assert_eq!(open("echo \"for x in a; do\""), Vec::<usize>::new(), "words in quotes are not blocks");
        assert_eq!(open("echo 'if'\necho \"multi\nline for\"\nfor a in b; do"), [3], "a string that runs over lines is read to its end");
        assert_eq!(open("# for x in a; do\necho hi"), Vec::<usize>::new(), "a comment is not read");
        assert_eq!(open("cat <<EOF\nfor x in a; do\nEOF\nfor y in b; do"), [3], "the body of a here-document is not read");
        assert_eq!(open("cat <<-'END'\n\tif true; then\n\tEND\necho ok"), Vec::<usize>::new(), "an end word with tabs before it, for `<<-`");
        assert_eq!(open("cat <<< \"x\"\nfor y in b; do"), [1], "a string handed to a program opens no here-document");
        assert_eq!(open("n=$(( 1 << 3 ))\nfor y in b; do"), [1], "a shift of a number opens none either");
        assert_eq!(open("for f in x; do echo $f; done; for g in y; do"), [0], "two blocks on a line: the second is open");
    }

    #[test]
    fn a_script_that_a_shell_was_handed_is_read_and_not_the_quote_round_it() {
        let open = |text: &str| open_blocks(&text.lines().collect::<Vec<_>>());
        assert_eq!(open("/bin/zsh -lc 'cd /w && for f in a; do\n  echo $f"), [0], "the loop that is open inside the quotes of the shell");
        assert_eq!(open("bash -c \"if true; then\n  echo yes\""), [0]);
        assert_eq!(open("sudo -c 'for x in a; do\n  true"), Vec::<usize>::new(), "a program that is no shell is not looked into");
    }

    /// A script of `lines` lines, each of about 30 bytes, with a loop that is still open at its end.
    fn long_script(lines: usize) -> String {
        let mut text = String::from("for f in *.rs; do\n");
        text.extend((0..lines).map(|at| format!("  echo step {at:0>6} of the long run\n")));
        text
    }

    fn reads() -> usize {
        READS.with(|reads| reads.get())
    }

    fn forget() {
        MEMO.with_borrow_mut(Vec::clear);
        READS.with(|reads| reads.set(0));
    }

    #[test]
    fn a_long_command_at_work_is_read_once_for_as_long_as_its_words_and_its_room_stay_and_gives_the_rows_of_a_fresh_read() {
        forget();
        let text = long_script(2_000);
        assert!(text.len() >= MEMO_FROM, "the script is one that is kept: {} bytes", text.len());
        let fresh = read(&text, 6, true);
        forget();
        let first = rows(&text, 6, true);
        assert_eq!(first, fresh, "the rows are the rows of a read");
        assert_eq!(reads(), 1);
        for _ in 0..50 {
            assert_eq!(rows(&text, 6, true), fresh);
        }
        assert_eq!(reads(), 1, "the frames after the first read nothing");
        // Another room is another read, and both are kept; the words changed by one letter, at the end or in the middle, are read again.
        let wider = rows(&text, 9, true);
        assert_eq!(reads(), 2);
        assert_eq!(wider, read(&text, 9, true));
        forget();
        let _ = rows(&text, 6, true);
        let grown = format!("{text}  echo one more\n");
        assert_eq!(rows(&grown, 6, true), read(&grown, 6, true), "a script that grew is read again");
        assert_eq!(rows(&grown, 6, true).last(), Some(&Row::Line(2_001, "  echo one more".to_string())));
        let mut middle = text.clone().into_bytes();
        let at = middle.len() / 2;
        middle[at] = b'X';
        let middle = String::from_utf8(middle).unwrap();
        let before = reads();
        assert_eq!(rows(&middle, 6, true), read(&middle, 6, true));
        assert_eq!(reads(), before + 2, "one letter in the middle is read again (the second read is the check's own)");
    }

    #[test]
    fn what_is_short_or_over_or_huge_is_never_kept_and_the_list_of_what_is_kept_is_short() {
        forget();
        let short = long_script(10);
        for _ in 0..3 {
            let _ = rows(&short, 6, true);
        }
        assert_eq!(reads(), 3, "a script that is read in a tenth of a millisecond is read each time");
        let over = long_script(2_000);
        forget();
        for _ in 0..3 {
            let _ = rows(&over, 6, false);
        }
        assert_eq!(reads(), 3, "a command that is over is cut at its head and not kept");
        forget();
        let huge = "x".repeat(MEMO_TO + 1);
        for _ in 0..2 {
            let _ = rows(&huge, 6, true);
        }
        assert_eq!(reads(), 2, "nor is one that is bigger than the most that is kept");
        forget();
        let scripts: Vec<String> = (0..MEMO_KEPT + 2).map(|at| long_script(1_000 + at)).collect();
        for script in &scripts {
            let _ = rows(script, 6, true);
        }
        assert_eq!(reads(), scripts.len());
        assert_eq!(MEMO.with_borrow(Vec::len), MEMO_KEPT, "only the last ones are kept");
        let _ = rows(scripts.last().unwrap(), 6, true);
        assert_eq!(reads(), scripts.len(), "the last one is still there");
        let _ = rows(&scripts[0], 6, true);
        assert_eq!(reads(), scripts.len() + 1, "the first one was let go of");
    }
}
