//! Where a text may be cut so that nothing a person reads is torn: between whole grapheme clusters (UAX #29), never inside one. A family
//! of emoji is seven `char`s joined, a flag is two, a letter with its accents is as many as it has marks, and a cut made between `char`s
//! leaves half a family, one letter of a flag, or an `e` that lost its accent. Every cut of a person's text (a tab's name, a title, a chip,
//! a line of the rail) asks here where the last whole cluster within its count ends.
//!
//! The unit of a count stays the `char`, as it was (a cell is another matter: a wide letter is two); only the place of the cut moves, to the
//! edge of the last cluster that fits. A cluster that is longer than the count by itself (a family cut to six) leaves nothing: a bare
//! ellipsis is better than half a family.

use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

/// The longest start of `text` that is whole clusters and has at most `most` chars; the text itself when it has no more than that.
/// It looks at no more than `most + 1` chars of the text, so a cut of a line of 20 MB costs what a cut of a short one does: one char past
/// the count is all a boundary needs from its right (whether the next char joins the cluster before it).
pub fn head(text: &str, most: usize) -> &str {
    if text.len() <= most {
        return text;
    }
    let probe = match text.char_indices().nth(most.saturating_add(1)) {
        Some((at, _)) => &text[..at],
        None => text,
    };
    let mut chars = 0;
    let mut end = 0;
    for (at, cluster) in probe.grapheme_indices(true) {
        chars += cluster.chars().count();
        if chars > most {
            break;
        }
        end = at + cluster.len();
    }
    &text[..end]
}

/// The longest start of `text` that is whole clusters and has at most `most` BYTES; the text itself when it has no more than that. For a cut
/// by size in bytes (a row of the Thread: b476, `chat_ui::piece_cut`), where `head` counts chars. It looks at the cluster that the cut falls in
/// and no further, so a cut of a line of 20 MB costs what a cut of a short one does. A cluster that is longer than `most` by itself leaves
/// nothing, as it does for `head`; a caller that must go on takes one char then.
pub fn head_bytes(text: &str, most: usize) -> &str {
    if text.len() <= most {
        return text;
    }
    let mut end = most;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let mut cursor = GraphemeCursor::new(end, text.len(), true);
    if !cursor.is_boundary(text, 0).unwrap_or(true) {
        end = cursor.prev_boundary(text, 0).ok().flatten().unwrap_or(0);
    }
    &text[..end]
}

/// Whether a cluster begins at byte `at` of `text`, or the text ends there: a cut at `at` tears nothing (b476). A place that is not the start of
/// a char is no edge. A space with an accent after it is one cluster, so the place after the space is not.
pub fn is_edge(text: &str, at: usize) -> bool {
    if at == 0 || at == text.len() {
        return true;
    }
    if at > text.len() || !text.is_char_boundary(at) {
        return false;
    }
    GraphemeCursor::new(at, text.len(), true).is_boundary(text, 0).unwrap_or(true)
}

/// Where the cluster that ends at byte `at` of `text` begins: the place that Backspace and Left go back to, `0` at the start of the text. A place inside a cluster goes back to where that cluster
/// begins, and one inside a char to the char before it. It reads the cluster and no more of the text (a flag looks back to the start of its run of flag letters, a family to its first member), so a
/// key in a text of twenty megabytes costs what one in a short text costs.
#[cfg(any(feature = "gui", test))]
pub fn edge_before(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    if at == 0 {
        return 0;
    }
    GraphemeCursor::new(at, text.len(), true)
        .prev_boundary(text, 0)
        .ok()
        .flatten()
        .unwrap_or_else(|| text[..at].char_indices().next_back().map_or(0, |(start, _)| start))
}

/// Where the cluster that begins at byte `at` of `text` ends: the place that Delete and Right go on to, the end of the text at its end. A place inside a cluster goes on to where that cluster ends,
/// and one inside a char to the char after it. Where it cannot tell, it is one char on, so a key never stands still.
#[cfg(any(feature = "gui", test))]
pub fn edge_after(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at += 1;
    }
    if at == text.len() {
        return at;
    }
    GraphemeCursor::new(at, text.len(), true)
        .next_boundary(text, 0)
        .ok()
        .flatten()
        .unwrap_or_else(|| at + text[at..].chars().next().map_or(0, char::len_utf8))
}

