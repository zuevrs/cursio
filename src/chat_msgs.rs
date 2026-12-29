//! What a person can do with one message of a conversation (copy it, go back to before it and have its words in the field, begin
//! another session from an answer), and how much of a very long conversation is built at a time. (Quoting is not here: it is done over a
//! selection, in the bar that comes up over it.)
//!
//! The window's side (the small buttons in the corner of his message and under an answer, the row that shows earlier messages) is in `chat_ui`. What is decided here is
//! plain data and plain functions, so that it is tested without a window: which of the actions a message has in the state the
//! conversation is in, what it says as plain text and as Markdown, the quote, and how the window of rows moves when earlier ones are
//! asked for.

use crate::chat::{ChatLog, How, Item};
use std::ops::Range;

// ---- what can be done with a message ------------------------------------------------------------

/// One thing that a person can do with a message. The order is the order of the buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    /// Put its words on the clipboard.
    Copy,
    /// Go back to before this message: the chat and the files of the turn are taken back, and what the user said (and the files that went
    /// with it) is put in the field, to change it and say it as a new turn. The agent's own history is not rewritten.
    Revert,
    /// Begin another session from this answer, in a tab of its own.
    Fork,
    /// Say a message that waits for its turn now: the agent is asked to stop, and this goes first.
    SendNow,
    /// Ask another agent to read this turn (`chat_ui::reviewer`): the button is the window's to add under the last answer of a turn that is over and changed
    /// something, since what it offers is the window's to know (which agents are ready), so `actions` never lists it.
    Review,
    /// Quote an answer of a side into the Thread's own field, as a draft to edit and send (`chat_ui::side`): the button is the window's to add, under a
    /// finished answer in the card of a side and only while the Thread is at rest, so `actions` never lists it.
    AddToThread,
}

impl Action {
    /// The name by which a script finds the button: `msg-{name}-{row}`.
    pub fn name(self) -> &'static str {
        match self {
            Action::Copy => "copy",
            Action::Revert => "revert",
            Action::Fork => "fork",
            Action::SendNow => "send-now",
            Action::Review => "review",
            Action::AddToThread => "add-to-thread",
        }
    }

    /// What the button is, in a word or two, for its tip.
    pub fn label(self) -> &'static str {
        match self {
            Action::Copy => tr!("Copy"),
            // The arrow cuts the Thread back to this message: "Go back to here" (T3-10). Taking FILES back is `Undo`; the action keeps its name `revert` for scripts.
            Action::Revert => tr!("Go back to here"),
            Action::Fork => tr!("Fork from here"),
            Action::SendNow => tr!("Send now"),
            Action::Review => tr!("Ask an agent to review\u{2026}"),
            Action::AddToThread => tr!("Add to the Thread"),
        }
    }

    /// A line more for the tip: what it does, and where that is not what it seems to be.
    pub fn about(self) -> Option<&'static str> {
        match self {
            Action::Copy => None,
            Action::Revert => None,
            Action::Fork => Some(tr!("Branch a new Thread seeded up to this turn")),
            Action::SendNow => Some(tr!("Ask the agent to stop, and say this first. The others stay queued")),
            Action::Review => Some(tr!("Another agent reads this turn, and only reads")),
            Action::AddToThread => None,
        }
    }

    /// The line for the tip as the session of this Thread would do the move: a branch or a way back that is made from a summary says so before it is pressed
    /// (`chat_branch::Way`), and the agent's own ways say what `about` always said. Where the window has no way to tell (a view with no window round it), `about`.
    pub fn about_in(self, ways: Option<&crate::chat_branch::Ways>) -> Option<&'static str> {
        use crate::chat_branch::Way;
        let Some(ways) = ways else { return self.about() };
        match self {
            Action::Fork => match ways.fork {
                Ok(way @ Way::Summary) => way.fork_note(),
                _ => self.about(),
            },
            Action::Revert => ways.back.ok().and_then(Way::back_note),
            _ => self.about(),
        }
    }
}

/// The state of the conversation, as far as what is offered goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Now {
    /// The agent is up and what is said to it is heard.
    pub open: bool,
    /// The agent is at work, or a question waits: what is said now waits for its turn, behind it.
    pub busy: bool,
    /// The agent says that it can fork a session.
    pub can_fork: bool,
}

impl Now {
    pub fn of(log: &ChatLog) -> Now {
        // A fork is of a session that is known by its id: the agent says which once it has one. What it said it can do counts while its session is up (`chat_branch::Session::of`).
        let session = crate::chat_branch::Session::of(log);
        Now { open: session.open, busy: session.busy, can_fork: session.forks && session.named }
    }
}

/// Whether the item at `at` is of the turn that goes on: it came after what the user said last, and the agent is at work. What is
/// said in such a turn is still changing, so no new session is forked from it yet.
pub fn in_flight(log: &ChatLog, at: usize) -> bool {
    log.working.is_some() && at >= log.turn_start()
}

/// Whether the item at `at` is the message that the turn which goes on answers (b3262): what the user said last that was not made to wait, while the agent is at work. The
/// messages that were said after it and wait for their turn are not it, and no message of an earlier turn is.
pub fn turn_runs(log: &ChatLog, at: usize) -> bool {
    log.working.is_some() && at + 1 == log.turn_start() && matches!(log.items.get(at), Some(Item::User { queued: false, .. }))
}

/// What can be done with this item in this state, in the order of the buttons. A message that waits for its turn can be said now and copied,
/// and has its own way to be taken back; a message that has no words (files alone) can only be taken back; what is no message
/// (a tool, a plan, the end of a turn) has nothing. His message is never forked from: the session that is begun from a turn is the one that
/// ends in the agent's answer, and the button for it is under the answer.
pub fn actions(item: &Item, in_flight: bool, now: Now) -> Vec<Action> {
    let mut out = Vec::new();
    match item {
        Item::User { text, queued, files } => {
            let words = !text.trim().is_empty();
            // A message that waits can be said now, once the agent is up to hear it: that is its first button.
            if *queued && now.open {
                out.push(Action::SendNow);
            }
            if words {
                out.push(Action::Copy);
            }
            if *queued {
                return out;
            }
            // Taken back while the agent works, the words would be put in the field to wait behind a turn that is going on: it is not offered then.
            if now.open && !now.busy && (words || !files.is_empty()) {
                out.push(Action::Revert);
            }
        }
        Item::Said(text) if !text.trim().is_empty() => {
            out.push(Action::Copy);
            // A branch is not made while a turn goes on, whichever answer it is under: the window answers that press with "is at work" (`fork_pane_from`), so it is not offered then,
            // as the arrow back is not (above).
            if !in_flight && now.open && !now.busy && now.can_fork {
                out.push(Action::Fork);
            }
        }
        _ => {}
    }
    out
}

// ---- what a message says ------------------------------------------------------------------------

/// What a message says as plain words: what a person types is plain already; the agent's Markdown has its marks taken off. A prompt that another agent sent has its mark in front of its
/// words (`control::tagged`), which the window does not show (the head says who sent it), so it is left off here as well.
pub fn plain(item: &Item) -> Option<String> {
    match item {
        Item::User { text, .. } if !text.trim().is_empty() => Some(crate::control::untagged(text).map_or(crate::assistant_rooms::transcript::visible(text), |sender| sender.words).to_string()),
        Item::Said(text) if !text.trim().is_empty() => Some(plain_of(text)),
        _ => None,
    }
}

/// What Copy puts on the clipboard for a message: its plain words.
pub fn copy_text(item: &Item) -> Option<String> {
    plain(item)
}

/// What `Copy as Markdown` puts on the clipboard for a message: the Markdown that the agent wrote, with none of its marks taken off. Only what the agent said has this second form;
/// what a person types is plain already, so his message has the one.
pub fn copy_markdown(item: &Item) -> Option<&str> {
    match item {
        Item::Said(text) if !text.trim().is_empty() => Some(text.as_str()),
        _ => None,
    }
}

/// The two ways a message goes to the clipboard: as the words that the window shows (Copy, everywhere it is offered) and as the Markdown that the agent wrote (the second line
/// of the message's menu).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyForm {
    Words,
    Markdown,
}

/// What the message puts on the clipboard in `form`: none where it has no such form.
pub fn copy_in(item: &Item, form: CopyForm) -> Option<String> {
    match form {
        CopyForm::Words => copy_text(item),
        CopyForm::Markdown => copy_markdown(item).map(str::to_string),
    }
}

/// Markdown as the words that it shows: the marks of headings, emphasis, inline code, links and quotes are taken off, the lines of a
/// block of code stay as they are (its fences go), the cells of a table are set apart by a tab and the rule under its head goes. A mark
/// that has no partner is a character like another (`snake_case`, `2 * 3`), and a list keeps its markers. Where the window draws less than what was written, so
/// does this: the line under a heading (`===`), a hard break (`\` at the end of a line), the definition of a link that a reference names and the title of a link, a
/// comment, the tags that only give a look (`<kbd>`, `<sub>`, `<b>`, `<summary>`), and a table that has no pipe at the start of its rows.
pub fn plain_of(markdown: &str) -> String {
    plain_with(markdown, false)
}

/// The words of Markdown as the window draws them, for a find that lights them there and counts the places: `plain_of`, but the address that follows the words of a link is left off, for
/// the window draws the words and not where they go.
pub fn plain_seen(markdown: &str) -> String {
    plain_with(markdown, true)
}

