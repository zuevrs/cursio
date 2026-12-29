//! Whether the words that a person selected on the screen are a stretch of the words of a message, when the message holds a list.
//!
//! The window draws a list with markers of its own, and a drag over the drawn steps gives back their words and not the `1.`, `-` or `[ ]` that the Markdown has: `chat_msgs::plain_of` keeps those, because what Copy
//! puts on the clipboard is the list as it was written. The two are the same words except for the markers at the start of a line, so they are compared without them: each line is read without the marker that
//! begins it, and blanks of every kind count as one. This only decides whether the selected words are the message's own (a plugin is given the words of one message and no more); what the plugin is given is the
//! words as they were selected.

/// The bullets that the window may draw for a list and that a selection may carry with it, beside the `-`, `*` and `+` that Markdown has.
const BULLETS: [char; 4] = ['\u{2022}', '\u{25e6}', '\u{25aa}', '\u{2023}'];

/// Whether `rest`, what follows a mark, makes the mark a marker: a marker is followed by a blank or by nothing, and a mark that is part of a word (`-5`, `*bold*`, `2024.5`) is no marker.
fn ends_the_mark(rest: &str) -> bool {
    rest.is_empty() || rest.starts_with(char::is_whitespace)
}

/// `text` without one marker of a list at its start (a bullet, `1.`, `1)`, `[ ]`, `[x]`), or as it was where it has none.
fn without_one_marker(text: &str) -> &str {
    if let Some(first) = text.chars().next().filter(|first| matches!(first, '-' | '*' | '+') || BULLETS.contains(first)) {
        let rest = &text[first.len_utf8()..];
        return if ends_the_mark(rest) { rest } else { text };
    }
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    if (1..=9).contains(&digits) {
        let rest = &text[digits..];
        return match rest.strip_prefix('.').or_else(|| rest.strip_prefix(')')) {
            Some(rest) if ends_the_mark(rest) => rest,
            _ => text,
        };
    }
    for boxed in ["[ ]", "[x]", "[X]"] {
        if let Some(rest) = text.strip_prefix(boxed).filter(|rest| ends_the_mark(rest)) {
            return rest;
        }
    }
    text
}

/// A line without the markers that begin it, as many as there are in a row (`- [ ] step`).
fn without_markers(line: &str) -> &str {
    let mut rest = line.trim_start();
    loop {
        let next = without_one_marker(rest).trim_start();
        if next.len() == rest.len() {
            return rest;
        }
        rest = next;
    }
}

/// The words of `text` as they are compared: no marker of a list at the start of a line, and blanks of every kind (a line break among them) as one.
pub fn bare(text: &str) -> String {
    text.lines().map(without_markers).flat_map(str::split_whitespace).collect::<Vec<_>>().join(" ")
}

/// Whether `selected` is a stretch of `shown`, the markers of lists left out of both.
pub fn lies_in(shown: &str, selected: &str) -> bool {
    let wanted = bare(selected);
    !wanted.is_empty() && bare(shown).contains(&wanted)
}
