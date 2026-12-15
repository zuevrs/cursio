//! A pasted text is one file, whole, whatever it is made of: a line break of either kind, a NUL, an escape, a mark with nothing before it, a joiner at the end, a run that reads from the right, letters of
//! four bytes. The file is the text byte for byte and what the chip says of it is its size, and what the tooltip shows of it is never more than the lines that it has.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::{hostile, scratch::Scratch};

#[cfg(unix)]
#[test]
fn the_file_under_a_chip_is_the_pasted_text_byte_for_byte_whatever_the_text_is_made_of() {
    let dir = Scratch::new("paste-chip-whole");
    for (name, text) in hostile::texts() {
        if text.is_empty() {
            continue;
        }
        // Said over and over until it is a paste (more than a thousand characters), and with the last line that the text has, as it ends.
        let words = hostile::long_of(&text, MOST_CHARS + 1);
        assert!(is_long(&words), "`{name}`: {} characters", words.chars().count());
        let kept = keep(words.clone(), &dir).unwrap_or_else(|why| panic!("`{name}` was not kept: {why}"));
        assert!(std::fs::read(&kept.path).unwrap() == words.as_bytes(), "`{name}`: the file is not the text");
        assert_eq!(kept.size, words.len() as u64, "`{name}`");
        assert_eq!(kept.lines, lines_in(words.as_bytes()), "`{name}`: the lines that the chip says are the lines that there are");
        let shown = tip(&words).map_or(0, |lines| lines.lines().count());
        assert!(shown <= TIP_LINES + 1, "`{name}`: the tooltip shows {shown} lines");
    }
}