/// The letter next to the caret at byte `caret` of `text`, behind it (`back`) or in front of it, when it is made of more than one char: the bytes that it takes. A family of emoji, a flag, an emoji
/// with a skin tone and a letter with an accent of its own are such letters, and a key that goes by one `char` takes a part of each and leaves the rest. `None` when the letter is one char, which that
/// key takes whole already, and where there is no letter on that side.
#[cfg(any(feature = "gui", test))]
pub fn whole_letter(text: &str, caret: usize, back: bool) -> Option<std::ops::Range<usize>> {
    let letter = if back { edge_before(text, caret)..caret } else { caret..edge_after(text, caret) };
    text.get(letter.clone())?.chars().nth(1).is_some().then_some(letter)
}

/// The longest end of `text` that is whole clusters and has at most `most` chars; the text itself when it has no more than that. What
/// comes before the end decides where a cluster begins (a flag is two letters from the start of its run, a family is joined from its first
/// member), so unlike `head` it reads the text from its right to as far as the count needs and no further.
pub fn tail(text: &str, most: usize) -> &str {
    if text.len() <= most {
        return text;
    }
    let mut chars = 0;
    let mut start = text.len();
    for (at, cluster) in text.grapheme_indices(true).rev() {
        chars += cluster.chars().count();
        if chars > most {
            break;
        }
        start = at;
    }
    &text[start..]
}

/// What stays of `text` when it is cut to `most` LINES, and whether it was cut. A line is what a line break ends (`\n`, or `\r\n`): the unit that a person
/// counts forty short lines by. gpui's `line_clamp(n)` is no such cut. It counts only the lines that a WRAP makes inside each line and never the lines
/// themselves (`text_system.rs`, `shape_text`: `wrapped_lines += layout.wrap_boundaries.len()`), so a prompt of forty short lines, which has no wrap at
/// all, stayed forty lines in a box that was to be four (b562). A box that shows words by lines cuts them here first and keeps `line_clamp` for the
/// lines that a wrap makes.
///
/// The text itself and `false` when it has no more than `most` lines; else its first `most` lines without the break that ends the last of them, and
/// `true`. A blank line and a line of only spaces are lines (each takes a line of height), a break at the very end of the text begins none, and only
/// `\n` breaks (gpui lays a `\u{2028}` or a lone `\r` out in the line it stands in). A cut at a break is never inside a cluster (a break is a control,
/// and UAX #29 breaks on both sides of one), so a family of emoji is whole or not there. It reads as far as the end of the last line it keeps (all of a
/// text that is not cut, which it must read to say so) and never the rest of one that is, so a text of twenty megabytes costs what its first lines cost.
pub fn clamp_lines(text: &str, most: usize) -> (&str, bool) {
    let (mut end, mut at) = (0, 0);
    for _ in 0..most {
        let Some(rel) = text[at..].find('\n') else { return (text, false) };
        let line_end = at + rel;
        end = if text[..line_end].ends_with('\r') { line_end - 1 } else { line_end };
        at = line_end + 1;
    }
    if at >= text.len() { (text, false) } else { (&text[..end], true) }
}

/// What stands where the middle of a name was taken out: the ellipsis.
const MIDDLE_MARK: &str = "\u{2026}";

/// A file's `name` in at most `most` chars with its middle taken out: the start of the name, an ellipsis, and the end of it with the extension
/// whole, so that `report-final-version-2.pdf` is told from `report-final-draft.pdf` and neither is taken for a `.md` (a cut at the end, which is
/// what `head` makes, loses the type first). A name that is not longer than `most` is kept whole, and a `most` of nothing leaves nothing.
/// Both ends are whole clusters (`head`, `tail`): a family of emoji, a flag or a letter with its accents is never torn, and where an end cannot
/// have even one whole cluster it has none and the ellipsis stands there.
pub fn middle(name: &str, most: usize) -> String {
    if most == 0 {
        return String::new();
    }
    match kept(name, most) {
        Some((start, end)) => format!("{start}{MIDDLE_MARK}{end}"),
        None => name.to_string(),
    }
}

/// The longest `middle` of `name` that `fits`, which the caller decides by measuring the text as it is drawn (a wide letter takes two cells and
/// a narrow one less than one, so a count of chars is not a width). The name itself when it fits; the ellipsis alone when no cut does. The count
/// is found by halving, so a name of a thousand chars is measured about ten times.
pub fn middle_to_fit(name: &str, fits: impl Fn(&str) -> bool) -> String {
    if fits(name) {
        return name.to_string();
    }
    let mut best = MIDDLE_MARK.to_string();
    let (mut low, mut high) = (1, name.chars().count().saturating_sub(1));
    while low <= high {
        let mid = low + (high - low) / 2;
        let cut = middle(name, mid);
        if fits(&cut) {
            best = cut;
            low = mid + 1;
        } else {
            high = mid - 1;
        }
    }
    best
}

