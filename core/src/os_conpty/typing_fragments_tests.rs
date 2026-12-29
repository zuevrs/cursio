//! Text typed into a pane that arrives in pieces: the writer of a pane (`server::write_pane`) writes each piece that it is handed as it comes, so a text that a window or a far end gives in parts
//! reaches the console as parts, cut where they were cut, in the middle of a letter of two or four bytes as well as between lines. A text of many lines in UTF-8 (Cyrillic, an emoji, a family of
//! emoji that are joined, Japanese, a letter with its accent as a character of its own, a blank line, the Return between the lines) is written in two pieces, a byte at a time, and in a piece for
//! each place that is inside a letter, with a pause between the pieces so that the console reads each as it comes; the program that reads it (the stand-in of `typing_tests`) says what it read, and that
//! is what the whole text says.

use super::*;

/// The text: lines that end with the Return, as `server::said_text` makes the ends of the lines of a text that is said to a pane, and a blank line between.
fn text_of_many_lines() -> String {
    format!("{HELLO}, \u{43c}\u{438}\u{440}\r\u{432}\u{442}\u{43e}\u{440}\u{430}\u{44f} \u{441}\u{442}\u{440}\u{43e}\u{43a}\u{430} {GRINNING} {TECHNOLOGIST}\r\r{JAPANESE} e\u{301} \u{20bb7}\rlast line")
}

/// The places in `bytes` that are inside a letter: the byte there is one that follows the first of its letter.
fn inside_a_letter(bytes: &[u8]) -> Vec<usize> {
    (1..bytes.len()).filter(|&at| bytes[at] & 0xC0 == 0x80).collect()
}

/// `bytes` written into a new pane, a piece at a time (cut before each place in `cuts`), with a pause after each, then the mark that ends what the program reads; what the program says it read.
fn written_in_pieces(bytes: &[u8], cuts: &[usize]) -> String {
    let (process, handle) = stand_in(READS_TEXT);
    let pane = PaneWriter::start(&handle);
    let mut from = 0;
    for &at in cuts.iter().chain(std::iter::once(&bytes.len())) {
        if at > from {
            pane.write(bytes[from..at].to_vec());
            from = at;
            std::thread::sleep(Duration::from_millis(4));
        }
    }
    pane.write(vec![END as u8]);
    let said = read_done(&handle);
    let wrote = pane.ends_within(Duration::from_secs(10));
    handle.kill();
    let mut process = process;
    let _ = ended_within(&mut process, slack_for(Duration::from_secs(10)));
    if wrote { said } else { format!("{said} (and the writer of the pane did not end)") }
}

#[test]
fn a_text_of_many_lines_that_reaches_a_pane_in_pieces_is_read_by_its_program_as_the_text_that_was_written() {
    let text = text_of_many_lines();
    let bytes = text.as_bytes();
    let inside = inside_a_letter(bytes);
    // The places inside a letter of each width: the first of the letter after the Cyrillic letter that begins the text, the emoji (after one byte, two and three), the Japanese letters.
    assert!(inside.len() > 20, "the text has places to cut in: {}", inside.len());
    let emoji = text.find(GRINNING).expect("the emoji is in the text");
    let japanese = text.find(JAPANESE).expect("the Japanese is in the text");
    let cases: Vec<(&str, Vec<usize>)> = vec![
        ("whole, in one piece", vec![]),
        ("in two, inside the first letter", vec![1]),
        ("in two, after one byte of the four of an emoji", vec![emoji + 1]),
        ("in two, after two bytes of the four of an emoji", vec![emoji + 2]),
        ("in two, after three bytes of the four of an emoji", vec![emoji + 3]),
        ("in two, after one byte of the three of a Japanese letter", vec![japanese + 1]),
        ("in two, after two bytes of the three of a Japanese letter", vec![japanese + 2]),
        ("in two, between a Return and the next one", vec![text.find("\r\r").expect("two Returns") + 1]),
        ("at every place that is inside a letter", inside.clone()),
        ("a byte at a time", (1..bytes.len()).collect()),
    ];
    let wanted = done_for(&text);
    let mut wrong = Vec::new();
    for (name, cuts) in cases {
        let said = written_in_pieces(bytes, &cuts);
        if said != wanted {
            wrong.push(format!("{name}: the program says {said:?}, not {wanted:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
