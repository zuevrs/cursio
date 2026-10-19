//! A note of the conversation (`Item::Note`): what the window or the agent says besides the answer, in the chat's own small words, so that
//! it can be selected and copied as everything else that is said is. A note has ONE look: a small grey line (red only for a failure) of
//! plain words, with no mark of Markdown, no longer than a line of the narrowest pane; what more it said is behind `Details`.

use super::*;

/// How many letters of a note stand on one line of a pane that is 360 points wide, in `META` size, with the room that `Details` takes:
/// the line is about 265 points there, and a letter of a font that is wide for its size is 6.6, so that 36 are a line in any font.
pub(super) const ONE_LINE: usize = 36;

/// The words of the button that opens what a note said besides its line, and of the one that shuts it.
const DETAILS: &str = "Details";
const HIDE: &str = "Hide";

/// What a note shows: its line, and under `Details` what it said besides (the lines after the first, or the rest of a first line that
/// is longer than a line). Nothing that it said is lost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Look {
    pub(super) line: String,
    pub(super) more: Option<String>,
}

/// The look of a note's words: its first line, in plain words, when that is one line long; else the first sentence of it, when that is;
/// else as many whole words of it as stand on a line, and then all of it is behind `Details`.
pub(super) fn look_of(text: &str) -> Look {
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty()).map(unmarked);
    let first = lines.next().unwrap_or_default();
    let mut more: Vec<String> = Vec::new();
    let line = if first.chars().count() <= ONE_LINE {
        first
    } else if let Some((sentence, rest)) = first_sentence(&first) {
        more.push(rest);
        sentence
    } else {
        more.push(first.clone());
        cut_at_a_word(&first)
    };
    more.extend(lines);
    Look { line, more: (!more.is_empty()).then(|| more.join("\n")) }
}

