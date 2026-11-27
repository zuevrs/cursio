//! Which of the words that the system calls wrong are underlined. A dictionary knows prose, and the field of a Thread holds a good deal that is not: the name of a file or a flag, a
//! word of code, the name of a tool or a person, a chip. A line under each of those would be wrong more often than right, so a word that is none of the system's business is left
//! alone here, and a word that is still being typed gets its line only when the caret has left it.

use std::ops::Range;

/// The words of `wrong` (places in `text`, in bytes) that are underlined: not inside a chip (`skips`) or a span of code, not a word of the shapes that no dictionary has, and not a
/// name. A place that is not a whole word of the text is dropped, so that what the system said of an older text can never cut a letter.
pub(crate) fn flagged(text: &str, wrong: &[Range<usize>], skips: &[Range<usize>]) -> Vec<Range<usize>> {
    let code = code_spans(text);
    wrong
        .iter()
        .filter(|word| word.start < word.end && word.end <= text.len() && text.is_char_boundary(word.start) && text.is_char_boundary(word.end))
        .filter(|word| !touches(word, skips) && !touches(word, &code))
        .filter(|word| worth_a_line(text, word))
        .cloned()
        .collect()
}

/// Whether the caret is at the end of the word: the last letter has just been typed, and a line under it now would flash at every pause between two letters.
pub(crate) fn being_typed(word: &Range<usize>, caret: Option<usize>) -> bool {
    caret == Some(word.end)
}

fn touches(word: &Range<usize>, spans: &[Range<usize>]) -> bool {
    spans.iter().any(|span| span.start < word.end && word.start < span.end)
}

/// The places of what is code: a fenced block (a line that begins with three backticks to the next such line, or to the end of the text), and what stands between two backticks
/// of a line. A backtick that is not closed on its line opens code to the end of the line, which is what a person who has not typed the second one yet means.
fn code_spans(text: &str) -> Vec<Range<usize>> {
    let mut spans = Vec::new();
    let mut fence: Option<usize> = None;
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        if line.trim_start().starts_with("```") {
            match fence.take() {
                Some(start) => spans.push(start..offset + line.len()),
                None => fence = Some(offset),
            }
        } else if fence.is_none() {
            inline_code(line, offset, &mut spans);
        }
        offset += line.len();
    }
    if let Some(start) = fence {
        spans.push(start..text.len());
    }
    spans
}

/// The code between the runs of backticks of one line: a run of some number of backticks closes at the next run of the same number.
fn inline_code(line: &str, offset: usize, spans: &mut Vec<Range<usize>>) {
    let bytes = line.as_bytes();
    let mut open: Option<(usize, usize)> = None;
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] != b'`' {
            at += 1;
            continue;
        }
        let run = bytes[at..].iter().take_while(|byte| **byte == b'`').count();
        match open {
            Some((start, length)) if length == run => {
                spans.push(offset + start..offset + at + run);
                open = None;
            }
            Some(_) => {}
            None => open = Some((at, run)),
        }
        at += run;
    }
    if let Some((start, _)) = open {
        spans.push(offset + start..offset + line.len());
    }
}

/// Whether a word that the system calls wrong is one that a person would want a line under.
fn worth_a_line(text: &str, word: &Range<usize>) -> bool {
    let spelled = &text[word.clone()];
    if spelled.chars().filter(|ch| ch.is_alphabetic()).count() < 2 {
        return false;
    }
    // A word with a digit or an underscore in it is a name, a version or a flag, and no dictionary has one.
    if spelled.chars().any(|ch| ch.is_numeric() || ch == '_') {
        return false;
    }
    // Letters that are all capitals are an acronym, and a capital after the first letter is a name of code (`camelCase`, `macOS`, `GitHub`).
    if spelled.chars().filter(|ch| ch.is_alphabetic()).all(char::is_uppercase) || spelled.chars().skip(1).any(char::is_uppercase) {
        return false;
    }
    if code_like(text, word) {
        return false;
    }
    // A name begins with a capital in the middle of a sentence; at the head of one it is a word like another, and `Teh` is underlined.
    if spelled.chars().next().is_some_and(char::is_uppercase) && !begins_a_sentence(text, word.start) {
        return false;
    }
    DEVELOPER_WORDS.binary_search(&spelled.to_lowercase().as_str()).is_err()
}

