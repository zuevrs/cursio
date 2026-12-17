//! What of a reply is read aloud: the words, and not the code, the tables, the logs, the links and the marks of Markdown.
//!
//! What is left out stays on the screen, where the person can look at it; the conversation says that something was (`LeftOut`) and is silent about
//! what it was.

/// A reply, ready to be said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Speakable {
    /// The words to say: plain sentences, each ending in a mark that gives the voice its pause. Empty where nothing can be read.
    pub text: String,
    /// The reply was longer than was asked for and its end is on the screen only.
    pub cut: bool,
    pub left_out: LeftOut,
}

/// What was not read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LeftOut {
    pub code: bool,
    pub table: bool,
    pub log: bool,
}

impl LeftOut {
    pub fn any(self) -> bool {
        self.code || self.table || self.log
    }
}

/// `reply` as it is said aloud, at most `most` characters of it (cut at the end of a sentence where one is near enough).
pub fn speakable(reply: &str, most: usize) -> Speakable {
    let reply = undoubled(reply);
    let mut left_out = LeftOut::default();
    let mut segments: Vec<String> = Vec::new();
    let mut fence: Option<(char, usize)> = None;

    for line in reply.lines() {
        let line = line.trim_end();
        let bare = line.trim_start();
        if let Some((mark, size)) = fence {
            left_out.code = true;
            if closes_fence(bare, mark, size) {
                fence = None;
            }
            continue;
        }
        if let Some(opened) = opens_fence(bare) {
            fence = Some(opened);
            left_out.code = true;
            continue;
        }
        if bare.is_empty() || is_rule(bare) {
            continue;
        }
        if is_table_row(bare) {
            left_out.table = true;
            continue;
        }
        if is_log_line(bare) {
            left_out.log = true;
            continue;
        }
        let words = plain(bare);
        if words.is_empty() {
            continue;
        }
        segments.push(with_stop(words));
    }

    let whole = segments.join(" ");
    let (text, cut) = cut_to(&whole, most);
    Speakable { text, cut, left_out }
}

/// A reply that an adapter told twice in a row (the same message again, after it was streamed) is read once.
fn undoubled(reply: &str) -> &str {
    let trimmed = reply.trim();
    if trimmed.len() < 2 {
        return trimmed;
    }
    let mid = trimmed.len() / 2;
    for at in [mid, mid + 1, mid.saturating_sub(1)] {
        if !trimmed.is_char_boundary(at) || at == 0 {
            continue;
        }
        let (first, second) = trimmed.split_at(at);
        let (first, second) = (first.trim(), second.trim());
        if !first.is_empty() && first == second {
            return first;
        }
    }
    trimmed
}

/// The opening of a fenced block of code: the mark and how many of it.
pub(crate) fn opens_fence(line: &str) -> Option<(char, usize)> {
    let mark = line.chars().next().filter(|mark| matches!(mark, '`' | '~'))?;
    let size = line.chars().take_while(|c| *c == mark).count();
    (size >= 3).then_some((mark, size))
}

pub(crate) fn closes_fence(line: &str, mark: char, size: usize) -> bool {
    let count = line.chars().take_while(|c| *c == mark).count();
    count >= size && line[count * mark.len_utf8()..].trim().is_empty()
}

/// A line of marks that only divides: `---`, `***`, `=====`.
pub(crate) fn is_rule(line: &str) -> bool {
    let mut marks = line.chars().filter(|c| !c.is_whitespace());
    let Some(first) = marks.next() else { return false };
    matches!(first, '-' | '*' | '_' | '=' | '~' | '#') && marks.clone().count() >= 2 && marks.all(|c| c == first)
}

pub(crate) fn is_table_row(line: &str) -> bool {
    if line.starts_with('|') {
        return true;
    }
    // A separator row of a table without the leading bar: `--- | ---`.
    line.contains('|') && line.chars().all(|c| matches!(c, '-' | ':' | '|' | ' ' | '+'))
}

