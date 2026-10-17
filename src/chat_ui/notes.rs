//! A note of the conversation (`Item::Note`): what the window or the agent says besides the answer, in the chat's own small words, so that
//! it can be selected and copied as everything else that is said is. Plain notes are quiet, the words of a failure are red.

use super::*;

/// The words of a note as the library's Markdown has them: nothing in them is a mark but a pair of backticks, which makes a name or a
/// command code (`git init`); a path is code and an address is a link; every other mark stays what it was written as, and a line that
/// was ended by hand is ended there.
pub(super) fn markdown_of(text: &str) -> String {
    text.split('\n').map(line_of).collect::<Vec<_>>().join("\\\n")
}

/// One line of a note: the room before it dropped (four spaces would make it code), what looks like the start of a list not one.
fn line_of(line: &str) -> String {
    let line = line.trim();
    let mut out = String::with_capacity(line.len() + 8);
    if line.starts_with("- ") || line.starts_with("+ ") {
        out.push('\\');
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let numbered = digits > 0 && matches!(line.as_bytes().get(digits), Some(b'.' | b')')) && line.as_bytes().get(digits + 1) == Some(&b' ');
    let rest = if numbered {
        out.push_str(&line[..digits]);
        out.push('\\');
        &line[digits..]
    } else {
        line
    };
    inline(rest, &mut out);
    out
}

/// A line with its pairs of backticks kept (the words between them are code as they stand) and its other words set by `plain`; a backtick
/// that has no partner on the line, or none that holds anything, is said as a backtick.
fn inline(line: &str, out: &mut String) {
    let mut rest = line;
    while let Some(open) = rest.find('`') {
        plain(&rest[..open], out);
        let after = &rest[open + 1..];
        match after.find('`') {
            Some(close) if close > 0 => {
                out.push('`');
                out.push_str(&after[..close]);
                out.push('`');
                rest = &after[close + 1..];
            }
            _ => {
                out.push_str("\\`");
                rest = after;
            }
        }
    }
    plain(rest, out);
}

/// Words that are no code: each word is set by `word`, with the spaces between them as they were.
fn plain(words: &str, out: &mut String) {
    for (at, word) in words.split(' ').enumerate() {
        if at > 0 {
            out.push(' ');
        }
        word_of(word, out);
    }
}

/// One word: a path is code, an address is a link (what a full stop or a comma after them is not part of), and the marks of any other
/// word are said as they were written.
fn word_of(word: &str, out: &mut String) {
    let stem = word.trim_end_matches(['.', ',', ';', ':', ')', '!', '?']);
    let tail = &word[stem.len()..];
    if is_path(stem) {
        out.push('`');
        out.push_str(stem);
        out.push('`');
    } else if is_address(stem) {
        out.push('<');
        out.push_str(stem);
        out.push('>');
    } else {
        escape(stem, out);
    }
    escape(tail, out);
}

/// Whether a word is a path, or a command of the chat that is said with a slash: it begins with `/`, `~/` or `./` and has something after.
fn is_path(word: &str) -> bool {
    (word.starts_with('/') || word.starts_with("~/") || word.starts_with("./")) && word.len() > 1 && !word.contains('`')
}

/// Whether a word is the address of a page.
fn is_address(word: &str) -> bool {
    (word.starts_with("http://") || word.starts_with("https://")) && word.len() > "https://".len() && !word.contains(['<', '>', '`'])
}

/// The marks of Markdown said as the characters that they are.
fn escape(words: &str, out: &mut String) {
    for ch in words.chars() {
        if "\\*_[]<>~#|".contains(ch) {
            out.push('\\');
        }
        out.push(ch);
    }
}

/// The row of a note: its words at the edge of the column, in the small words of what is said beside the answer (the quiet ones for a
/// note, red for a failure), set by the library as the answer is, so that a drag selects them and they are copied with the rest.
pub(super) fn row(ix: usize, text: &str, bad: bool, theme: Theme) -> AnyElement {
    let ink = if bad { red(theme) } else { dim(theme) };
    let body = div()
        .w_full()
        .text_size(px(META))
        .text_color(ink)
        .line_height(relative(1.5))
        .child(prose_view_shared(("chat-note", part_id(ix, 0)), SharedString::from(markdown_of(text)), theme));
    named(body, move || format!("chat-note-{ix}")).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_without_a_mark_are_the_words_and_a_pair_of_backticks_is_code() {
        let plain = "Undo is not available here: this folder is not a git repository.";
        assert_eq!(markdown_of(plain), plain);
        let said = "Undo is not available here: this folder is not a git repository. Run `git init` in it to turn it on.";
        assert_eq!(markdown_of(said), said);
    }

    #[test]
    fn a_mark_that_was_not_meant_as_one_is_said_as_what_it_was_written() {
        assert_eq!(markdown_of("a_b *c* [d] <e> & ~f~ #g | h"), r"a\_b \*c\* \[d\] \<e\> & \~f\~ \#g \| h");
        // A backtick with no partner is a backtick, and so is an empty pair.
        assert_eq!(markdown_of("it's a ` alone"), "it's a \\` alone");
        assert_eq!(markdown_of("two `` together"), "two \\`\\` together");
        // What looks like the start of a list is not one.
        assert_eq!(markdown_of("- not a list"), "\\- not a list");
        assert_eq!(markdown_of("+ not a list"), "\\+ not a list");
        assert_eq!(markdown_of("1. not a list"), "1\\. not a list");
        assert_eq!(markdown_of("2) not a list"), "2\\) not a list");
        assert_eq!(markdown_of("10 files changed"), "10 files changed");
    }

    #[test]
    fn a_line_that_was_ended_by_hand_is_ended_there_and_the_room_before_a_line_is_dropped() {
        assert_eq!(markdown_of("one\ntwo"), "one\\\ntwo");
        assert_eq!(markdown_of("one\n    four spaces are not code"), "one\\\nfour spaces are not code");
    }

    #[test]
    fn a_path_is_code_and_an_address_is_a_link_and_the_full_stop_after_them_is_not_part_of_them() {
        assert_eq!(markdown_of("Saved /Users/me/a_b.png."), "Saved `/Users/me/a_b.png`.");
        assert_eq!(markdown_of("Saved ~/notes/x_y.txt, then ./z"), "Saved `~/notes/x_y.txt`, then `./z`");
        assert_eq!(markdown_of("Try /compact now"), "Try `/compact` now");
        assert_eq!(markdown_of("See https://example.dev/a_b."), "See <https://example.dev/a_b>.");
        // Not paths: a word with a slash in it, a lone slash, a path that is code already.
        assert_eq!(markdown_of("and/or a / b"), "and/or a / b");
        assert_eq!(markdown_of("Saved `/x/y_z`"), "Saved `/x/y_z`");
    }
}
