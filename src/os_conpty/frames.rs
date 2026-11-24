//! A frame of a window (`ESC ] 7701 ; json BEL`, which `chat::input_command` writes), carried into a pseudo-console so that the program there gets it.
//!
//! A Thread is a program, `cursio acp`, that draws its conversation on the screen of its pane as frames that the window reads, and is answered by frames in the
//! other direction, typed into the pane where its keys go. A Unix terminal takes them as they are. The input of a pseudo-console is a reader of keys: a letter it
//! knows for a key it keeps, and an operating system command it throws away whole, so that not one letter of a frame is ever read by the program. The win32 input
//! mode that the console asks for itself (`ESC [ ? 9001 h`, see the top of `os_conpty`) is the form in which a key of any letter, Escape and the bell among them, is
//! given to it and kept: `ESC [ Vk ; Sc ; Uc ; Kd ; Cs ; Rc _`, with the letter in `Uc` as a number. A frame is therefore written as a key for each letter of it,
//! pressed and let go (the virtual key, the scan code and the state of the control keys are 0: the letter is all there is of the key). The program reads the keys
//! with VT input, the letters of the records are the bytes of the frame, and the one decoder of `ttyio` reads it as it does everywhere else.
//!
//! Only a frame is changed, and what is not one is left as it is, so that what a person types and what a program is told (an arrow, a paste, the answer to a
//! question of the terminal) goes in the form that the console reads best. This is a function of the bytes of one write and holds no state: a window writes a
//! frame whole, in one write, and the writer of the pane takes one write at a time.

use std::borrow::Cow;
use std::io::Write as _;

/// How a frame of a window begins.
const START: &[u8] = b"\x1b]7701;";

/// What is written into the input of a console in front of the first key that follows a new size of it: the Shift key pressed and let go, as the console is told of a key in the win32 input
/// mode (the virtual key 16, the scan code of the left Shift, no letter). A program that reads its keys through the console and not as bytes (the bash of Git for Windows) takes a new size
/// when it next reads a key, and loses that key: a line typed after a new size, at once or long after, lost its first letter in about one line of three. The key that has no letter is the
/// one that it loses in its place. No program makes anything of it: a program that asked for VT input reads nothing of it (`keys_tests`), and one that reads key records leaves out a key
/// that is only a modifier. The server queues it as it gives a console its size, and the writer of the pane holds it back for the first key (`write_pane_counted`).
pub(crate) const SIZE_TAKEN: &[u8] = b"\x1b[16;42;0;1;16;1_\x1b[16;42;0;0;0;1_";

/// How long a console is left to take a new size before `SIZE_TAKEN` is written: the size goes to it on a pipe of its own and the keys on another, and a key that went in at once was
/// read before the size by about one line in seventy (the console paints its screen again within 20 ms of the size, as a line of its output shows). Its two users, the writer of a
/// pane and `typing_tests`, are for Windows, so a build for another system (which has this file for the tests of the keys) has no use for it.
#[cfg(windows)]
pub(crate) const SIZE_SETTLES: std::time::Duration = std::time::Duration::from_millis(40);

/// The most room that the keys of a write are begun in: a megabyte. A write of hundreds of megabytes (a paste with a frame in it) was given 18 times its length before one
/// byte of it was written, which is gigabytes from the allocator at once, and most of such a write is no frame. The buffer grows as the keys come (it doubles each time:
/// nine times from here to half a gigabyte), and a write of ordinary size is begun at its 18 times, as it was.
const START_AT_MOST: usize = 1 << 20;

/// The room that the keys of a write are begun in: `len` bytes, 18 times over (what the frames of an ordinary write come to), and never more than `START_AT_MOST`.
fn start_capacity(len: usize) -> usize {
    len.saturating_mul(18).min(START_AT_MOST)
}

/// `bytes` as they are written into the input of a pseudo-console: each frame of a window as the keys of its letters, and the rest as it is. A frame ends with the bell
/// or with `ESC \`, which are keys of it too; one that has no end in the bytes goes to the end of them.
pub(crate) fn console_input(bytes: &[u8]) -> Cow<'_, [u8]> {
    let Some(mut at) = find(bytes, START) else {
        return Cow::Borrowed(bytes);
    };
    let mut out = Vec::with_capacity(start_capacity(bytes.len()));
    let mut rest = bytes;
    loop {
        out.extend_from_slice(&rest[..at]);
        let frame = frame_length(&rest[at..]);
        keys_of(&rest[at..at + frame], &mut out);
        rest = &rest[at + frame..];
        match find(rest, START) {
            Some(next) => at = next,
            None => break,
        }
    }
    out.extend_from_slice(rest);
    Cow::Owned(out)
}

/// How long the frame that begins `frame` is, its end included.
fn frame_length(frame: &[u8]) -> usize {
    let mut at = START.len();
    while at < frame.len() {
        match frame[at] {
            0x07 => return at + 1,
            0x1b if frame.get(at + 1) == Some(&b'\\') => return at + 2,
            _ => at += 1,
        }
    }
    frame.len()
}

