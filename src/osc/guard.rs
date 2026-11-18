//! A title or a write to the clipboard that the program cancels is not done (b479, fix151; b442 found it and pinned it as the emulator's own way).
//!
//! The emulator underneath (`vte` 0.15.0) acts on an operating system command at its end, and takes the bytes CAN and SUB for an end as it takes
//! BEL: a program that wrote `ESC ] 0 ; a title` and then cancelled it had the title set to the words it had written, and one that cancelled
//! `ESC ] 52 ; c ; ...` had the clipboard written with the payload it had written. xterm throws such a string away, and a program that cancels
//! one means it. The parser cannot be told, so what it is given is changed here, where the bytes of a pane come in: a string of the kinds that
//! reach outside the grid (a title, `0` and `2`; the clipboard, `52`) is held back from its `ESC ]` to its end. When it ends as it should (BEL,
//! `ESC \`, or the `ESC` that begins whatever follows) it goes on to the emulator whole, as it was written. When it is cancelled it is dropped,
//! and the emulator is given the byte that cancelled it, alone, which it takes as it takes any: it was in no string.
//!
//! Nothing is changed or reordered, only given later (and, for a cancelled string, left out), so the emulator reads one stream whatever pieces the
//! bytes come in. Everything else (text, colours, every other string) goes on in the same call, at once. What is held is bounded: a string longer
//! than `HELD_MOST` is not held but given on as it comes, and ends as it ends, as every string did before.

const ESC: u8 = 0x1b;
const BEL: u8 = 0x07;
const CAN: u8 = 0x18;
const SUB: u8 = 0x1a;

/// The kinds of string that are held: what the emulator does outside its grid (`vte`'s `osc_dispatch` sets a title for `0` and `2`, and
/// stores to the clipboard for `52`). The colours (`4`, `10`, `11`, `12`) act on a cancel too and are not held: a window that is told to
/// take them away would be a change of what a program may ask, which this is not.
const KINDS: [&[u8]; 3] = [b"0", b"2", b"52"];

/// The most that is held for one string: a megabyte, which is most of a write to the clipboard of 750 KB of text. A pane that is cut off in the
/// middle of a string holds this much and no more, and the emulator holds as much (`vte` keeps the bytes of a string until its end).
const HELD_MOST: usize = 1 << 20;

/// What has been held back of the bytes of one pane, for the pieces they come in are cut anywhere.
#[derive(Default)]
pub(super) struct Guard {
    /// From the `ESC` of a string that may still be cancelled to the end of the bytes that were given: or the few bytes (`ESC`, `ESC ]`,
    /// `ESC ] 5`) of what is too short to be told yet. Empty when nothing is held.
    held: Vec<u8>,
    /// What `held` is, when it is a string of the kinds that are held whose kind and `;` have been read and that has no end yet. More bytes that end nothing
    /// are added to it as they are and it is not looked through again: a program writes a string a few bytes at a time and a pipe hands it on as it comes,
    /// and what is held (a megabyte at the most) joined to each piece and read from its first byte would be copied and read once for each of them.
    open: bool,
}

impl Guard {
    /// Calls `give` with what goes on to the emulator out of `bytes` and of what was held before them, in order, and holds back what may still
    /// be cancelled.
    pub(super) fn pass(&mut self, bytes: &[u8], mut give: impl FnMut(&[u8])) {
        // The common case: text, and nothing held.
        if self.held.is_empty() && !bytes.contains(&ESC) {
            give(bytes);
            return;
        }
        // More of a string that is held, and no end in it: it is held as well, and what was held is not read again.
        if self.open && self.held.len() + bytes.len() <= HELD_MOST && !bytes.iter().any(|&byte| matches!(byte, BEL | ESC | CAN | SUB)) {
            self.held.extend_from_slice(bytes);
            return;
        }
        self.open = false;
        let joined;
        let work: &[u8] = if self.held.is_empty() {
            bytes
        } else {
            joined = [self.held.as_slice(), bytes].concat();
            self.held.clear();
            &joined
        };
        let mut give = |part: &[u8]| {
            if !part.is_empty() {
                give(part);
            }
        };
        // `work[from..]` is not yet given; `at` is where the next `ESC` is looked for.
        let (mut from, mut at) = (0, 0);
        while let Some(offset) = work[at..].iter().position(|&byte| byte == ESC) {
            let start = at + offset;
            match work.get(start + 1) {
                // The piece ends on the `ESC`: whether a string begins is told by the next one.
                None => {
                    give(&work[from..start]);
                    self.held.extend_from_slice(&work[start..]);
                    return;
                }
                Some(&b']') => {}
                Some(_) => {
                    at = start + 1;
                    continue;
                }
            }
            // `ESC ]`, the digits of its kind and the `;` after them.
            let digits = work[start + 2..].iter().take(4).take_while(|byte| byte.is_ascii_digit()).count();
            let after = start + 2 + digits;
            match work.get(after) {
                Some(&b';') if KINDS.contains(&&work[start + 2..after]) => {}
                // The piece ends inside the kind.
                None if digits < 4 => {
                    give(&work[from..start]);
                    self.held.extend_from_slice(&work[start..]);
                    return;
                }
                // A string that reaches nowhere outside the grid, or none: it goes on as it is.
                _ => {
                    at = after;
                    continue;
                }
            }
            let body = after + 1;
            match work[body..].iter().position(|&byte| matches!(byte, BEL | ESC | CAN | SUB)).map(|offset| body + offset) {
                // Not ended yet.
                None if work.len() - start <= HELD_MOST => {
                    give(&work[from..start]);
                    self.held.extend_from_slice(&work[start..]);
                    self.open = true;
                    return;
                }
                // Too long to hold: it goes on as it comes.
                None => at = body,
                // Cancelled: the string is dropped, and the byte that cancelled it goes on alone.
                Some(end) if matches!(work[end], CAN | SUB) => {
                    give(&work[from..start]);
                    (from, at) = (end, end);
                }
                // Ended by BEL, or by an `ESC` (`ESC \`, or the beginning of what follows): as it was.
                Some(end) => at = end,
            }
        }
        give(&work[from..]);
    }