/// A line with its pairs of backticks taken away: the words between them stay, as they were not a mark but the way a name was set in code.
/// A backtick that has no partner is a backtick.
fn unmarked(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open) = rest.find('`') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('`') {
            Some(close) if close > 0 => {
                out.push_str(&after[..close]);
                rest = &after[close + 1..];
            }
            _ => {
                out.push('`');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The first sentence of a line, with its full stop, when it is one line long and something follows it, and what follows.
fn first_sentence(line: &str) -> Option<(String, String)> {
    let end = ['.', '!', '?'].into_iter().filter_map(|stop| line.find(&format!("{stop} "))).min()?;
    let (sentence, rest) = (&line[..=end], line[end + 1..].trim());
    (sentence.chars().count() <= ONE_LINE && !rest.is_empty()).then(|| (sentence.to_string(), rest.to_string()))
}

/// As many whole words of a line as stand on one line, and the mark that there is more. A word that is longer than the line (an
/// address) is cut where the line ends, for there is no space to cut it at.
fn cut_at_a_word(line: &str) -> String {
    let cut: String = line.chars().take(ONE_LINE).collect();
    let end = if line.chars().nth(ONE_LINE) == Some(' ') { cut.len() } else { cut.rfind(' ').unwrap_or(cut.len()) };
    format!("{}\u{2026}", cut[..end].trim_end_matches([' ', ',', ';', ':', '-', '.']))
}

/// The words of a note as the library's Markdown has them: nothing in them is a mark, and a note shows none (a pair of backticks is the
/// words between them, a path is as it is written, and no word is set in code); an address is a link, and every other mark stays what
/// it was written as. A line that was ended by hand is ended there.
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

/// A line with its pairs of backticks taken away (the words between them are plain words, set by `plain` as the others are); a backtick
/// that has no partner on the line, or none that holds anything, is said as a backtick.
fn inline(line: &str, out: &mut String) {
    let mut rest = line;
    while let Some(open) = rest.find('`') {
        plain(&rest[..open], out);
        let after = &rest[open + 1..];
        match after.find('`') {
            Some(close) if close > 0 => {
                plain(&after[..close], out);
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

/// Plain words: each word is set by `word_of`, with the spaces between them as they were.
fn plain(words: &str, out: &mut String) {
    for (at, word) in words.split(' ').enumerate() {
        if at > 0 {
            out.push(' ');
        }
        word_of(word, out);
    }
}

/// One word: an address is a link (what a full stop or a comma after it is not part of), and the marks of any other word, a path too,
/// are said as they were written.
fn word_of(word: &str, out: &mut String) {
    let stem = word.trim_end_matches(['.', ',', ';', ':', ')', '!', '?']);
    let tail = &word[stem.len()..];
    if is_address(stem) {
        out.push('<');
        out.push_str(stem);
        out.push('>');
    } else {
        escape(stem, out);
    }
    escape(tail, out);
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

/// The row of a note: its line at the edge of the column, in the small words of what is said beside the answer (the quiet ones for a note,
/// red for a failure), set by the library as the answer is, so that a drag selects them and they are copied with the rest; and, when it
/// said more than the line, `Details` at the end of the line, which opens the rest under it.
pub(super) fn row(ix: usize, text: &str, bad: bool, expanded: bool, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let look = look_of(text);
    let ink = if bad { red(theme) } else { dim(theme) };
    let words = move |at: usize, said: &str| {
        div()
            .w_full()
            .min_w_0()
            .text_size(px(META))
            .text_color(ink)
            .line_height(relative(1.5))
            .child(prose_view_shared(("chat-note", part_id(ix, at)), SharedString::from(markdown_of(said)), theme))
    };
    let toggle = look.more.is_some().then(|| details_toggle(ix, expanded, theme, view, cx));
    let line = div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(S2))
        .child(div().flex_1().min_w_0().child(named(words(0, &look.line), move || format!("chat-note-{ix}"))))
        .children(toggle);
    let more = look.more.as_deref().filter(|_| expanded).map(|more| named(words(1, more), move || format!("chat-note-{ix}-more")));
    div().w_full().flex().flex_col().child(line).children(more).into_any_element()
}

/// The button at the end of a note's line that opens what the note said besides, and shuts it (`chat-note-more-N`): as high as the
/// other small buttons of a row, so that a thumb finds it.
fn details_toggle(ix: usize, expanded: bool, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let name = format!("chat-note-more-{ix}");
    let handle = view.read_with(cx, |this, cx| this.stop_handle(&name, cx)).unwrap_or_else(|_| cx.focus_handle());
    let view = view.clone();
    let toggle = div()
        .id(("chat-note-more", ix))
        .flex_none()
        .h(px(PILL))
        .min_w(px(PILL))
        .px(px(S1))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .rounded(px(crate::design::R_SMALL))
        .text_size(px(META))
        .text_color(dim(theme))
        .hover(move |style| style.text_color(theme.text))
        .child(if expanded { HIDE } else { DETAILS })
        .on_click(move |_: &ClickEvent, _, cx| {
            view.update(cx, |this, cx| this.toggle(&format!("note-{ix}"), ix, cx)).ok();
        });
    let shown = name.clone();
    named(crate::controls::key_stop(toggle, &handle, name, &theme), move || shown.clone()).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_without_a_mark_are_the_words_and_a_pair_of_backticks_is_the_words_between_them() {
        let plain = "This folder has more than 50000 files, which is too many for undo to keep.";
        assert_eq!(markdown_of(plain), plain);
        let said = "Open the thread in a folder that exists. Run `git init` in it to turn it on.";
        assert_eq!(markdown_of(said), "Open the thread in a folder that exists. Run git init in it to turn it on.");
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
    fn a_path_is_plain_words_and_an_address_is_a_link_and_the_full_stop_after_it_is_not_part_of_it() {
        assert_eq!(markdown_of("Saved /Users/me/a_b.png."), "Saved /Users/me/a\\_b.png.");
        assert_eq!(markdown_of("Saved ~/notes/x_y.txt, then ./z"), "Saved \\~/notes/x\\_y.txt, then ./z");
        assert_eq!(markdown_of("Try /compact now"), "Try /compact now");
        assert_eq!(markdown_of("See https://example.dev/a_b."), "See <https://example.dev/a_b>.");
        assert_eq!(markdown_of("and/or a / b"), "and/or a / b");
        assert_eq!(markdown_of("Saved `/x/y_z`"), "Saved /x/y\\_z");
    }

    fn look(line: &str, more: Option<&str>) -> Look {
        Look { line: line.into(), more: more.map(str::to_string) }
    }

    #[test]
    fn a_note_of_one_short_line_is_that_line_and_has_nothing_behind_details() {
        assert_eq!(look_of("Handed off to Codex"), look("Handed off to Codex", None));
        assert_eq!(look_of("  compacted: 120k -> 20k \n"), look("compacted: 120k -> 20k", None));
        assert_eq!(look_of(""), look("", None));
        // Exactly a line is a line.
        let full = "x".repeat(ONE_LINE);
        assert_eq!(look_of(&full), look(&full, None));
    }

    #[test]
    fn what_a_note_says_after_its_first_line_is_behind_details_and_none_of_it_is_lost() {
        let said = "This turn cannot be undone\nThe folder is too big.\n\nTo keep more, raise a key.";
        assert_eq!(look_of(said), look("This turn cannot be undone", Some("The folder is too big.\nTo keep more, raise a key.")));
    }

    #[test]
    fn a_first_line_that_is_longer_than_a_line_is_cut_at_its_first_sentence_or_at_a_word_and_all_of_it_is_behind_details() {
        // A long first line of two sentences: the first, when it fits, and the rest.
        let restart = "Went back to before this message. The agent was started again and told what was said before it";
        assert_eq!(look_of(restart), look("Went back to before this message.", Some("The agent was started again and told what was said before it")));
        // One long sentence is cut at a word, with the mark that there is more, and says all of itself behind `Details`.
        let long = "codex finished: the build of the whole workspace in release mode and every test of it";
        let seen = look_of(long);
        assert!(seen.line.ends_with('\u{2026}') && seen.line.chars().count() <= ONE_LINE + 1, "{seen:?}");
        assert!(long.starts_with(seen.line.trim_end_matches('\u{2026}')), "a cut is a beginning: {seen:?}");
        assert!(!seen.line.trim_end_matches('\u{2026}').ends_with(' '), "{seen:?}");
        assert_eq!(seen.more.as_deref(), Some(long));
        // A word with no space in it is cut where the line ends.
        let word = "x".repeat(ONE_LINE + 10);
        assert_eq!(look_of(&word).line.chars().count(), ONE_LINE + 1);
    }

    #[test]
    fn the_marks_of_a_note_are_taken_out_of_its_line_and_out_of_what_is_behind_details() {
        let seen = look_of("Run `git init` here\nthen `git add .` and /tmp/a_b");
        assert_eq!(seen, look("Run git init here", Some("then git add . and /tmp/a_b")));
        assert!(!look_of("`a` `b`").line.contains('`'));
    }
}