fn plain_with(markdown: &str, hide_destinations: bool) -> String {
    let markdown = crate::chat_ui::with_leading_pipes(markdown);
    let mut refs = Refs::of(&markdown);
    refs.hide_destinations = hide_destinations;
    let mut out = String::with_capacity(markdown.len());
    let mut first_line = true;
    let mut fence: Option<(char, usize)> = None;
    // How many lines of a table came one right after the other before this line, and how many cells the first of them has: the line under the head is the one of dashes that says how the columns lean,
    // and only there. A row of a table whose cells are dashes (`| - | - |`) is a row of words anywhere else in it.
    let (mut table_run, mut head_width) = (0usize, 0usize);
    // Whether the line before was a line of a paragraph, which a line of `=` under it makes a heading, and whether a comment that began on an earlier line is still open.
    let (mut paragraph, mut in_comment) = (false, false);
    let mut lines = markdown.lines().peekable();
    let mut seen = 0usize;
    while let Some(line) = lines.next() {
        let at = seen;
        seen += 1;
        if let Some((mark, size)) = fence {
            // A fence is shut by a line of the same mark, as long as the one that opened it, and nothing else.
            if crate::code_fence::closes(line, mark, size) {
                fence = None;
            } else {
                if !first_line {
                    out.push('\n');
                }
                first_line = false;
                out.push_str(line.trim_end());
            }
            continue;
        }
        if let Some(opened) = crate::code_fence::open(line) {
            fence = Some((opened.mark, opened.size));
            table_run = 0;
            paragraph = false;
            continue;
        }
        let was_in_comment = in_comment;
        let uncommented = without_comments(line, &mut in_comment);
        if uncommented.trim().is_empty() && (was_in_comment || uncommented.len() != line.len()) {
            // A line that is only a comment, or is inside one, draws nothing, not even a gap.
            continue;
        }
        let line = uncommented.as_ref();
        let body = line.trim_start();
        let indent = &line[..line.len() - body.len()];
        let body = body.trim_end();
        if is_rule(body) {
            table_run = 0;
            paragraph = false;
            continue;
        }
        if paragraph && indent.len() <= 3 && is_setext_underline(body) {
            // The line under a paragraph that is only `=` makes it a heading, and is no words of it.
            paragraph = false;
            continue;
        }
        if is_fold_tag(body) {
            // The lines that open and shut a fold (`<details>`, `</details>`) are no words; its summary and what is under it are.
            paragraph = false;
            continue;
        }
        if refs.is_definition_line(at) {
            // What a reference names is told where it stands, and the window draws nothing for the line that tells it.
            table_run = 0;
            paragraph = false;
            continue;
        }
        let heading = heading_text(body);
        let was_quoted = body.starts_with('>');
        let body = heading.unwrap_or(body);
        let body = unquote(body);
        let next_is_rule = lines.peek().is_some_and(|next| is_table_rule(next.trim()));
        let cells = table_cells(body, table_run > 0 || next_is_rule);
        let is_dashes = match &cells {
            Some(cells) => table_run == 1 && cells.len() == head_width && cells.iter().all(|cell| is_rule_cell(cell)),
            None => is_table_rule(body),
        };
        if is_dashes {
            table_run = if cells.is_some() { table_run + 1 } else { 0 };
            continue;
        }
        if !first_line {
            out.push('\n');
        }
        first_line = false;
        match cells {
            Some(cells) => {
                paragraph = false;
                if table_run == 0 {
                    head_width = cells.len();
                }
                table_run += 1;
                for (i, cell) in cells.iter().enumerate() {
                    if i > 0 {
                        out.push('\t');
                    }
                    // A line break in a cell is a space: the cell stays one cell of its row.
                    let from = out.len();
                    inline_into_with(&mut out, cell, &refs);
                    if out[from..].contains('\n') {
                        let words = out.split_off(from).replace('\n', " ");
                        out.push_str(&words);
                    }
                }
            }
            None => {
                table_run = 0;
                // What a line is that the next line may be the underline of: not a heading, a quote, an item of a list, nor blank.
                paragraph = heading.is_none() && !was_quoted && !body.is_empty() && !is_item(body);
                // A backslash at the end of a line, when words go on under it, is a break of the line: it is the break, and not a character of the words.
                let body = match lines.peek() {
                    Some(next) if heading.is_none() && !next.trim().is_empty() => hard_break(body).unwrap_or(body),
                    _ => body,
                };
                out.push_str(indent);
                inline_into_with(&mut out, body, &refs);
            }
        }
    }
    trimmed(out)
}

/// The words with the blank lines before them and the blanks after them taken off: the first line keeps the room it was written with, as every line after it does (a message that begins with an indented
/// line, a block of code or a list that is inside another, is not pulled to the left in its first line only).
fn trimmed(out: String) -> String {
    let end = out.trim_end().len();
    let start = out[..end].char_indices().find(|(_, ch)| !ch.is_whitespace()).map_or(end, |(at, _)| out[..at].rfind('\n').map_or(0, |newline| newline + 1));
    if start == 0 && end == out.len() { out } else { out[start..end].to_string() }
}

/// `---`, `***` or `___` alone on a line, spaces allowed between.
fn is_rule(line: &str) -> bool {
    let mut marks = line.chars().filter(|c| !c.is_whitespace());
    let Some(first) = marks.next().filter(|c| matches!(c, '-' | '*' | '_')) else {
        return false;
    };
    let mut count = 1usize;
    for ch in marks {
        if ch != first {
            return false;
        }
        count += 1;
    }
    count >= 3
}

/// The line under the head of a table: `|---|:---:|`.
fn is_table_rule(line: &str) -> bool {
    line.contains('|') && line.contains('-') && line.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t'))
}

/// A line that is only `=` marks: under a line of a paragraph it makes the paragraph a heading, and it is no words of it.
fn is_setext_underline(line: &str) -> bool {
    !line.is_empty() && line.chars().all(|c| c == '=')
}

/// A line that begins an item of a list: a bullet, or a number and a stop, and then a space.
fn is_item(line: &str) -> bool {
    let mut chars = line.chars();
    match chars.next() {
        Some('-' | '*' | '+') => matches!(chars.next(), Some(' ') | None),
        Some(first) if first.is_ascii_digit() => {
            let digits = 1 + line[1..].bytes().take_while(u8::is_ascii_digit).count();
            digits <= 9 && matches!(line[digits..].chars().next(), Some('.' | ')')) && matches!(line[digits + 1..].chars().next(), Some(' ') | None)
        }
        _ => false,
    }
}

/// The line without the backslash that ends it, when that backslash is a break of the line (an odd number of them end the line: the last one has none before it that takes it, and a pair is one backslash).
fn hard_break(line: &str) -> Option<&str> {
    let bare = line.trim_end_matches('\\');
    ((line.len() - bare.len()) % 2 == 1 && !bare.is_empty()).then(|| &line[..line.len() - 1])
}

/// The tags that open and shut a fold, or a block that a README centres, on a line of their own: they draw nothing, the summary and what is under it are what is shown.
fn is_fold_tag(line: &str) -> bool {
    if !line.starts_with('<') || !line.ends_with('>') {
        return false;
    }
    let name = line[1..line.len() - 1].trim_start_matches('/').split_whitespace().next().unwrap_or("").to_ascii_lowercase();
    matches!(name.as_str(), "details" | "summary" | "div" | "center" | "p") && !line[1..line.len() - 1].contains('<')
}

/// The line without the comments of HTML in it (`<!-- a note -->`, which the window does not draw), and whether a comment goes on past its end (`open` is that, before the line and after it). A `<!--` that has a
/// piece of code open before it on the line (a backtick that is not shut) is words.
fn without_comments<'a>(line: &'a str, open: &mut bool) -> std::borrow::Cow<'a, str> {
    if !*open && !line.contains("<!--") {
        return std::borrow::Cow::Borrowed(line);
    }
    let (mut out, mut rest, mut ticks) = (String::new(), line, 0usize);
    loop {
        if *open {
            match rest.find("-->") {
                Some(end) => {
                    rest = &rest[end + 3..];
                    *open = false;
                    continue;
                }
                None => return std::borrow::Cow::Owned(out),
            }
        }
        let Some(begin) = rest.find("<!--") else {
            out.push_str(rest);
            return std::borrow::Cow::Owned(out);
        };
        let kept = &rest[..begin];
        ticks += kept.bytes().filter(|byte| *byte == b'`').count();
        out.push_str(kept);
        if ticks % 2 == 1 {
            // In a piece of code: the mark is words, and the line goes on after it.
            out.push_str("<!--");
        } else {
            *open = true;
        }
        rest = &rest[begin + 4..];
    }
}

/// The words of a heading (`## Title`), without its marks: the hashes that shut it (`## Title ##`) go too, and a hash that is stuck to a word (`C#`) is a letter of it.
fn heading_text(line: &str) -> Option<&str> {
    let marks = line.chars().take_while(|c| *c == '#').count();
    let words = (1..=6).contains(&marks).then(|| line[marks..].strip_prefix(' ')).flatten().map(str::trim)?;
    let bare = words.trim_end_matches('#');
    Some(if bare.len() < words.len() && (bare.is_empty() || bare.ends_with([' ', '\t'])) { bare.trim_end() } else { words })
}

/// A line of a quote (`> words`, `> > words`) without its marks.
fn unquote(mut line: &str) -> &str {
    while let Some(rest) = line.strip_prefix('>') {
        line = rest.strip_prefix(' ').unwrap_or(rest);
    }
    line
}

/// A cell of the line under the head of a table: dashes, with a colon at either end or at both (`---`, `:--`, `:-:`).
fn is_rule_cell(cell: &str) -> bool {
    let dashes = cell.strip_prefix(':').unwrap_or(cell);
    let dashes = dashes.strip_suffix(':').unwrap_or(dashes);
    !dashes.is_empty() && dashes.chars().all(|c| c == '-')
}