    /// Whether anything is held back.
    #[cfg(test)]
    pub(super) fn is_holding(&self) -> bool {
        !self.held.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a guard gives of `pieces` in order, joined, and whether it holds anything at the end.
    fn given(pieces: &[&[u8]]) -> (Vec<u8>, bool) {
        let mut guard = Guard::default();
        let mut out = Vec::new();
        for piece in pieces {
            guard.pass(piece, |part| out.extend_from_slice(part));
        }
        (out, guard.is_holding())
    }

    #[test]
    fn text_and_the_other_strings_go_on_in_the_same_call_and_whole() {
        let mut guard = Guard::default();
        let mut calls = Vec::new();
        for text in [&b"plain text\r\n"[..], b"\x1b[31mred\x1b[0m", b"\x1b]8;;https://example.dev\x07link\x1b]8;;\x07", b"\x1b]133;A\x07$ "] {
            guard.pass(text, |part| calls.push(part.to_vec()));
            assert_eq!(calls.pop().as_deref(), Some(text), "{:?} is given at once", String::from_utf8_lossy(text));
            assert!(calls.is_empty() && !guard.is_holding());
        }
    }

    #[test]
    fn a_string_that_ends_is_given_whole_and_one_that_is_cancelled_is_dropped_with_only_the_cancel_going_on() {
        for (stream, gone) in [
            (&b"a\x1b]0;a title\x07b"[..], &b""[..]),
            (b"a\x1b]0;a title\x1b\\b", b""),
            (b"a\x1b]2;a title\x1b[1mb", b""),
            (b"a\x1b]52;c;aGVsbG8=\x07b", b""),
            (b"a\x1b]0;a title\x18b", b"\x1b]0;a title"),
            (b"a\x1b]2;a title\x1ab", b"\x1b]2;a title"),
            (b"a\x1b]52;p;aGVsbG8=\x18b", b"\x1b]52;p;aGVsbG8="),
        ] {
            // The stream with the dropped string taken out is what the emulator is to read, however the stream was cut.
            let mut want = stream.to_vec();
            if !gone.is_empty() {
                let at = stream.windows(gone.len()).position(|window| window == gone).expect("the cancelled string is in the stream");
                want.drain(at..at + gone.len());
            }
            for cut in 0..=stream.len() {
                let (out, holding) = given(&[&stream[..cut], &stream[cut..]]);
                assert_eq!(out, want, "{:?} cut at {cut}", String::from_utf8_lossy(stream));
                assert!(!holding, "nothing is held at the end of {:?}", String::from_utf8_lossy(stream));
            }
            let ones: Vec<&[u8]> = stream.chunks(1).collect();
            assert_eq!(given(&ones).0, want, "{:?} a byte at a time", String::from_utf8_lossy(stream));
        }
    }

    #[test]
    fn a_string_that_has_not_ended_is_held_and_nothing_before_it_is() {
        let mut guard = Guard::default();
        let mut out = Vec::new();
        guard.pass(b"before\x1b]0;a ti", |part| out.extend_from_slice(part));
        assert_eq!(out, b"before");
        assert!(guard.is_holding());
        guard.pass(b"tle", |part| out.extend_from_slice(part));
        assert_eq!(out, b"before");
        guard.pass(b"\x07after", |part| out.extend_from_slice(part));
        assert_eq!(out, b"before\x1b]0;a title\x07after");
        assert!(!guard.is_holding());
    }

    #[test]
    fn an_escape_at_the_end_of_a_piece_is_held_for_the_next_one_to_tell() {
        assert_eq!(given(&[&b"x\x1b"[..], &b"[1my"[..]]), (b"x\x1b[1my".to_vec(), false));
        assert_eq!(given(&[&b"x\x1b"[..], &b"]0;t\x18y"[..]]), (b"x\x18y".to_vec(), false), "a string that begins across the pieces is cancelled all the same");
        assert_eq!(given(&[&b"x\x1b"[..], &b"]8;;u\x07y"[..]]), (b"x\x1b]8;;u\x07y".to_vec(), false), "and another is given as it was");
    }

    #[test]
    fn a_string_longer_than_the_bound_is_not_held_and_goes_on_as_it_comes() {
        let mut stream = b"\x1b]52;c;".to_vec();
        stream.extend(std::iter::repeat_n(b'A', HELD_MOST + 10));
        let mut guard = Guard::default();
        let mut out = Vec::new();
        guard.pass(&stream, |part| out.extend_from_slice(part));
        assert_eq!(out, stream, "what is too long to hold is given at once");
        assert!(!guard.is_holding());
        guard.pass(b"\x18more", |part| out.extend_from_slice(part));
        assert!(out.ends_with(b"\x18more"), "and ends as it ends, as it did before");
    }
}