/// The longest start of `text` that ends where a WORD ends and, with the ellipsis after it, `fits`: what a line of words says when it has less room than it needs and
/// must not leave half a word (`pre-approv…`) behind. The text itself when it fits. None where no cut at the end of a word fits (the first word is wider than the room, or
/// the text is one word), and the caller keeps what its layout does at a letter. The mark stands right after the last word: a comma or a colon that ended it is dropped, and so is a dash
/// that stood alone after it, and the caller measures (`fits` is asked with the mark in), since a count of chars is not a width.
pub fn words_to_fit(text: &str, fits: impl Fn(&str) -> bool) -> Option<String> {
    if fits(text) {
        return Some(text.to_string());
    }
    let mut ends: Vec<usize> = text
        .char_indices()
        .filter(|(at, letter)| letter.is_whitespace() && is_edge(text, *at) && text[..*at].chars().next_back().is_some_and(|before| !before.is_whitespace()))
        .map(|(at, _)| at)
        .collect();
    ends.reverse();
    ends.into_iter().find_map(|end| {
        let start = text[..end].trim_end_matches(|letter: char| letter.is_whitespace() || matches!(letter, ',' | ';' | ':' | '-' | '\u{2013}' | '\u{2014}'));
        let cut = format!("{start}{MIDDLE_MARK}");
        (!start.is_empty() && fits(&cut)).then_some(cut)
    })
}

/// What stays of `name` when it is cut to `most` chars (the ellipsis is one of them): its start, and its end with the extension. None when the
/// name needs no cut.
fn kept(name: &str, most: usize) -> Option<(&str, &str)> {
    if name.len() <= most || name.chars().count() <= most {
        return None;
    }
    let room = most.saturating_sub(1);
    let ext = extension(name);
    // The extension is kept apart, whole, only when a char of the start and one of the end stay with it: a type with none of the name says too little.
    let apart = if !ext.is_empty() && ext.chars().count() + 2 <= room { ext } else { "" };
    let stem = &name[..name.len() - apart.len()];
    let room = room - apart.chars().count();
    // The end of the name is asked for first, its smaller half; the start takes the most that is left, and what the start could not use (a cluster
    // that is too long for it) goes to the end.
    let first = tail(stem, room / 2);
    let start = head(stem, room - first.chars().count());
    let last = tail(stem, room - start.chars().count());
    Some((start, &name[name.len() - last.len() - apart.len()..]))
}

/// The extension of `name` with its dot (`.pdf`), nothing when there is none. The dot of a hidden file (`.gitignore`) is the first letter of its
/// name and not the start of an extension, a dot that ends the name has nothing after it, and the dot must be where a cluster begins.
fn extension(name: &str) -> &str {
    let Some(dot) = name.rfind('.') else { return "" };
    if dot == 0 || dot + 1 >= name.len() || !name.grapheme_indices(true).any(|(at, _)| at == dot) {
        return "";
    }
    &name[dot..]
}

/// A name of the person's as the one line that a row of a list has: a line break, a tab or another control becomes one replacement mark, so that
/// it stays on the line and does not push the rows under it down or write over them. What is drawn is changed and the name that is acted on is not.
pub fn on_one_line(name: &str) -> std::borrow::Cow<'_, str> {
    if name.chars().any(char::is_control) {
        std::borrow::Cow::Owned(name.chars().map(|ch| if ch.is_control() { '\u{fffd}' } else { ch }).collect())
    } else {
        std::borrow::Cow::Borrowed(name)
    }
}