/// The cells of a row of a table, when the line is one: it begins with a bar and ends with one that is no part of a cell, or (`open_end`: the line is in a table, or the one under it is the line of
/// dashes) ends with the words of its last cell, as a table may be written. A bar that has a backslash before it (`\|`) is a character of its cell,
/// and the backslash is not (the table says `ls | wc` in the cell that was written `ls \| wc`).
fn table_cells(line: &str, open_end: bool) -> Option<Vec<String>> {
    let mut chars = line.strip_prefix('|')?.chars().peekable();
    let (mut cells, mut cell) = (Vec::new(), String::new());
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                chars.next();
                cell.push('|');
            }
            '|' => cells.push(std::mem::take(&mut cell).trim().to_string()),
            _ => cell.push(c),
        }
    }
    if cell.is_empty() && !cells.is_empty() {
        return Some(cells);
    }
    if open_end && !cell.trim().is_empty() {
        cells.push(cell.trim().to_string());
        return Some(cells);
    }
    None
}

/// One line of Markdown as its words: see `plain_of`.
#[cfg(test)]
fn inline(text: &str) -> String {
    inline_with(text, &Refs::default())
}

fn inline_with(text: &str, refs: &Refs) -> String {
    let mut out = String::with_capacity(text.len());
    inline_into_with(&mut out, text, refs);
    out
}

fn inline_into_with(out: &mut String, text: &str, refs: &Refs) {
    if !text.bytes().any(|b| matches!(b, b'\\' | b'`' | b'!' | b'[' | b'*' | b'_' | b'~' | b'&' | b'<')) {
        out.push_str(text);
        return;
    }
    let chars: Vec<char> = text.chars().collect();
    // The emphasis marks that were taken off and are waited for: the mark and how long its run is.
    let mut open: Vec<(char, usize)> = Vec::new();
    // What is looked for ahead is found once for as many marks as come before it, so that a long line is read in a time that grows
    // with it: the next `]` and `)` (`Ahead`), where the last run that could shut an emphasis is (`last_closing`), and the runs of ticks that
    // could shut a piece of code (`Ticks`, made when the first tick comes).
    let (mut brackets, mut parens) = (Ahead::new(']'), Ahead::new(')'));
    let mut closings: [Option<Option<usize>>; 9] = [None; 9];
    let mut ticks: Option<Ticks> = None;
    // The tags that only give a look and were left off, waiting for their closing tags, and where the last closing tag of each name is (found once, when the first of them is asked about).
    let mut tags: Vec<String> = Vec::new();
    let mut closers: Option<std::collections::HashMap<String, usize>> = None;
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        match c {
            '\\' if chars.get(at + 1).is_some_and(|next| next.is_ascii_punctuation()) => {
                out.push(chars[at + 1]);
                at += 2;
            }
            '`' => {
                let run = run_of(&chars, at);
                // Code is its own words, up to the next run of as many ticks (or the last ones of a longer run: `Ticks::shut`).
                match ticks.get_or_insert_with(|| Ticks::of(&chars)).shut(at + run, run) {
                    Some(close) => {
                        out.extend(&chars[at + run..close]);
                        at = close + run;
                    }
                    None => {
                        out.extend(&chars[at..at + run]);
                        at += run;
                    }
                }
            }
            '!' | '[' => {
                let label_from = if c == '!' && chars.get(at + 1) == Some(&'[') { at + 2 } else if c == '[' { at + 1 } else { 0 };
                let link = (label_from > 0)
                    .then(|| {
                        let close = brackets.find(&chars, label_from)?;
                        let label: String = chars[label_from..close].iter().collect();
                        match chars.get(close + 1) {
                            Some('(') => {
                                let end = parens.find(&chars, close + 2)?;
                                let inside: String = chars[close + 2..end].iter().collect();
                                Some((label, destination(&inside).to_string(), end))
                            }
                            // A link that a reference names (`[a][b]`, `[a][]`) and one that is the name itself (`[a]`) have their address where the reference is told, and none where it is not.
                            Some('[') if !refs.is_empty() => {
                                let second = brackets.find(&chars, close + 2)?;
                                let name: String = chars[close + 2..second].iter().collect();
                                let url = refs.get(if name.trim().is_empty() { &label } else { &name })?;
                                Some((label, url.to_string(), second))
                            }
                            _ if !refs.is_empty() => {
                                let url = refs.get(&label)?;
                                Some((label, url.to_string(), close))
                            }
                            _ => None,
                        }
                    })
                    .flatten();
                match link {
                    Some((label, url, end)) => {
                        let label = inline_with(&label, refs);
                        if url.is_empty() || url == label || refs.hide_destinations {
                            out.push_str(&label);
                        } else {
                            out.push_str(&label);
                            out.push_str(" (");
                            out.push_str(&url);
                            out.push(')');
                        }
                        at = end + 1;
                    }
                    None => {
                        out.push(c);
                        at += 1;
                    }
                }
            }
            '*' | '_' | '~' => {
                let run = run_of(&chars, at);
                // A strike through is two tildes or one.
                let wanted = if c == '~' { run <= 2 } else { run <= 3 };
                let before = at.checked_sub(1).map(|i| chars[i]);
                let after = chars.get(at + run).copied();
                if wanted && open.last() == Some(&(c, run)) && before.is_some_and(|b| !b.is_whitespace()) {
                    // It shuts what was opened.
                    open.pop();
                    at += run;
                } else if wanted
                    && after.is_some_and(|a| !a.is_whitespace())
                    // An underscore inside a word is part of the word.
                    && !(c == '_' && before.is_some_and(|b| b.is_alphanumeric()))
                    && {
                        let slot = match (c, run) {
                            ('*', 1) => 0,
                            ('*', 2) => 1,
                            ('*', 3) => 2,
                            ('_', 1) => 3,
                            ('_', 2) => 4,
                            ('_', 3) => 5,
                            ('~', 1) => 6,
                            ('~', 2) => 7,
                            _ => 8,
                        };
                        closings[slot].get_or_insert_with(|| last_closing(&chars, c, run)).is_some_and(|last| last > at + run)
                    }
                {
                    open.push((c, run));
                    at += run;
                } else {
                    out.extend(&chars[at..at + run]);
                    at += run;
                }
            }
            // The window draws the tag of a line break as one, and an address in angle brackets as a link that is made of the address.
            '<' => {
                if let Some(len) = break_at(&chars[at..]) {
                    out.push('\n');
                    at += len;
                } else if let Some((len, address)) = autolink_at(&chars[at..]) {
                    out.extend(address);
                    at += len;
                } else if let Some(tag) = tag_at(&chars[at..]) {
                    // A tag that only gives a look is not words, where it is a pair: the window draws what is between the two and the tags themselves are left off. A tag that nothing answers is words.
                    let pair = if tag.closing {
                        let place = tags.iter().rposition(|open| *open == tag.name);
                        if let Some(place) = place {
                            tags.truncate(place);
                        }
                        place.is_some()
                    } else {
                        let closers = closers.get_or_insert_with(|| closing_tags(&chars));
                        let answered = closers.get(&tag.name).is_some_and(|last| *last > at);
                        if answered {
                            tags.push(tag.name.clone());
                        }
                        answered
                    };
                    if pair {
                        at += tag.len;
                    } else {
                        out.push('<');
                        at += 1;
                    }
                } else {
                    out.push('<');
                    at += 1;
                }
            }
            // What the window shows for `&lt;` is `<`, and never a mark that opens emphasis again: the character is put out as it is and is not read again.
            '&' => match entity_at(&chars[at..]) {
                Some((decoded, len)) => {
                    out.push(decoded);
                    at += len;
                }
                None => {
                    out.push('&');
                    at += 1;
                }
            },
            _ => {
                out.push(c);
                at += 1;
            }
        }
    }
}

/// The names of the entities that an answer is likely to write, and what each stands for (a no-break space is a space, since what is copied or found is typed again).
const ENTITIES: &[(&str, char)] = &[
    ("amp", '&'),
    ("lt", '<'),
    ("gt", '>'),
    ("quot", '"'),
    ("apos", '\''),
    ("nbsp", ' '),
    ("copy", '\u{a9}'),
    ("reg", '\u{ae}'),
    ("trade", '\u{2122}'),
    ("middot", '\u{b7}'),
    ("bull", '\u{2022}'),
    ("times", '\u{d7}'),
    ("deg", '\u{b0}'),
    ("mdash", '\u{2014}'),
    ("ndash", '\u{2013}'),
    ("hellip", '\u{2026}'),
    ("lsquo", '\u{2018}'),
    ("rsquo", '\u{2019}'),
    ("ldquo", '\u{201c}'),
    ("rdquo", '\u{201d}'),
    ("larr", '\u{2190}'),
    ("rarr", '\u{2192}'),
    ("uarr", '\u{2191}'),
    ("darr", '\u{2193}'),
];

/// The character that the entity that `chars` begins with (`&amp;`, `&#43;`, `&#x2260;`) stands for, and how many characters of the line it takes. An entity that is not one of the common ones, or a number that is
/// no character, is no entity here and stays as it was written. The `;` is looked for within a dozen characters, so that a line of `&` is read in a time that grows with it.
fn entity_at(chars: &[char]) -> Option<(char, usize)> {
    let semi = chars.iter().take(12).position(|c| *c == ';')?;
    let name = &chars[1..semi];
    let decoded = match name {
        ['#', rest @ ..] => {
            let (digits, radix) = match rest {
                ['x' | 'X', hex @ ..] => (hex, 16),
                digits => (digits, 10),
            };
            if digits.is_empty() || digits.len() > 7 || !digits.iter().all(|digit| digit.is_digit(radix)) {
                return None;
            }
            let number = digits.iter().fold(0u32, |number, digit| number * radix + digit.to_digit(radix).unwrap_or(0));
            char::from_u32(number).filter(|c| *c != '\0').map(|c| if c == '\u{a0}' { ' ' } else { c })?
        }
        _ => ENTITIES.iter().find(|(word, _)| word.chars().eq(name.iter().copied())).map(|(_, c)| *c)?,
    };
    Some((decoded, semi + 1))
}