/// The keys of the letters of `text`, each pressed and let go, as the console is told of them in the win32 input mode. A letter that is not in the basic plane is two units of 16
/// bits, and each is a key, as it is when a keyboard makes one.
fn keys_of(text: &[u8], out: &mut Vec<u8>) {
    for unit in String::from_utf8_lossy(text).encode_utf16() {
        for down in [1, 0] {
            // Writing to a `Vec` does not fail.
            let _ = write!(out, "\x1b[0;0;{unit};{down};0;1_");
        }
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a console reads back from `bytes`: the letters of the keys that went down, in the win32 input mode, and the bytes that are not part of one as they are.
    fn read_back(bytes: &[u8]) -> Vec<u8> {
        let mut units: Vec<u16> = Vec::new();
        let mut plain: Vec<u8> = Vec::new();
        let flush = |units: &mut Vec<u16>, plain: &mut Vec<u8>| {
            if !units.is_empty() {
                plain.extend_from_slice(String::from_utf16_lossy(units).as_bytes());
                units.clear();
            }
        };
        let mut at = 0;
        while at < bytes.len() {
            if bytes[at..].starts_with(b"\x1b[") {
                let end = bytes[at..].iter().position(|&byte| byte == b'_').map(|n| at + n);
                let finishing = end.filter(|&end| bytes[at + 2..end].iter().all(|&byte| byte.is_ascii_digit() || byte == b';'));
                if let Some(end) = finishing {
                    let fields: Vec<&str> = std::str::from_utf8(&bytes[at + 2..end]).unwrap().split(';').collect();
                    assert_eq!(fields.len(), 6, "a key has six fields: {fields:?}");
                    assert_eq!((fields[0], fields[1], fields[4], fields[5]), ("0", "0", "0", "1"), "no virtual key, no scan code, no control keys, once");
                    if fields[3] == "1" {
                        units.push(fields[2].parse().unwrap());
                    }
                    at = end + 1;
                    continue;
                }
            }
            flush(&mut units, &mut plain);
            plain.push(bytes[at]);
            at += 1;
        }
        flush(&mut units, &mut plain);
        plain
    }

    #[test]
    fn what_is_no_frame_is_written_as_it_is() {
        for text in [
            &b""[..],
            b"hello\r",
            b"\x1b[A\x1b[B",
            b"\x1b[200~pasted\r\ntext\x1b[201~",
            b"\x1b]52;c;aGVsbG8=\x07",
            b"\x1b]7700;key;{}\x07",
            b"\x1b]7701",
            b"\x1b]770",
            "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}".as_bytes(),
        ] {
            let said = console_input(text);
            assert!(matches!(said, Cow::Borrowed(_)), "{:?} is taken as it is", String::from_utf8_lossy(text));
            assert_eq!(&*said, text);
        }
    }

    #[test]
    fn what_follows_a_new_size_is_the_shift_key_pressed_and_let_go_with_no_letter_and_is_no_frame() {
        let text = std::str::from_utf8(SIZE_TAKEN).unwrap();
        let records: Vec<Vec<u32>> =
            text.split('_').filter(|record| !record.is_empty()).map(|record| record.trim_start_matches("\x1b[").split(';').map(|field| field.parse().unwrap()).collect()).collect();
        assert_eq!(records.len(), 2, "one press and one release: {text:?}");
        for record in &records {
            assert_eq!((record.len(), record[0], record[1], record[2], record[5]), (6, 16, 42, 0, 1), "the key Shift, and no letter, once: {record:?}");
        }
        assert_eq!((records[0][3], records[1][3]), (1, 0), "pressed, then let go");
        assert!(matches!(console_input(SIZE_TAKEN), Cow::Borrowed(_)), "it is written as it is");
    }

    #[test]
    fn a_key_is_pressed_and_let_go_with_its_letter_alone() {
        let frame = console_input(b"\x1b]7701;a\x07");
        let text = String::from_utf8(frame.into_owned()).unwrap();
        assert!(text.starts_with("\x1b[0;0;27;1;0;1_\x1b[0;0;27;0;0;1_\x1b[0;0;93;1;0;1_"), "{text:?}: Escape first, then the bracket");
        assert!(text.contains("\x1b[0;0;55;1;0;1_\x1b[0;0;55;0;0;1_\x1b[0;0;55;1;0;1_"), "{text:?}: a 7, and a second 7 after its own up");
        assert!(text.ends_with("\x1b[0;0;97;1;0;1_\x1b[0;0;97;0;0;1_\x1b[0;0;7;1;0;1_\x1b[0;0;7;0;0;1_"), "{text:?}: the `a` and then the bell, which is a key of it");
    }

    #[test]
    fn a_frame_is_what_the_program_reads_whatever_it_holds_and_what_is_around_it_is_left() {
        let json = r#"{"t":"say","text":"a ; b \"quoted\" \\ \u001b [x] \r\n \u0007 пр \u20ac 😀 \u{1F600}","files":["C:\\Users\\me\\a b.txt"]}"#;
        let frame = format!("\x1b]7701;{json}\x07");
        for (before, after) in [("", ""), ("abc", ""), ("", "\r"), ("\x1b[A", "\x1b[B"), ("\x1b]52;c;x\x07", "tail")] {
            let written = [before.as_bytes(), frame.as_bytes(), after.as_bytes()].concat();
            let sent = console_input(&written);
            assert!(sent.starts_with(before.as_bytes()), "what comes before the frame is not changed");
            assert!(sent.ends_with(after.as_bytes()), "nor what comes after it");
            // The bell that ends the frame is a key of it, the last one, and what comes after the frame comes straight after that key: a bell that is let through as it is is no key.
            assert!(sent[..sent.len() - after.len()].ends_with(b"\x1b[0;0;7;0;0;1_"), "the bell is the last key of the frame, before {after:?}");
            assert!(!sent.windows(START.len()).any(|window| window == START), "no frame is left in the form that the console throws away");
            assert_eq!(read_back(&sent), written, "before {before:?} and after {after:?}");
        }
    }

    #[test]
    fn a_letter_outside_the_basic_plane_is_two_keys_as_a_keyboard_makes_it() {
        let sent = console_input("\x1b]7701;{\"text\":\"\u{1F600}\"}\x07".as_bytes());
        let text = String::from_utf8(sent.into_owned()).unwrap();
        assert!(text.contains("\x1b[0;0;55357;1;0;1_\x1b[0;0;55357;0;0;1_\x1b[0;0;56832;1;0;1_\x1b[0;0;56832;0;0;1_"), "the two halves of the pair, one key each: {text}");
    }

    #[test]
    fn a_frame_ends_with_the_bell_or_with_escape_and_a_backslash_and_what_is_after_the_end_is_not_in_it() {
        let by_st = console_input(b"\x1b]7701;{}\x1b\\xy");
        assert_eq!(read_back(&by_st), b"\x1b]7701;{}\x1b\\xy");
        assert!(by_st.ends_with(b"xy"), "the letters after the end are as typed");
        let by_bell = console_input(b"\x1b]7701;{}\x07xy");
        assert!(by_bell.ends_with(b"\x1b[0;0;7;0;0;1_xy"));
        // A frame that is not ended goes to the end of what was written.
        let cut = console_input(b"\x1b]7701;{\"t\":\"sa");
        assert_eq!(read_back(&cut), b"\x1b]7701;{\"t\":\"sa");
        assert!(cut.ends_with(b"\x1b[0;0;97;0;0;1_"));
    }

    #[test]
    fn two_frames_in_one_write_and_text_between_them() {
        let written = b"one\x1b]7701;{\"t\":\"cancel\"}\x07two\x1b]7701;{\"t\":\"resend\"}\x07three";
        let sent = console_input(written);
        assert_eq!(read_back(&sent), written);
        assert!(sent.windows(5).any(|window| window == b"two\x1b["), "the text between the two frames is as it was typed");
        assert!(sent.ends_with(b"\x1b[0;0;7;0;0;1_three"));
    }

    #[test]
    fn a_write_of_hundreds_of_megabytes_is_not_given_a_buffer_of_gigabytes_before_a_byte_of_it_is_written() {
        const MB: usize = 1 << 20;
        // The room is a function of the length alone: no buffer of 300 MB is made here, and none is asked for.
        assert!(start_capacity(300 * MB) <= 4 * MB, "a paste of 300 MB is given a start of {} bytes", start_capacity(300 * MB));
        assert!(start_capacity(usize::MAX) <= 4 * MB, "a length that overflows is no start of gigabytes either: {}", start_capacity(usize::MAX));
        // A write of an ordinary size is given its room at once, as it was: 18 times its length, which is what a frame of the usual words needs to be written without growing.
        for len in [0, 1, 100, 4096, 50_000] {
            assert_eq!(start_capacity(len), len * 18, "a write of {len} bytes");
        }
        // Whatever the start, the keys of a frame that come to more than it come out whole: the buffer grows.
        let text = "x".repeat(50_000);
        let written = format!("\x1b]7701;{{\"t\":\"say\",\"text\":\"{text}\"}}\x07");
        let sent = console_input(written.as_bytes());
        assert!(sent.len() > start_capacity(written.len()), "{} bytes of keys are more than the {} that they began in", sent.len(), start_capacity(written.len()));
        assert_eq!(read_back(&sent), written.as_bytes());
    }

    #[test]
    fn a_frame_of_the_most_that_a_window_says_is_still_a_frame() {
        let text = "x".repeat(130_000);
        let written = format!("\x1b]7701;{{\"t\":\"say\",\"text\":\"{text}\"}}\x07");
        let sent = console_input(written.as_bytes());
        assert_eq!(read_back(&sent), written.as_bytes());
        assert!(sent.len() < written.len() * 40, "a key of a letter is about {} bytes", sent.len() / written.len());
    }
}