/// A character that takes no room and says nothing, or that makes text run the other way round: pasted into a name
/// it would pass for nothing and change what the rest looks like. Here and not in `tabs` because the headless build (which has no
/// window module) refuses a task's name by it too (`worktree::tidy_name`).
pub fn is_unseen(ch: char) -> bool {
    matches!(ch, '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
}

/// The two joiners that hold something together and are not for the eye on their own: U+200C (zero-width non-joiner) and U+200D (zero-width joiner).
pub fn is_joiner(ch: char) -> bool {
    matches!(ch, '\u{200c}' | '\u{200d}')
}

/// `text` without what is not for the eye (`is_unseen`), except the joiners that have a letter or an emoji on each side: those make a family of emoji one picture and keep the letters of Persian
/// and of some other scripts from running into each other, so a name without them reads as another. A joiner beside a blank, a digit, a mark of its own or the end of the text joins nothing and goes
/// with the rest. The side before is the cluster that ends there (a letter with its virama or its accent counts as its letter, an emoji with its skin tone as its emoji).
pub fn without_unseen_keeping_joiners(text: &str) -> String {
    let mut seen = String::with_capacity(text.len());
    let mut after = text.chars().peekable();
    while let Some(ch) = after.next() {
        let kept = !is_unseen(ch) || (is_joiner(ch) && after.peek().is_some_and(|next| carries(*next)) && head_of_last_cluster(&seen).is_some_and(carries));
        if kept {
            seen.push(ch);
        }
    }
    seen
}

/// How many characters back from a joiner are looked at to find the cluster that ends there. A letter with its marks, or a few emoji joined, is far shorter; a name that is one cluster of
/// thousands of characters (a chain of emoji, a letter under a pile of marks) is read by its last stretch, so that cleaning it is one pass over the text and not one more for each joiner in it.
const JOINER_LOOKBACK: usize = 64;

/// The first character of the cluster that ends `text`, as far back as `JOINER_LOOKBACK` characters see it.
fn head_of_last_cluster(text: &str) -> Option<char> {
    let from = text.char_indices().rev().nth(JOINER_LOOKBACK).map_or(0, |(at, _)| at);
    text[from..].graphemes(true).next_back().and_then(|cluster| cluster.chars().next())
}

/// Whether a joiner has something to hold on `ch`'s side: a letter, or an emoji.
fn carries(ch: char) -> bool {
    ch.is_alphabetic() || is_pictograph(ch)
}

/// Whether `ch` is a picture that other pictures join with (an emoji, a heart, a flame: `Extended_Pictographic`). The library has no name for the property, but it has the rule that it makes (UAX #29,
/// GB11): two of them with a joiner between are one cluster, and no other pair is. A mark that goes on the letter before it (an accent, a joiner) is one cluster with any such pair too, so the first
/// probe says that `ch` begins a cluster of its own.
fn is_pictograph(ch: char) -> bool {
    format!("a{ch}").graphemes(true).count() == 2 && format!("{ch}\u{200d}{ch}").graphemes(true).count() == 1
}

/// The clusters of `text` (UAX #29), each with the byte where it begins: a letter and the marks that stand on it, a flag, a family of emoji, one at
/// a time. `fold` puts a text in the one form cluster by cluster with it, so that a stretch of the folded text is always a whole cluster of the
/// original. Only the window draws what a search found in the accent, so the headless build does not have it.
pub fn clusters(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.grapheme_indices(true)
}

#[cfg(test)]
mod middle_tests;
#[cfg(test)]
mod words_to_fit_tests;
#[cfg(test)]
mod text_folding_tests;
#[cfg(test)]
mod head_bytes_tests;
#[cfg(test)]
mod clamp_lines_tests;
#[cfg(all(test, feature = "gui"))]
mod clusters_tests;
#[cfg(test)]
mod joiners_kept_tests;
#[cfg(test)]
mod whole_letter_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::hostile;

    const FAMILY: &str = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";

    #[test]
    fn a_text_that_is_not_longer_than_the_count_is_kept_whole() {
        for text in ["", "abc", "e\u{301}", FAMILY, "\u{1F1F7}\u{1F1FA}"] {
            let chars = text.chars().count();
            assert_eq!((head(text, chars), tail(text, chars)), (text, text), "{text:?}");
            assert_eq!((head(text, usize::MAX), tail(text, usize::MAX)), (text, text), "{text:?}");
        }
    }

    #[test]
    fn a_family_is_kept_whole_or_not_at_all() {
        assert_eq!(FAMILY.chars().count(), 7);
        let text = format!("{FAMILY} home");
        assert_eq!(head(&text, 7), FAMILY);
        assert_eq!(head(&text, 6), "", "half a family is not shown");
        assert_eq!(head(&text, 3), "");
        let text = format!("home {FAMILY}");
        assert_eq!(tail(&text, 7), FAMILY);
        assert_eq!(tail(&text, 6), "");
        assert_eq!(head(&text, 6), "home ");
    }

    #[test]
    fn a_flag_is_two_letters_and_a_run_of_flags_is_cut_between_pairs() {
        let flags = "\u{1F1F7}\u{1F1FA}\u{1F1FA}\u{1F1F8}\u{1F1EF}\u{1F1F5}";
        assert_eq!(head(flags, 4), "\u{1F1F7}\u{1F1FA}\u{1F1FA}\u{1F1F8}");
        assert_eq!(head(flags, 3), "\u{1F1F7}\u{1F1FA}", "a third letter would be the first of another flag");
        assert_eq!(head(flags, 1), "");
        assert_eq!(tail(flags, 3), "\u{1F1EF}\u{1F1F5}");
        // Where a run of letters has an odd one at its start, the pairs begin there: the text "a" then three letters.
        let odd = "a\u{1F1F7}\u{1F1FA}\u{1F1FA}";
        assert_eq!(tail(odd, 2), "\u{1F1FA}", "the last letter has no partner and is a cluster of its own");
    }

    #[test]
    fn a_letter_keeps_its_accents_and_a_skin_tone_and_a_keycap_their_parts() {
        let accents = "e\u{301}e\u{301}e\u{301}";
        assert_eq!(head(accents, 3), "e\u{301}");
        assert_eq!(head(accents, 4), "e\u{301}e\u{301}");
        assert_eq!(head(accents, 1), "");
        assert_eq!(tail(accents, 3), "e\u{301}");
        assert_eq!(head("a\u{300}\u{301}\u{302}\u{303}\u{304}b", 4), "", "a stack of marks is one letter");
        assert_eq!(head("\u{1F44D}\u{1F3FD}x", 1), "");
        assert_eq!(head("\u{1F44D}\u{1F3FD}x", 2), "\u{1F44D}\u{1F3FD}");
        assert_eq!(head("1\u{fe0f}\u{20e3}2", 2), "");
        assert_eq!(head("1\u{fe0f}\u{20e3}2", 3), "1\u{fe0f}\u{20e3}");
        assert_eq!(head("a\r\nb", 2), "a", "a line break of two bytes is one");
    }

    /// The whole table, at every count: what is kept is a start (an end) of the text that ends (begins) where a cluster does, is no longer than
    /// asked, and is as long as it can be: the next cluster would have been too much.
    #[test]
    fn every_hostile_text_is_cut_whole_and_as_long_as_the_count_allows() {
        let counts = (0..=40).chain([100, usize::MAX]);
        for (name, text) in hostile::texts() {
            let edges: Vec<usize> = text.grapheme_indices(true).map(|(at, _)| at).chain(std::iter::once(text.len())).collect();
            for most in counts.clone() {
                let kept = head(&text, most);
                assert!(text.starts_with(kept) && edges.contains(&kept.len()), "`{name}` at {most}: {kept:?} does not end where a cluster does");
                assert!(kept.chars().count() <= most, "`{name}` at {most}: {} chars", kept.chars().count());
                if let Some(next) = text[kept.len()..].graphemes(true).next() {
                    assert!(kept.chars().count() + next.chars().count() > most, "`{name}` at {most}: {kept:?} left room for {next:?}");
                }
                let kept = tail(&text, most);
                assert!(text.ends_with(kept) && edges.contains(&(text.len() - kept.len())), "`{name}` at {most}: {kept:?} does not begin where a cluster does");
                assert!(kept.chars().count() <= most, "`{name}` at {most}: {} chars", kept.chars().count());
                if let Some(before) = text[..text.len() - kept.len()].graphemes(true).next_back() {
                    assert!(kept.chars().count() + before.chars().count() > most, "`{name}` at {most}: {kept:?} left room for {before:?}");
                }
            }
        }
    }

    #[test]
    fn a_line_of_millions_of_marks_is_cut_with_a_look_at_a_few_of_them() {
        // One letter and then a mark after a mark: a cluster as long as the line. `head` reads `most + 1` chars of it and says that the
        // cluster does not fit; it does not read the rest to find where it ends (the same cut on 20 MB would take a long time, not a wrong answer).
        let line = format!("e{}", "\u{301}".repeat(5_000_000));
        assert_eq!(head(&line, 100), "");
        assert_eq!(head(&format!("ab{}", "\u{301}".repeat(1000)), 100), "a");
    }
}

#[cfg(test)]
mod one_line_tests {
    use super::on_one_line;
    use std::borrow::Cow;

    #[test]
    fn a_name_with_a_break_in_it_is_one_line_and_a_plain_name_is_left_as_it_is() {
        assert_eq!(on_one_line("two\nlines.txt"), "two\u{fffd}lines.txt");
        assert_eq!(on_one_line("tab\there\r\n\u{1b}[31mred"), "tab\u{fffd}here\u{fffd}\u{fffd}\u{fffd}[31mred");
        assert!(matches!(on_one_line("na\u{ef}ve caf\u{e9} \u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}.txt"), Cow::Borrowed(_)), "a name without a control is not copied");
        assert_eq!(on_one_line(""), "");
    }
}