/// Whether a line is the output of a program and no sentence: a timestamp, a bracketed level, a frame of a stack, a line of a diff, a prompt, a place in a file.
pub(crate) fn is_log_line(line: &str) -> bool {
    let first = line.split_whitespace().next().unwrap_or_default();
    if has_timestamp(line) || line.starts_with("$ ") || line.starts_with("@@ ") || line.starts_with("diff --git") {
        return true;
    }
    if line.starts_with("+++ ") || line.starts_with("--- ") || line.starts_with("Traceback (most recent call last)") {
        return true;
    }
    if line.starts_with("File \"") && line.contains(", line ") {
        return true;
    }
    if line.starts_with("at ") && line.ends_with(')') && ends_with_line_number(line.trim_end_matches(')')) {
        return true;
    }
    if first.starts_with('[') && first.ends_with(']') && matches!(&first[1..first.len() - 1], "INFO" | "WARN" | "WARNING" | "ERROR" | "DEBUG" | "TRACE" | "FATAL") {
        return true;
    }
    if is_commit_line(first, line) || is_place(first) {
        return true;
    }
    if line.chars().any(|c| ('\u{2500}'..='\u{257f}').contains(&c)) {
        return true;
    }
    // What is mostly marks, digits and braces is data and not words.
    let marks: Vec<char> = line.chars().filter(|c| !c.is_whitespace()).collect();
    marks.len() >= 12 && (marks.iter().filter(|c| c.is_alphabetic()).count() as f32) < marks.len() as f32 * 0.5
}

/// Whether `text` ends in `:12` or `:12:5`, a place in a file.
fn ends_with_line_number(text: &str) -> bool {
    let numbers = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    let mut parts = text.rsplitn(3, ':');
    let last = parts.next().unwrap_or_default();
    let before = parts.next().unwrap_or_default();
    match parts.next() {
        Some(file) => !file.is_empty() && numbers(last) && numbers(before),
        None => numbers(last) && !before.is_empty(),
    }
}

fn has_timestamp(line: &str) -> bool {
    let b = line.as_bytes();
    let digit = |at: usize| b.get(at).is_some_and(u8::is_ascii_digit);
    let is = |at: usize, c: u8| b.get(at) == Some(&c);
    // 2026-12-16T07:01 or 2026-12-16 07:01
    if (0..4).all(digit) && is(4, b'-') && digit(5) && digit(6) && is(7, b'-') && digit(8) && digit(9) && (is(10, b'T') || is(10, b' ')) && digit(11) && digit(12) && is(13, b':') {
        return true;
    }
    // [07:01:02]
    is(0, b'[') && digit(1) && digit(2) && is(3, b':') && digit(4) && digit(5) && is(6, b':')
}

/// A line of `git log --oneline`: a short hash of lowercase hex with a digit in it, then words.
fn is_commit_line(first: &str, line: &str) -> bool {
    (7..=40).contains(&first.len())
        && first.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
        && first.chars().any(|c| c.is_ascii_digit())
        && line.len() > first.len()
}

/// `src/main.rs:12:5:` at the head of a line: a compiler's or a linter's.
fn is_place(first: &str) -> bool {
    let place = first.trim_end_matches(':');
    ends_with_line_number(place) && (place.contains('/') || place.contains('.'))
}

/// The words of a line without the marks of Markdown.
pub(crate) fn plain(line: &str) -> String {
    let mut line = line;
    // A heading, a quote, a list item.
    line = line.trim_start_matches('#').trim_start();
    while let Some(rest) = line.strip_prefix('>') {
        line = rest.trim_start();
    }
    line = strip_bullet(line);
    let mut text = String::with_capacity(line.len());
    let chars: Vec<char> = line.chars().collect();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        match c {
            '!' if chars.get(at + 1) == Some(&'[') => {
                // A picture: nothing to say of it.
                match link_end(&chars, at + 1) {
                    Some((_, end)) => at = end,
                    None => at += 1,
                }
            }
            '[' => match link_end(&chars, at) {
                Some((label, end)) => {
                    let label: String = chars[label.0..label.1].iter().collect();
                    // A note's number (`[1]`, `[^2]`) is no word.
                    if !label.trim_start_matches('^').chars().all(|c| c.is_ascii_digit()) {
                        text.push_str(&label);
                    }
                    at = end;
                }
                None => at += 1,
            },
            '<' if chars.get(at + 1).is_some_and(|n| n.is_alphabetic() || *n == '/') => match chars[at..].iter().position(|c| *c == '>') {
                Some(close) => at += close + 1,
                None => {
                    text.push(c);
                    at += 1;
                }
            },
            '`' | '*' | '~' => at += 1,
            '_' => {
                let inside = at > 0 && chars[at - 1].is_alphanumeric() && chars.get(at + 1).is_some_and(|n| n.is_alphanumeric());
                if inside {
                    text.push(' ');
                }
                at += 1;
            }
            c if is_symbol(c) => at += 1,
            c => {
                text.push(c);
                at += 1;
            }
        }
    }
    text.split_whitespace().filter(|word| !is_link(word) && word.chars().count() <= 48).collect::<Vec<_>>().join(" ")
}