/// The tags that only give a look to the words between them: the window draws the words and leaves the tags off (`H<sub>2</sub>O`, `<kbd>Enter</kbd>`, a fold's `<summary>`, the `<div>` and `<p>` that a README
/// puts round a line, `<h1 align="center">`), and a link's words are what is shown.
const LOOK_TAGS: &[&str] = &[
    "a", "abbr", "b", "bdi", "bdo", "center", "cite", "code", "del", "details", "dfn", "div", "em", "font", "h1", "h2", "h3", "h4", "h5", "h6", "i", "ins", "kbd", "mark", "p", "q", "s", "samp", "small", "span",
    "strike", "strong", "sub", "summary", "sup", "tt", "u", "var",
];

/// A tag of `LOOK_TAGS` that a text has at its start: how many characters it takes, whether it shuts, and its name in small letters.
struct Tag {
    len: usize,
    closing: bool,
    name: String,
}

/// The tag that `chars` begins with, when it is a tag of `LOOK_TAGS` (with attributes, for one that opens; a closing tag has only blanks after its name). A tag longer than a thousand characters is words.
fn tag_at(chars: &[char]) -> Option<Tag> {
    let closing = chars.get(1) == Some(&'/');
    let from = if closing { 2 } else { 1 };
    let name_len = chars.get(from..)?.iter().take(8).take_while(|c| c.is_ascii_alphanumeric()).count();
    if name_len == 0 || !chars[from].is_ascii_alphabetic() {
        return None;
    }
    let name: String = chars[from..from + name_len].iter().map(char::to_ascii_lowercase).collect();
    if !LOOK_TAGS.contains(&name.as_str()) {
        return None;
    }
    let rest = &chars[from + name_len..];
    let end = rest.iter().take(1024).position(|c| matches!(c, '>' | '<'))?;
    let shut = rest[end] == '>' && (end == 0 || rest[0].is_whitespace()) && (!closing || rest[..end].iter().all(|c| c.is_whitespace()));
    shut.then_some(Tag { len: from + name_len + end + 1, closing, name })
}

/// Where the last closing tag of each name of `LOOK_TAGS` is in a line: an opening tag is a pair where one is after it.
fn closing_tags(chars: &[char]) -> std::collections::HashMap<String, usize> {
    let mut last = std::collections::HashMap::new();
    for at in 0..chars.len().saturating_sub(2) {
        if chars[at] == '<'
            && chars[at + 1] == '/'
            && let Some(tag) = tag_at(&chars[at..])
        {
            last.insert(tag.name, at);
        }
    }
    last
}

/// The address in the parentheses of a link, less the title that may follow it (`[a](https://x.y "the title")`): the window keeps a title to show over the link and draws it nowhere in the words. An address in angle brackets
/// may have blanks in it; the parentheses of a link that has no title are its address as they are.
fn destination(inside: &str) -> &str {
    let inside = inside.trim();
    if let Some(rest) = inside.strip_prefix('<')
        && let Some(end) = rest.find('>')
    {
        return &rest[..end];
    }
    match inside.split_once(char::is_whitespace) {
        Some((address, rest)) if titled(rest) => address,
        _ => inside,
    }
}

/// Whether `text` is a title of a link: words in double quotes, in single quotes or in parentheses.
fn titled(text: &str) -> bool {
    let text = text.trim();
    text.len() >= 2 && matches!((text.chars().next(), text.chars().next_back()), (Some('"'), Some('"')) | (Some('\''), Some('\'')) | (Some('('), Some(')')))
}

/// The links that a text names and tells the address of elsewhere (`[docs][d]` with a line `[d]: https://example.com`): the address by the name of each (blanks made one, capitals small), and which lines of
/// the text are the lines that tell. A line that tells is in no code and is not in the middle of a paragraph (it cannot interrupt one), and the first telling of a name is the one that counts.
#[derive(Default)]
struct Refs {
    by_name: std::collections::HashMap<String, String>,
    lines: std::collections::HashSet<usize>,
    /// Whether the words of a link are left alone, with no address after them (`plain_seen`).
    hide_destinations: bool,
}

impl Refs {
    fn of(markdown: &str) -> Refs {
        let mut refs = Refs::default();
        if !markdown.contains("]:") {
            return refs;
        }
        let mut fence: Option<(char, usize)> = None;
        let mut paragraph = false;
        for (at, line) in markdown.lines().enumerate() {
            if let Some((mark, size)) = fence {
                if crate::code_fence::closes(line, mark, size) {
                    fence = None;
                }
                continue;
            }
            if let Some(opened) = crate::code_fence::open(line) {
                fence = Some((opened.mark, opened.size));
                paragraph = false;
                continue;
            }
            match definition(line).filter(|_| !paragraph) {
                Some((name, address)) => {
                    refs.by_name.entry(name).or_insert(address);
                    refs.lines.insert(at);
                }
                None => paragraph = !line.trim().is_empty() && !line.trim_start().starts_with('#'),
            }
        }
        refs
    }

    fn is_empty(&self) -> bool {
        self.by_name.is_empty()
    }

    fn get(&self, name: &str) -> Option<&str> {
        self.by_name.get(&name_of(name)).map(String::as_str)
    }

    fn is_definition_line(&self, at: usize) -> bool {
        self.lines.contains(&at)
    }
}

