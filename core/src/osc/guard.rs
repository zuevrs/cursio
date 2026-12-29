//! What the emulator is given of an operating system command: a string that begins with `ESC ]` (a title, a link, the clipboard, a picture, a mark of the shell).
//!
//! The emulator underneath (`vte` 0.15.0) acts on such a string at its end, and takes the bytes CAN and SUB for an end as it takes BEL, and it keeps the bytes of the string in a `Vec`
//! that only the end of the string empties. The parser cannot be told what a program means by a string, so what it is given is changed here, where the bytes of a pane come in: a string
//! is held back from its `ESC ]` to its end. When it ends as it should (BEL, `ESC \`, or the `ESC` that begins whatever follows) it goes on to the emulator whole, as it was written.
//! Two kinds of string do not go on that way:
//!
//! - A title or a write to the clipboard that the program cancels is not done (b479, fix151; b442 found it and pinned it as the emulator's own way). A program that wrote `ESC ] 0 ; a title`
//!   and then cancelled it had the title set to the words it had written, and one that cancelled `ESC ] 52 ; c ; ...` had the clipboard written with the payload it had written. xterm throws
//!   such a string away, and a program that cancels one means it. So a string of the kinds that reach outside the grid (`KINDS`) that is cancelled is dropped, and the emulator is given the
//!   byte that cancelled it, alone, which it takes as it takes any: it was in no string. The colours (`4`, `10`, `11`, `12`) act on a cancel too and go on as they were written: a window that is
//!   told to take them away would be a change of what a program may ask, which this is not.
//! - A string longer than `HELD_MOST`, 1 MiB (1,048,576 bytes), is dropped whole (b2683). `ESC ] 8 ; ;` and then any amount of text made the emulator keep all of it: 8 MiB of it took 16.8 MB, a gigabyte
//!   two, in the server and again in each window, and a stray `ESC ]` in a big file of text held the rest of the file. The emulator is never given the beginning of such a string, and what follows it
//!   up to its end is thrown away as it comes, so the guard holds no more than the bound and the emulator keeps no more than twice it (a `Vec` that grows doubles). A picture (OSC 1337) and a write to
//!   the clipboard (OSC 52) that are under the bound go on whole; one over it is not shown, or copied. The bound is of the string from its `ESC` to the byte before its end.
//!
//! Nothing is changed or reordered, only given later (and, for a cancelled or a too long string, left out), so the emulator reads one stream whatever pieces the bytes come in. Everything
//! else (text, colours, every escape sequence that is no string) goes on in the same call, at once.

const ESC: u8 = 0x1b;
const BEL: u8 = 0x07;
const CAN: u8 = 0x18;
const SUB: u8 = 0x1a;

/// The kinds of string that a cancel throws away: what the emulator does outside its grid (`vte`'s `osc_dispatch` sets a title for `0` and `2`, and stores to the clipboard for `52`).
const KINDS: [&[u8]; 3] = [b"0", b"2", b"52"];

/// The most that is held of one string, and the longest that is given to the emulator: 1 MiB, 1,048,576 bytes, which is most of a write to the clipboard of 750 KB of text. A pane that is cut
/// off in the middle of a string holds this much and no more, and the emulator holds at most twice as much (`vte` keeps the bytes of a string until its end, in a `Vec` that doubles).
const HELD_MOST: usize = 1 << 20;

/// What has been held back of the bytes of one pane, for the pieces they come in are cut anywhere.
#[derive(Default)]
pub(super) struct Guard {
    /// From the `ESC` of a string that has not ended to the end of the bytes that were given: or the one byte (`ESC`) of what is too short to be told yet. Empty when nothing is held.
    held: Vec<u8>,
    /// What `held` is, when it is a string (`ESC ]` and what came after) that has no end yet. More bytes that end nothing are added to it as they are and it is not looked through again:
    /// a program writes a string a few bytes at a time and a pipe hands it on as it comes, and what is held (a megabyte at the most) joined to each piece and read from its first byte would
    /// be copied and read once for each of them.
    open: bool,
    /// The rest of a string that was longer than the bound is going by: it is thrown away up to its end, and nothing is held.
    dropping: bool,
}

impl Guard {
    /// Calls `give` with what goes on to the emulator out of `bytes` and of what was held before them, in order, and holds back what may still be cancelled or may still prove too long.
    pub(super) fn pass(&mut self, bytes: &[u8], give: impl FnMut(&[u8])) {
        self.pass_within(HELD_MOST, bytes, give);
    }