/// Whether the word is part of something that was written for a program: a path, an address, a flag, a call. The piece of the text between two blanks is looked at, not the word alone.
fn code_like(text: &str, word: &Range<usize>) -> bool {
    let start = text[..word.start].char_indices().rev().find(|(_, ch)| ch.is_whitespace()).map_or(0, |(at, ch)| at + ch.len_utf8());
    let end = text[word.end..].find(char::is_whitespace).map_or(text.len(), |at| word.end + at);
    let piece: Vec<char> = text[start..end].chars().collect();
    if piece.iter().any(|ch| matches!(ch, '/' | '\\' | '@' | '_' | '=' | '#' | '<' | '>' | '{' | '}' | '|' | '^' | '~' | '$' | '%' | '&')) {
        return true;
    }
    // `a::b`, `f(` and `a[`, and `a.b` (a file name or an address: a full stop that has a letter or a digit on both sides).
    piece.windows(2).any(|pair| (pair[0] == ':' && pair[1] == ':') || (pair[0].is_alphanumeric() && matches!(pair[1], '(' | '[')))
        || piece.windows(3).any(|three| three[1] == '.' && three[0].is_alphanumeric() && three[2].is_alphanumeric())
}

/// Whether a sentence begins at `at`: the start of the text or of a line, or what stands before it (past blanks, opening quotes and brackets, and the marks of a list) ends one.
fn begins_a_sentence(text: &str, at: usize) -> bool {
    for ch in text[..at].chars().rev() {
        match ch {
            '\n' => return true,
            ch if ch.is_whitespace() => {}
            '"' | '\'' | '\u{ab}' | '\u{201c}' | '\u{2018}' | '(' | '[' | '{' | '-' | '*' | '>' | '#' | '\u{2022}' => {}
            '.' | '!' | '?' | ':' | ';' | '\u{2026}' => return true,
            _ => return false,
        }
    }
    true
}

