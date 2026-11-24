//! Whatever a file has in it and whatever words are looked for, a line is told when the line and the words, both in the one form (`fold::lower`), say them, and no other is; and
//! a row that is told is fit to be shown. The hostile texts are the lines, and the stretches of each of them are the words, so that the letters whose small form is not
//! the one that a byte search sees (the dotted capital I, the sign of the Kelvin), a letter and its mark apart, and the clusters at every cut are all in it.

use super::*;
use crate::testkit::hostile;

/// The numbers of the lines of `content` that say the words by the one rule (`fold::lower` on both sides), which is what the look has to tell.
fn numbers_by_the_rule(content: &[u8], folded: &str) -> Vec<usize> {
    content
        .split(|byte| *byte == b'\n')
        .enumerate()
        .filter(|(_, raw)| crate::fold::lower(&String::from_utf8_lossy(raw)).contains(folded))
        .map(|(index, _)| index + 1)
        .collect()
}

/// The numbers of the lines that a search of bytes tells for a word of plain ASCII, as the look did before the lines that have a letter that is not plain ASCII were held up in the one form.
fn numbers_by_the_bytes(content: &[u8], folded: &str) -> Vec<usize> {
    let says = |raw: &[u8]| {
        if folded.is_ascii() { find_ascii(raw, folded.as_bytes()).is_some() } else { !raw.is_ascii() && crate::fold::lower(&String::from_utf8_lossy(raw)).contains(folded) }
    };
    content.split(|byte| *byte == b'\n').enumerate().filter(|(_, raw)| says(raw)).map(|(index, _)| index + 1).collect()
}

#[test]
fn the_lines_that_are_told_are_those_that_say_the_words_in_the_one_form_whatever_the_text_is() {
    // How many times the search of bytes and the one form tell different lines: the texts have to have such a line, or this says nothing of the one form.
    let mut apart = 0;
    for (name, text) in hostile::texts().into_iter().filter(|(_, text)| text.len() <= 160) {
        let edges: Vec<usize> = text.char_indices().map(|(at, _)| at).chain(Some(text.len())).collect();
        // The text between plain lines, and the same with a letter that is not ASCII at the end: a file is looked through whole as bytes where it is plain ASCII, and line by line where it is not.
        let contents = [format!("first line\n{text}\nlast line\n"), format!("first line\n{text}\nlast line\n\u{e9}\n")];
        for (from, &start) in edges.iter().enumerate() {
            for length in 2..=6 {
                let Some(&end) = edges.get(from + length) else { break };
                let words = &text[start..end];
                // What a person types in a field is no line break and no control character.
                if words.chars().any(char::is_control) {
                    continue;
                }
                let Some(needle) = Needle::new(words) else { continue };
                let places = marks(words, &text);
                assert!(places.windows(2).all(|two| two[0] < two[1]) && places.iter().all(|at| *at < text.chars().count()), "{name}: the marks of {words:?}: {places:?}");
                for content in &contents {
                    let rule = numbers_by_the_rule(content.as_bytes(), &needle.folded);
                    apart += usize::from(numbers_by_the_bytes(content.as_bytes(), &needle.folded) != rule);
                    let found = scan(content.as_bytes(), &needle);
                    let told: Vec<usize> = found.iter().flat_map(|(lines, ..)| lines.iter().map(|line| line.number)).collect();
                    let total = found.as_ref().map_or(0, |(lines, more, _)| lines.len() + more);
                    let first: Vec<usize> = rule.iter().copied().take(MOST_LINES).collect();
                    assert_eq!((told, total), (first, rule.len()), "{name}: the words {words:?} in {content:?}");
                    for line in found.iter().flat_map(|(lines, ..)| lines) {
                        assert!(!line.text.chars().any(|ch| ch.is_control() || bends(ch)), "{name}: {words:?}: a row with a character that is not fit to be shown: {:?}", line.text);
                        assert!(line.text.chars().count() <= MOST_SHOWN + 1, "{name}: {words:?}: a row of {} letters", line.text.chars().count());
                    }
                }
            }
        }
    }
    assert!(apart > 0, "no word of these texts is a line that a search of bytes gets wrong: the texts have lost the letters that the one form is for");
}