/// A name of a link as it is compared: the blanks in it made one and the capitals small.
fn name_of(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// The name and the address of a line that tells where a link goes (`[d]: https://example.com "Title"`), with up to three spaces before it. A note of a page (`[^1]: words`) is not one.
fn definition(line: &str) -> Option<(String, String)> {
    let body = line.trim_start_matches(' ');
    if line.len() - body.len() > 3 {
        return None;
    }
    let rest = body.strip_prefix('[')?;
    let close = rest.find(']')?;
    let name = &rest[..close];
    let after = rest[close + 1..].strip_prefix(':')?.trim();
    if name.trim().is_empty() || name.starts_with('^') || name.contains('[') {
        return None;
    }
    let (address, tail) = match after.strip_prefix('<') {
        Some(inner) => {
            let end = inner.find('>')?;
            (&inner[..end], inner[end + 1..].trim())
        }
        None => after.split_once(char::is_whitespace).map_or((after, ""), |(address, tail)| (address, tail.trim())),
    };
    (!address.is_empty() && (tail.is_empty() || titled(tail))).then(|| (name_of(name), address.to_string()))
}

/// How many characters the tag of a line break takes (`<br>`, `<br/>`, `<br />`, in any case) where `chars` begins with one: the window draws it as a line break. Any other tag is words here, as it is to
/// the window where it has no look (`Vec<String>`), and a tag that has one stays as it was written.
fn break_at(chars: &[char]) -> Option<usize> {
    if !chars.get(1).is_some_and(|c| c.eq_ignore_ascii_case(&'b')) {
        return None;
    }
    let head: String = chars.iter().take(6).collect::<String>().to_ascii_lowercase();
    ["<br>", "<br/>", "<br />"].into_iter().find(|tag| head.starts_with(tag)).map(str::len)
}

/// How many characters an address in angle brackets takes (`<https://example.com>`, `<mailto:a@b.c>`) where `chars` begins with one, and the address: the window shows it as a link that is made of the address, with no
/// brackets round it. An address is a scheme of two to thirty-two letters, digits, `+`, `.` or `-` that begins with a letter, a colon, and then no blank, no control character and no `<` up to the `>`.
fn autolink_at(chars: &[char]) -> Option<(usize, &[char])> {
    let scheme = chars[1..].iter().take(33).take_while(|c| c.is_ascii_alphanumeric() || matches!(**c, '+' | '.' | '-')).count();
    if !(2..=32).contains(&scheme) || !chars[1].is_ascii_alphabetic() || chars.get(1 + scheme) != Some(&':') {
        return None;
    }
    let rest = chars[2 + scheme..].iter().take_while(|c| !c.is_whitespace() && !c.is_control() && !matches!(**c, '<' | '>')).count();
    let end = 2 + scheme + rest;
    (chars.get(end) == Some(&'>')).then(|| (end + 1, &chars[1..end]))
}

/// How long the run of `chars[at]` is that begins at `at`.
fn run_of(chars: &[char], at: usize) -> usize {
    chars[at..].iter().take_while(|next| **next == chars[at]).count()
}

/// The runs of ticks of a line: where each begins and how long it is, and the longest of the runs from each one to the end. What is asked of them is
/// the place where a piece of code is shut, which is in the first run after the opening one that has as many ticks, and the answer is found in a step
/// that does not grow with the line: a run that has no later run as long is told at once (b312: the scan that looked at every place after it, and
/// counted the ticks after each, was the square of the length for runs that fall in length).
struct Ticks {
    runs: Vec<(usize, usize)>,
    /// `longest[i]` is the most ticks in any of `runs[i..]`.
    longest: Vec<usize>,
}

impl Ticks {
    fn of(chars: &[char]) -> Ticks {
        let mut runs = Vec::new();
        let mut at = 0;
        while at < chars.len() {
            if chars[at] == '`' {
                let run = run_of(chars, at);
                runs.push((at, run));
                at += run;
            } else {
                at += 1;
            }
        }
        let mut longest = vec![0; runs.len()];
        let mut most = 0;
        for (slot, (_, run)) in longest.iter_mut().zip(&runs).rev() {
            most = most.max(*run);
            *slot = most;
        }
        Ticks { runs, longest }
    }

    /// Where the ticks that shut a piece of code begin, when `size` ticks that end at `from` opened it: the last `size` ticks of the first run after
    /// `from` that has `size` or more (what comes before them in a longer run is the code's), or none when no run after it is long enough. A piece of
    /// code that is shut is read to its end, so the runs that it passes are not asked about again; one that is not shut costs a search, and no more.
    fn shut(&self, from: usize, size: usize) -> Option<usize> {
        let first = self.runs.partition_point(|&(begin, _)| begin < from);
        if self.longest.get(first).is_none_or(|&longest| longest < size) {
            return None;
        }
        let &(begin, run) = self.runs[first..].iter().find(|&&(_, run)| run >= size)?;
        Some(begin + run - size)
    }
}

/// Where the last run of exactly `size` of `mark` begins that has something other than a space before it: what shuts an emphasis. An
/// emphasis that is opened before it has a closing run after it, and one that is opened after it has none, whatever else is in the line.
fn last_closing(chars: &[char], mark: char, size: usize) -> Option<usize> {
    let mut last = None;
    let mut at = 0;
    while at < chars.len() {
        if chars[at] == mark {
            let run = run_of(chars, at);
            if run == size && at > 0 && !chars[at - 1].is_whitespace() {
                last = Some(at);
            }
            at += run;
        } else {
            at += 1;
        }
    }
    last
}

/// Where the next `mark` is, at or after a place, asked for places that only grow: it is looked for once, and not again until the place is
/// past what was found (or at all, when there was none), so that a bracket that nothing answers costs one look in a line and not one for each
/// bracket before it.
struct Ahead {
    mark: char,
    /// The place the last look began at, and what it found.
    seen: Option<(usize, Option<usize>)>,
}

impl Ahead {
    fn new(mark: char) -> Ahead {
        Ahead { mark, seen: None }
    }

    fn find(&mut self, chars: &[char], from: usize) -> Option<usize> {
        if let Some((began, found)) = self.seen
            && from >= began
            && found.is_none_or(|at| from <= at)
        {
            return found;
        }
        let found = (from..chars.len()).find(|&at| chars[at] == self.mark);
        self.seen = Some((from, found));
        found
    }
}

/// A Markdown quote of some words, to be put in the field: every line has its `> `, and a blank line follows, for the answer to be
/// written in.
pub fn quote(words: &str) -> String {
    let words = words.trim_end();
    let mut lines: Vec<String> =
        words.lines().take(MOST_QUOTED).map(|line| if line.trim().is_empty() { ">".to_string() } else { format!("> {line}") }).collect();
    // The field is not made for a megabyte: what is left out is said in a line of the quote.
    let left = words.lines().skip(MOST_QUOTED).count();
    if left > 0 {
        lines.push(tr_n!(left, "> (and {n} more line, not quoted)", "> (and {n} more lines, not quoted)"));
    }
    format!("{}\n\n", lines.join("\n"))
}

/// How many lines of a message a quote holds.
const MOST_QUOTED: usize = 3000;

// ---- how much of a long conversation is built --------------------------------------------------------

/// How many of the last items a long conversation is built from, how many more each press of "Show earlier" adds, and the most that
/// is left out for "Show all" to be offered besides (more than that is a conversation to go through a step at a time).
pub const FIRST: usize = 300;
pub const STEP: usize = 300;
pub const ALL_BELOW: usize = 3000;

/// The items that are built once the person has asked for `step` more than those from `from` on: the same end, and a beginning `step`
/// earlier, as far as there are items.
pub fn window(len: usize, from: usize, step: usize) -> Range<usize> {
    from.saturating_sub(step).min(len)..len
}

/// Where the built items begin when a conversation is shown for the first time (or begins again): `FIRST` from the end, taken back to
/// the start of the turn that this cuts into (a message of the user), so that no turn is shown from the middle, unless that is more than
/// `STEP` back (a turn of thousands of rows is cut where it is). 0 is all of them.
pub fn first_from(items: &[Item]) -> usize {
    let cut = items.len().saturating_sub(FIRST);
    if cut == 0 {
        return 0;
    }
    match items[..=cut].iter().rposition(|item| matches!(item, Item::User { queued: false, .. })) {
        Some(at) if cut - at <= STEP => at,
        _ => cut,
    }
}

/// What stands above the built rows while some of the earlier ones are left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Earlier {
    /// How many rows "Show earlier" adds.
    pub step: usize,
    /// How many are left out.
    pub hidden: usize,
    /// "Show all" is offered too: what is left is more than a step, and not so much that all of it at once is a cost.
    pub all: bool,
}

/// What is above the rows when the first built item is `from`; nothing when all are built.
pub fn earlier(from: usize) -> Option<Earlier> {
    (from > 0).then(|| Earlier { step: from.min(STEP), hidden: from, all: from > STEP && from < ALL_BELOW })
}

impl Earlier {
    /// `Show 300 earlier (1,240 more)`; the last step has no more to say.
    pub fn words(&self) -> String {
        if self.hidden > self.step {
            tr_f!("Show {} earlier ({} more)", crate::diff::thousands(self.step), crate::diff::thousands(self.hidden))
        } else {
            tr_f!("Show {} earlier", crate::diff::thousands(self.step))
        }
    }
}

/// The item that a row of the list shows, when the first built item is `from`: the row above the built ones, while some are left out, is
/// no item.
pub fn item_at(row: usize, from: usize) -> Option<usize> {
    if from == 0 { Some(row) } else { row.checked_sub(1).map(|row| row + from) }
}

/// The row of the list that shows an item, when the first built item is `from`: none for an item that is left out.
pub fn row_of(item: usize, from: usize) -> Option<usize> {
    item.checked_sub(from).map(|built| built + usize::from(from > 0))
}

/// Where a row of the list goes when the first built item moves earlier, from `old_from` to `new_from`: the row that shows the first
/// content row (the one under the row of "Show earlier", which is row 1) is the anchor, and it is what stays where it is looked at, with
/// the new rows above it. A row that is the control itself counts as the first content row.
pub fn row_after(row: usize, old_from: usize, new_from: usize) -> usize {
    let (before, after) = (usize::from(old_from > 0), usize::from(new_from > 0));
    row.saturating_sub(before) + old_from.saturating_sub(new_from) + after
}

// ---- the id of the request that failed ------------------------------------------------------------

/// What the menu of a message of a failed turn has for the id of the request (b3381).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RequestLine {
    /// The service gave an id: the line copies it, with what goes with it (`failure_copy`).
    Copy { text: String },
    /// The service gave none: the line says so in words, and copies nothing.
    NoId,
}

impl RequestLine {
    /// What the line says.
    pub fn words(&self) -> &'static str {
        match self {
            RequestLine::Copy { .. } => tr!(crate::chat_states::words::COPY_REQUEST_ID),
            RequestLine::NoId => tr!("This error has no request ID"),
        }
    }

    /// What a press of the line puts on the clipboard: nothing where there is no id.
    pub fn copies(&self) -> Option<&str> {
        match self {
            RequestLine::Copy { text } => Some(text),
            RequestLine::NoId => None,
        }
    }
}

/// What `Copy request ID` puts on the clipboard (b3381): the id first, so that a paste of the first line is the id; then which agent and when, what the card said of the failure, and what the
/// service said, whole, for the person who sends the id on with what goes with it. All of it has the secrets taken out and the home folder written `~` (`report::shareable`). Where the service gave no id there is no line for
/// one. `raw` is the words of the failed turn as the footer has them, and `at` is the time, in seconds since 1970.
pub fn failure_copy(raw: &str, agent: &str, at: i64) -> String {
    use crate::chat_states::{clean_error_words, extract_request_id, plain_error_with};
    let said = clean_error_words(raw);
    // What the card said of the failure, which names the servers of an agent that has some of its own (`thread_states::reach`).
    let plain = crate::thread_states::reach::named_plain(plain_error_with(raw, None, at), agent);
    let mut lines: Vec<String> = Vec::new();
    lines.extend(extract_request_id(said).map(|id| format!("{}: {id}", tr!("Request ID"))));
    if !agent.trim().is_empty() {
        lines.push(format!("{}: {}", tr!("Agent"), agent.trim()));
    }
    lines.push(format!("{}: {}", tr!("Time"), crate::window_log::stamp(at)));
    lines.push(plain.line.clone());
    // What the service said as it said it and, where the card keeps something else behind its `more` (a start that was given up on), that too; what is already a line is not said twice.
    for part in [said, plain.details.as_str()] {
        if !part.is_empty() && !lines.iter().any(|line| line == part) {
            lines.push(part.to_string());
        }
    }
    crate::report::shareable(&lines.join("\n"))
}

/// The line of the id of the request in the menu of the message at `at` (b3381): for a message of a turn that failed, `Copy request ID` where the service gave an id and the line that says there
/// is none where it did not; no line for a message of a turn that did not fail, or that has not ended. The turn is the one the message is in: from what the person said to the line that
/// ends it, so the id of an earlier turn is not the id of this one. `agent_of` says which agent said the message at an item (`ChatLog::author_of`), and `now` is the time of the copy.
pub fn request_line<'a>(items: &[Item], at: usize, agent_of: impl Fn(usize) -> &'a str, now: i64) -> Option<RequestLine> {
    let mut ended = None;
    for (ix, item) in items.iter().enumerate().skip(at) {
        match item {
            Item::Footer { how: How::Failed, words, .. } => {
                ended = Some(words.as_str());
                break;
            }
            Item::Footer { .. } => break,
            // The next thing the person said, with no line that ends this turn before it: the turn has not ended.
            Item::User { .. } if ix > at => break,
            _ => {}
        }
    }
    let words = ended?;
    let gave_an_id = crate::chat_states::extract_request_id(crate::chat_states::clean_error_words(words)).is_some();
    Some(if gave_an_id { RequestLine::Copy { text: failure_copy(words, agent_of(at), now) } } else { RequestLine::NoId })
}

