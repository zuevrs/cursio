//! What a terminal would act on in a stranger's text, found so that it can be left out. The output of a command, a CI log and the words of an
//! agent reach a person's screen and another agent's line, and the escape sequences in them move the cursor, change colours, set the title or
//! the clipboard, or hand a program a whole string. Three places clean such text (`chat_tools::strip_ansi`, `acp::wire::inert`,
//! `gitops::inert`), and each used to end a sequence by a guess of its own: one that took a single byte after `ESC` printed the `B` of
//! `ESC ( B`, one that ran a control sequence on to the next letter ate the words after a cut-off `ESC [ 31`, and one that let a string with no
//! end run to the end of the text ate every line after it. All three read it by this grammar now (ECMA-48, the part that the terminals share):
//!
//! - `ESC`, any intermediate bytes (0x20 to 0x2f), and one final byte (0x30 to 0x7e): `ESC ( B`, `ESC 7`, `ESC c`.
//! - A control sequence (`ESC [`, or U+009B alone): parameter bytes (0x30 to 0x3f), intermediate bytes (0x20 to 0x2f), one final byte (0x40 to
//!   0x7e). Any other byte ends the sequence where it stands, and is text.
//! - A string, begun by `ESC ]` (OSC), `ESC P` (DCS), `ESC X` (SOS), `ESC ^` (PM) or `ESC _` (APC), or by U+009D, U+0090, U+0098, U+009E or
//!   U+009F alone: it ends at the bell, at ST (`ESC \` or U+009C), or, when it has no end, at the end of its LINE. The end of the line, and the
//!   `ESC` of a sequence that begins inside the string, are not part of it: what follows is text again.
//!
//! A sequence takes the character that begins it and what the grammar lets follow, and never more: what is cut short ends where it is cut, and
//! the words after it are the person's. The reader goes forward once and looks at each byte of a sequence a few times, so the work grows with
//! the text and not with what a hostile text does with its escapes (`tests::a_megabyte_of_hostile_text_costs_a_few_looks_a_byte`).

use std::borrow::Cow;

/// Whether a character begins an escape sequence by itself: `ESC`, or one of the C1 characters that stand for an introducer in one character
/// (U+0090 DCS, U+0098 SOS, U+009B CSI, U+009D OSC, U+009E PM, U+009F APC).
fn begins(ch: char) -> bool {
    matches!(ch, '\u{1b}' | '\u{90}' | '\u{98}' | '\u{9b}' | '\u{9d}' | '\u{9e}' | '\u{9f}')
}

#[cfg(test)]
thread_local! {
    /// How many times the reader has looked at a byte on this thread: the test that bounds what a hostile text costs reads it.
    static LOOKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The byte at `at`, if there is one. Every look at the bytes of a sequence goes through here, so that a test can count them.
#[inline]
fn byte(bytes: &[u8], at: usize) -> Option<u8> {
    #[cfg(test)]
    LOOKS.with(|looks| looks.set(looks.get() + 1));
    bytes.get(at).copied()
}

/// The place after the bytes that are in `range`, counted from `at` (`at` itself when the byte there is not in it).
fn skip(bytes: &[u8], mut at: usize, range: std::ops::RangeInclusive<u8>) -> usize {
    while byte(bytes, at).is_some_and(|b| range.contains(&b)) {
        at += 1;
    }
    at
}

/// How many bytes follow the introducer of a control sequence and belong to it: parameter bytes, intermediate bytes, and the final byte if the
/// bytes have one.
fn csi_len(bytes: &[u8]) -> usize {
    let at = skip(bytes, skip(bytes, 0, 0x30..=0x3f), 0x20..=0x2f);
    at + usize::from(byte(bytes, at).is_some_and(|b| (0x40..=0x7e).contains(&b)))
}

/// How many bytes follow an `ESC` that opens neither a control sequence nor a string and belong to it: intermediate bytes, and the final byte if
/// the bytes have one.
fn escape_len(bytes: &[u8]) -> usize {
    let at = skip(bytes, 0, 0x20..=0x2f);
    at + usize::from(byte(bytes, at).is_some_and(|b| (0x30..=0x7e).contains(&b)))
}

/// How many bytes follow the introducer of a string and belong to it: up to and with the bell or ST that ends it, or up to (and not with) the
/// end of its line or the `ESC` that begins another sequence. A string with none of these runs to the end of the text.
fn string_len(bytes: &[u8]) -> usize {
    let mut at = 0;
    while let Some(b) = byte(bytes, at) {
        match b {
            0x07 => return at + 1,
            b'\n' | b'\r' => return at,
            0x1b => return if byte(bytes, at + 1) == Some(b'\\') { at + 2 } else { at },
            // U+009C, ST in one character, is C2 9C in UTF-8; C2 begins no other character.
            0xc2 if byte(bytes, at + 1) == Some(0x9c) => return at + 2,
            _ => at += 1,
        }
    }
    at
}

/// How many bytes the sequence at the front of `text` takes. `text` begins with a character that `begins` one.
fn sequence_len(text: &str) -> usize {
    let bytes = text.as_bytes();
    if bytes[0] != 0x1b {
        // A C1 character is C2 and the byte that says which, 0x90 to 0x9f.
        return 2 + if bytes[1] == 0x9b { csi_len(&bytes[2..]) } else { string_len(&bytes[2..]) };
    }
    match byte(bytes, 1) {
        Some(b'[') => 2 + csi_len(&bytes[2..]),
        Some(b']' | b'P' | b'X' | b'^' | b'_') => 2 + string_len(&bytes[2..]),
        _ => 1 + escape_len(&bytes[1..]),
    }
}

/// The escape sequences of `text` in order, each as the byte where it begins and how many bytes it takes. None takes a byte that another does.
fn sequences(text: &str) -> impl Iterator<Item = (usize, usize)> + '_ {
    let mut from = 0;
    std::iter::from_fn(move || {
        let at = from + text[from..].find(begins)?;
        let len = sequence_len(&text[at..]);
        from = at + len;
        Some((at, len))
    })
}