/// For the `[` at `open`: where its label is and where the whole link ends (after its `(...)`, or after the `]` where there is none).
fn link_end(chars: &[char], open: usize) -> Option<((usize, usize), usize)> {
    let close = open + 1 + chars[open + 1..].iter().position(|c| *c == ']')?;
    let label = (open + 1, close);
    if chars.get(close + 1) == Some(&'(')
        && let Some(end) = chars[close + 2..].iter().position(|c| *c == ')')
    {
        return Some((label, close + 2 + end + 1));
    }
    Some((label, close + 1))
}

pub(crate) fn strip_bullet(line: &str) -> &str {
    for bullet in ["- ", "* ", "+ ", "\u{2022} "] {
        if let Some(rest) = line.strip_prefix(bullet) {
            return rest.trim_start();
        }
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if (1..=3).contains(&digits)
        && let Some(rest) = line[digits..].strip_prefix(['.', ')'])
        && rest.starts_with(' ')
    {
        return rest.trim_start();
    }
    line
}

fn is_link(word: &str) -> bool {
    let word = word.trim_start_matches(['(', '"', '\'']);
    word.starts_with("http://") || word.starts_with("https://") || word.starts_with("www.") || word.starts_with("file://")
}

/// Pictures and signs that a voice would spell out by name.
fn is_symbol(c: char) -> bool {
    matches!(c as u32, 0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0xFE00..=0xFE0F | 0x200D | 0x2190..=0x21FF | 0x25A0..=0x25FF)
}

/// A sentence ends in a mark; a line that has none gets one, so that a heading and each item are said with a pause.
pub(crate) fn with_stop(mut words: String) -> String {
    if !words.ends_with(['.', '!', '?', '\u{2026}', ':', ';', ',']) {
        words.push('.');
    }
    words
}

/// At most `most` characters, ending where a sentence does when one ends in the last third, else at a word.
fn cut_to(text: &str, most: usize) -> (String, bool) {
    let text = text.trim();
    if most == 0 {
        return (String::new(), !text.is_empty());
    }
    let head = crate::graphemes::head(text, most);
    if head.len() == text.len() {
        return (text.to_string(), false);
    }
    let floor = head.len() * 2 / 3;
    let sentence = head.char_indices().filter(|(at, c)| *at >= floor && matches!(c, '.' | '!' | '?' | '\u{2026}')).map(|(at, c)| at + c.len_utf8()).last();
    let end = match sentence {
        Some(end) => end,
        // After a word: the last place where a word ended, unless the whole of the head is one.
        None => head.rfind(char::is_whitespace).filter(|at| *at > 0).unwrap_or(head.len()),
    };
    (head[..end].trim_end().to_string(), true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(reply: &str) -> String {
        speakable(reply, 1600).text
    }

    #[test]
    fn plain_sentences_are_read_as_they_are() {
        assert_eq!(said("The build is green. Two tests were slow."), "The build is green. Two tests were slow.");
    }

    #[test]
    fn code_blocks_are_not_read_and_the_reply_says_that_some_was_left_out() {
        let reply = "Here is the fix:\n```rust\nfn main() {\n    println!(\"hi\");\n}\n```\nRun it again.";
        let out = speakable(reply, 1600);
        assert_eq!(out.text, "Here is the fix: Run it again.");
        assert!(out.left_out.code && !out.left_out.table && !out.left_out.log);
    }

    #[test]
    fn a_block_that_is_never_closed_takes_the_rest_of_the_reply() {
        let out = speakable("Done.\n~~~\nlet x = 1;\nlet y = 2;", 1600);
        assert_eq!(out.text, "Done.");
        assert!(out.left_out.code);
    }

    #[test]
    fn a_fence_closes_only_with_as_many_marks_as_opened_it() {
        let out = speakable("````\n```\nstill code\n```\n````\nAfter.", 1600);
        assert_eq!(out.text, "After.");
    }

    #[test]
    fn tables_and_logs_are_left_out() {
        let reply = "Results below.\n| name | ms |\n|---|---|\n| a | 3 |\n2026-12-16 07:01:02 started the worker\n[ERROR] failed to bind\nsrc/main.rs:12:5: unused variable\nThat is all.";
        let out = speakable(reply, 1600);
        assert_eq!(out.text, "Results below. That is all.");
        assert!(out.left_out.table && out.left_out.log);
    }

    #[test]
    fn stack_frames_and_diffs_and_commit_lists_are_logs() {
        let reply = "It crashed.\nat run (src/lib.rs:10:3)\n@@ -1,2 +1,3 @@\n3ff3542 Keep file bytes intact\nSee the trace.";
        assert_eq!(said(reply), "It crashed. See the trace.");
    }

    #[test]
    fn a_sentence_that_starts_with_the_word_error_is_still_a_sentence() {
        assert_eq!(said("Error handling is in place."), "Error handling is in place.");
        assert_eq!(said("Failed to connect, so I retried."), "Failed to connect, so I retried.");
    }

    #[test]
    fn marks_of_markdown_are_not_read() {
        assert_eq!(said("## Summary\n- **Fast** and _calm_\n- uses `cargo check`\n1. first\n2) second"), "Summary. Fast and calm. uses cargo check. first. second.");
    }

    #[test]
    fn links_say_their_label_and_pictures_and_notes_nothing() {
        assert_eq!(said("See [the guide](https://example.com/guide) now[1]. ![chart](chart.png) Done."), "See the guide now. Done.");
        assert_eq!(said("Open https://example.com/a/b/c?x=1 later."), "Open later.");
    }

    #[test]
    fn names_with_underscores_are_read_as_words() {
        assert_eq!(said("The snake_case name is read_file."), "The snake case name is read file.");
    }

    #[test]
    fn pictures_that_a_voice_would_spell_out_are_dropped() {
        assert_eq!(said("All done \u{2705} \u{1F680} ship it \u{2192} now"), "All done ship it now.");
    }

    #[test]
    fn a_reply_with_only_code_has_nothing_to_say() {
        let out = speakable("```\nls -la\n```", 1600);
        assert_eq!(out.text, "");
        assert!(out.left_out.code);
        assert_eq!(speakable("   \n  ", 1600).text, "");
    }

    #[test]
    fn a_message_that_an_adapter_told_twice_is_read_once() {
        assert_eq!(said("Fixed the race.Fixed the race."), "Fixed the race.");
        assert_eq!(said("All set. \n\nAll set."), "All set.");
        assert_eq!(said("Yes. No."), "Yes. No.", "two different halves are two sentences");
    }

    #[test]
    fn a_long_reply_is_cut_at_the_end_of_a_sentence() {
        let sentence = "This is a sentence of some length. ";
        let reply = sentence.repeat(50);
        let out = speakable(&reply, 200);
        assert!(out.cut);
        assert!(out.text.chars().count() <= 200);
        assert!(out.text.ends_with('.'), "cut at a sentence: {:?}", out.text);
        assert!(!speakable(&reply, 10_000).cut);
    }

    #[test]
    fn a_reply_with_no_sentence_end_near_is_cut_at_a_word() {
        let out = speakable(&"word ".repeat(100), 50);
        assert!(out.cut);
        assert!(out.text.chars().count() <= 50);
        assert!(out.text.ends_with("word") || out.text.ends_with("word."), "{:?}", out.text);
    }

    #[test]
    fn a_line_of_json_is_data_and_no_words() {
        let out = speakable("The reply was:\n{\"id\":42,\"ok\":true,\"items\":[1,2,3]}\nThat worked.", 1600);
        assert_eq!(out.text, "The reply was: That worked.");
        assert!(out.left_out.log);
    }
}