/// The words of the work with agents that the system's dictionaries do not have, in lower case and in order (`binary_search`). A person writes them all day, and a line under each would
/// teach them to switch the check off. It is not a list of every tool: a name with a capital or a digit is already left alone above.
const DEVELOPER_WORDS: &[&str] = &[
    "api", "apis", "args", "async", "auth", "backend", "bashrc", "boolean", "clippy", "config", "configs", "dedupe", "dockerfile", "enum", "enums", "env", "frontend", "github", "gitignore",
    "gitlab", "gpui", "grep", "kubectl", "kubernetes", "linter", "linters", "localhost", "lockfile", "macos", "middleware", "monorepo", "mutex", "neovim", "nginx", "npm", "nvim", "oauth",
    "param", "params", "pnpm", "postgres", "readme", "refactor", "refactored", "refactoring", "regex", "regexp", "repo", "repos", "rustc", "rustfmt", "rustup", "stderr", "stdin", "stdout",
    "struct", "structs", "subcommand", "subcommands", "sudo", "tmux", "toml", "tsv", "unmount", "url", "urls", "username", "uuid", "wasm", "webhook", "webhooks", "worktree", "worktrees",
    "yaml", "zsh",
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The places in `text` of every one of `words`, as a dictionary that calls those words wrong would say it.
    fn wrong_in(text: &str, words: &[&str]) -> Vec<Range<usize>> {
        let mut places: Vec<Range<usize>> = words.iter().flat_map(|word| text.match_indices(word).map(|(at, found)| at..at + found.len())).collect();
        places.sort_by_key(|place| place.start);
        places
    }

    /// A list of one place. `[a..b]` written out is what clippy takes for a mistake (a list of every number from `a` to `b`).
    fn one(place: Range<usize>) -> Vec<Range<usize>> {
        vec![place]
    }

    /// The words of `text` that are underlined where a dictionary calls `words` wrong.
    fn lines(text: &str, words: &[&str]) -> Vec<String> {
        flagged(text, &wrong_in(text, words), &[]).into_iter().map(|range| text[range].to_string()).collect()
    }

    #[test]
    fn a_word_of_prose_that_the_system_calls_wrong_is_underlined_in_any_script() {
        assert_eq!(lines("please fix the teh bug and the wnat", &["teh", "wnat"]), ["teh", "wnat"]);
        assert_eq!(lines("привет превет", &["превет"]), ["превет"]);
    }

    #[test]
    fn the_developer_words_stand_in_order_in_lower_case_without_a_repeat_and_are_left_alone_in_any_case() {
        assert!(DEVELOPER_WORDS.windows(2).all(|pair| pair[0] < pair[1]), "binary_search needs them sorted and none twice");
        assert!(DEVELOPER_WORDS.iter().all(|word| word.chars().all(|ch| ch.is_ascii_lowercase())));
        assert!(lines("run tmux and the clippy of the worktree", &["tmux", "clippy", "worktree"]).is_empty());
        assert!(lines("Tmux is here", &["Tmux"]).is_empty(), "at the head of a sentence too");
    }

    #[test]
    fn code_is_left_alone_inline_and_in_a_fence_and_the_words_round_it_are_not() {
        let text = "fix teh `teh` and ``a teh b`` then teh\n```rust\nlet teh = 1;\n```\nteh";
        let at: Vec<usize> = flagged(text, &wrong_in(text, &["teh"]), &[]).iter().map(|range| range.start).collect();
        assert_eq!(at, [text.find("teh").unwrap(), text.find("then teh").unwrap() + 5, text.len() - 3], "only the three that are prose");
        // A backtick that is not closed yet opens code to the end of its line.
        assert!(lines("look at `teh", &["teh"]).is_empty());
        assert_eq!(lines("look at `teh\nteh", &["teh"]).len(), 1, "the next line is prose again");
        // A fence that is not closed holds the rest of the text.
        assert!(lines("```\nteh\nteh", &["teh"]).is_empty());
    }

    #[test]
    fn a_chip_of_the_field_is_left_alone_and_one_that_touches_the_word_covers_it() {
        let text = "ask teh about teh";
        let wrong = wrong_in(text, &["teh"]);
        assert_eq!(flagged(text, &wrong, &one(4..7)), one(14..17));
        assert_eq!(flagged(text, &wrong, &one(2..5)), one(14..17));
    }

    #[test]
    fn what_was_written_for_a_program_is_left_alone_and_the_marks_of_prose_round_a_word_are_not_code() {
        for text in ["open src/teh.rs", "see https://teh.example.com/page", "run teh_tool now", "set teh=1 now", "call foo(teh) now", "use teh::run", "mail teh@host", "in C:\\teh\\file", "end.teh"] {
            assert!(lines(text, &["teh"]).is_empty(), "{text}");
        }
        assert_eq!(lines("the teh. And teh, then (teh) or \"teh\"", &["teh"]).len(), 4);
    }

    #[test]
    fn words_of_the_shapes_that_no_dictionary_has_are_left_alone() {
        for word in ["v2", "abc123", "snake_case", "camelCase", "PascalCase", "iPhone", "HTTP", "API", "x"] {
            let text = format!("use {word} now");
            assert!(lines(&text, &[word]).is_empty(), "{word}");
        }
        assert_eq!(lines("use teh now", &["teh"]).len(), 1);
    }

    #[test]
    fn a_capital_in_the_middle_of_a_sentence_is_a_name_and_one_at_the_head_of_a_sentence_is_not() {
        assert!(lines("ask Cursio to wait", &["Cursio"]).is_empty());
        assert_eq!(lines("Teh bug", &["Teh"]).len(), 1, "the head of the text");
        assert_eq!(lines("It works. Teh bug", &["Teh"]).len(), 1, "after a full stop");
        assert_eq!(lines("It works.\nTeh bug", &["Teh"]).len(), 1, "the head of a line");
        assert_eq!(lines("1. Teh bug\n- Teh bug\n> Teh bug", &["Teh"]).len(), 3, "after the mark of a list or a quote");
        assert_eq!(lines("Note: Teh bug", &["Teh"]).len(), 1, "after a colon");
        assert!(lines("He said \"Teh bug\"", &["Teh"]).is_empty(), "a quote that follows a word of the sentence does not begin one");
    }

    #[test]
    fn a_word_that_the_caret_stands_at_the_end_of_is_still_being_typed() {
        assert!(being_typed(&(4..7), Some(7)));
        assert!(!being_typed(&(4..7), Some(8)), "the caret has moved on");
        assert!(!being_typed(&(4..7), Some(5)), "inside it, words are being mended and not written");
        assert!(!being_typed(&(4..7), None), "a field that has not the keyboard has no caret to wait for");
    }

    #[test]
    fn a_place_that_is_not_a_whole_word_of_the_text_is_dropped_and_never_cuts_a_letter() {
        let text = "café teh";
        assert!(flagged(text, &one(0..4), &[]).is_empty(), "the end of it is in the middle of the e with an accent");
        assert!(flagged(text, &one(3..4), &[]).is_empty());
        assert!(flagged(text, &one(6..99), &[]).is_empty(), "past the end");
        assert!(flagged(text, &one(7..7), &[]).is_empty(), "an empty one");
        assert_eq!(flagged(text, &one(6..9), &[]), one(6..9));
    }
}