/// `text` with its escape sequences taken out and nothing else changed: the controls that are left (a bell, a stray C1 character) are for the
/// caller to drop by its own rule. The text itself, and no copy, when it has no sequence.
pub(crate) fn without_escapes(text: &str) -> Cow<'_, str> {
    let mut found = sequences(text).peekable();
    if found.peek().is_none() {
        return Cow::Borrowed(text);
    }
    let mut kept = String::with_capacity(text.len());
    let mut from = 0;
    for (at, len) in found {
        kept.push_str(&text[from..at]);
        from = at + len;
    }
    kept.push_str(&text[from..]);
    Cow::Owned(kept)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn plain(text: &str) -> String {
        without_escapes(text).into_owned()
    }

    /// How many looks at a byte it takes to read `text`.
    fn looks(text: &str) -> usize {
        LOOKS.with(|looks| looks.set(0));
        let kept = without_escapes(text);
        assert!(kept.len() <= text.len());
        LOOKS.with(Cell::get)
    }

    #[test]
    fn a_sequence_is_read_by_its_grammar_and_what_follows_it_stays() {
        let table = [
            // `ESC`, intermediates, a final byte: the `B` of the character set is part of it.
            ("\u{1b}(B\u{1b}[m", ""),
            ("\u{1b}(0x", "x"),
            ("\u{1b}7\u{1b}8ok", "ok"),
            ("\u{1b}c", ""),
            ("\u{1b}#8", ""),
            ("\u{1b} Fx", "x"),
            ("\u{1b}\\", ""),
            // `ESC` with nothing after it that can follow: it goes alone, and what is there stays.
            ("a\u{1b}", "a"),
            ("\u{1b}\nx", "\nx"),
            ("\u{1b}\u{e9}", "\u{e9}"),
            ("\u{1b}\u{1b}c", ""),
            // A control sequence: parameters, intermediates, one final byte, and no more.
            ("\u{1b}[31;1mred\u{1b}[0m", "red"),
            ("\u{1b}[?25lx", "x"),
            ("\u{1b}[38:2::255:0:0mx", "x"),
            ("\u{1b}[2 qx", "x"),
            ("\u{1b}[>4;2mx", "x"),
            ("\u{1b}[1;2;3;4;5;6H", ""),
            // A space is an intermediate byte, so `h` is the final byte of this one.
            ("\u{1b}[31 hello", "ello"),
            // One that is cut off ends at the first byte that is no part of a control sequence, and that byte is the person's.
            ("\u{1b}[31\nhello", "\nhello"),
            ("\u{1b}[31", ""),
            ("\u{1b}[", ""),
            ("\u{1b}[31\u{e9}", "\u{e9}"),
            ("\u{1b}[\u{7}x", "\u{7}x"),
            ("\u{1b}[;\u{1b}[1mx", "x"),
            // A string ends at the bell, or at ST as two bytes or as one character...
            ("a\u{1b}]0;title\u{7}b", "ab"),
            ("a\u{1b}]0;title\u{1b}\\b", "ab"),
            ("a\u{1b}]0;title\u{9c}b", "ab"),
            ("\u{1b}]8;;http://x\u{1b}\\link\u{1b}]8;;\u{1b}\\", "link"),
            // ...or at the end of its line, which stays, or where another sequence begins, which is read in its turn, or at the end of the text.
            ("a\u{1b}]0;title\nb", "a\nb"),
            ("a\u{1b}]0;title\r\nb", "a\r\nb"),
            ("a\u{1b}]0;ti\u{1b}[31mb", "ab"),
            ("a\u{1b}]0;title", "a"),
            // The other four kinds of string; a device control string is a string of one line, like the rest.
            ("x\u{1b}Pq#0;2;0\u{1b}\\y", "xy"),
            ("x\u{1b}Xbody\u{1b}\\y", "xy"),
            ("x\u{1b}^body\u{7}y", "xy"),
            ("x\u{1b}_body\u{1b}\\y", "xy"),
            ("x\u{1b}Pq\ny", "x\ny"),
            // The one-character forms of the introducers.
            ("\u{9b}31mtext", "text"),
            ("a\u{9b}", "a"),
            ("\u{9d}0;title\u{7}after", "after"),
            ("\u{9d}0;title\u{9c}after", "after"),
            ("\u{90}q\u{9c}after", "after"),
            ("\u{98}x\u{9e}y\u{9f}z\u{9c}after", "after"),
            // What is no introducer stays, and so do the words that only look like one; a caller drops the controls.
            ("\u{85}\u{9c}e", "\u{85}\u{9c}e"),
            ("[31m]0;x\\", "[31m]0;x\\"),
            // The letters of other scripts around a sequence are whole.
            ("\u{e9}\u{1b}[m\u{fc}", "\u{e9}\u{fc}"),
            ("\u{65e5}\u{672c}\u{1b}]0;\u{65e5}\u{672c}\u{7}\u{8a9e}", "\u{65e5}\u{672c}\u{8a9e}"),
        ];
        for (text, kept) in table {
            assert_eq!(plain(text), kept, "{text:?}");
        }
    }

    #[test]
    fn a_text_with_no_sequence_is_not_copied_and_one_with_a_sequence_is_a_new_text() {
        assert!(matches!(without_escapes("plain, with \u{e9} and a tab\t and a newline\n"), Cow::Borrowed(_)));
        assert!(matches!(without_escapes(""), Cow::Borrowed("")));
        assert!(matches!(without_escapes("a\u{1b}[mb"), Cow::Owned(_)));
    }

    #[test]
    fn a_megabyte_of_hostile_text_costs_a_few_looks_a_byte() {
        // A reader that goes back over what it passed (to see whether a string has an end, to find a final byte that is not there) does, for
        // every sequence of these, as much work as there is text left: here that is minutes, and a bound of looks tells it at once.
        let units = [
            "\u{1b}]",
            "\u{1b}]0;x",
            "\u{1b}[",
            "\u{1b}[1;",
            "\u{1b}",
            "\u{1b}(",
            "\u{1b}P",
            "\u{1b}\u{1b}[m",
            "\u{9d}",
            "\u{9b}",
            "\u{9d}\u{9c}",
            "\u{1b}]x\u{1b}",
            "\u{1b}[\u{1b}",
            "x\n\u{1b}]0;title",
            "\u{1b}]\u{7}",
        ];
        for unit in units {
            let text = unit.repeat((1 << 20) / unit.len());
            let used = looks(&text);
            assert!(used <= 4 * text.len(), "{unit:?}: {used} looks for {} bytes", text.len());
        }
        // One string, one control sequence and one run of plain text as long as that: one pass each.
        for text in [format!("\u{1b}]{}", "a".repeat(1 << 20)), format!("\u{1b}[{}", "1;".repeat(1 << 19)), "a".repeat(1 << 20)] {
            assert!(looks(&text) <= 4 * text.len());
        }
    }

    #[test]
    fn however_it_is_cut_short_or_mixed_what_is_left_has_no_introducer_and_is_a_part_of_what_was_given() {
        let alphabet = [
            '\u{1b}', '[', ']', '(', 'P', '\\', '\u{7}', '\n', '\r', ';', '1', 'm', 'x', '\u{e9}', '\u{9b}', '\u{9d}', '\u{9c}', '\u{90}', ' ', '?',
            '_',
        ];
        let mut state: u64 = 0x2545_f491_4f6c_dd1d;
        for round in 0..300 {
            let text: String = (0..200 + round)
                .map(|_| {
                    state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                    alphabet[(state >> 33) as usize % alphabet.len()]
                })
                .collect();
            let kept = plain(&text);
            assert!(!kept.contains(begins), "{text:?} -> {kept:?}");
            // What is left is the text with pieces taken out: its characters, in their order.
            let mut rest = text.chars();
            assert!(kept.chars().all(|c| rest.any(|t| t == c)), "{text:?} -> {kept:?}");
            // With nothing in it to begin a sequence, reading it again changes nothing.
            assert_eq!(plain(&kept), kept);
            assert!(looks(&text) <= 4 * text.len(), "{text:?}");
        }
    }
}