    /// `pass` where a string is held up to `most` bytes (a test makes it short, so that a string of the bound's length is not a megabyte of test).
    fn pass_within(&mut self, most: usize, bytes: &[u8], mut give: impl FnMut(&[u8])) {
        // The rest of a string that was too long: thrown away up to its end. BEL ends it and goes with it; any other end is read as it is anywhere (it begins what follows, or it cancels).
        let bytes = if self.dropping {
            let Some(end) = bytes.iter().position(|&byte| matches!(byte, BEL | ESC | CAN | SUB)) else { return };
            self.dropping = false;
            &bytes[end + usize::from(bytes[end] == BEL)..]
        } else {
            bytes
        };
        // The common case: text, and nothing held.
        if self.held.is_empty() && !bytes.contains(&ESC) {
            give(bytes);
            return;
        }
        // More of a string that is held, and no end in it: it is held as well, and what was held is not read again.
        if self.open && self.held.len() + bytes.len() <= most && !bytes.iter().any(|&byte| matches!(byte, BEL | ESC | CAN | SUB)) {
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
            // `ESC ]`: a string begins, and its body after them.
            let body = start + 2;
            match work[body..].iter().position(|&byte| matches!(byte, BEL | ESC | CAN | SUB)).map(|offset| body + offset) {
                // Not ended yet: held while it is no longer than the bound, and thrown away as it comes when it is.
                None => {
                    give(&work[from..start]);
                    if work.len() - start <= most {
                        self.held.extend_from_slice(&work[start..]);
                        self.open = true;
                    } else {
                        self.dropping = true;
                    }
                    return;
                }
                // Ended, and longer than the bound: left out whole. BEL goes with it; any other end is read as it is anywhere.
                Some(end) if end - start > most => {
                    give(&work[from..start]);
                    let after = end + usize::from(work[end] == BEL);
                    (from, at) = (after, after);
                }
                // Cancelled, and of a kind that a cancel throws away: dropped, and the byte that cancelled it goes on alone.
                Some(end) if matches!(work[end], CAN | SUB) && reaches_outside(&work[body..end]) => {
                    give(&work[from..start]);
                    (from, at) = (end, end);
                }
                // Ended by BEL, or by an `ESC` (`ESC \`, or the beginning of what follows), or cancelled where the emulator is let do as it did: as it was.
                Some(end) => at = end,
            }
        }
        give(&work[from..]);
    }

    /// What is held back now, from the `ESC` that begins it: a string that has not ended, or the one byte (`ESC`) of what is too short to be told yet. Empty where nothing is held.
    pub(super) fn held(&self) -> &[u8] {
        &self.held
    }

    /// Whether anything is held back.
    #[cfg(any(test, test_support))]
    pub(super) fn is_holding(&self) -> bool {
        !self.held.is_empty()
    }
}

/// Whether a string with this body (what comes after `ESC ]`) is of a kind that a cancel throws away: one of `KINDS` and its `;`.
fn reaches_outside(body: &[u8]) -> bool {
    let digits = body.iter().take(4).take_while(|byte| byte.is_ascii_digit()).count();
    body.get(digits) == Some(&b';') && KINDS.contains(&&body[..digits])
}

#[cfg(test)]
mod bound_tests;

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
    fn a_string_longer_than_the_bound_is_left_out_whole_however_the_bytes_were_cut_and_what_follows_it_goes_on() {
        const MOST: usize = 16;
        // Every string kind, ended every way: the string and its BEL are gone; an `ESC` or a cancel that ends it is read as it is anywhere.
        let long = |head: &[u8], end: &[u8]| [b"a\x1b]".as_slice(), head, &[b'z'; MOST], end, b"b"].concat();
        for (stream, want) in [
            (long(b"8;;", b"\x07"), &b"ab"[..]),
            (long(b"1337;File=:", b"\x07"), b"ab"),
            (long(b"52;c;", b"\x07"), b"ab"),
            (long(b"0;", b"\x1b\\"), b"a\x1b\\b"),
            (long(b"8;;", b"\x1b[1m"), b"a\x1b[1mb"),
            (long(b"8;;", b"\x18"), b"a\x18b"),
            (long(b"52;c;", b"\x1a"), b"a\x1ab"),
        ] {
            for cut in 0..=stream.len() {
                let mut guard = Guard::default();
                let mut out = Vec::new();
                guard.pass_within(MOST, &stream[..cut], |part| out.extend_from_slice(part));
                guard.pass_within(MOST, &stream[cut..], |part| out.extend_from_slice(part));
                assert_eq!(out, want, "{:?} cut at {cut}", String::from_utf8_lossy(&stream));
                assert!(!guard.is_holding(), "nothing is held at the end of {:?}", String::from_utf8_lossy(&stream));
            }
            let mut guard = Guard::default();
            let mut out = Vec::new();
            for byte in &stream {
                guard.pass_within(MOST, std::slice::from_ref(byte), |part| out.extend_from_slice(part));
            }
            assert_eq!(out, want, "{:?} a byte at a time", String::from_utf8_lossy(&stream));
        }
        // A string of exactly the bound is held and given; one byte more is left out.
        let at_the_bound = [b"\x1b]8;;".as_slice(), &[b'z'; MOST - 5], b"\x07"].concat();
        let over = [b"\x1b]8;;".as_slice(), &[b'z'; MOST - 4], b"\x07"].concat();
        let (mut guard, mut out) = (Guard::default(), Vec::new());
        guard.pass_within(MOST, &at_the_bound, |part| out.extend_from_slice(part));
        assert_eq!(out, at_the_bound, "a string of {MOST} bytes, from its ESC to the byte before its end, is given");
        out.clear();
        guard.pass_within(MOST, &over, |part| out.extend_from_slice(part));
        assert!(out.is_empty(), "one byte more is left out: {out:?}");
    }
}