#[cfg(test)]
mod plain_scan_tests;
#[cfg(test)]
mod request_line_tests;
#[cfg(test)]
mod copied_home_tests;
#[cfg(test)]
mod shapes_tests;
#[cfg(test)]
mod seen_tests;
#[cfg(test)]
mod block_tags_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn user(text: &str) -> Item {
        Item::User { text: text.to_string(), queued: false, files: Vec::new() }
    }

    fn queued(text: &str) -> Item {
        Item::User { text: text.to_string(), queued: true, files: Vec::new() }
    }

    fn files(text: &str, paths: &[&str]) -> Item {
        Item::User { text: text.to_string(), queued: false, files: paths.iter().map(|path| path.to_string()).collect() }
    }

    fn said(text: &str) -> Item {
        Item::Said(text.to_string())
    }

    const IDLE: Now = Now { open: true, busy: false, can_fork: false };
    const BUSY: Now = Now { open: true, busy: true, can_fork: false };

    #[test]
    fn an_answer_has_no_revert() {
        use Action::*;
        let forking = Now { can_fork: true, ..IDLE };
        assert!(!actions(&said("hello"), false, IDLE).contains(&Revert));
        assert!(!actions(&said("hello"), false, forking).contains(&Revert));
        assert_eq!(actions(&said("hello"), false, IDLE), [Copy]);
        assert_eq!(actions(&said("hello"), false, forking), [Copy, Fork]);
    }

    #[test]
    fn a_fork_is_not_offered_under_any_answer_while_a_turn_goes_on() {
        use Action::*;
        // An answer of an earlier turn is no exception: the window answers a press on it with "is at work" (`fork_pane_from`), so it is not offered under it while the agent works.
        assert_eq!(actions(&said("hello"), false, Now { can_fork: true, ..BUSY }), [Copy]);
        // The answer of the turn that goes on has none either (`in_flight`), and the same answer at rest has it again.
        assert_eq!(actions(&said("hello"), true, Now { can_fork: true, ..IDLE }), [Copy]);
        assert_eq!(actions(&said("hello"), false, Now { can_fork: true, ..IDLE }), [Copy, Fork]);
    }

    #[test]
    fn what_can_be_done_with_a_message_depends_on_who_said_it_and_on_what_the_agent_is_at() {
        use Action::*;
        // The user's message: Copy and the one arrow back, when the agent has nothing to do; there is no way back while it is busy.
        assert_eq!(actions(&user("hi"), false, IDLE), [Copy, Revert]);
        assert_eq!(actions(&user("hi"), false, BUSY), [Copy]);
        // The agent's: Fork is offered when the agent can fork, and Revert is only on the user's message.
        assert_eq!(actions(&said("hello"), false, IDLE), [Copy]);
        let forking = Now { can_fork: true, ..IDLE };
        assert_eq!(actions(&said("hello"), false, forking), [Copy, Fork]);
        assert_eq!(actions(&said("hello"), false, Now { open: false, ..forking }), [Copy]);
    }

    #[test]
    fn his_message_has_no_fork_and_no_pencil_and_no_send_again_whatever_the_agent_can_do() {
        use Action::*;
        // Fork stays under the answer (above); under his message there is the arrow and nothing that branches or says it again.
        for now in [IDLE, BUSY, Now { can_fork: true, ..IDLE }, Now { can_fork: true, ..BUSY }] {
            let his = actions(&user("hi"), false, now);
            assert!(!his.contains(&Fork), "{now:?}: {his:?}");
            assert_eq!(his.contains(&Revert), now.open && !now.busy, "the arrow is there while the agent is idle, and not while it works: {now:?}");
        }
        assert_eq!(actions(&user("hi"), false, Now { can_fork: true, ..IDLE }), [Copy, Revert]);
        assert_eq!(actions(&user("hi"), false, Now { can_fork: true, ..BUSY }), [Copy]);
        let names: Vec<_> = [Copy, Revert, Fork, SendNow].map(Action::name).into();
        assert_eq!(names, ["copy", "revert", "fork", "send-now"], "the names that scripts click are kept; edit, again and quote are gone (quoting is the bar over a selection)");
    }

    #[test]
    fn the_arrow_is_named_and_does_not_explain_itself() {
        // Mended for T3-10: it said "Revert to here"; the arrow cuts the Thread back, and putting files back is called Undo.
        assert_eq!(Action::Revert.label(), "Go back to here");
        assert_eq!(Action::Revert.about(), None);
    }

    #[test]
    fn a_message_that_waits_for_its_turn_is_said_now_and_copied_and_nothing_more() {
        use Action::*;
        assert_eq!(actions(&queued("later"), false, BUSY), [SendNow, Copy]);
        assert_eq!(actions(&queued("later"), false, IDLE), [SendNow, Copy]);
        // Not even Fork, where the agent can.
        assert_eq!(actions(&queued("later"), false, Now { can_fork: true, ..BUSY }), [SendNow, Copy]);
        // The agent is not up to hear it: it waits, and can be copied.
        assert_eq!(actions(&queued("later"), false, Now { open: false, ..BUSY }), [Copy]);
    }

    #[test]
    fn a_message_of_files_alone_can_only_be_taken_back_and_has_no_words_to_copy() {
        use Action::*;
        let alone = files("", &["/a/b.png"]);
        assert_eq!(actions(&alone, false, IDLE), [Revert]);
        assert_eq!(actions(&alone, false, Now { can_fork: true, ..IDLE }), [Revert]);
        assert_eq!(actions(&alone, false, BUSY), Vec::<Action>::new());
        // Nothing at all to say, and nothing to send.
        assert_eq!(actions(&user("  \n"), false, IDLE), Vec::<Action>::new());
        assert_eq!(actions(&said(""), false, IDLE), Vec::<Action>::new());
    }

    #[test]
    fn what_is_no_message_has_no_actions() {
        use crate::chat::{How, Tool, ToolState};
        let tool = Item::Tool(Tool { id: "1".into(), title: "Run it".into(), kind: "execute".into(), state: ToolState::Done, details: vec![], whole: vec![], parent: None, agent: None, args: None, purpose: None });
        for item in [
            Item::Thought("hm".into()),
            tool,
            Item::Plan(vec![]),
            Item::Footer { how: How::Fine, words: "done".into(), secs: 1 },
            Item::Note { text: "note".into(), bad: false },
        ] {
            assert!(actions(&item, false, Now { can_fork: true, ..IDLE }).is_empty(), "{item:?}");
        }
        assert_eq!(plain(&Item::Note { text: "n".into(), bad: true }), None);
    }

    #[test]
    fn a_session_that_is_over_or_not_up_offers_nothing_that_is_said_to_the_agent() {
        use Action::*;
        let log = |events: Vec<crate::chat::Event>| {
            let mut log = ChatLog::default();
            for event in events {
                log.apply(event);
            }
            log
        };
        let hello = crate::chat::Event::Hello { who: "A".into(), cwd: "/".into(), ready: true, session: None };
        let said_user = crate::chat::Event::User { text: "go".into(), queued: false, files: vec![] };
        let mut open = log(vec![hello.clone(), said_user.clone()]);
        assert_eq!(Now::of(&open), IDLE);
        assert_eq!(actions(&open.items[0], false, Now::of(&open)), [Copy, Revert]);
        open.apply(crate::chat::Event::Started);
        assert_eq!(Now::of(&open), BUSY);
        // The agent is at work on what the user said: its rows are in flight, and the user's own words are not.
        assert!(!in_flight(&open, 0));
        open.apply(crate::chat::Event::Said { text: "so far".into(), fresh: true });
        assert!(in_flight(&open, 1));
        open.apply(crate::chat::Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 });
        assert!(!in_flight(&open, 1), "a turn that is over is not in flight");
        open.apply(crate::chat::Event::Over);
        assert_eq!(Now::of(&open), Now { open: false, ..IDLE });
        assert_eq!(actions(&open.items[0], false, Now::of(&open)), [Copy]);
        let mut not_up = log(vec![crate::chat::Event::Hello { who: "A".into(), cwd: "/".into(), ready: false, session: None }, said_user]);
        assert_eq!(actions(&not_up.items[0], false, Now::of(&not_up)), [Copy]);
        // A question that waits is the agent being busy, too.
        not_up.apply(hello);
        not_up.apply(crate::chat::Event::Ask {
            id: 1,
            what: crate::chat::AskKind::Permission,
            title: "Run it".into(),
            details: vec![],
            offers: vec!["Yes".into()],
            shape: Default::default(),
        });
        assert!(Now::of(&not_up).busy);
    }

    #[test]
    fn what_the_agent_says_it_can_do_is_kept_through_a_conversation_that_begins_again() {
        let mut log = ChatLog::default();
        assert!(!log.can_fork);
        log.apply(crate::chat::Event::Forkable { can: true });
        assert!(log.can_fork);
        log.apply(crate::chat::Event::Reset);
        assert!(log.can_fork, "it is a thing about the agent, which is not said again with the conversation");
        log.apply(crate::chat::Event::Forkable { can: false });
        assert!(!log.can_fork);
        assert_eq!(serde_json::to_string(&crate::chat::Event::Forkable { can: true }).unwrap(), r#"{"t":"forkable","can":true}"#);
    }

    #[test]
    fn what_the_user_said_comes_back_with_what_went_along_with_it_and_only_when_it_was_said() {
        let mut log = ChatLog::default();
        log.apply(crate::chat::Event::User { text: "look at these".into(), queued: false, files: vec!["/a.png".into()] });
        log.apply(crate::chat::Event::Said { text: "ok".into(), fresh: true });
        log.apply(crate::chat::Event::User { text: "and then".into(), queued: true, files: vec![] });
        assert_eq!(log.said_at(0), Some(("look at these".to_string(), vec!["/a.png".to_string()])));
        assert_eq!(log.said_at(1), None, "that is the agent's");
        assert_eq!(log.said_at(2), None, "that waits, and has its own way to be taken back");
        assert_eq!(log.said_at(9), None);
    }

    #[test]
    fn copy_text_gives_a_users_words_as_typed_and_an_answers_plain_words() {
        assert_eq!(copy_text(&user("a **star** and `tick` as typed")).as_deref(), Some("a **star** and `tick` as typed"));
        let answer = "## Heading\n\nSome **bold**, *italic* and `code`, see [link](https://x.y).\n\n```rust\nlet x = 1;\n```\n\n| col | val |\n|---|---|\n| **a** | 1 |\n";
        assert_eq!(
            copy_text(&said(answer)).as_deref(),
            Some("Heading\n\nSome bold, italic and code, see link (https://x.y).\n\nlet x = 1;\n\ncol\tval\na\t1")
        );
        assert_eq!(copy_text(&Item::Thought("hm".into())), None);
        assert_eq!(copy_text(&said("   ")), None);
        assert_eq!(Action::Copy.about(), None);
    }

    #[test]
    fn plain_text_is_what_a_person_typed_and_the_agents_words_with_the_marks_off() {
        let words = "# Title\n\nSome **bold**, *italic* and ~~gone~~ words with `code`, see [the docs](https://x.y/z).\n\n- one\n- two\n";
        assert_eq!(plain(&user("a *star* is as typed")).as_deref(), Some("a *star* is as typed"));
        assert_eq!(
            plain(&said(words)).as_deref(),
            Some("Title\n\nSome bold, italic and gone words with code, see the docs (https://x.y/z).\n\n- one\n- two")
        );
    }

    #[test]
    fn plain_text_keeps_the_lines_of_code_and_takes_the_fences_away() {
        let words = "Run:\n\n```rust\nfn main() {\n    println!(\"**not bold**\");\n}\n```\n\nand:\n\n~~~~\nlet a = 1;\n```\n~~~~\nDone.";
        assert_eq!(plain_of(words), "Run:\n\nfn main() {\n    println!(\"**not bold**\");\n}\n\nand:\n\nlet a = 1;\n```\nDone.");
        // A fence that is never shut takes the rest of the text for code.
        assert_eq!(plain_of("a\n```\nx *y*\nz"), "a\nx *y*\nz");
    }

    #[test]
    fn plain_text_says_tables_by_tabs_and_quotes_without_their_marks_and_drops_rules() {
        assert_eq!(plain_of("| name | n |\n|---|:-:|\n| one | 1 |\n| **two** | 2 |"), "name\tn\none\t1\ntwo\t2");
        assert_eq!(plain_of("> quoted *text*\n> > and deeper\n\n---\nafter"), "quoted text\nand deeper\n\nafter");
        assert_eq!(plain_of("### Third level\n#not a heading\n####### seven"), "Third level\n#not a heading\n####### seven");
    }

    #[test]
    fn a_mark_with_no_partner_is_a_character_like_another() {
        assert_eq!(plain_of("snake_case_name and a_b"), "snake_case_name and a_b");
        assert_eq!(plain_of("2 * 3 = 6 and 4 * 5"), "2 * 3 = 6 and 4 * 5");
        assert_eq!(plain_of("* a bullet with *emphasis*"), "* a bullet with emphasis");
        assert_eq!(plain_of("a lone ** and a lone `tick"), "a lone ** and a lone `tick");
        assert_eq!(plain_of("_emphasis_ and __strong__ and ***both***"), "emphasis and strong and both");
        assert_eq!(plain_of(r"an escaped \*star\* stays"), "an escaped *star* stays");
        assert_eq!(plain_of("[just text]"), "[just text]");
        assert_eq!(plain_of("![the alt](https://i/x.png) and [same](same)"), "the alt (https://i/x.png) and same");
        // Words in other scripts are words.
        assert_eq!(plain_of("**\u{4e2d}\u{6587}** \u{3068} `\u{30b3}\u{30fc}\u{30c9}`"), "\u{4e2d}\u{6587} \u{3068} \u{30b3}\u{30fc}\u{30c9}");
    }

    #[test]
    fn a_quote_has_its_mark_on_every_line_and_a_blank_line_after_it_for_the_answer() {
        assert_eq!(quote("one\ntwo"), "> one\n> two\n\n");
        assert_eq!(quote("one\n\ntwo\n"), "> one\n>\n> two\n\n");
        assert_eq!(quote("```rs\nlet a = 1;\n```"), "> ```rs\n> let a = 1;\n> ```\n\n");
        assert_eq!(quote("  indented\n"), ">   indented\n\n");
        // An answer of a megabyte is cut to some thousand lines, and a line says how many were left out.
        let answer = "a line of the answer, which is not a short one\n".repeat(25_000);
        assert!(answer.len() > 1 << 20);
        let quoted = quote(&answer);
        assert!(quoted.len() < 200_000, "{}", quoted.len());
        assert_eq!(quoted.lines().filter(|line| line.starts_with("> a line")).count(), MOST_QUOTED);
        // The omitted line count uses the same thousands grouping as other counts in the window.
        assert!(quoted.ends_with(&format!("> (and {} more lines, not quoted)\n\n", crate::diff::thousands(25_000 - MOST_QUOTED))), "{:?}", &quoted[quoted.len() - 60..]);
        // One that fits is quoted whole, without that line.
        assert_eq!(quote(&"x\n".repeat(MOST_QUOTED)).lines().count(), MOST_QUOTED + 1);
    }

    #[test]
    fn the_line_of_a_quote_that_left_lines_out_counts_them_in_the_number_they_take() {
        let left = |extra: usize| quote(&"x\n".repeat(MOST_QUOTED + extra)).trim_end().lines().last().map(str::to_string).unwrap_or_default();
        assert_eq!(left(1), "> (and 1 more line, not quoted)");
        assert_eq!(left(2), "> (and 2 more lines, not quoted)");
        let _russian = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
        assert_eq!(left(1), "> (и ещё 1 строка, не процитирована)");
        assert_eq!(left(3), "> (и ещё 3 строки, не процитированы)");
        assert_eq!(left(5), "> (и ещё 5 строк, не процитированы)");
        assert_eq!(left(21), "> (и ещё 21 строка, не процитирована)");
    }

    fn turns(count: usize) -> Vec<Item> {
        (0..count).flat_map(|n| [user(&format!("q{n}")), said(&format!("a{n}")), Item::Footer { how: crate::chat::How::Fine, words: String::new(), secs: 1 }]).collect()
    }

    #[test]
    fn a_window_widens_by_a_step_and_stops_at_the_first_item() {
        assert_eq!(window(5000, 5000, 300), 4700..5000);
        assert_eq!(window(5000, 4700, 300), 4400..5000);
        assert_eq!(window(5000, 100, 300), 0..5000);
        assert_eq!(window(5000, 0, 300), 0..5000);
        assert_eq!(window(0, 0, 300), 0..0);
        // A start that is past the end (the conversation was cut) is the end.
        assert_eq!(window(10, 50, 5), 10..10);
    }

    #[test]
    fn a_long_conversation_is_built_from_the_start_of_the_turn_that_the_last_rows_cut_into() {
        // Short ones are built whole.
        assert_eq!(first_from(&turns(0)), 0);
        assert_eq!(first_from(&turns(50)), 0);
        assert_eq!(first_from(&turns(100)), 0, "300 items");
        // 1,000 turns are 3,000 items; the cut is 2,700, which is the start of turn 900.
        let long = turns(1000);
        let from = first_from(&long);
        assert_eq!(from, 2700);
        assert!(matches!(long[from], Item::User { .. }), "a turn begins with what the user said");
        // A cut that falls inside a turn goes back to the start of it (a turn is a user's message, an answer and an end: three items).
        let mut odd = turns(1000);
        odd.push(said("one more"));
        assert_eq!(first_from(&odd), 2700, "the cut is 2,701, the answer of the turn that began at 2,700");
        odd.push(said("and another"));
        assert_eq!(first_from(&odd), 2700, "the cut is 2,702, the end of that turn");
        odd.push(said("and a third"));
        assert_eq!(first_from(&odd), 2703, "the cut is 2,703, which is a user's message again");
        // A turn of thousands of rows is cut where it is, and not taken back to its start.
        let mut huge = vec![user("go")];
        huge.extend((0..5000).map(|n| said(&format!("step {n}"))));
        assert_eq!(first_from(&huge), 5001 - FIRST);
        // What waits to be said is not the start of a turn.
        let mut waiting = vec![user("go")];
        waiting.extend((0..400).map(|n| said(&format!("step {n}"))));
        waiting.insert(150, queued("later"));
        assert_eq!(first_from(&waiting), 0, "the turn is 401 items: the cut is back to 0 only when that is no more than a step");
    }

    #[test]
    fn the_controls_above_the_rows_say_how_much_is_left_out_and_offer_all_only_when_it_is_not_much() {
        assert_eq!(earlier(0), None);
        assert_eq!(earlier(120), Some(Earlier { step: 120, hidden: 120, all: false }));
        assert_eq!(earlier(1240), Some(Earlier { step: 300, hidden: 1240, all: true }));
        assert_eq!(earlier(2999).map(|e| e.all), Some(true));
        assert_eq!(earlier(3000).map(|e| e.all), Some(false));
        assert_eq!(earlier(300).map(|e| e.all), Some(false), "one step is all of it");
        assert_eq!(earlier(1240).unwrap().words(), "Show 300 earlier (1,240 more)");
        assert_eq!(earlier(300).unwrap().words(), "Show 300 earlier");
        assert_eq!(earlier(7).unwrap().words(), "Show 7 earlier");
        assert_eq!(earlier(12_345).unwrap().words(), "Show 300 earlier (12,345 more)");
    }

    #[test]
    fn rows_and_items_are_told_from_each_other_with_the_control_row_above_when_some_are_left_out() {
        // All built: a row is an item.
        assert_eq!((item_at(0, 0), item_at(7, 0), row_of(7, 0)), (Some(0), Some(7), Some(7)));
        // 1,000 left out: row 0 is the control, row 1 is item 1,000.
        assert_eq!((item_at(0, 1000), item_at(1, 1000), item_at(5, 1000)), (None, Some(1000), Some(1004)));
        assert_eq!((row_of(1000, 1000), row_of(1004, 1000), row_of(999, 1000)), (Some(1), Some(5), None));
        for item in [1000, 1001, 2345] {
            assert_eq!(row_of(item, 1000).and_then(|row| item_at(row, 1000)), Some(item));
        }
    }

    #[test]
    fn what_is_looked_at_stays_where_it_is_when_earlier_rows_are_shown_above_it() {
        // 1,000 left out; 300 are shown above: the first content row, which was row 1, is row 301 (the control is still row 0).
        assert_eq!(row_after(1, 1000, 700), 301);
        // The control itself, pressed, counts as the first content row.
        assert_eq!(row_after(0, 1000, 700), 301);
        // And one row down from it is one row down.
        assert_eq!(row_after(2, 1000, 700), 302);
        // The last step shows all of it, and then there is no control row.
        assert_eq!(row_after(1, 250, 0), 250);
        // The same item, counted both ways.
        for (old, new, row) in [(1000, 700, 4), (1000, 0, 9), (250, 0, 1), (600, 300, 77)] {
            let item = item_at(row, old).unwrap();
            assert_eq!(row_of(item, new), Some(row_after(row, old, new)), "from {old} to {new}, row {row}");
        }
    }

    use std::time::Duration;

    // ---- a long line is read in time that grows with it, and what comes back is what it was ---------------------------------

    /// `inline` as it was when every position took the length of its run and every opener looked to the end of the line: the reference that
    /// the one that does not must agree with, on every input.
    fn inline_the_old_way(text: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::with_capacity(text.len());
        let mut open: Vec<(char, usize)> = Vec::new();
        let mut at = 0;
        while at < chars.len() {
            let c = chars[at];
            let run = chars[at..].iter().take_while(|next| **next == c).count();
            match c {
                '\\' if chars.get(at + 1).is_some_and(|next| next.is_ascii_punctuation()) => {
                    out.push(chars[at + 1]);
                    at += 2;
                }
                '`' => match (at + run..chars.len()).find(|&from| chars[from] == '`' && chars[from..].iter().take_while(|next| **next == '`').count() == run) {
                    Some(close) => {
                        out.extend(&chars[at + run..close]);
                        at = close + run;
                    }
                    None => {
                        out.extend(&chars[at..at + run]);
                        at += run;
                    }
                },
                '!' | '[' => {
                    let label_from = if c == '!' && chars.get(at + 1) == Some(&'[') { at + 2 } else if c == '[' { at + 1 } else { 0 };
                    let link = (label_from > 0)
                        .then(|| {
                            let close = (label_from..chars.len()).find(|&i| chars[i] == ']')?;
                            (chars.get(close + 1) == Some(&'(')).then_some(())?;
                            let end = (close + 2..chars.len()).find(|&i| chars[i] == ')')?;
                            Some((label_from..close, close + 2..end, end))
                        })
                        .flatten();
                    match link {
                        Some((label, url, end)) => {
                            let label: String = chars[label].iter().collect();
                            // MENDED with the function that it is the reference of: the address is read as `destination` reads it (spaces round it and a title after it are not part of it), which a row of
                            // its own pins; this reference keeps only what the scan of the marks must agree on.
                            let url: String = destination(&chars[url].iter().collect::<String>()).to_string();
                            let label = inline_the_old_way(&label);
                            if url.is_empty() || url == label {
                                out.push_str(&label);
                            } else {
                                out.push_str(&format!("{label} ({url})"));
                            }
                            at = end + 1;
                        }
                        None => {
                            out.push(c);
                            at += 1;
                        }
                    }
                }
                '*' | '_' | '~' => {
                    // MENDED with the one that is read for Copy and Find: a strike through is one tilde or two, as the window draws it (it was two only), so the reference follows.
                    let wanted = if c == '~' { run <= 2 } else { run <= 3 };
                    let before = at.checked_sub(1).map(|i| chars[i]);
                    let after = chars.get(at + run).copied();
                    if wanted && open.last() == Some(&(c, run)) && before.is_some_and(|b| !b.is_whitespace()) {
                        open.pop();
                        at += run;
                    } else if wanted
                        && after.is_some_and(|a| !a.is_whitespace())
                        && !(c == '_' && before.is_some_and(|b| b.is_alphanumeric()))
                        && shuts_later_the_old_way(&chars, at + run, c, run)
                    {
                        open.push((c, run));
                        at += run;
                    } else {
                        out.extend(&chars[at..at + run]);
                        at += run;
                    }
                }
                _ => {
                    out.push(c);
                    at += 1;
                }
            }
        }
        out
    }

    fn shuts_later_the_old_way(chars: &[char], from: usize, mark: char, size: usize) -> bool {
        let mut at = from;
        while at < chars.len() {
            if chars[at] == mark {
                let run = chars[at..].iter().take_while(|c| **c == mark).count();
                if run == size && at > from && !chars[at - 1].is_whitespace() {
                    return true;
                }
                at += run;
            } else {
                at += 1;
            }
        }
        false
    }

    /// The answer of `work` and the CPU time that its thread took for it, if it comes within `limit` of the wall clock: a version of it that is
    /// quadratic is found out then, and not after the minute that it takes (the thread that is left is let go of when the test ends). What it
    /// costs is the CPU clock of its thread and not the wall's, which moves for nothing when the process is not run for seconds.
    fn within<T: Send + 'static>(limit: Duration, work: impl FnOnce() -> T + Send + 'static) -> Option<(T, Duration)> {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let began = crate::testkit::mutate::thread_cpu_time();
            let answer = work();
            let _ = tx.send((answer, crate::testkit::mutate::thread_cpu_time().saturating_sub(began)));
        });
        rx.recv_timeout(limit).ok()
    }

    #[test]
    fn one_long_line_of_one_character_or_of_marks_that_nothing_answers_is_made_plain_in_a_blink() {
        // 200,000 characters each: a plain one, an opening bracket, a mark with a word after it that nothing shuts (with and without the space).
        for (what, line) in [("a", "a".repeat(200_000)), ("[", "[".repeat(200_000)), ("*a ", "*a ".repeat(66_000)), ("* a ", "* a ".repeat(50_000)), ("[a](", "[a](".repeat(50_000)), ("_a ", "_a ".repeat(66_000))] {
            let text = line.clone();
            let (plain, took) = within(Duration::from_secs(5), move || plain_of(&text)).unwrap_or_else(|| panic!("{what}: not made plain within 5 s"));
            assert!(took < Duration::from_secs(1), "{what}: {took:?} of CPU time");
            // There is no mark in it that has a partner, so what comes back is the line as it is.
            assert_eq!(plain, line.trim(), "{what}");
        }
    }

    #[test]
    fn what_a_line_is_made_into_has_not_changed_for_any_short_line_of_marks_and_words() {
        // Every line of up to five of the characters that mean something to it, and then some thousands of longer ones made up by a
        // generator that is the same every time.
        let alphabet = ['a', ' ', '*', '_', '~', '`', '[', ']', '(', ')', '!', '\\'];
        fn each_line(alphabet: &[char], most: usize, line: &mut String, each: &mut impl FnMut(&str)) {
            each(line);
            if line.len() < most {
                for &c in alphabet {
                    line.push(c);
                    each_line(alphabet, most, line, each);
                    line.pop();
                }
            }
        }
        let mut checked = 0;
        each_line(&alphabet, 5, &mut String::new(), &mut |line| {
            assert_eq!(inline(line), inline_the_old_way(line), "{line:?}");
            checked += 1;
        });
        assert!(checked > 200_000, "{checked}");
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        for _ in 0..20_000 {
            let mut line = String::new();
            for _ in 0..(seed % 40) {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                line.push(alphabet[(seed >> 33) as usize % alphabet.len()]);
            }
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            assert_eq!(inline(&line), inline_the_old_way(&line), "{line:?}");
        }
        for line in [
            "**bold** and *em* and ~~gone~~ and `code` and [a link](https://example.com/x_y) and ![pic](p.png)",
            "snake_case_name and 2 * 3 * 4 and a_b_c and **a**b",
            "see [one [two]](x) or [a](b) [c](d) trailing [",
            "`` a ` b `` and ``` c ``",
            "_a_ __b__ ___c___ *a* **b** ***c*** ~~d~~ ~e~",
        ] {
            assert_eq!(inline(line), inline_the_old_way(line), "{line:?}");
        }
    }
}
